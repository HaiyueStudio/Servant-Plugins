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

const RULES: &str = "Q / E 旋转   A / D 滑动   空格出发   F2 接管   P 暂停   R 重开";
const KEYS: [&str; 5] = ["Q", "E", "A", "D", "SPACE"];
fn manifest() -> Value {
    json!({"manifest_version":1,"id":"adapter.valley-of-light","version":env!("CARGO_PKG_VERSION"),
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
    hwnd: HWND,
    seq: u64,
    round: u64,
    session: String,
    closed: bool,
    dirty: bool,
    paused: bool,
    manual: bool,
    pos: usize,
    step: usize,
    done: bool,
    tick: Instant,
    policy: Policy,
    text: String,
}
impl Game {
    fn next(&mut self) {
        self.round += 1;
        self.paused = false;
        self.manual = false;
        self.pos = START;
        self.step = 0;
        self.done = false;
        self.hint();
    }
    fn hint(&mut self) {
        self.dirty = true;
        self.tick = Instant::now();
        self.text = if self.done {
            format!("抵达光门 · {} 步 · 按 R 再来一次", self.step)
        } else {
            format!(
                "{} · 建议 {} · 已连接 {}/4",
                if self.policy.iter().any(|&v| v > 0) {
                    "已载入训练策略"
                } else {
                    "基础策略"
                },
                KEYS[policy::choose(self.pos, &self.policy)],
                LINKS[self.pos]
            )
        };
    }
    fn act(&mut self, k: usize) {
        if self.paused || self.done {
            return;
        }
        if k == 4 {
            self.done = GOAL[self.pos]
        } else {
            self.pos = NEXT[self.pos][k]
        }
        self.step += 1;
        self.hint();
        if k == 4 && !self.done {
            self.text = "通路尚未连通，先对齐两座桥".into()
        }
    }
    fn key(&mut self, key: usize) {
        match key {
            81 => self.act(0),
            69 => self.act(1),
            65 => self.act(2),
            68 => self.act(3),
            32 => self.act(4),
            80 => {
                self.paused = !self.paused;
                self.hint()
            }
            113 => {
                self.manual = !self.manual;
                self.hint()
            }
            82 => self.next(),
            _ => (),
        }
    }
    fn open(&mut self) -> Result<()> {
        unsafe {
            if self.hwnd.is_null() || IsWindow(self.hwnd) == 0 {
                let class = WNDCLASSW {
                    hInstance: GetModuleHandleW(null()),
                    lpszClassName: w!("Servant-valley-of-light"),
                    lpfnWndProc: Some(DefWindowProcW),
                    hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                    ..Default::default()
                };
                RegisterClassW(&class);
                self.hwnd = CreateWindowExW(
                    0,
                    class.lpszClassName,
                    w!("谷外之光  /  SERVANT"),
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
            if !self.closed
                && !self.done
                && !self.paused
                && !self.manual
                && self.tick.elapsed().as_millis() > if self.step == 0 { 3600 } else { 900 }
            {
                if self.step >= N || self.policy.iter().all(|&v| v == 0) {
                    self.manual = true;
                    self.hint();
                    self.text.push_str(" · 请接手或训练");
                } else {
                    self.act(policy::choose(self.pos, &self.policy));
                }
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

            fill(0, 0, 662, 485, 0x301b15);
            label(26, 20, 27, 0xfff5df, NAME);
            label(
                26,
                58,
                14,
                0xe7b69a,
                "01   /   THE CROSSING      ·      让光路在视野中相接",
            );
            label(
                478,
                25,
                18,
                0x99f3ff,
                &format!(
                    "{}    {:02} 步",
                    if self.done {
                        "完成"
                    } else if self.manual {
                        "手动"
                    } else {
                        "协作"
                    },
                    self.step
                ),
            );
            fill(26, 93, 590, 232, 0x43251c);
            for i in 1..95 {
                fill(34 + i * 113 % 573, 104 + i * i * 27 % 206, 2, 2, 0x78513a);
            }
            let road = |[x, y, u, v]: [i32; 4], w, c| {
                let pen = CreatePen(PS_SOLID, w, c);
                let prev = SelectObject(buffer, pen);
                MoveToEx(buffer, x, y, null_mut());
                LineTo(buffer, u, v);
                SelectObject(buffer, prev);
                DeleteObject(pen);
            };
            let paths = ROADS[self.pos];
            for [x, y, u, v] in paths {
                let cx = (x + u) / 2;
                let cy = (y + v) / 2;
                fill(cx - 9, cy, 18, 325 - cy, 0x50342a);
                fill(cx - 9, cy, 6, 325 - cy, 0x70452e);
                road([x, y + 6, u, v + 6], 19, 0x845441);
            }
            for (i, line) in paths.into_iter().enumerate() {
                let c = match i {
                    1 => 0x8bd6ff,
                    3 => 0xc4e260,
                    _ => 0xffe6c0,
                };
                road(line, 18, c);
                road(line, 2, 0xffffff);
            }
            for (i, text) in [(1, "Q  E"), (3, "A  D")] {
                let [x, y, u, v] = paths[i];
                label((x + u) / 2 - 14, (y + v) / 2 - 39, 14, 0xffffff, text);
            }
            let [x, y, u, v] = paths[4];
            let gx = (x + u) / 2;
            let gy = (y + v) / 2;
            fill(gx - 12, gy - 33, 24, 31, 0x8bd6ff);
            fill(gx - 7, gy - 28, 14, 26, 0x43251c);
            let [x, y, u, v] = paths[if self.done { 4 } else { 0 }];
            let x = (x + u) / 2;
            let y = (y + v) / 2;
            fill(x - 6, y - 18, 12, 17, 0x7663ff);
            fill(x - 4, y - 24, 8, 8, 0xffffff);
            label(
                28,
                344,
                18,
                0xd3f58b,
                if self.paused { "已暂停" } else { &self.text },
            );
            label(28, 390, 15, 0xffdfb5, RULES);
            BitBlt(dc, 0, 0, 662, 485, buffer, 0, 0, SRCCOPY);
            SelectObject(buffer, old);
            DeleteObject(bitmap);
            DeleteDC(buffer);
            ReleaseDC(self.hwnd, dc);
        }
    }

    fn reply(&mut self, p: &Value) -> Result<Value> {
        let op = p["op"].as_str().context("op")?;
        match op {
            "catalog" => {
                return Ok(
                    json!({"games":[{"id":ID,"name":NAME,"aliases":[ID],"controls":RULES,"modes":false,"adaptive":false,"tactical":false}],"help":RULES}),
                );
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
        Ok(
            json!({"session":session,"seq":self.seq,"round":self.round,"open":!self.closed,
            "phase":phase,"playing":phase=="playing","training":false,"ended":phase=="ended",
            "done":phase=="ended","seeded":false,"notice":(self.done||matches!(op,"scene"|"start")).then_some(&self.text)}),
        )
    }
}
fn main() -> Result<()> {
    let g = Rc::new(RefCell::new(Game {
        hwnd: null_mut(),
        session: String::new(),
        seq: 0,
        round: 0,
        closed: true,
        paused: false,
        dirty: false,
        pos: 2,
        manual: false,
        done: false,
        tick: Instant::now(),
        step: 0,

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
