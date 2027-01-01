// Companion executable. Win32 and all game WebViews belong to this thread.
// Old offline fixture diagnostics must never become protocol frames.
macro_rules! println { ($($arg:tt)*) => {eprintln!($($arg)*)}; }
#[allow(dead_code)]
mod adapters;
mod package_files;
mod algorithm;
mod arcade;
mod checkpoint;
#[allow(dead_code)]
mod companion;
mod mine;
mod motion;
mod orders;
mod planner;
mod protocol;
mod rustlab;
mod sense;
mod service;
mod sudoku;
mod tactics;
mod transfer;
mod wire;
use motion as gesture;
#[path = "scene_text.rs"]
mod battle;
#[allow(dead_code)]
mod budget;
#[allow(dead_code)]
mod conversation;
#[allow(dead_code)]
mod links;
#[allow(dead_code)]
mod rhythm;
#[allow(dead_code)]
mod team;
#[allow(dead_code)]
mod work;
use anyhow::{Context, Result, bail, ensure};
use companion::{Command, Tools};
use serde_json::{Value, json};
use std::ptr::null_mut;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
// Only the offline tactical fixture uses SQL in this adapter. It never opens the host DB.
#[allow(dead_code)]
mod memory {
    use anyhow::Result;
    pub struct Memory {
        pub db: rusqlite::Connection,
        pub scope: String,
    }
    impl Memory {
        pub fn open(path: &std::path::Path, scope: &str) -> Result<Self> {
            anyhow::ensure!(path == std::env::temp_dir().join("team-fixture.sqlite"));
            let db = rusqlite::Connection::open(path)?;
            db.execute_batch(crate::rhythm::SCHEMA)?;
            Ok(Self {
                db,
                scope: scope.to_string(),
            })
        }
        pub fn tank_style(&self) -> Result<&'static str> {
            Ok("guard")
        }
        pub fn refresh_battle(&self) -> Result<()> {
            Ok(())
        }
    }
}
mod pipe {
    pub fn home() -> anyhow::Result<std::path::PathBuf> {
        Ok(std::path::PathBuf::from(
            std::env::var_os("LOCALAPPDATA").ok_or_else(|| anyhow::anyhow!("LOCALAPPDATA"))?,
        )
        .join("HaiyuePet"))
    }
}
mod panel;
fn pump() {
    unsafe {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
fn catalog() -> Value {
    let games = arcade::CATALOG
        .iter()
        .map(|g| wire::Entry {
            id: g.id.into(),
            name: g.name.into(),
            aliases: g.aliases.iter().map(|s| s.to_string()).collect(),
            tactical: matches!(*g, arcade::TANK | arcade::FPS),
            adaptive: rhythm::supported(*g),
            modes: *g == arcade::PATH,
            controls: g.controls.into(),
        })
        .collect::<Vec<_>>();
    json!({"games":games,"help":companion::HELP})
}
#[derive(Default)]
struct Server {
    tools: Tools,
    session: String,
    seq: u64,
    round: u64,
    ended: bool,
    event: u64,
    outcome: Option<(u64, wire::Winner)>,
    lease: Option<String>,
    last: Option<(u64, Value, Value)>,
    fixture: bool,
    done: bool,
    resume_manual: Option<std::time::Instant>,
}
fn field<'a>(p: &'a Value, k: &str) -> Result<&'a str> {
    p[k].as_str().context("missing field")
}
fn game(p: &Value) -> Result<arcade::Game> {
    let installed=crate::adapters::installed()?;
    arcade::CATALOG
        .iter()
        .copied()
        .filter(|g|installed.iter().any(|id|id==g.id))
        .find(|g| p["game"] == g.id)
        .context("未知游戏")
}
impl Server {
    fn dispatch(&mut self, p: &Value) -> Result<Value> {
        let op = field(p, "op")?;
        if op == "catalog" {
            return Ok(catalog());
        }
        let session = field(p, "session")?;
        ensure!(!session.is_empty() && session.len() <= 64);
        if op == "poll" {
            ensure!(self.session == session);
            return self.snapshot(p, None);
        }
        let id = p["command_id"].as_u64().context("command id")?;
        if let Some((last, old, r)) = &self.last {
            if *last == id {
                ensure!(p == old, "重复指令冲突");
                return Ok(r.clone());
            }
            ensure!(id > *last, "过期指令")
        }
        if self.session != session {
            ensure!(
                !self.tools.has_game() && !self.tools.training(),
                "请先结束当前对局或训练"
            );
            self.session = session.into();
            self.seq = 0;
            self.event = 0;
            self.outcome = None;
            self.ended = false;
            self.round = 1;
            self.lease = None;
            self.done = false;
        }
        let t = &mut self.tools;
        self.resume_manual = if op == "resume" && t.phase() == "manual" {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let msg = match op {
            "start" => {
                let g = game(p)?;
                let spec = field(p, "spec")?;
                ensure!(
                    spec.len() <= 80 && !t.has_game(),
                    "已有对局。请先停止陪玩。"
                );
                self.fixture = std::env::args().any(|a| a == "--buddy-test" || a == "--duel-test");
                let prior = p["prior"].as_str();
                ensure!(
                    prior.is_none() || p["lease"].as_str().is_some_and(|s| s.len() == 32),
                    "缺少学习授权"
                );
                if self.fixture
                    && !std::env::args().any(|a| a == "--h2-actor")
                    && std::env::args().any(|a| {
                        matches!(
                            a.as_str(),
                            "--squad-test" | "--team-test" | "--tactics-test"
                        )
                    })
                {
                    t.start(g, spec, true)?
                } else {
                    t.start_profile(g, spec, self.fixture, prior)?;
                    if self.fixture && std::env::args().any(|a| a == "--h2-actor") {
                        t.verify_prior = prior.map(String::from);
                    }
                }
                self.lease = p["lease"].as_str().map(String::from);
                format!(
                    "{}已启动。{}{}",
                    g.name,
                    g.controls,
                    if prior.is_some() {
                        " 已载入历史配合习惯。"
                    } else {
                        ""
                    }
                )
            }
            "takeover" => t.takeover().unwrap_or_else(|e| e.to_string()),
            "pause" => t.run(Command::Pause).unwrap_or_else(|e| e.to_string()),
            "resume" => t.run(Command::Resume).unwrap_or_else(|e| e.to_string()),
            "stop" => t.run(Command::Stop)?,
            "scene" => t.battle_scene().unwrap_or_else(|| "暂无局内感知".into()),
            "order" => t.issue_order(serde_json::from_value(p["order"].clone())?)?,
            "revoke" => {
                self.lease = None;
                String::new()
            }
            "lab" => {
                let c = match field(p, "action")? {
                    "cancel" => Command::Cancel,
                    "sample" => Command::RustSample,
                    "train" => Command::Train(game(p)?),
                    "rust" => Command::Rust(game(p)?),
                    "design" => Command::Design(game(p)?),
                    "improve" => Command::Improve(game(p)?),
                    "history" => Command::History(game(p)?),
                    "reproduce" => Command::Reproduce(game(p)?),
                    "status" => Command::Status(game(p)?),
                    "undo" => Command::Undo(game(p)?),
                    _ => bail!("未知操作"),
                };
                t.run(c).unwrap_or_else(|e| e.to_string())
            }
            _ => bail!("不支持该命令"),
        };
        let r = self.snapshot(p, Some(msg))?;
        self.last = Some((id, p.clone(), r.clone()));
        Ok(r)
    }
    fn snapshot(&mut self, p: &Value, msg: Option<String>) -> Result<Value> {
        let t = &mut self.tools;
        // Manual reports mask a focus pause. After explicit resume, wait for F2
        // to hand back the controller, then undo that pause once in the foreground.
        if let Some(at) = self.resume_manual {
            let phase = t.phase();
            if at.elapsed().as_millis() > 950 || phase != "manual" {
                self.resume_manual = None;
                if phase == "paused" && at.elapsed().as_millis() <= 950 && t.foreground() {
                    t.resume()?;
                }
            }
        }
        let mut seeded = false;
        if self.fixture && p["op"] == "poll" && !self.done && t.has_game() {
            if std::env::args().any(|a| a == "--disconnect-qa")
                && p["frames"].as_u64().unwrap_or_default() >= 8
            {
                std::process::exit(9)
            }
            if let Some(v) = p.get("seed").filter(|v| !v.is_null()) {
                seeded = t.seed_duel(serde_json::from_value(v.clone())?)?;
            } else if std::env::args().any(|s| s == "--buddy-test") {
                self.done = if std::env::args().any(|s| s == "--spider-round") {
                    t.spider_round()?
                } else {
                    t.test_step(p["frames"].as_u64().unwrap_or(0) as u32)?
                };
            }
        }
        let stats = if self.lease.is_some() {
            t.observation()
        } else {
            None
        };
        let notice = msg.or_else(|| t.poll());
        self.seq += 1;
        let ended = t.duel_ended();
        if self.ended && !ended {
            self.round += 1;
            self.outcome = None;
        }
        self.ended = ended;
        if p["ack"].as_u64() == Some(self.event) {
            self.outcome = None
        }
        if let Some(w) = t.take_result() {
            self.event += 1;
            self.outcome = Some((self.event, w))
        }
        let s = wire::Snapshot {
            session: self.session.clone(),
            seq: self.seq,
            round: self.round,
            open: t.has_game(),
            phase: t.phase(),
            playing: t.playing(),
            training: t.training(),
            ended,
            outcome: self.outcome,
            target: t.motion().map(|(h, m)| (h as usize, m)),
            callout: t.callout(),
            lesson: t.lesson(),
            notice,
            stats,
            lease: self.lease.clone(),
            done: self.done,
            seeded,
        };
        Ok(serde_json::to_value(s)?)
    }
}
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--game-wasm" | "--mine-wasm") => {
            use std::io::Write;
            let code = std::env::args().nth(2).context("missing code")?;
            std::io::stdout().write_all(&mine::compile(&code)?)?;
            return Ok(());
        }
        Some("--lab-test") => return companion::lab_check(arcade::selected()),
        Some("--rust-test") => return companion::rust_check(arcade::selected()),
        Some("--stdio") => {
            panel::Panel::new()?;
        }
        _ => {}
    }
    let mut server = Server::default();
    service::serve(true, |p| server.dispatch(p), pump)
}
