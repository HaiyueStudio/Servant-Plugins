//! Trusted local game kit. Only validated integer rankers cross the program boundary.
#![allow(dead_code)]
mod calendar_solver;
mod package_files;
mod policy_lab;
mod protocol;
mod service;
use anyhow::{Context, Result, ensure};
use calendar_solver::{Row, Solver, case};
use policy_lab::{Case, Program};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    cell::RefCell,
    num::NonZeroIsize,
    ptr::{null, null_mut},
    rc::Rc,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*},
    core::w,
};
use wry::{
    NewWindowResponse, PermissionResponse, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, http::Response,
};

struct Host(HWND);
impl HasWindowHandle for Host {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        let raw = Win32WindowHandle::new(
            NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?,
        );
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(raw)) })
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
struct Board {
    view: WebView,
    host: Host,
    _context: WebContext,
    rx: Receiver<Value>,
    state: Value,
    solver: Solver,
    solution: Vec<Row>,
    serial: u64,
    count: usize,
    waiting: bool,
    auto: bool,
    chain: bool,
    paused: bool,
    mode: &'static str,
    next: Instant,
    program: Program,
    base: Program,
    feedback: Option<Case>,
    target: (f64, f64),
    error: Option<String>,
}
impl Board {
    fn open(program: Program, base: Program, rehearsal: bool) -> Result<Self> {
        let host = unsafe {
            let class = WNDCLASSW {
                hInstance: GetModuleHandleW(null()),
                lpszClassName: w!("Haiyue.Calendar.Game"),
                lpfnWndProc: Some(DefWindowProcW),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            RegisterClassW(&class);
            Host(CreateWindowExW(
                0,
                class.lpszClassName,
                w!(
                    "三角日历拼图  ·  海月陪玩    H 帮放    N 连续协作    J 提示落子    D 练习日    F2 接管    空格 暂停"
                ),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                36,
                24,
                (GetSystemMetrics(SM_CXSCREEN) - 110).clamp(720, 1200),
                (GetSystemMetrics(SM_CYSCREEN) - 110).clamp(520, 820),
                null_mut(),
                null_mut(),
                class.hInstance,
                null(),
            ))
        };
        ensure!(!host.0.is_null());
        let folder = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").context("profile")?)
            .join("HaiyueCalendar/WebView");
        std::fs::create_dir_all(&folder)?;
        let mut context = WebContext::new(Some(folder));
        let (tx, rx) = mpsc::sync_channel(64);
        let view=WebViewBuilder::new_with_web_context(&mut context).with_incognito(true).with_https_scheme(true).with_devtools(false)
            .with_new_window_req_handler(|_,_|NewWindowResponse::Deny)
            .with_download_started_handler(|_,_|false)
            .with_permission_handler(|_|PermissionResponse::Deny)
            .with_navigation_handler(|u|matches!(u.as_str(),"https://puzzle.localhost/index.html"|"puzzle://localhost/index.html"))
            .with_initialization_script("window.addEventListener('error',e=>window.ipc.postMessage(JSON.stringify({error:e.message||'资源加载失败'})),true);setTimeout(()=>{if(document.body?.dataset.renderStatus!=='passed')window.ipc.postMessage(JSON.stringify({error:'游戏加载超时'}))},15000)")
            .with_custom_protocol("puzzle".into(),|_,r|{
                let(mime,bytes):(&str,&'static[u8])=match r.uri().path(){
                    "/index.html"=>("text/html; charset=utf-8",include_bytes!("../assets/calendar/index.html")),
                    "/bundle.js"=>("text/javascript",include_bytes!("../assets/calendar/bundle.js")),
                    _=>return Response::builder().status(404).body(Cow::Borrowed(&[] as &[u8])).unwrap()
                };
                Response::builder().header("Content-Type",mime).header("Content-Security-Policy","default-src 'self'; connect-src 'none'; img-src 'self' data: blob:; style-src 'unsafe-inline'; object-src 'none'; frame-src 'none'").body(Cow::Borrowed(bytes)).unwrap()
            }).with_ipc_handler(move|r|{
                if r.body().len()<8192&&let Ok(v)=serde_json::from_str(r.body()){let _=tx.try_send(v);}
            }).with_url("puzzle://localhost/index.html").build(&host)?;
        unsafe {
            if !rehearsal {
                ShowWindow(host.0, SW_SHOW);
            }
        }
        if !rehearsal {
            view.focus()?;
        }
        Ok(Self {
            view,
            host,
            _context: context,
            rx,
            state: Value::Null,
            solver: Solver::new()?,
            solution: vec![],
            serial: 0,
            count: 0,
            waiting: false,
            auto: false,
            chain: false,
            paused: false,
            mode: "playing",
            next: Instant::now(),
            program,
            base,
            feedback: None,
            target: (0.5, 0.5),
            error: None,
        })
    }
    fn tell(&self, v: Value) -> Result<()> {
        self.view
            .evaluate_script(&format!("window.petBoard?.({v})"))?;
        Ok(())
    }
    fn control(&mut self, op: &str) -> Result<()> {
        match op {
            "pause" => self.paused = true,
            "resume" => self.paused = false,
            _ if self.paused => return Ok(()),
            "practice" => {
                self.chain = false;
                self.auto = false;
                self.feedback = None;
                return self.tell(json!({"op":"practice"}));
            }
            "help" | "player" => return self.place(op == "player"),
            "next" => {
                if self.mode != "manual" {
                    self.chain = !self.chain;
                    self.next = Instant::now();
                }
            }
            "takeover" | "lock" => {
                let requested = if op == "takeover" { "manual" } else { "locked" };
                self.mode = if self.mode == requested {
                    "playing"
                } else {
                    requested
                };
                self.chain = false;
                self.auto = false;
            }
            _ => return Ok(()),
        }
        let text = if self.mode == "manual" {
            "手动接管 · F2 交还"
        } else if self.mode == "locked" {
            "已锁定初始策略 · F3 解锁"
        } else if self.chain {
            "连续协作中 · N 停止"
        } else {
            "拖动放好一块，我接下一块 · H 帮放 · N 连续 · D 练习日"
        };
        self.tell(
            json!({"op":"mode","paused":self.paused,"manual":self.mode=="manual","text":text}),
        )
    }
    fn place(&mut self, player: bool) -> Result<()> {
        if self.serial == 0
            || self.count == 11
            || self.waiting
            || self.paused
            || self.mode == "manual" && !player
        {
            return Ok(());
        }
        self.auto = false;
        if self.solution.is_empty() {
            self.solution = match self.solver.solve(&self.state) {
                Ok(s) => s,
                Err(e) => {
                    self.chain = false;
                    return self.tell(json!({"text":e.to_string()}));
                }
            };
        }
        let c = case(&self.solution, format!("live-{}", self.serial));
        let index = if player {
            self.solution.len() - 1
        } else if self.mode == "locked" {
            self.base.choose(&c.actions)
        } else {
            self.program.choose(&c.actions)
        };
        let Row(i, rot, flip, x, y, _) = self.solution.remove(index);
        if !player && self.mode == "playing" {
            self.feedback = Some(c);
        }
        self.waiting = !player;
        self.target = (x / 1200., y / 760.);
        self.next = Instant::now() + Duration::from_millis(700);
        self.tell(json!({"op":"place","serial":self.serial,"i":i,"rot":rot,"flip":flip,"x":x,"y":y,"player":player}))
    }
    fn pump(&mut self) -> Result<()> {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.hwnd == self.host.0 && msg.message == WM_KEYDOWN {
                    let op = match msg.wParam {
                        72 => "help",
                        78 => "next",
                        74 => "player",
                        68 => "practice",
                        _ => "",
                    };
                    if !op.is_empty() {
                        self.control(op)?;
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        while let Ok(v) = self.rx.try_recv() {
            if let Some(e) = v["error"].as_str() {
                anyhow::bail!("{e}")
            }
            if let Some(op) = v["op"].as_str() {
                self.control(op)?;
                continue;
            }
            ensure!(v["renderer"] == "haiyue-mesh2d-gui");
            let count = v["pieces"]
                .as_array()
                .context("pieces")?
                .iter()
                .filter(|p| p.as_array().is_some_and(|a| !a.is_empty()))
                .count();
            let changed = v["targets"] != self.state["targets"];
            let serial = v["serial"].as_u64().context("serial")?;
            if changed || count == 0 {
                self.chain = false;
                self.feedback = None;
            }
            self.auto =
                !changed && !self.waiting && count == self.count + 1 && self.mode != "manual";
            if !self.waiting || count != self.count + 1 || changed {
                self.solution.clear();
            }
            self.waiting = false;
            self.next = Instant::now() + Duration::from_millis(640);
            self.serial = serial;
            self.count = count;
            self.state = v;
            if count == 11 {
                self.chain = false;
                self.tell(json!({"text":"11 / 11 · 拼图完成！"}))?;
            } else if changed && !self.paused {
                self.control("resume")?;
            }
        }
        if self.waiting && Instant::now() > self.next + Duration::from_secs(1) {
            self.waiting = false;
            self.solution.clear();
            self.chain = false;
            self.feedback = None;
        }
        if (self.auto || self.chain) && Instant::now() >= self.next {
            self.place(false)?;
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--kit") {
        let d = Solver::new()?.curriculum()?;
        let base = d.fit(&Program {
            weights: vec![0, 0],
        })?;
        eprintln!(
            "dataset {}+{} proposal {:?}",
            d.train.len(),
            d.hold.len(),
            base
        );
        println!(
            "{}",
            json!({"id":"local.calendar","name":"三角日历拼图","game":"triangle-calendar-puzzle","goal":"优先替我旋转和翻转大块","bonus":1,"data":d})
        );
        return Ok(());
    }
    let manifest: Value = serde_json::from_slice(&std::fs::read(
        std::env::current_exe()?.with_file_name("plugin.json"),
    )?)?;
    let program: Program = serde_json::from_value(manifest["ranker"]["program"].clone())?;
    let base: Program = serde_json::from_value(manifest["ranker"]["base"].clone())?;
    program.validate(2)?;
    base.validate(2)?;
    let board = Rc::new(RefCell::new(None::<Board>));
    let events = board.clone();
    let (mut session, mut seq, mut id, mut last, mut reply) =
        (String::new(), 0u64, 0u64, Value::Null, Value::Null);
    service::serve_manifest(
        manifest,
        true,
        move |p| {
            let op = p["op"].as_str().context("op")?;
            if op == "catalog" {
                return Ok(
                    json!({"games":[{"id":"triangle-calendar-puzzle","name":"三角日历拼图","aliases":["日历拼图","三角拼图","calendar"],"controls":"拖动 / H 帮放 / J 提示落子 / N 连续 / F2 接管","modes":true,"adaptive":false,"tactical":false}],"help":"拖动拼块，搭档接力。H 协助，N 连续协作，D 练习日。"}),
                );
            }
            if op == "rehearse" {
                let mut b = Board::open(program.clone(), base.clone(), true)?;
                let start = Instant::now();
                let mut requested = false;
                let mut count = 0;
                while b.count < 11 {
                    ensure!(
                        start.elapsed() < Duration::from_secs(18),
                        "模拟对局超时，已落子 {}",
                        b.count
                    );
                    b.pump()?;
                    if b.serial > 0 && !requested {
                        b.control("practice")?;
                        requested = true;
                    }
                    if b.serial >= 2 && !b.waiting && b.count < 11 {
                        ensure!(b.count == count, "落子未被原游戏确认");
                        b.place(false)?;
                        ensure!(b.waiting, "无法落子");
                        count += 1;
                    }
                    std::thread::sleep(Duration::from_millis(14));
                }
                ensure!(count == 11 && b.state["complete"] == true);
                return Ok(json!({"completed":true,"moves":count}));
            }
            if op == "rank" {
                let rows: Vec<Vec<Vec<i16>>> = serde_json::from_value(p["actions"].clone())?;
                return Ok(json!(
                    rows.iter()
                        .map(|a| [program.choose(a), base.choose(a), 0])
                        .collect::<Vec<_>>()
                ));
            }
            let mut guard = board.borrow_mut();
            let s = p["session"].as_str().context("session")?;
            if op == "start" && s != session {
                ensure!(guard.is_none() && p["game"] == "triangle-calendar-puzzle");
                *guard = Some(Board::open(
                    if p["personal"].is_null() {
                        base.clone()
                    } else {
                        let custom: Program = serde_json::from_value(p["personal"].clone())?;
                        custom.validate(2)?;
                        custom
                    },
                    base.clone(),
                    false,
                )?);
                session = s.to_owned();
                id = 0;
                seq = 0;
            }
            ensure!(session == s && !s.is_empty());
            if op != "poll" && op != "feedback" {
                let command = p["command_id"].as_u64().context("command")?;
                if id == command {
                    ensure!(p == &last);
                    return Ok(reply.clone());
                }
                ensure!(command > id);
                id = command;
                last = p.clone();
            }
            let b = guard.as_mut().context("game")?;
            if let Some(e) = &b.error {
                anyhow::bail!("{e}")
            }
            if op == "feedback" {
                return Ok(json!(b.feedback));
            }
            b.control(op)?;
            let open = op != "stop" && unsafe { IsWindow(b.host.0) != 0 };
            let ended = b.count == 11 && b.state["complete"] == true;
            let phase = if !open {
                "closed"
            } else if b.paused {
                "paused"
            } else if ended {
                "ended"
            } else if b.serial == 0 {
                "loading"
            } else {
                b.mode
            };
            let msg = (op == "scene").then(|| {
                format!(
                    "海月 Mesh2D · 已吸附 {}/11 · 序号 {} · 策略 {:?}",
                    b.count, b.serial, b.program.weights
                )
            });
            seq += 1;
            let out = json!({"session":session,"seq":seq,"round":1,"open":open,"phase":phase,"playing":open&&phase!="loading"&&!ended&&!b.paused&&b.mode!="manual","training":false,"ended":ended,"done":ended,"seeded":false,
        "target":[b.host.0 as usize,{"kind":"tap","x":b.target.0,"y":b.target.1,"left":false}],"notice":msg});
            if !open {
                *guard = None;
            }
            if op != "poll" {
                reply = out.clone();
            }
            Ok(out)
        },
        move || {
            if let Some(b) = events.borrow_mut().as_mut()
                && b.error.is_none()
                && let Err(e) = b.pump()
            {
                b.error = Some(e.to_string());
            }
        },
    )
}
