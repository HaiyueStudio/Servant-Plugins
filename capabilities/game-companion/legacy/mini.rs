#![windows_subsystem = "windows"]
#![allow(dead_code)]
mod avatar;
mod bridge;
mod cast;
mod daily;
mod gpu;
mod hya;
mod package_files;
mod protocol;
mod roles;
use package_files as wardrobe;
mod motion;
mod wire;
mod rhythm {
    pub type Rhythm = serde_json::Value;
}
mod coach;
mod depot;
mod evolution;
mod game_catalog;
mod mini_tip;
mod policy_lab;
mod provider_menu;
fn provider_home() -> anyhow::Result<std::path::PathBuf> {
    Ok(base()?.join("game-depot"))
}
fn base() -> anyhow::Result<std::path::PathBuf> {
    Ok(std::path::PathBuf::from(std::env::var("LOCALAPPDATA")?).join("HaiyuePetMini"))
}

use anyhow::{Context, Result, ensure};
use daily::Action;
use provider_menu::{line, say, sub};
use serde_json::{Value, json};
use std::{
    fs,
    num::NonZeroIsize,
    ptr::{null, null_mut},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::*,
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
const SIZE: i32 = 232;
thread_local! {static MASK:std::cell::RefCell<Vec<bool>>=std::cell::RefCell::new(vec![true; (SIZE*SIZE)as usize]);}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => {
                let mut r = RECT::default();
                GetWindowRect(hwnd, &mut r);
                let x = (l as i16) as i32 - r.left;
                let y = ((l >> 16) as i16) as i32 - r.top;
                if (0..SIZE).contains(&x)
                    && (0..SIZE).contains(&y)
                    && MASK.with(|m| m.borrow()[(y * SIZE + x) as usize])
                {
                    HTCLIENT as isize
                } else {
                    HTTRANSPARENT as isize
                }
            }
            WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
            WM_CLOSE => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
struct Play {
    commands: mpsc::SyncSender<Value>,
    replies: mpsc::Receiver<Result<wire::Snapshot>>,
    stop: Arc<AtomicBool>,
    _worker: thread::JoinHandle<()>,
}
impl Drop for Play {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
impl Play {
    fn start(r: depot::Route, actor: String, index: usize) -> Result<Self> {
        let game = r.catalog.games.get(index).context("游戏不可用")?.id.clone();
        let (commands, rx) = mpsc::sync_channel::<Value>(4);
        let (out, replies) = mpsc::sync_channel(2);
        let stop = Arc::new(AtomicBool::default());
        let cancel = stop.clone();
        let worker = thread::spawn(move || {
            let run = || -> Result<()> {
                let mut rpc = depot::Session::open(r, actor, cancel.clone())?;
                let session = bridge::token()?;
                let mut p =
                    json!({"op":"start","game":game,"spec":"guard","prior":null,"lease":null});
                let mut id = 0;
                let mut ack = 0;
                while !cancel.load(Ordering::Acquire) {
                    p["session"] = json!(session);
                    if p["op"] != "poll" {
                        id += 1;
                        p["command_id"] = json!(id);
                    }
                    let v = rpc.request(p)?;
                    let open = v.open;
                    let seq = v.seq;
                    if let Some((event, _)) = v.outcome {
                        ack = event;
                    }
                    if out.send(Ok(v)).is_err() || !open {
                        break;
                    }
                    p = match rx.recv_timeout(Duration::from_millis(44)) {
                        Ok(p) => p,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            json!({"op":"poll","after":seq,"ack":ack})
                        }
                        Err(_) => break,
                    }
                }
                Ok(())
            };
            if let Err(e) = run() {
                let _ = out.send(Err(e));
            }
        });
        Ok(Self {
            commands,
            replies,
            stop,
            _worker: worker,
        })
    }
    fn send(&self, p: Value) -> Result<()> {
        self.commands
            .try_send(p)
            .map_err(|_| anyhow::anyhow!("游戏正在响应，请稍后再试"))
    }
}
struct App {
    skins: cast::Catalog,
    screen: cast::Screen,
    manager: provider_menu::Panel,
    mentor: depot::Mentor,
    tip: mini_tip::Tip,
    route: Option<depot::Route>,
    play: Option<Play>,
    visible: bool,
    celebrated: u64,
    action: Option<(Instant, Action)>,
    sheet: Option<usize>,
}
impl App {
    fn new() -> Result<Self> {
        let mut skins = cast::Catalog::new(
            rusqlite::Connection::open(base()?.join("avatars.sqlite3"))?,
            std::env::current_exe()?.with_file_name("avatars"),
            "whale",
        )?;
        let screen = skins.change(cast::Op::Open)?;
        Ok(Self {
            skins,
            screen,
            manager: Default::default(),
            mentor: Default::default(),
            tip: Default::default(),
            route: depot::Store::open()?.selected()?,
            play: None,
            visible: false,
            celebrated: 0,
            action: None,
            sheet: None,
        })
    }
    fn play(&mut self, i: usize) -> Result<()> {
        ensure!(self.play.is_none() && !self.manager.busy());
        let r = self.route.clone().context("无已启用的游戏服务")?;
        self.celebrated = 0;
        self.play = Some(Play::start(r, self.screen.pack.character.id.clone(), i)?);
        Ok(())
    }
    fn menu(&mut self, h: HWND) -> Result<()> {
        let m = unsafe { CreatePopupMenu() };
        let playing = self.play.is_some();
        let items = self.screen.menu.items();
        line(m, MF_STRING, 1, "打招呼");
        if !playing && !self.manager.busy() {
            let looks = sub(m, "形象与角色");
            for (i, (_, label)) in self.screen.menu.profiles.iter().enumerate() {
                line(looks, MF_STRING, 100 + i, &format!("切换角色 · {label}"));
            }
            for (i, (label, _, checked)) in items.iter().enumerate() {
                line(
                    looks,
                    if *checked { MF_CHECKED } else { MF_STRING },
                    1000 + i,
                    label,
                );
            }
        }
        if let Some(r) = &self.route
            && !self.manager.busy()
        {
            let games = sub(m, "游戏陪玩");
            if playing {
                for (i, label) in ["暂停", "继续", "手动接管", "结束对局"].iter().enumerate()
                {
                    line(games, MF_STRING, 10 + i, label);
                }
            } else {
                for (i, g) in r.catalog.games.iter().enumerate() {
                    line(games, MF_STRING, 300 + i, &g.name);
                }
            }
        }
        let _ = self.manager.build(m, true, playing);
        line(m, MF_STRING, 2, "退出海月");
        let id = unsafe {
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            SetForegroundWindow(h);
            let v = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
            DestroyMenu(m);
            v as usize
        };
        match id {
            1 => self.action = Some((Instant::now(), Action::Pat)),
            2 => unsafe { PostQuitMessage(0) },
            10..=13 => {
                if let Some(play) = &self.play {
                    play.send(json!({"op":(["pause","resume","takeover","stop"][id-10])}))?
                }
            }
            100..=131 => {
                self.screen = self.skins.change(cast::Op::Switch(
                    self.screen.menu.profiles[id - 100].0.clone(),
                ))?;
                self.sheet = None;
            }
            300..=331 => self.play(id - 300)?,
            provider_menu::FIRST.. => {
                if let Some(p) =
                    self.manager
                        .choose(h, id, &self.screen.pack.character.id, playing)?
                    && let Some(play) = &self.play
                {
                    play.send(p)?
                }
            }
            1000.. => {
                self.screen = self.skins.change(items[id - 1000].1.clone())?;
                self.sheet = None;
            }
            _ => {}
        }
        Ok(())
    }
    fn poll(&mut self, h: HWND) -> Result<()> {
        if self.play.is_none()
            && !self.manager.busy()
            && let Some((k, text)) = self.mentor.poll(&self.screen.pack.character.id)
        {
            self.action = Some((Instant::now(), k));
            self.tip.show(h, text);
        }
        if self.play.is_some() {
            self.tip.hide()
        } else {
            self.tip.follow(h)
        }
        if self
            .manager
            .tick(h, &self.screen.pack.character.id, self.play.is_some())?
        {
            self.route = depot::Store::open()?.selected()?;
        }
        if let Some(play) = &self.play {
            let v = match play.replies.try_recv() {
                Ok(v) => v?,
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
                Err(_) => anyhow::bail!("游戏已断开"),
            };
            self.visible = v.playing;
            if let Some((_, win)) = v.outcome
                && self.celebrated != v.round
            {
                self.celebrated = v.round;
                self.action = Some((
                    Instant::now(),
                    if win == wire::Winner::Pet {
                        Action::Win
                    } else {
                        Action::Praise
                    },
                ));
            }
            if let Some(text) = v.notice
                && text.contains("纠正")
            {
                say(h, &text);
            }
            if !v.open {
                self.play = None;
                self.visible = false;
            }
        }
        Ok(())
    }
    fn draw(&mut self, g: &mut gpu::Gpu, t: f32) -> Result<()> {
        let screen = &self.screen;
        let lib = &screen.library;
        let (index, pose) = if let Some((now, kind)) = self.action
            && now.elapsed().as_secs_f32() < lib.clip(kind).duration
        {
            (
                lib.sheet(kind),
                lib.clip(kind).sample(now.elapsed().as_secs_f32()),
            )
        } else if self.visible {
            let (kind, p) = lib.controller(t);
            (lib.sheet(kind), p)
        } else {
            (usize::MAX, screen.pack.idle.sample(t))
        };
        let atlas = lib.sheets.get(index).unwrap_or(&screen.pack.atlas);
        if self.sheet != Some(index) {
            g.switch_atlas(atlas);
            self.sheet = Some(index);
        }
        MASK.with(|m| {
            let mut mask = m.borrow_mut();
            for y in 0..SIZE {
                for x in 0..SIZE {
                    mask[(y * SIZE + x) as usize] =
                        atlas.hit(pose, x as f32 / SIZE as f32, y as f32 / SIZE as f32);
                }
            }
        });
        g.draw(SIZE as u32, pose)?;
        Ok(())
    }
}
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|s| s == "--train-policy") {
        return policy_lab::run_file(std::path::Path::new(args.get(2).context("缺少数据集路径")?));
    }
    if args.get(1).is_some_and(|s| s == "--inspect-game") {
        let p = depot::Package::inspect(std::path::Path::new(args.get(2).context("缺少目录")?))?;
        println!("{}", json!({"manifest":p.manifest,"hash":p.hash}));
        return Ok(());
    }
    let verify = args.get(1).is_some_and(|s| s == "--smoke");
    let check = args.get(1).is_some_and(|s| s == "--play-check");
    let dir = base()?;
    fs::create_dir_all(&dir)?;
    let lock = FileLock::new(&dir)?;
    let mut app = App::new()?;
    let start = Instant::now();
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let c = WNDCLASSW {
            hInstance: GetModuleHandleW(null()),
            lpszClassName: w!("HaiyueMini"),
            lpfnWndProc: Some(window),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        ensure!(RegisterClassW(&c) != 0);
        let h = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE,
            c.lpszClassName,
            w!("海月 Mini"),
            WS_POPUP,
            GetSystemMetrics(SM_CXSCREEN) - SIZE - 80,
            GetSystemMetrics(SM_CYSCREEN) - SIZE - 110,
            SIZE,
            SIZE,
            null_mut(),
            null_mut(),
            c.hInstance,
            null(),
        );
        let a = &app.screen.pack.atlas;
        let mut gpu = gpu::Gpu::new(
            NonZeroIsize::new(h as isize).context("窗口创建失败")?,
            SIZE as u32,
            a.w,
            a.h,
            &a.rgba,
        )?;
        ShowWindow(h, SW_SHOWNOACTIVATE);
        let mut drag = None;
        let mut frames = 0;
        let mut msg = MSG::default();
        let mut seen = 0;
        if check {
            let name = args.get(2).context("提供游戏别名")?.to_string_lossy();
            let r = app.route.as_ref().context("无已启用的游戏服务")?;
            let g = r.catalog.lookup(&name).context("游戏尚未安装")?;
            let i = r.catalog.games.iter().position(|e| e.id == g.id).unwrap();
            app.play(i)?;
        }
        'desktop: loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break 'desktop;
                }
                if msg.hwnd == h {
                    match msg.message {
                        WM_RBUTTONUP => {
                            app.tip.hide();
                            if let Err(e) = app.menu(h) {
                                say(h, &format!("{e:#}"))
                            }
                        }
                        WM_LBUTTONDOWN => {
                            SetCapture(h);
                            drag = Some((
                                (msg.lParam as i16) as i32,
                                ((msg.lParam >> 16) as i16) as i32,
                            ));
                        }
                        WM_MOUSEMOVE => {
                            if let Some((x, y)) = drag {
                                let mut r = RECT::default();
                                GetWindowRect(h, &mut r);
                                SetWindowPos(
                                    h,
                                    null_mut(),
                                    r.left + (msg.lParam as i16) as i32 - x,
                                    r.top + ((msg.lParam >> 16) as i16) as i32 - y,
                                    0,
                                    0,
                                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                                );
                            }
                        }
                        WM_LBUTTONUP => {
                            drag = None;
                            ReleaseCapture();
                            app.action = Some((Instant::now(), Action::Pat));
                        }
                        WM_CAPTURECHANGED => drag = None,
                        _ => {}
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if let Err(e) = app.poll(h) {
                if check || verify {
                    return Err(e);
                }
                app.play = None;
                app.visible = false;
                app.route = depot::Store::open()?.selected()?;
                say(h, &format!("服务状态已刷新。{e:#}"));
            }
            app.draw(&mut gpu, start.elapsed().as_secs_f32())?;
            frames += 1;
            if check {
                if app.visible {
                    seen += 1;
                }
                if seen == 32
                    && let Some(p) = &app.play
                {
                    p.send(json!({"op":"stop"}))?;
                    seen += 1;
                }
                ensure!(
                    start.elapsed() < Duration::from_secs(35),
                    "游戏没有进入活动状态"
                );
                if app.play.is_none() {
                    ensure!(seen >= 32);
                    println!("PASS session playing controller frames={seen}, stopped");
                    break;
                }
            }
            if verify {
                if frames == 4 {
                    app.tip.show(
                        h,
                        "刚才我们一起操作了。想试试更快的节奏吗？回复「陪玩偏好 迅捷」。",
                    );
                    ensure!(!app.tip.handle.is_null() && IsWindowVisible(app.tip.handle) != 0);
                }
                if frames == 5 {
                    let mut r = RECT::default();
                    GetWindowRect(h, &mut r);
                    let anchor = 100 + (100 << 16);
                    PostMessageW(h, WM_LBUTTONDOWN, 1, anchor);
                    PostMessageW(h, WM_MOUSEMOVE, 1, anchor - 13);
                    PostMessageW(h, WM_LBUTTONUP, 0, anchor - 13);
                    seen = r.left;
                }
                if frames == 32 {
                    let mut r = RECT::default();
                    GetWindowRect(h, &mut r);
                    ensure!(r.left == seen - 13);
                    println!(
                        "PASS native DX12 frames={frames} drag=13 skin={} games={} adapter={}",
                        app.screen.menu.skin,
                        app.route.as_ref().map_or(0, |r| r.catalog.games.len()),
                        gpu.adapter
                    );
                    break;
                }
            }
            thread::sleep(Duration::from_millis(22));
        }
        drop(gpu);
        DestroyWindow(h);
    }
    drop(lock);
    Ok(())
}
struct FileLock {
    _file: fs::File,
}
impl FileLock {
    fn new(dir: &std::path::Path) -> Result<Self> {
        let f = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("mini.lock"))?;
        f.try_lock().context("海月 Mini 已经启动")?;
        Ok(Self { _file: f })
    }
}
fn main() {
    if let Err(e) = run() {
        if std::env::args_os().len() == 1 {
            say(null_mut(), &format!("{e:#}"))
        }
        eprintln!("{e:#}");
        std::process::exit(1);
    }
}
