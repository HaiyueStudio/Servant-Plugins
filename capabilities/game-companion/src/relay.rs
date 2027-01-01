//! A stand-alone two-player native game. Implements only public game.session and a bounded policy extension.
use crate::coach::{Mode, Policy, Scene};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    rc::Rc,
};
use windows_sys::{
    Win32::{
        Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

const CONTROLS: &str = "数字 1–5 选航道，F2 手动接管，F3 锁定，空格暂停，R 再来";
fn manifest(schema: u8) -> Value {
    let (version, entry) = if schema == 1 {
        ("1.0.0", "relay-classic.exe")
    } else {
        ("1.1.0", "relay-plus.exe")
    };
    json!({"manifest_version":1,"id":"orbital.relay","version":version,"target":"x86_64-pc-windows-msvc",
        "entry":entry,"args":["--stdio"],"protocol":{"min":1,"max":1},"activation":"on_demand","state_schema":schema,
        "provides":[{"name":"game.session","major":1,"method":"game.request"},{"name":"game.policy","major":1,"method":"game.request"}],
        "requires":[],"permissions":["game.window","presentation.suggest"]})
}
fn board(step: u8, pet: u8, user: u8, manual: u8) -> Scene {
    let mut rewards = [1, 2, 4, 3, 1];
    rewards.rotate_right((step as usize * 3) % 5);
    Scene {
        user,
        manual,
        pet,
        rewards,
        danger: 1 << ((step * 2 + 2) % 5),
    }
}
struct Game {
    hwnd: HWND,
    session: String,
    seq: u64,
    round: u64,
    id: u64,
    last: Value,
    answer: Value,
    mode: Mode,
    policy: Policy,
    scene: Scene,
    manual: Option<u8>,
    step: u8,
    score: i32,
    paused: bool,
    closed: bool,
    schema: u8,
    feedback: Option<(Scene, u8)>,
    text: String,
    dirty: bool,
}
impl Game {
    fn new(schema: u8) -> Self {
        Self {
            hwnd: null_mut(),
            session: String::new(),
            seq: 0,
            round: 0,
            id: 0,
            last: Value::Null,
            answer: Value::Null,
            mode: Mode::Auto,
            policy: Policy::default(),
            scene: board(0, 2, 0, 2),
            manual: None,
            step: 0,
            score: 0,
            paused: false,
            closed: true,
            schema,
            feedback: None,
            text: String::new(),
            dirty: true,
        }
    }
    fn next(&mut self) {
        self.round += 1;
        self.score = 0;
        self.step = 0;
        self.paused = false;
        self.manual = None;
        self.feedback = None;
        self.scene = board(0, 2, 0, 2);
        self.text = "合作收集 45 点星光，同一航道只能领取一次。".into();
        self.dirty = true;
    }
    fn mode(&mut self, m: Mode) {
        self.mode = if self.mode == m { Mode::Auto } else { m };
        self.manual = None;
        self.text = if self.mode == Mode::Manual {
            "先选你的航道，再替搭档选一次。"
        } else {
            "下一次选道时搭档会自动行动。"
        }
        .into();
        self.dirty = true;
    }
    fn pick(&mut self, col: u8) {
        if self.paused || self.step >= 10 || col >= 5 {
            return;
        }
        self.dirty = true;
        if self.mode == Mode::Manual && self.manual.is_none() {
            self.manual = Some(col);
            self.text = format!("你选了 {} 号航道，现在替搭档选择。", col + 1);
            return;
        }
        let s = Scene {
            user: self.manual.take().unwrap_or(col),
            manual: col,
            ..self.scene
        };
        let pet = s.choose(self.policy, self.mode);
        let points = |i: u8| {
            if s.danger & (1 << i) != 0 {
                -2
            } else {
                i32::from(s.rewards[i as usize])
            }
        };
        let change = points(s.user) + if s.user == pet { 0 } else { points(pet) };
        self.score += change;
        self.step += 1;
        if self.mode == Mode::Auto {
            self.feedback = Some((s, pet));
        }
        self.text = format!(
            "你选了 {} 号，搭档选了 {} 号。本回合 {:+} 分。",
            s.user + 1,
            pet + 1,
            change
        );
        self.scene = board(self.step, pet, s.user, pet);
        if self.step == 10 {
            self.text = format!(
                "{}　共 {} 分，按 R 再来一局。",
                if self.score >= 45 {
                    "合作成功！"
                } else {
                    "再试一次吧！"
                },
                self.score
            );
        }
    }
    fn key(&mut self, key: usize) {
        match key {
            49..=53 => self.pick((key - 49) as u8),
            97..=101 => self.pick((key - 97) as u8),
            113 => self.mode(Mode::Manual),
            114 => self.mode(Mode::Locked),
            32 => {
                self.paused = !self.paused;
                self.dirty = true
            }
            82 if self.step == 10 => self.next(),
            _ => {}
        }
    }
    fn open(&mut self) -> Result<()> {
        unsafe {
            if self.hwnd.is_null() || IsWindow(self.hwnd) == 0 {
                let class = WNDCLASSW {
                    hInstance: GetModuleHandleW(null()),
                    lpszClassName: w!("HaiyueRelayDemo"),
                    lpfnWndProc: Some(DefWindowProcW),
                    hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                    ..Default::default()
                };
                RegisterClassW(&class);
                self.hwnd = CreateWindowExW(
                    0,
                    class.lpszClassName,
                    w!("星桥接力  /  ORBITAL RELAY"),
                    WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    662,
                    485,
                    null_mut(),
                    null_mut(),
                    class.hInstance,
                    null(),
                );
                ensure!(!self.hwnd.is_null());
            }
            ShowWindow(self.hwnd, SW_SHOW);
            self.closed = false;
            self.next();
            self.paint();
        }
        Ok(())
    }
    fn pump(&mut self) {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.hwnd == self.hwnd {
                    match msg.message {
                        WM_KEYDOWN if msg.lParam & (1 << 30) == 0 => self.key(msg.wParam),
                        WM_LBUTTONUP => {
                            let x = (msg.lParam & 65535) as i32;
                            let y = (msg.lParam >> 16) as i32;
                            if (25..625).contains(&x) && (124..318).contains(&y) {
                                self.pick(((x - 25) / 120) as u8);
                            }
                        }
                        WM_PAINT | WM_SIZE => self.dirty = true,
                        _ => {}
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if IsWindow(self.hwnd) == 0 {
                self.closed = true
            }
            if !self.closed && self.dirty {
                self.paint();
            }
        }
    }
    fn paint(&mut self) {
        unsafe {
            self.dirty = false;
            let dc = GetDC(self.hwnd);
            let buffer = CreateCompatibleDC(dc);
            let bitmap = CreateCompatibleBitmap(dc, 662, 485);
            let old = SelectObject(buffer, bitmap);
            let fill = |x, y, w, h, c| {
                let b = CreateSolidBrush(c);
                FillRect(
                    buffer,
                    &RECT {
                        left: x,
                        top: y,
                        right: x + w,
                        bottom: y + h,
                    },
                    b,
                );
                DeleteObject(b);
            };
            let label = |x, y, n: i32, c, s: &str| {
                let font = CreateFontW(
                    -n,
                    0,
                    0,
                    0,
                    if n > 18 { 650 } else { 400 },
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    w!("Microsoft YaHei UI"),
                );
                let prev = SelectObject(buffer, font);
                SetBkMode(buffer, TRANSPARENT as _);
                SetTextColor(buffer, c);
                let chars = s.encode_utf16().collect::<Vec<_>>();
                TextOutW(buffer, x, y, chars.as_ptr(), chars.len() as i32);
                SelectObject(buffer, prev);
                DeleteObject(font);
            };
            fill(0, 0, 662, 485, 0x291810);
            label(26, 20, 27, 0xfaf6ee, "星桥接力");
            let mode = match self.mode {
                Mode::Auto => "自动配合",
                Mode::Locked => "锁定策略",
                Mode::Manual => "手动接管",
            };
            label(
                28,
                64,
                15,
                0xe3bf94,
                &format!("ORBITAL RELAY   /   {mode}    ·    第 {} 局", self.round),
            );
            label(
                430,
                26,
                23,
                0xd9f578,
                &format!("{:02} / 10    {} 分", self.step, self.score),
            );
            for i in 0..5 {
                let x = 26 + i * 120;
                let danger = self.scene.danger & (1 << i) != 0;
                let accent = if danger { 0x8f90ff } else { 0xd9f578 };
                fill(x, 121, 111, 188, if danger { 0x403054 } else { 0x493325 });
                fill(x, 121, 111, 3, accent);
                label(x + 14, 137, 15, 0xe3c59c, &format!("0{}", i + 1));
                label(
                    x + 30,
                    180,
                    33,
                    accent,
                    &format!("+{}", self.scene.rewards[i as usize]),
                );
                label(
                    x + 16,
                    239,
                    15,
                    accent,
                    if danger { "陨石  −2" } else { "星光" },
                );
                if self.schema >= 2 && self.scene.pet == i as u8 {
                    label(x + 16, 272, 14, 0xffd9ae, "搭档位置");
                }
            }
            label(
                27,
                332,
                18,
                0xfcf8ef,
                if self.paused {
                    "已暂停 · 空格继续"
                } else {
                    &self.text
                },
            );
            label(27, 390, 15, 0xe3bf94, CONTROLS);
            BitBlt(dc, 0, 0, 662, 485, buffer, 0, 0, SRCCOPY);
            SelectObject(buffer, old);
            DeleteObject(bitmap);
            DeleteDC(buffer);
            ReleaseDC(self.hwnd, dc);
        }
    }
    fn reply(&mut self, p: &Value) -> Result<Value> {
        let op = p["op"].as_str().context("op")?;
        if op == "catalog" {
            return Ok(
                json!({"games":[{"id":"star-bridge","name":"星桥接力","aliases":["relay","星桥"],"controls":CONTROLS,"modes":true,"adaptive":false,"tactical":false}],"help":CONTROLS}),
            );
        }
        if op == "evaluate" {
            let policy: Policy = serde_json::from_value(p["policy"].clone())?;
            let scenes: Vec<(Scene, Mode)> = serde_json::from_value(p["cases"].clone())?;
            ensure!(policy.valid() && scenes.len() <= 256 && scenes.iter().all(|(s, _)| s.valid()));
            return Ok(json!(
                scenes
                    .iter()
                    .map(|(s, m)| s.choose(policy, *m))
                    .collect::<Vec<_>>()
            ));
        }
        let session = p["session"].as_str().context("session")?;
        ensure!(!session.is_empty());
        if op == "feedback" {
            ensure!(session == self.session);
            return Ok(json!(self.feedback));
        }
        if op != "poll" {
            let id = p["command_id"].as_u64().context("command_id")?;
            if self.id == id && session == self.session {
                ensure!(p == &self.last);
                return Ok(self.answer.clone());
            }
            ensure!(id > self.id || session != self.session);
            if op == "start" {
                ensure!(self.closed && p["game"] == "star-bridge");
                self.policy = serde_json::from_value(
                    p.get("policy")
                        .cloned()
                        .unwrap_or(json!({"avoid":0,"yield_lane":0})),
                )?;
                ensure!(self.policy.valid());
                self.mode = Mode::Auto;
                self.open()?;
                self.session = session.into();
            } else {
                ensure!(session == self.session);
                match op {
                    "pause" => self.paused = true,
                    "resume" => self.paused = false,
                    "takeover" => self.mode(Mode::Manual),
                    "lock" => self.mode(Mode::Locked),
                    "stop" => {
                        self.closed = true;
                        unsafe {
                            DestroyWindow(self.hwnd);
                        }
                    }
                    "scene" => {}
                    _ => anyhow::bail!("不支持的操作"),
                }
            }
            self.dirty = true;
            self.id = id;
            self.last = p.clone();
        }
        ensure!(session == self.session);
        self.pump();
        self.seq += 1;
        let ended = self.step == 10;
        let phase = if self.closed {
            "closed"
        } else if self.paused {
            "paused"
        } else if ended {
            "ended"
        } else {
            match self.mode {
                Mode::Auto => "playing",
                Mode::Manual => "manual",
                Mode::Locked => "locked",
            }
        };
        let msg = if op == "scene" || op == "start" {
            Some(self.text.clone())
        } else {
            None
        };
        let s = json!({"session":session,"seq":self.seq,"round":self.round,"open":!self.closed,"phase":phase,
          "playing":!self.closed&&!ended&&!self.paused&&self.mode!=Mode::Manual,"training":false,"ended":ended,"outcome":null,
          "target":[self.hwnd as usize,{"kind":"run","x":(self.scene.pet as f32+0.5)/5.0,"y":0.65,"left":false}],
          "callout":null,"lesson":null,"notice":msg,"stats":null,"lease":null,"done":ended,"seeded":false});
        if op != "poll" {
            self.answer = s.clone();
        }
        Ok(s)
    }
}
pub fn serve(schema: u8) -> Result<()> {
    let game = Rc::new(RefCell::new(Game::new(schema)));
    let draw = game.clone();
    crate::service::serve_manifest(
        manifest(schema),
        true,
        move |p| game.borrow_mut().reply(p),
        move || draw.borrow_mut().pump(),
    )
}
