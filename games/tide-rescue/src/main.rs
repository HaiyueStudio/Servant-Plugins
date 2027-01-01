#![windows_subsystem = "console"]
#[allow(dead_code)]
#[path = "../../../packages/plugin-sdk/rust/protocol.rs"]
mod protocol;
#[path = "../../../packages/plugin-sdk/rust/service.rs"]
mod service;
mod tides;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    rc::Rc,
};
use tides::{Policy, ROUNDS, Sea};
use windows_sys::{
    Win32::{
        Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

const NAME: &str = "潮汐救援";
const ID: &str = "tide-rescue";
const RULES: &str = "点击航道或按 1–5 救援，F2 接管，空格暂停，R 重开";
fn manifest() -> Value {
    json!({"manifest_version":1,"id":"adapter.tide-rescue","version":env!("CARGO_PKG_VERSION"),
    "target":"x86_64-pc-windows-msvc","entry":"driver.exe","args":["--stdio"],"protocol":{"min":1,"max":1},
    "activation":"on_demand","state_schema":1,"requires":[],"permissions":["game.window","presentation.suggest"],
    "provides":[{"name":"game.session","major":1,"method":"game.request"}]})
}
fn parameters(p: &Value) -> Result<Policy> {
    if p.is_null() {
        return Ok([0; 3]);
    }
    let params: Policy = serde_json::from_value(p.clone())?;
    ensure!(params.iter().all(|v| (0..=12).contains(v)));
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
    first: Option<usize>,
    pos: usize,
    step: u8,
    score: i32,
    policy: Policy,
    text: String,
}
impl Game {
    fn next(&mut self) {
        self.round += 1;
        self.paused = false;
        self.manual = false;
        self.first = None;
        self.pos = 2;
        self.step = 0;
        self.score = 0;
        self.text = if self.policy == [0; 3] {
            "基础策略"
        } else {
            "已载入训练策略"
        }
        .to_owned()
            + " · 12 回合合力救援，目标 85 分";
        self.dirty = true;
    }
    fn sea(&self) -> Sea {
        Sea::at(self.round as u32 * 171, self.step)
    }
    fn pick(&mut self, lane: u8) {
        if self.paused || self.step >= ROUNDS {
            return;
        }
        let human = self.first.unwrap_or(lane as usize);
        let (to, points) = if self.manual {
            self.dirty = true;
            if self.first.is_none() {
                self.first = Some(human);
                self.text = "选择救援艇航道，最多移动两格".into();
                return;
            }
            let dest = lane as usize;
            if dest.abs_diff(self.pos) > 2 {
                self.text = "超出救援范围，请重新选择".into();
                return;
            }
            self.first = None;
            (dest, self.sea().resolve(self.pos, human, dest))
        } else {
            self.sea().rescue(self.pos, human, self.policy)
        };
        self.pos = to;
        self.score += points;
        self.step += 1;
        self.text = format!(
            "直升机 {} 号  /  搭档救援艇 {} 号     本回合 {:+} 分",
            human + 1,
            to + 1,
            points
        );
        if self.step == ROUNDS {
            self.text = format!(
                "{} · 共 {} 分，按 R 再来一次",
                if self.score >= 85 {
                    "救援成功"
                } else {
                    "返航补给"
                },
                self.score
            );
        }
        self.dirty = true;
    }
    fn key(&mut self, key: usize) {
        match key {
            49..=53 => self.pick((key - 49) as u8),
            97..=101 => self.pick((key - 97) as u8),
            113 => {
                self.manual = !self.manual;
                self.first = None;
                self.dirty = true;
                self.text = if self.manual {
                    "手动接管 · 先选直升机，再选救援艇"
                } else {
                    "搭档已接手救援艇"
                }
                .into();
            }
            82 => self.next(),
            32 => {
                self.paused = !self.paused;
                self.dirty = true
            }
            _ => (),
        }
    }
    fn open(&mut self) -> Result<()> {
        unsafe {
            if self.hwnd.is_null() || IsWindow(self.hwnd) == 0 {
                let class = WNDCLASSW {
                    hInstance: GetModuleHandleW(null()),
                    lpszClassName: w!("ServantTideRescue"),
                    lpfnWndProc: Some(DefWindowProcW),
                    hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                    ..Default::default()
                };
                RegisterClassW(&class);
                self.hwnd = CreateWindowExW(
                    0,
                    class.lpszClassName,
                    w!("潮汐救援  /  TIDE RESCUE"),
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

            let sea = self.sea();
            fill(0, 0, 662, 485, 0x302010);
            label(26, 21, 28, 0xfff4e2, "潮汐救援   /   TIDE RESCUE");
            label(
                440,
                25,
                21,
                0xc9f775,
                &format!("{:02} / 12    {} 分", self.step, self.score),
            );
            label(
                27,
                67,
                16,
                0xfdd69c,
                if sea.east {
                    "洋流向右  →   逆流每格扣 1 分，救援艇限移两格"
                } else {
                    "洋流向左  ←   逆流每格扣 1 分，救援艇限移两格"
                },
            );
            for i in 0..5 {
                let x = 26 + i as i32 * 120;
                let danger = i == sea.reef;
                let accent = if danger { 0x9690ff } else { 0xc7ed65 };
                fill(x, 119, 111, 189, if danger { 0x48304f } else { 0x573919 });
                label(x + 13, 133, 15, 0xffd6a3, &format!("0{}", i + 1));
                label(x + 31, 168, 31, accent, &format!("{:+}", sea.value(i)));
                for j in 0..sea.buoys[i] {
                    fill(x + 14 + j * 14, 214, 10, 5, accent)
                }
                label(
                    x + 16,
                    234,
                    16,
                    accent,
                    if danger { "暗礁" } else { "待救信标" },
                );
                if self.pos == i {
                    fill(x + 8, 267, 95, 29, 0x65942c);
                    label(x + 17, 272, 15, 0xffffff, "搭档救援艇");
                }
            }
            label(
                27,
                330,
                18,
                0xfff6ed,
                if self.paused {
                    "已暂停 · 空格继续"
                } else {
                    &self.text
                },
            );
            label(27, 384, 15, 0xfbd19d, RULES);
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
                return Ok(json!(tides::train(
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
                    scores.push(tides::episode(u32::from_str_radix(hex, 16)?, policy));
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
        } else if self.step == ROUNDS {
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
            "done":phase=="ended","seeded":false,"notice":matches!(op,"scene"|"start").then_some(&self.text)}),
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
        first: None,
        step: 0,
        score: 0,
        policy: [0; 3],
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
