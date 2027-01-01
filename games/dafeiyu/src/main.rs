#![windows_subsystem = "console"]
mod model;
mod policy;
#[allow(dead_code)]
#[path = "../../../packages/plugin-sdk/rust/protocol.rs"]
mod protocol;
#[path = "../../../packages/plugin-sdk/rust/service.rs"]
mod service;
use anyhow::{Context, Result, ensure};
use model::*;
use policy::Policy;
use serde_json::{Value, json};
use std::time::Instant;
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

mod program;
#[path = "../../../packages/plugin-sdk/rust/world.rs"]
mod world;
use policy::{Puzzle, plan, start};
use world::World;
const RULES: &str =
    "方向键 移动    F2 接管    H 帮一步    Z 撤销    1 – 5 选关    N 下一关    R 重开    P 暂停";
fn manifest() -> Value {
    json!({"manifest_version":1,"id":"adapter.dafeiyu","version":env!("CARGO_PKG_VERSION"),
    "target":"x86_64-pc-windows-msvc","entry":"driver.exe","args":["--stdio"],"protocol":{"min":1,"max":1},
    "activation":"on_demand","state_schema":1,"requires":[],"permissions":["game.window","presentation.suggest"],
    "provides":[{"name":"game.session","major":1,"method":"game.request"}]})
}
fn parameters(p: &Value) -> Result<Policy> {
    if p.is_null() {
        return Ok(vec![0; N]);
    }
    let params: Policy = serde_json::from_value(p.clone())?;
    policy::validate(&params)?;
    Ok(params)
}
struct Game {
    feedback: bool,
    hwnd: HWND,
    seq: u64,
    round: u64,
    session: String,
    closed: bool,
    dirty: bool,
    paused: bool,
    manual: bool,
    level: usize,
    history: std::collections::VecDeque<(policy::State, u64, u64, f64, bool)>,
    user_step: bool,
    board: policy::State,
    route: Vec<u8>,
    visited: usize,
    moves: u64,
    pace: Option<u64>,
    samples: u64,
    total: f64,
    keys: [bool; 256],
    done: bool,
    tick: Instant,
    elapsed: f64,
    policy: Policy,
    text: String,
}
impl Game {
    fn next(&mut self) {
        self.round += 1;
        self.paused = false;
        self.done = false;
        self.manual = false;
        self.keys = [false; 256];
        self.history.clear();
        self.user_step = false;
        self.board = start(self.level);
        self.moves = 0;
        self.samples = 0;
        self.total = 0.;
        self.replan();
        self.elapsed = 0.;
        self.tick = Instant::now();
        self.hint();
    }
    fn replan(&mut self) {
        let q = plan(self.level, self.board.clone(), &self.policy);
        self.route = q.path;
        self.visited = q.expanded;
        self.manual |= !q.solved;
    }
    fn hint(&mut self) {
        self.dirty = true;
        let route = String::from_utf8_lossy(&self.route);
        self.text = if self.done {
            format!(
                "协作通关 · 第 {} 关 · 共 {} 步 · 玩家 {} 步",
                self.level + 1,
                self.moves,
                self.samples
            )
        } else {
            format!(
                "{} · 关卡 {} · 探索 {} · 节奏 {} · 路线 {}",
                if self.manual { "手动" } else { "搭档" },
                self.level + 1,
                self.visited,
                self.pace.map_or("默认".into(), |x| x.to_string()),
                if self.route.is_empty() {
                    "未找到，R 重开"
                } else {
                    &route
                }
            )
        };
    }
    fn step(&mut self, a: u8, user: bool) {
        let w = Puzzle {
            level: self.level,
            policy: &self.policy,
        };
        if let Some(next) = w.step(&self.board, a) {
            if self.history.len() >= 64 {
                self.history.pop_front();
            }
            self.history.push_back((
                self.board.clone(),
                self.moves,
                self.samples,
                self.total,
                self.user_step,
            ));
            self.user_step = user;
            self.moves += 1;
            if user {
                self.samples += 1;
                self.total += self.elapsed.min(2.)
            }
            self.board = next;
            self.done = w.won(&self.board);
            if user {
                self.replan()
            }
            self.elapsed = 0.;
        }
        self.hint()
    }
    fn key(&mut self, k: usize) {
        match k {
            80 => self.paused = !self.paused,
            113 if !self.route.is_empty() => self.manual = !self.manual,
            90 if !self.done && !self.paused => {
                if let Some((board, moves, samples, total, user_step)) = self.history.pop_back() {
                    self.board = board;
                    self.moves = moves;
                    self.samples = samples;
                    self.total = total;
                    self.user_step = user_step;
                    self.manual = true;
                    self.elapsed = 0.;
                    self.replan();
                }
            }
            72 if !self.done && !self.paused && !self.route.is_empty() => {
                self.manual = true;
                let a = self.route.remove(0);
                self.step(a, false)
            }
            82 => self.next(),
            78 => {
                self.level = (self.level + 1) % ROOMS.len();
                self.next()
            }
            49..=64 if k - 49 < ROOMS.len() => {
                self.level = k - 49;
                self.next()
            }
            37..=40 if !self.done && !self.paused => self.step(b"LURD"[k - 37], true),
            _ => {}
        }
        self.hint()
    }
    fn advance(&mut self) {
        let dt = self.tick.elapsed().as_secs_f64().min(0.2);
        self.tick = Instant::now();
        if self.done || self.paused {
            return;
        }
        self.elapsed += dt;
        let delay = if self.moves == 0 {
            3.6
        } else {
            let local = self.total / self.samples.max(1) as f64;
            let base = 1.1 - self.pace.unwrap_or(60).min(100) as f64 * 0.007;
            if self.user_step {
                (local * 1.35).clamp(base + 0.25, 2.2)
            } else {
                base
            }
        };
        if !self.manual && !self.route.is_empty() && self.elapsed >= delay {
            let a = self.route.remove(0);
            self.step(a, false)
        }
    }
    fn open(&mut self) -> Result<()> {
        unsafe {
            if self.hwnd.is_null() || IsWindow(self.hwnd) == 0 {
                let class = WNDCLASSW {
                    hInstance: GetModuleHandleW(null()),
                    lpszClassName: w!("Servant-dafeiyu"),
                    lpfnWndProc: Some(DefWindowProcW),
                    hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                    ..Default::default()
                };
                RegisterClassW(&class);
                self.hwnd = CreateWindowExW(
                    0,
                    class.lpszClassName,
                    w!("大肥鱼  /  SERVANT"),
                    WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    852,
                    522,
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
                        WM_KEYDOWN if msg.wParam < 256 => {
                            self.keys[msg.wParam] = true;
                            if msg.lParam & (1 << 30) == 0 {
                                self.key(msg.wParam)
                            }
                        }
                        WM_KEYUP if msg.wParam < 256 => self.keys[msg.wParam] = false,
                        WM_KILLFOCUS => self.keys = [false; 256],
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
            if !self.closed {
                self.advance();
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
            let bitmap = CreateCompatibleBitmap(dc, 852, 522);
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

            fill(0, 0, 852, 522, 0x301d10);
            label(28, 18, 26, 0xffffff, NAME);
            label(184, 27, 14, 0xe2b87e, "R E E F    /    潮汐规则实验室");
            let (w, h) = policy::size(self.level);
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    fill(30 + 40 * x as i32, 26 + 40 * y as i32, 38, 38, 0x533820);
                }
            }
            for &(k, p) in &self.board {
                let x = 30 + 40 * (p % 16) as i32;
                let y = 26 + 40 * (p / 16) as i32;
                let color = if k >= 16 {
                    0xffdfaa
                } else if policy::controlled(&self.board, k) {
                    0x8bfcd1
                } else if k == 1 {
                    0x84dbff
                } else {
                    0xad8965
                };
                fill(x + 2, y + 2, 34, 34, color);
                label(x + 8, y + 6, 21, 0x301d10, policy::NAMES[(k % 16) as usize]);
            }
            label(604, 84, 22, 0x8bfcd1, "协作解谜");
            for (i, line) in [
                "浅蓝色字块可以推动",
                "横竖连成规则",
                "薄荷色目标由你控制",
                "靠近「胜」指向的物品",
                "随时按方向键改变路线",
            ]
            .iter()
            .enumerate()
            {
                label(604, 142 + i as i32 * 31, 16, 0xffdfaa, line);
            }
            label(
                604,
                329,
                20,
                0x84dbff,
                &format!("第 {} 关   /   {} 步", self.level + 1, self.moves),
            );
            fill(0, 386, 852, 110, 0x301d10);
            label(
                26,
                398,
                19,
                0xc7f4a3,
                if self.paused {
                    "已暂停 · P 继续"
                } else {
                    &self.text
                },
            );
            label(26, 440, 15, 0xf7d9b5, RULES);
            BitBlt(dc, 0, 0, 852, 522, buffer, 0, 0, SRCCOPY);
            SelectObject(buffer, old);
            DeleteObject(bitmap);
            DeleteDC(buffer);
            ReleaseDC(self.hwnd, dc);
        }
    }

    fn reply(&mut self, p: &Value) -> Result<Value> {
        let op = p["op"].as_str().context("op")?;
        match op {
            "explore" => {
                let p = parameters(&p["parameters"])?;
                let mut rooms = vec![];
                for i in 0..ROOMS.len() {
                    let mut s = start(i);
                    let q = plan(i, s.clone(), &p);
                    let mut frames = vec![s.clone()];
                    for &a in &q.path {
                        s = Puzzle {
                            level: i,
                            policy: &p,
                        }
                        .step(&s, a)
                        .context("replay")?;
                        frames.push(s.clone());
                    }
                    rooms.push(json!({"level":i+1,"frames":frames,"size":policy::size(i),"expanded":q.expanded,"seen":q.discovered,"solved":q.solved,"actions":String::from_utf8(q.path)?}));
                }
                return Ok(json!(rooms));
            }
            "catalog" => {
                let mut info = json!({"games":[{"id":ID,"name":NAME,"aliases":[ID],"controls":RULES,"modes":false,"adaptive":false,"tactical":false}],"help":RULES});
                if p["cooperation_api"] == 1 {
                    info["cooperation_api"] = json!(1);
                }
                // Bit i describes seed i. True belongs to the fitting group.
                if p["benchmark_api"] == 1 {
                    let cases = policy::benchmark_split();
                    if cases.len() <= 64 {
                        info["benchmark_fit"] = json!(cases);
                    }
                }
                return Ok(info);
            }
            "train" => {
                ensure!(p["api"] == 1);
                return Ok(json!(policy::train(
                    &parameters(&p["current"])?,
                    p["budget"].as_u64().context("budget")?
                )?));
            }
            "benchmark" => {
                let seeds = p["seeds"].as_array().context("seeds")?;
                ensure!(p["api"] == 1 && seeds.len() <= 64);
                let policy = parameters(&p["parameters"])?;
                let mut scores = Vec::new();
                for seed in seeds {
                    let hex = seed.as_str().and_then(|s| s.get(0..8)).context("seed")?;
                    scores.push(policy::episode(u32::from_str_radix(hex, 16)?, &policy));
                }
                return Ok(json!(scores));
            }
            _ => {}
        }
        let session = p["session"].as_str().context("session")?;
        if op == "start" {
            ensure!(self.closed && p["game"] == ID);
            self.session = session.into();
            self.policy = parameters(&p["parameters"])?;
            self.pace = p["pace"].as_u64();
            self.feedback = p["cooperation_api"] == 1;
            self.open()?;
        } else {
            ensure!(self.session == session);
            match op {
                "stop" => {
                    self.closed = true;
                    unsafe {
                        DestroyWindow(self.hwnd);
                    }
                }
                "pause" => self.paused = true,
                "resume" => self.paused = false,
                "scene" | "poll" => {}
                "takeover" => {
                    self.key(113);
                }
                _ => anyhow::bail!("unsupported command"),
            }
            if op != "poll" {
                self.dirty = true
            }
        }
        self.pump();
        self.seq += 1;
        let phase = if self.closed {
            "closed"
        } else if self.done {
            "ended"
        } else if self.paused {
            "paused"
        } else if self.manual {
            "manual"
        } else {
            "playing"
        };
        let mut snapshot = json!({"session":session,"seq":self.seq,"round":self.round,"open":!self.closed,
            "phase":phase,"playing":phase=="playing","training":false,"ended":phase=="ended",
            "cooperation":{"samples":self.samples,"pace":(100.-50.*self.total/self.samples.max(1) as f64).clamp(0.,100.) as u64,"won":self.done},
            "done":phase=="ended","seeded":false,"notice":(self.done||matches!(op,"scene"|"start")).then_some(&self.text)});
        if !self.feedback || !self.done {
            snapshot.as_object_mut().unwrap().remove("cooperation");
        }
        Ok(snapshot)
    }
}
fn main() -> Result<()> {
    let g = Rc::new(RefCell::new(Game {
        feedback: false,
        hwnd: null_mut(),
        session: String::new(),
        seq: 0,
        round: 0,
        closed: true,
        paused: false,
        dirty: false,
        manual: false,
        done: false,
        tick: Instant::now(),
        elapsed: 0.,
        keys: [false; 256],
        level: 0,
        history: Default::default(),
        user_step: false,
        board: vec![],
        route: vec![],
        visited: 0,
        moves: 0,
        pace: None,
        samples: 0,
        total: 0.,
        policy: vec![0; N],
        text: String::new(),
    }));
    let ui = g.clone();
    service::serve_manifest(
        manifest(),
        true,
        move |p| g.borrow_mut().reply(p),
        move || ui.borrow_mut().pump(),
    )
}
