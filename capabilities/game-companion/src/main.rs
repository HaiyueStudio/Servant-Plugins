//! Servant desktop.extension/v1. The game service and all strategy management
//! stay behind this process boundary. Stdout is reserved for JSON-RPC.
#![allow(dead_code)]
macro_rules! println { ($($arg:tt)*) => {eprintln!($($arg)*)}; }
mod adapter_commands;
mod adapters;
mod bridge;
mod budget;
mod capability;
#[path = "../../../games/orbital-relay/src/coach.rs"]
mod coach;
mod conversation;
mod daily;
mod depot;
mod drivers;
#[path = "../../../games/orbital-relay/src/evolution.rs"]
mod evolution;
mod game_catalog;
mod game_session;
mod links;
mod memory;
mod motion;
mod orders;
mod package_files;
#[cfg(test)]
mod panel;
mod policy_lab;
mod protocol;
mod provider_menu;
mod service;
mod wire;
mod work;
// The arcade fixtures exercise the same adapters against the extension memory store.
#[cfg(test)]
mod algorithm;
#[cfg(test)]
mod arcade;
#[cfg(test)]
mod checkpoint;
#[cfg(test)]
mod companion;
#[cfg(test)]
mod mine;
#[cfg(test)]
mod planner;
#[cfg(test)]
mod rustlab;
#[cfg(test)]
mod sudoku;
#[cfg(test)]
mod tactics;
#[cfg(test)]
mod transfer;
#[cfg(not(test))]
use orders as tactics;
#[cfg(not(test))]
#[path = "legacy_play.rs"]
mod arcade;
mod battle;
mod rhythm;
mod scene_text;
mod sense;
mod team;
use motion as gesture;
mod pipe {
    pub fn home() -> anyhow::Result<std::path::PathBuf> {
        Ok(std::path::PathBuf::from(std::env::var("LOCALAPPDATA")?).join("HaiyuePet"))
    }
}
fn provider_home() -> anyhow::Result<std::path::PathBuf> {
    Ok(pipe::home()?.join("game-depot"))
}

use anyhow::{Context, Result, ensure};
use memory::Memory;
use provider_menu::{line, sub};
use serde_json::{Value, json};
use std::{
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
    core::w,
};
fn manifest() -> Value {
    json!({"id":"play","version":env!("CARGO_PKG_VERSION"),"permissions":["presentation.suggest","command.explicit","actor.scope"],"provides":[{"name":"desktop.extension","major":1,"method":"desktop.request"}]})
}
struct App {
    h: HWND,
    tools: game_session::Tools,
    db: Memory,
    mentor: depot::Mentor,
    lines: daily::Lines,
    next_save: Instant,
    next_update: Instant,
    updater: Option<std::process::Child>,
    forge: Option<(String, std::process::Child)>,
}
impl App {
    fn new(scope: &str) -> Result<Self> {
        let db = Memory::local(scope)?;
        let mut tools = game_session::Tools::default();
        tools.state = capability::State::load()?;
        let h = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("Servant Play"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        ensure!(!h.is_null(), "插件窗口不可用");
        Ok(Self {
            h,
            tools,
            db,
            mentor: Default::default(),
            lines: Default::default(),
            next_save: Instant::now(),
            next_update: Instant::now() + Duration::from_secs(20),
            updater: None,
            forge: None,
        })
    }
    fn sync_adapters(&mut self) -> Result<()> {
        let t = &mut self.tools;
        if t.state.provider.is_none()
            && !t.managing_session()
            && adapters::revision()? != t.state.revision
        {
            t.state = capability::State::load()?;
        }
        Ok(())
    }
    fn menu(&mut self) -> Result<Option<String>> {
        self.sync_adapters()?;
        let m = unsafe { CreatePopupMenu() };
        ensure!(!m.is_null());
        let t = &mut self.tools;
        let playing = t.has_game();
        if playing {
            for (i, s) in ["暂停", "继续", "手动接管", "停止陪玩"].iter().enumerate() {
                line(m, MF_STRING, 10 + i, s);
            }
        } else if !t.providers.borrow().busy() {
            let games = sub(m, "游戏陪玩");
            if t.list().is_empty() {
                line(games, MF_GRAYED, 0, "输入 /play 可用游戏 查看目录")
            }
            for (i, g) in t.list().iter().enumerate() {
                if g.tactical {
                    let modes = sub(games, &g.name);
                    line(modes, MF_STRING, 400 + i, "动态陪玩");
                    line(modes, MF_STRING, 300 + 2 * i, "防守");
                    line(modes, MF_STRING, 301 + 2 * i, "进攻");
                } else {
                    line(games, MF_STRING, 300 + 2 * i, &g.name)
                }
            }
        }
        if !t.state.drivers.is_empty() {
            let reports = sub(m, "学习报告");
            for (i, g) in t.state.catalog.games.iter().enumerate() {
                if t.state.drivers.contains(&g.id) {
                    line(reports, MF_STRING, 600 + i, &g.name);
                }
            }
        }
        let built = t.providers.borrow_mut().build(m, false, playing);
        line(m, MF_STRING, 2, "插件中心…");
        line(m, MF_STRING, 1, "陪玩指令帮助");
        let id = unsafe {
            let mut point = POINT::default();
            GetCursorPos(&mut point);
            SetForegroundWindow(self.h);
            let id = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.h,
                null(),
            );
            DestroyMenu(m);
            id as usize
        };
        built?;
        match id {
            1 => {
                return Ok(Some(format!(
                    "输入 /play 后加指令，如 /play 陪玩列表\n{}",
                    t.state.catalog.help
                )));
            }
            2 => return Ok(Some(adapter_commands::center()?)),
            10 => t.pause()?,
            11 => t.resume()?,
            12 => t.command(json!({"op":"takeover"}))?,
            13 => t.stop(),
            600..=699 => {
                let g = t.state.catalog.games.get(id - 600).context("找不到游戏")?;
                ensure!(t.state.drivers.contains(&g.id));
                return Ok(Some(drivers::report(g, &self.db)?));
            }
            provider_menu::FIRST.. => {
                let event = t
                    .providers
                    .borrow_mut()
                    .choose(self.h, id, &self.db.scope, playing)?;
                if let Some(event) = event {
                    t.command(event)?
                }
            }
            300..=499 => t.menu(Some(&self.db), id)?,
            _ => {}
        }
        Ok(None)
    }
    fn command(&mut self, s: &str) -> Result<Option<String>> {
        self.sync_adapters()?;
        let t = &mut self.tools;
        let db = &self.db;
        let busy = t.managing_session() || t.providers.borrow().busy();
        if let Some(slug) = s.strip_prefix("自主开发独立插件 ") {
            ensure!(!busy, "请先结束对局");
            ensure!(self.forge.is_none(), "正在编译独立插件");
            self.forge = Some((slug.into(), adapter_commands::forge(slug)?));
            return Ok(None);
        }
        if s == "学习报告" {
            let names = t
                .state
                .catalog
                .games
                .iter()
                .filter(|g| t.state.drivers.contains(&g.id))
                .map(|g| g.name.as_str())
                .collect::<Vec<_>>();
            return Ok(Some(if names.is_empty() {
                "请先安装独立游戏驱动，例如鲸屿制造或大肥鱼。".into()
            } else {
                format!(
                    "输入 /play 学习报告 加游戏名，可查看实战趋势与训练结果。已安装游戏有 {}",
                    names.join("、")
                )
            }));
        }
        if let Some((action, name)) = s.split_once(' ')
            && matches!(action, "训练游戏" | "自迭代游戏" | "回退训练" | "学习报告")
        {
            let g = t
                .state
                .catalog
                .lookup(name.trim())
                .context("请先安装独立游戏驱动")?;
            ensure!(t.state.drivers.contains(&g.id), "此游戏使用原版实验室");
            if action == "学习报告" {
                return Ok(Some(drivers::report(g, db)?));
            }
            ensure!(!busy, "请先结束对局");
            return Ok(Some(drivers::train(g, &db.scope, action)?));
        }
        if let Some(reply) = adapter_commands::handle(s, busy)? {
            if !busy {
                t.state = capability::State::load()?
            }
            return Ok(Some(reply));
        }
        if t.list().is_empty() && matches!(s, "陪玩列表" | "游戏列表" | "陪玩帮助") {
            return Ok(Some(format!(
                "暂未安装可玩游戏。{}",
                adapter_commands::HELP
            )));
        }
        let msg = match s {
            "开启战术提醒" | "关闭战术提醒" => {
                t.quiet_tactics = s == "关闭战术提醒";
                format!("本次运行已{s}。")
            }
            "战场感知" if t.has_game() => t.scene()?,
            "战场感知" | "栈桥战况" => battle::tide_snapshot()?,
            "开启战斗同步" | "关闭战斗同步" | "战斗习惯" | "忘记战斗习惯" => {
                db.battle_command(s)?
            }
            "开启陪玩学习" | "关闭陪玩学习" | "忘记陪玩习惯" | "陪玩习惯" => {
                if !db.learns_play()? {
                    t.stop_learning()
                }
                t.save_play(db)?;
                if matches!(s, "关闭陪玩学习" | "忘记陪玩习惯") {
                    t.stop_learning()
                }
                db.play_command(s)?
            }
            _ => {
                if let Some(order) = tactics::Order::parse(s) {
                    t.issue_order(order)?
                } else if let Some((msg, _)) =
                    t.route(s, db, |text| provider_menu::confirm(self.h, text))?
                {
                    msg
                } else {
                    "未知指令，输入 /play 陪玩帮助 查看用法。".into()
                }
            }
        };
        Ok(Some(msg))
    }
    fn poll(&mut self, p: &Value) -> Result<Value> {
        ensure!(p["scope"] == self.db.scope, "角色或项目已变化");
        let requested = match p["op"].as_str() {
            Some("menu") => self.menu(),
            Some("command") => self.command(
                p["text"]
                    .as_str()
                    .filter(|s| s.len() <= 4096)
                    .context("需要指令")?,
            ),
            Some("poll") => Ok(None),
            _ => anyhow::bail!("未知操作"),
        };
        let mut notice = requested.unwrap_or_else(|e| Some(format!("{e:#}")));
        let t = &mut self.tools;
        if Instant::now() >= self.next_save {
            self.next_save = Instant::now() + Duration::from_secs(3);
            let _ = self.db.refresh_battle();
            t.save_play(&self.db)?;
        }
        if let Some((slug, worker)) = &mut self.forge
            && let Some(status) = worker.try_wait()?
        {
            let result = if status.success() {
                "已生成并通过编译、测试与打包"
            } else {
                "未完成，请检查开发工具及报告"
            };
            notice = Some(format!("{slug} {result} · dist/forge-{slug}.json"));
            self.forge = None;
        }
        if let Some(worker) = &mut self.updater
            && let Some(done) = worker.try_wait()?
        {
            self.updater = None;
            if !done.success() {
                notice = notice
                    .or_else(|| Some("自动更新未完成，已保留当前版本。请在插件中心重试。".into()))
            }
        }
        if Instant::now() >= self.next_update
            && self.updater.is_none()
            && !t.managing_session()
            && !t.providers.borrow().busy()
        {
            self.next_update = Instant::now() + Duration::from_secs(900);
            if let Ok(worker) = adapter_commands::background() {
                self.updater = worker
            }
        }
        let update = t
            .providers
            .borrow_mut()
            .tick(self.h, &self.db.scope, t.has_game());
        if !matches!(update, Ok(false)) && !t.has_game() {
            t.state = capability::State::load()?;
        }
        if let Err(e) = update {
            notice = Some(format!("{e:#}"));
        }
        match t.tick(Some(&self.db)) {
            Ok(s) => notice = notice.or(s),
            Err(e) => {
                t.clear();
                notice = Some(format!("陪玩已停止 · {e:#}"));
                t.state = capability::State::load()?;
            }
        }
        let d = t.display(true);
        let cue = if let Some(w) = d.winner {
            Some(
                self.lines
                    .choose(w, self.db.scope.split('/').next().unwrap_or("")),
            )
        } else if !t.has_game() && !t.providers.borrow().busy() {
            self.mentor.poll(&self.db.scope)
        } else {
            None
        };
        let reaction = cue.map(|(a, s)| (daily::SEMANTICS.iter().find(|x| x.0 == a).unwrap().1, s));
        let note = d
            .callout
            .map(|s| ("战术提醒", s))
            .or_else(|| d.lesson.map(|s| ("解题思路", s)));
        Ok(
            json!({"active":t.has_game(),"animation":d.playing.then_some("controller"),"writing":d.training||self.forge.is_some(),
     "target":d.target.map(|(h,m)|(h as usize,m)),"reaction":reaction,"note":note,"notice":notice}),
        )
    }
}
impl Drop for App {
    fn drop(&mut self) {
        let _ = self.tools.save_play(&self.db);
        self.tools.clear();
        unsafe {
            DestroyWindow(self.h);
        }
    }
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--train-policy") => {
            return policy_lab::run_file(std::path::Path::new(
                args.get(2).context("缺少数据集路径")?,
            ));
        }
        Some("--inspect-game") => {
            let p =
                depot::Package::inspect(std::path::Path::new(args.get(2).context("缺少目录")?))?;
            std::println!("{}", json!({"manifest":p.manifest,"hash":p.hash}));
            return Ok(());
        }
        Some("--stdio" | "--describe" | "--version") => {}
        _ => anyhow::bail!("请从 Servant 打开扩展"),
    }
    let mut app = None;
    service::serve_manifest(
        manifest(),
        true,
        |p| {
            if app.is_none() {
                app = Some(App::new(p["scope"].as_str().context("缺少档案")?)?);
            }
            app.as_mut().unwrap().poll(p)
        },
        || unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        },
    )
}
