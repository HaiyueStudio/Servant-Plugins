#![windows_subsystem = "console"]
mod model;
mod navigation;
mod policy;
mod program;
#[allow(dead_code)]
#[path = "../../../packages/plugin-sdk/rust/protocol.rs"]
mod protocol;
#[path = "../../../packages/plugin-sdk/rust/service.rs"]
mod service;
#[path = "../../../packages/plugin-sdk/rust/world.rs"]
mod world;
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

const RULES: &str =
    "A / D  移动      空格  按住跳跃      F2  接管搭档      P  暂停      R  重来   N  探索新关";
use policy::Runner;
fn manifest() -> Value {
    json!({"manifest_version":1,"id":"adapter.whale-maker","version":env!("CARGO_PKG_VERSION"),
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
    seed: u32,
    gaps: navigation::Course,
    learned: Policy,
    pace: Option<u64>,
    eligible: bool,
    active: u64,
    total: u64,
    escort: navigation::Escort,
    racers: [Runner; 2],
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
        self.escort = Default::default();
        self.racers = [Runner::new(3.), Runner::new(4.)];
        self.eligible = self.seed == 0;
        self.total = 0;
        self.active = 0;
        self.elapsed = 0.;
        self.tick = Instant::now();
        self.hint();
    }
    fn hint(&mut self) {
        self.dirty = true;
        let [a, b] = self.racers;
        self.text = if a.failed || b.failed {
            format!(
                "{} 落水了  ·  R 重来，按住跳跃可以跳得更远",
                if a.failed { "玩家" } else { "搭档" }
            )
        } else if self.done {
            format!("双人抵达 · 搭档跳跃 {} 次 · R 再玩一局", b.jumps)
        } else if self.manual {
            "方向键移动搭档，回车跳跃 · F2 交还".into()
        } else {
            format!(
                "{} · 2P 跳跃 {} / {} / {} 帧 · 触旗 {} 帧 · 已跳 {} 次",
                if self.policy.iter().any(|&x| x > 0) {
                    "已载入训练策略"
                } else {
                    "基础策略"
                },
                policy::duration(&self.policy, 0),
                policy::duration(&self.policy, 1),
                policy::duration(&self.policy, 2),
                FLAG_TICKS,
                b.jumps
            )
        };
        if self.seed > 0 {
            self.text += &format!(" · 探索 {}", self.seed)
        }
        if let Some(pace) = self.pace {
            self.text += &format!(" · 节奏 {pace}")
        }
    }
    fn key(&mut self, key: usize) {
        match key {
            80 => self.paused = !self.paused,
            113 => {
                self.eligible = false;
                self.manual = !self.manual;
                self.escort = Default::default();
            }
            82 => self.next(),
            78 => {
                let seed = (self.seed + 1) % 65;
                let gaps = navigation::course(seed);
                if let Some((plan, _)) = navigation::solve(gaps) {
                    self.seed = seed;
                    self.gaps = gaps;
                    self.policy = if seed == 0 {
                        self.learned.clone()
                    } else {
                        plan
                    };
                    self.next()
                }
            }
            _ => {}
        }
        self.hint()
    }
    fn advance(&mut self) {
        let dt = self.tick.elapsed().as_secs_f64().min(0.1);
        self.tick = Instant::now();
        if self.paused || self.done {
            return;
        }
        self.elapsed += dt;
        if self.elapsed < 1. / 60. {
            return;
        }
        while self.elapsed >= 1. / HZ && !self.done {
            self.elapsed -= 1. / HZ;
            let k = &self.keys;
            if self.eligible && !self.racers[0].arrived && (self.total > 0 || k[68] != k[65]) {
                self.total += 1;
                self.active += (k[68] != k[65]) as u64;
            }
            self.racers[0].drive_on(
                &self.gaps,
                &self.policy,
                k[68] as i32 - k[65] as i32,
                k[32],
                false,
            );
            let [a, b] = self.racers;
            let axis = if self.manual {
                k[39] as i32 - k[37] as i32
            } else {
                self.escort.axis(&self.gaps, a, b, self.pace)
            };
            self.racers[1].drive_on(&self.gaps, &self.policy, axis, k[13], !self.manual);
            self.done =
                self.racers.iter().any(|r| r.failed) || self.racers.iter().all(|r| r.arrived);
        }
        self.hint()
    }
    fn open(&mut self) -> Result<()> {
        unsafe {
            if self.hwnd.is_null() || IsWindow(self.hwnd) == 0 {
                let class = WNDCLASSW {
                    hInstance: GetModuleHandleW(null()),
                    lpszClassName: w!("Servant-whale-maker"),
                    lpfnWndProc: Some(DefWindowProcW),
                    hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                    ..Default::default()
                };
                RegisterClassW(&class);
                self.hwnd = CreateWindowExW(
                    0,
                    class.lpszClassName,
                    w!("鲸屿制造  /  SERVANT"),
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
            label(184, 27, 14, 0xe2b87e, "S U R F    /    双人潮汐赛道");
            let [a, b] = self.racers;
            let camera = ((a.x + b.x) * 0.5 - 9.).clamp(0., GOAL - 18.);
            let screen = |x: f64| 22 + ((x - camera) * 38.) as i32;
            let gap = |x: f64| self.gaps.iter().any(|&(e, w)| x >= e && x < e + w);
            label(
                622,
                21,
                18,
                0x95ebff,
                &format!(
                    "抵达  {} / 2   ·   第 {} 局",
                    a.arrived as u8 + b.arrived as u8,
                    self.round
                ),
            );
            fill(28, 64, 776, 4, 0x655039);
            for (x, color) in [(a.x, 0xffcc81), (b.x, 0x75e2ff)] {
                fill(28 + (768. * x / GOAL) as i32, 60, 9, 12, color)
            }
            fill(0, 86, 852, 264, 0x62462b);
            fill(0, 216, 852, 134, 0x8b7042);
            fill(0, 275, 852, 94, 0xa58d4a);
            for j in 0..12 {
                let x = (j * 167 - (camera * 11.) as i32).rem_euclid(980) - 80;
                let y = 118 + (j % 4) * 20;
                fill(x, y, 58, 6, 0xebca95);
                fill(x + 12, y - 5, 28, 5, 0xebca95);
            }
            for j in 0..70 {
                fill(j * 61 % 840, 356 + j * 37 % 24, 16, 2, 0xffdc84);
            }
            for x in 0..(GOAL as i32 + 4) {
                if gap(x as f64) {
                    continue;
                }
                let u = screen(x as f64);
                fill(u, 321, 38, 65, 0x65503f);
                fill(u, 321, 38, 9, 0xadf4ad);
                fill(u, 330, 38, 6, 0x90af44);
                fill(u + 3, 345 + (x % 3) * 6, 22, 4, 0x796552);
            }
            for (edge, w) in self.gaps {
                label(
                    screen(edge + w / 2.) - 19,
                    357,
                    15,
                    0xffffff,
                    &format!("{} 格", w as i32),
                );
            }
            let gx = screen(GOAL);
            fill(gx, 212, 4, 109, 0xfff5de);
            fill(gx, 212, 43, 25, 0x6699ff);
            label(gx + 7, 213, 16, 0xffffff, "终点");
            for (r, name, color, dy) in [(a, "1P", 0xffcc81, 0), (b, "2P", 0x75e2ff, 20)] {
                let x = screen(r.x);
                let y = if r.failed {
                    365
                } else {
                    320 - (r.h * 38.) as i32
                };
                fill(x - 14, y - 23, 28, 17, color);
                fill(x - 10, y - 28, 20, 5, color);
                fill(x - 8, y - 10, 18, 6, 0xfff6ec);
                fill(x + 5, y - 21, 4, 5, 0x241917);
                fill(x - 18, y - 15, 6, 6, color);
                fill(x - 23, y - 19, 5, 12, color);
                fill(x - 10, y - 4, 6, 4, color);
                fill(x + 5, y - 4, 6, 4, color);
                label(x - 10, y - 49 - dy, 16, 0xffffff, name);
            }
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
                let seed = p["seed"].as_u64().context("seed")?;
                ensure!(seed <= u32::MAX as u64);
                return navigation::trace(seed as u32).context("no safe route");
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
            self.learned = self.policy.clone();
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
            "cooperation":{"pace":self.active*100/self.total.max(1),"samples":self.total/30,"won":self.racers.iter().all(|x|x.arrived)},
            "done":phase=="ended","seeded":false,"notice":(self.done||matches!(op,"scene"|"start")).then_some(&self.text)});
        if !self.feedback || !self.done || !self.eligible {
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
        seed: 0,
        gaps: GAPS,
        learned: vec![],
        pace: None,
        eligible: false,
        active: 0,
        total: 0,
        escort: Default::default(),
        racers: [Runner::new(3.), Runner::new(4.)],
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
