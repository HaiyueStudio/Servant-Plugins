//! Explicit local tools. Only the embedded game has a host IPC channel.
//! Ordinary web content never gets a bridge into chat, memory, or the desktop.
use crate::arcade::{self, Game, Job, Store, TANK, Trial};
use crate::panel::{put, wide};
use anyhow::{Context, Result, bail, ensure};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::{
    borrow::Cow,
    cell::RefCell,
    num::NonZeroIsize,
    ptr::{null, null_mut},
    rc::Rc,
    sync::mpsc::{Receiver, channel},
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

#[path = "rustlab/batch.rs"]
mod batch;
use crate::rustlab;
pub const HELP: &str = "### 陪玩实验室\n- Rust复现实验 2048 · 离线复测随包源码\n- Rust开发算法 2048 · 最多三轮编写、编译和对测，胜出才安装\n- 战场感知 · 栈桥战况 · 战斗习惯\n- 开启战术提醒 · 关闭战术提醒\n- 掩护我 · 跟着我 · 一起进攻 · 帮我守家（坦克）\n- 白笔等我 · 同步落笔 · 白笔快点 · 自动配合\n- 开启陪玩学习 · 陪玩习惯 · 关闭陪玩学习 · 忘记陪玩习惯\n- 允许聊天引用陪玩习惯 · 禁止聊天引用陪玩习惯\n- 开启战斗同步 · 关闭战斗同步 · 忘记战斗习惯\n- 暂停陪玩 · 手动接管 · 继续游戏 · 停止陪玩\n- 陪我玩扫雷 · 陪我玩球面扫雷 · 持续优化 扫雷\n- 陪玩列表 · 陪我玩乒乓球\n- 陪我玩数独 · 陪我玩三消 · 陪我玩俄罗斯方块\n- 持续优化 三消 · 训练记录 俄罗斯方块\n- 所有游戏支持「持续优化」，自动尝试迁移兼容策略并复测\n- 开发算法 数独 · AI开发算法 三消 · 查看算法 俄罗斯方块\n- 陪我玩2048 · 陪我玩推箱子\n- 开发算法 2048 · AI开发算法 推箱子\n- 复现实验 推箱子 · 使用随包样例\n- 陪我玩国标雀局 · 陪我玩墨白双生\n- 陪我玩蜘蛛纸牌 · 开发算法 蜘蛛纸牌\n- 陪我玩阡陌交通 · 陪我玩阡陌交通 双盘竞分\n- 开发算法 阡陌交通\n- 陪我玩前线交锋 · 陪我玩台球 · 陪我玩3D台球\n- 开发算法 前线交锋 · 开发算法 台球 · 开发算法 3D台球\n- 开发算法 麻将 · 开发算法 墨白\n- 开发算法 坦克 · 开发算法 Pong\n- 查看算法 坦克 · 回滚算法 Pong\n- 取消训练\n\n### 一起玩\n- 陪我玩坦克 · 动态陪玩\n- 陪我玩坦克 进攻\n- 制作关卡 3 8 42 进攻\n- 停止陪玩\n\n### 浏览器\n- 搜索 关键词\n- 打开 https://example.org\n- 读取网页 · 网页链接 · 打开链接 1\n- 后退 · 前进 · 上翻 · 下翻 · 刷新 · 关闭浏览器\n\n输入「游戏开发 需求」准备 Codex 开发草稿。";
#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Game(Game, String),
    List,
    Train(Game),
    Improve(Game),
    History(Game),
    Design(Game),
    Rust(Game),
    RustSample,
    Reproduce(Game),
    Status(Game),
    Undo(Game),
    Cancel,
    Unknown,
    Stop,
    Pause,
    Resume,
    Draft(String),
    Web(String),
    Read,
    Links,
    Follow(usize),
    Back,
    Forward,
    Up,
    Down,
    Refresh,
    Close,
}
impl Command {
    pub fn parse(input: &str) -> Option<Self> {
        let msg = input.trim().trim_start_matches('/');
        let arg = |prefix: &str| {
            msg.strip_prefix(prefix)
                .map(str::trim)
                .filter(|x| !x.is_empty())
        };
        if msg == "Rust复现实验 2048" {
            return Some(Self::RustSample);
        }
        for (prefix, action) in [
            ("Rust开发算法", Self::Rust as fn(Game) -> Self),
            ("Rust 开发算法", Self::Rust),
            ("rust开发算法", Self::Rust),
            ("自主开发算法", Self::Rust),
            ("AI开发算法", Self::Design),
            ("AI 开发算法", Self::Design),
            ("复现实验", Self::Reproduce),
            ("开发算法", Self::Train as fn(Game) -> Self),
            ("训练算法", Self::Train),
            ("优化算法", Self::Train),
            ("迭代算法", Self::Train),
            ("持续优化", Self::Improve),
            ("训练记录", Self::History),
            ("查看算法", Self::Status),
            ("回滚算法", Self::Undo),
        ] {
            if let Some(title) = arg(prefix) {
                return Some(arcade::lookup(title).map_or(Self::Unknown, action));
            }
        }
        for prefix in ["陪我玩一局", "陪我玩", "一起玩", "陪玩 "] {
            if let Some(title) = arg(prefix) {
                let (name, style) = if let Some(s) = title.strip_suffix("进攻") {
                    (s, "press")
                } else {
                    (title.trim_end_matches("防守"), "guard")
                };
                for (mode, race) in [("双盘竞分", true), ("共盘对弈", false)] {
                    if let Some(base) = name.trim().strip_suffix(mode)
                        && arcade::lookup(base) == Some(arcade::PATH)
                    {
                        let spec = if race {
                            format!("race-{style}")
                        } else {
                            style.into()
                        };
                        return Some(Self::Game(arcade::PATH, spec));
                    }
                }
                if let Some(g) = arcade::lookup(name) {
                    return Some(Self::Game(g, style.into()));
                }
            }
        }
        Some(match msg {
            "陪玩列表" | "游戏列表" => Self::List,
            "取消训练" | "取消开发算法" => Self::Cancel,
            "工具帮助" | "陪玩帮助" | "游戏开发" | "help" => Self::Help,
            "陪我玩"
            | "陪我玩坦克"
            | "陪我玩一局坦克"
            | "陪我玩一局铁甲前线"
            | "陪我玩游戏"
            | "一起玩坦克"
            | "一起玩铁甲前线"
            | "开始陪玩"
            | "陪我玩铁甲前线"
            | "陪我玩坦克 防守"
            | "陪玩" => Self::Game(TANK, "guard".into()),
            "陪我玩坦克 进攻" | "陪玩 进攻" => Self::Game(TANK, "press".into()),
            "暂停陪玩" | "暂停游戏" => Self::Pause,
            "继续游戏" | "继续陪玩" | "恢复陪玩" => Self::Resume,
            "停止陪玩" | "结束陪玩" => Self::Stop,
            "打开浏览器" => Self::Web("https://www.bing.com/".into()),
            "后退" | "浏览器后退" => Self::Back,
            "前进" | "浏览器前进" => Self::Forward,
            "上翻" | "向上滚动" => Self::Up,
            "下翻" | "向下滚动" => Self::Down,
            "刷新" | "刷新网页" => Self::Refresh,
            "关闭浏览器" => Self::Close,
            "网页链接" | "搜索结果" => Self::Links,
            "读取网页" | "读取当前网页" => Self::Read,
            _ => {
                if let Some(s) = arg("打开链接 ") {
                    Self::Follow(s.parse().unwrap_or_default())
                } else if let Some(s) = arg("制作关卡") {
                    Self::Game(TANK, s.into())
                } else if let Some(s) = arg("游戏开发 ") {
                    Self::Draft(s.into())
                } else if let Some(s) = arg("搜索 ")
                    .or_else(|| arg("帮我搜索一下"))
                    .or_else(|| arg("帮我搜索"))
                    .or_else(|| arg("帮我搜一下"))
                    .or_else(|| arg("搜索一下"))
                    .or_else(|| arg("search "))
                    .or_else(|| arg("搜索："))
                {
                    let mut u = url::Url::parse("https://www.bing.com/search").ok()?;
                    u.query_pairs_mut().append_pair("q", s);
                    Self::Web(u.to_string())
                } else {
                    Self::Web(
                        arg("打开 ")
                            .or_else(|| arg("打开网页"))
                            .or_else(|| arg("open "))?
                            .into(),
                    )
                }
            }
        })
    }
    pub fn confirmation(&self) -> Option<String> {
        match self {
            Self::RustSample=>Some("在本机编译随包的 2048 Rust 算法，与当前策略对测，严格胜出才安装。不请求模型。继续吗？".into()),
            Self::Rust(g) => Some(format!(
                "为{}用 Codex 自主编写 Rust，最多 3 次请求，会消耗账号额度。只发送规则、公开接口、该游戏生成的 Rust 草稿与测试反馈，不附聊天、记忆或项目代码。本地编译并复测，严格胜出才自动安装。可输入「取消训练」。继续吗？",
                g.name
            )),
            Self::Design(g) if g.evolves() => Some(format!(
                "为 {} 发起一次 Codex 请求，发送固定规则、示例和特征接口，消耗账号额度，不发聊天或记忆。候选将作为首轮种子，随后在本机按失误再优化两轮，验收通过后自动安装。继续吗？",
                g.name
            )),
            Self::Improve(g) => Some(format!(
                "在本机为 {} 连续优化，最多三批，每批比较候选搜索程序并复测。通过后自动安装独立 WASM，下一批从生效策略继续。连续两批未通过即停止。可输入「取消训练」，已通过的策略可回滚。继续吗？",
                g.name
            )),
            Self::Train(g) if g.evolves() => Some(format!(
                "在本机为 {} 迭代三轮搜索算法和评分特征。另用六局复测，通过后自动安装，下局生效。继续吗？",
                g.name
            )),
            Self::Design(g) if !g.plans() => Some(format!(
                "为{}发起一次 Codex 请求，仅发送固定战术条件和动作接口，消耗账号额度。候选与本机生成的策略一起参加训练，复测通过后自动安装。继续吗？",
                g.name
            )),
            Self::Design(g) if g.plans() => Some(format!(
                "为 {} 新建一次独立 Codex 文字会话，仅发送固定规则、示例棋盘和评分接口，会消耗账号额度。无聊天和记忆。返回的候选程序通过本地测试后自动安装。继续吗？",
                g.name
            )),
            Self::Reproduce(g) => Some(format!(
                "用随包的 AI 样例在本机对比 {} 的当前策略。通过后自动安装，下局生效。不联网，不消耗额度。继续吗？",
                g.name
            )),
            Self::Train(g) => Some(format!(
                "为 {} 生成候选 WASM 算法，在本机模拟对局并复测。通过后自动安装，下局生效。可随时回滚。继续吗？",
                g.name
            )),
            Self::Undo(g) => Some(format!("回滚 {} 的上一版陪玩算法？下局生效。", g.name)),
            Self::Web(u) => Some(format!(
                "在桌宠的独立浏览器中访问以下地址？\n\n{u}\n\n仅导航到该地址，不发送记忆或对话记录。"
            )),
            Self::Draft(s) => Some(format!(
                "将这项游戏开发需求和接口说明预填到 Codex 新草稿？需在客户端自行发送。\n\n{s}"
            )),
            _ => None,
        }
    }
}

fn team_fixture() -> Result<crate::memory::Memory> {
    ensure!(
        std::env::args().any(|a| a == "--buddy-test"),
        "需要隔离测试环境"
    );
    crate::memory::Memory::open(
        &std::env::temp_dir().join("team-fixture.sqlite"),
        "team-qa/whale",
    )
}
fn game_url(game: Game, spec: &str) -> Result<String> {
    if game == arcade::PATH && matches!(spec, "race-guard" | "race-press") {
        return Ok(format!(
            "arcade://localhost/{}?buddy={}&mode=race",
            game.entry,
            &spec[5..]
        ));
    }
    if matches!(spec, "guard" | "press") {
        return Ok(format!("arcade://localhost/{}?buddy={spec}", game.entry));
    }
    ensure!(game == TANK, "此游戏不支持自定义关卡");
    let a: Vec<_> = spec.split_whitespace().collect();
    let hint = "示例：制作关卡 3 8 42 进攻。依次为地图 1–5、敌军 1–24、种子 0–999999、防守或进攻。";
    ensure!((2..=4).contains(&a.len()), "{hint}");
    let stage = a[0].parse::<u8>().context(hint)?;
    let n = a[1].parse::<u8>().context(hint)?;
    let seed = a.get(2).unwrap_or(&"1985").parse::<u32>().context(hint)?;
    let tactic = match a.get(3).copied().unwrap_or("防守") {
        "进攻" => "press",
        "防守" => "guard",
        _ => bail!(hint),
    };
    ensure!(
        (1..=5).contains(&stage) && (1..=24).contains(&n) && seed < 1000000,
        "{hint}"
    );
    Ok(format!(
        "arcade://localhost/index.html?buddy={tactic}&drill={stage}-{n}-{seed}"
    ))
}
fn web_url(s: &str) -> bool {
    s.len() <= 4096
        && !s.contains(['\\', '\r', '\n', '\0'])
        && url::Url::parse(s).is_ok_and(|u| {
            u.scheme() == "https"
                && u.password().is_none()
                && u.username().is_empty()
                && u.has_host()
        })
}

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

#[derive(serde::Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Report {
    #[serde(default)]
    coop: Option<crate::tactics::Cooperation>,
    #[serde(default)]
    impact: Option<crate::tactics::Impact>,
    #[serde(default)]
    motion: Option<crate::gesture::Motion>,
    #[serde(default)]
    scene: Option<crate::sense::Scene>,
    #[serde(default)]
    rhythm: Option<crate::rhythm::Rhythm>,
    game: String,
    policy: String,
    phase: String,
    style: String,
    tick: u32,
    x: u16,
    y: u16,
    score: u32,
}
impl Report {
    fn valid(&self, game: Game, policy: &str) -> bool {
        self.game == game.id
            && self.coop.as_ref().is_none_or(|v| v.valid(game.id))
            && self
                .impact
                .as_ref()
                .is_none_or(|v| game == TANK && v.valid(self.tick))
            && self.rhythm.as_ref().is_none_or(|v| {
                v.valid()
                    && crate::rhythm::supported(game)
                    && (self.scene.is_some() || self.impact.is_some() || self.coop.is_some())
            })
            && self
                .scene
                .as_ref()
                .is_none_or(|s| s.tick == u64::from(self.tick) && s.valid(game.id))
            && self.motion.is_none_or(|m| {
                (game.control == arcade::Control::Pointer || game.saves() || game == arcade::SUDOKU)
                    && m.valid()
            })
            && (game != arcade::SPIDER || self.score <= 8)
            && self.policy == policy
            && matches!(self.style.as_str(), "guard" | "press")
            && matches!(
                self.phase.as_str(),
                "playing" | "paused" | "manual" | "waiting" | "cleared" | "gameover" | "victory"
            )
            && self.x <= game.bounds.0
            && self.y <= game.bounds.1
    }
}
pub use crate::wire::Winner;

#[derive(Default)]
struct Status {
    calls: crate::tactics::Calls,
    ack: Option<(Instant, String)>,
    ack_revision: u32,
    recap: Option<(Instant, String)>,
    lesson: String,
    study_requested: bool,
    study_verified: bool,
    study: Option<crate::sudoku::Study>,
    duel_live: bool,
    result: Option<Winner>,
    latest: Option<(Instant, Report)>,
    trial: Option<Trial>,
    rust: Option<String>,
    moved: bool,
    error: bool,
}
impl Status {
    fn observe(&mut self, game: Game, r: Report) {
        if (r.phase == "playing"
            || (game == arcade::PATH
                && matches!(r.phase.as_str(), "waiting" | "victory" | "gameover")))
            && (r.x, r.y) != game.spawn
        {
            self.moved = true;
        }
        if game.control == arcade::Control::Duel {
            // Only a new rally / rack arms another result. Pause and repeated final
            // snapshots (including F2/style changes) never replay the celebration.
            match r.phase.as_str() {
                "playing" | "waiting" | "manual" => {
                    self.duel_live = true;
                    self.result = None;
                }
                "victory" | "gameover" | "cleared" if self.duel_live => {
                    self.duel_live = false;
                    self.result = match r.phase.as_str() {
                        "victory" => Some(Winner::Pet),
                        "gameover" => Some(Winner::Player),
                        _ => None,
                    };
                }
                _ => {}
            }
        }
        let now = Instant::now();
        if matches!(r.phase.as_str(), "gameover" | "cleared" | "victory") {
            // Announce the first final snapshot once, including when 2P is down.
            if self
                .latest
                .as_ref()
                .is_some_and(|(_, v)| matches!(v.phase.as_str(), "playing" | "waiting"))
                && let Some(i) = r.impact.as_ref()
                && i.count() > 0
                && r.rhythm.as_ref().is_some_and(|v| !v.locked)
            {
                self.recap = Some((now, i.recap(r.phase != "gameover")));
            }
        } else {
            self.recap = None;
        }
        let active = r.phase == "playing" && !r.rhythm.as_ref().is_some_and(|v| v.locked);
        if active && let Some(c) = &r.coop {
            if c.revision != self.ack_revision
                && (c.order == crate::tactics::Order::Auto
                    || c.action != crate::tactics::Order::Auto)
            {
                self.ack_revision = c.revision;
                self.ack = Some((
                    now,
                    format!("**收到，{}。** 当前{}。", c.order.name(), c.action.name()),
                ));
            }
        } else {
            self.ack = None;
        }
        self.calls.observe(
            now,
            r.tick,
            if active { r.scene.as_ref() } else { None },
            r.coop.as_ref(),
        );
        self.latest = Some((now, r));
    }
}
struct Frame {
    game: Option<Game>,
    fixture: bool,
    view: WebView,
    host: Host,
    status: Rc<RefCell<Status>>,
    began: Instant,
    _context: WebContext,
}
fn asset(path: &str) -> Response<Cow<'static, [u8]>> {
    let (mime, data): (&str, &'static [u8]) = match path {
        "/guobiao-mahjong/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/arcade/guobiao-mahjong/index.html"),
        ),
        "/guobiao-mahjong/style.css" => (
            "text/css",
            include_bytes!("../assets/arcade/guobiao-mahjong/style.css"),
        ),
        "/guobiao-mahjong/bundle.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/guobiao-mahjong/bundle.js"),
        ),
        "/guobiao-mahjong/ai/mahjong.worker.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/guobiao-mahjong/ai/mahjong.worker.js"),
        ),
        "/guobiao-mahjong/ai/coach.worker.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/guobiao-mahjong/ai/coach.worker.js"),
        ),
        "/guobiao-mahjong/assets/mcr.wasm" => (
            "application/wasm",
            include_bytes!("../assets/arcade/guobiao-mahjong/assets/mcr.wasm"),
        ),
        "/guobiao-mahjong/assets/tiles-atlas.png" => (
            "image/png",
            include_bytes!("../assets/arcade/guobiao-mahjong/assets/tiles-atlas.png"),
        ),
        "/guobiao-mahjong/assets/tiles-normal-v1.png" => (
            "image/png",
            include_bytes!("../assets/arcade/guobiao-mahjong/assets/tiles-normal-v1.png"),
        ),
        "/guobiao-mahjong/assets/ui-backdrop-v1.png" => (
            "image/png",
            include_bytes!("../assets/arcade/guobiao-mahjong/assets/ui-backdrop-v1.png"),
        ),
        "/guobiao-mahjong/assets/ui-drawer-v1.png" => (
            "image/png",
            include_bytes!("../assets/arcade/guobiao-mahjong/assets/ui-drawer-v1.png"),
        ),
        "/guobiao-mahjong/assets/ui-ranking-v1.png" => (
            "image/png",
            include_bytes!("../assets/arcade/guobiao-mahjong/assets/ui-ranking-v1.png"),
        ),
        "/guobiao-mahjong/assets/tablecloth-emerald-v1.png" => (
            "image/png",
            include_bytes!("../assets/arcade/guobiao-mahjong/assets/tablecloth-emerald-v1.png"),
        ),
        "/guobiao-mahjong/assets/wind-beasts-v1.png" => (
            "image/png",
            include_bytes!("../assets/arcade/guobiao-mahjong/assets/wind-beasts-v1.png"),
        ),
        "/ink-twin/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/arcade/ink-twin/index.html"),
        ),
        "/ink-twin/style.css" => (
            "text/css",
            include_bytes!("../assets/arcade/ink-twin/style.css"),
        ),
        "/ink-twin/bundle.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/ink-twin/bundle.js"),
        ),
        "/ink-twin/plan.worker.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/ink-twin/plan.worker.js"),
        ),
        "/ink-twin/assets/brush-digits.fnt.json" => (
            "application/json",
            include_bytes!("../assets/arcade/ink-twin/assets/brush-digits.fnt.json"),
        ),
        "/ink-twin/assets/brush-digits.png" => (
            "image/png",
            include_bytes!("../assets/arcade/ink-twin/assets/brush-digits.png"),
        ),
        "/ink-twin/assets/xuan-paper.png" => (
            "image/png",
            include_bytes!("../assets/arcade/ink-twin/assets/xuan-paper.png"),
        ),
        "/pong/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/arcade/pong/index.html"),
        ),
        "/pong/style.css" => (
            "text/css",
            include_bytes!("../assets/arcade/pong/style.css"),
        ),
        "/pong/bundle.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/pong/bundle.js"),
        ),
        "/lab.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/arcade/lab.html"),
        ),
        "/lab.css" => ("text/css", include_bytes!("../assets/arcade/lab.css")),
        "/lab.js" => ("text/javascript", include_bytes!("../assets/arcade/lab.js")),
        "/planner.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/planner.js"),
        ),
        "/worker.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/worker.js"),
        ),
        "/site/game-host.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/game-host.js"),
        ),
        "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/arcade/index.html"),
        ),
        "/style.css" => ("text/css", include_bytes!("../assets/arcade/style.css")),
        "/bundle.js" => (
            "text/javascript",
            include_bytes!("../assets/arcade/bundle.js"),
        ),
        "/assets/atlas.png" => (
            "image/png",
            include_bytes!("../assets/arcade/assets/atlas.png"),
        ),
        "/assets/mobile-atlas.png" => (
            "image/png",
            include_bytes!("../assets/arcade/assets/mobile-atlas.png"),
        ),
        _ => include!("../assets/arcade/squad.rs"),
    };
    // glTF decoders fetch object URLs for textures embedded in the local GLBs.
    let connect = if path == "/frontline-fps/index.html" {
        "'self' blob:"
    } else {
        "'self'"
    };
    Response::builder().header("Content-Type",mime)
        .header("Content-Security-Policy",format!("default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src {connect}; worker-src blob:; img-src 'self' data: blob:; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'"))
        .body(Cow::Borrowed(data)).unwrap()
}

impl Frame {
    fn control(&self, pause: bool) -> Result<()> {
        let game = self.game.context("没有游戏窗口")?;
        let st = self.status.borrow();
        let phase = st
            .latest
            .as_ref()
            .map(|(_, r)| r.phase.as_str())
            .unwrap_or("");
        ensure!(
            !matches!(phase, "gameover" | "victory"),
            "本局已结束，请在游戏中重新开局。"
        );
        if !pause && !self.fixture && unsafe { GetForegroundWindow() != self.host.0 } {
            unsafe {
                if IsIconic(self.host.0) != 0 {
                    ShowWindow(self.host.0, SW_RESTORE);
                }
                SetForegroundWindow(self.host.0);
            }
            self.view.focus()?;
        }
        if game.plans() {
            let event = if pause { "pet-pause" } else { "pet-resume" };
            self.view
                .evaluate_script(&format!("window.dispatchEvent(new Event('{event}'))"))?;
        } else {
            let key = match (pause, phase, game) {
                (true, "paused", _) => return Ok(()),
                (true, _, arcade::FPS) => "Escape",
                (true, _, _) => "KeyP",
                (false, "manual", _) => "F2",
                (false, "paused", arcade::FPS) => "Enter",
                (false, "paused", _) => "KeyP",
                _ => return Ok(()),
            };
            let text = if key == "KeyP" { "p" } else { key };
            self.view.evaluate_script(&format!("for(const type of ['keydown','keyup'])(document.querySelector('canvas')||window).dispatchEvent(new KeyboardEvent(type,{{code:'{key}',key:'{text}',bubbles:true,cancelable:true}}));"))?;
        }
        Ok(())
    }
    fn open(location: &str, game: Option<Game>, fixture: bool) -> Result<Self> {
        Self::launch(location, game, fixture, None)
    }
    fn launch(
        location: &str,
        game: Option<Game>,
        fixture: bool,
        profile: Option<&std::path::Path>,
    ) -> Result<Self> {
        let lab = location.starts_with("arcade://localhost/lab.html?");
        let title = if lab {
            "海月 · 陪玩实验室"
        } else if let Some(g) = game {
            g.title
        } else {
            "海月 · 独立浏览器"
        };
        let host = Host(unsafe {
            let w = if lab {
                560
            } else {
                (GetSystemMetrics(SM_CXSCREEN) - 100).clamp(720, 1200)
            };
            let h = if lab {
                360
            } else {
                (GetSystemMetrics(SM_CYSCREEN) - 90).clamp(550, 940)
            };
            CreateWindowExW(
                0,
                w!("Haiyue.Pet.Memory"),
                wide(title).as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                36,
                24,
                w,
                h,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        });
        ensure!(!host.0.is_null(), "无法创建工具窗口");
        let folder = if fixture {
            std::env::temp_dir().join("HaiyuePet-QA")
        } else {
            crate::pipe::home()?
        }
        .join(if game.is_some() { "Arcade" } else { "Browser" });
        std::fs::create_dir_all(&folder)?;
        let mut context = WebContext::new(Some(folder));
        let status = Rc::new(RefCell::new(Status::default()));
        let mut builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_incognito(true)
            .with_https_scheme(true)
            .with_devtools(false)
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_permission_handler(|_| PermissionResponse::Deny);
        if let Some(game) = game {
            let expected = location.to_owned();
            let https = location.replace("arcade://localhost", "https://arcade.localhost");
            let policy = url::Url::parse(location)?
                .query_pairs()
                .find(|(k, _)| k == "policy")
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default();
            let events = status.clone();
            if fixture
                && !lab
                && game == arcade::GLOBE
                && std::env::args().any(|a| a == "--blast-test")
            {
                builder = builder.with_initialization_script(
                    include_str!("../tools/blast-fixture.js").replace(
                        "__GRAPH__",
                        include_str!("../brain/globe.json").trim_start_matches('\u{feff}'),
                    ),
                );
            }
            let checkpoints = if game.saves()
                && !lab
                && (!fixture || std::env::args().any(|a| a == "--resume-test"))
            {
                Some(crate::checkpoint::Checkpoints::open(
                    profile.context("缺少对局目录")?,
                )?)
            } else {
                None
            };
            if let Some(db) = &checkpoints
                && let Some(data) = db.read(game)?
            {
                builder =
                    builder.with_initialization_script(format!("window.petCheckpoint={data};"));
            }
            let rust_plugins = rustlab::runtime::open(profile, game, location)?;
            if let Some(table) = rust_plugins.get(&policy).and_then(|p| p.table.as_ref()) {
                builder = builder.with_initialization_script(format!(
                    "window.petPolicyBytes={};",
                    serde_json::to_string(table)?
                ));
            }
            let installed = if !lab && !policy.is_empty() && !rustlab::id(&policy) {
                let root = profile.context("缺少算法目录")?;
                ensure!(game.accepts(&policy));
                // Legacy profiles stored only the validated expression/tree.
                if !game.mine() && !crate::mine::path(root, game.id, &policy).exists() {
                    crate::mine::install(root, game.id, &policy)?;
                }
                Some((
                    policy.clone(),
                    crate::mine::load(profile.context("缺少算法目录")?, game.id, &policy)?,
                ))
            } else {
                None
            };
            if let Some((_, bytes)) = &installed {
                if fixture {
                    println!("WASM {} {} bytes", game.id, bytes.len());
                }
                if !game.plans() {
                    builder = builder.with_initialization_script(format!(
                        "window.petPolicyBytes={};",
                        serde_json::to_string(bytes)?
                    ));
                }
            }
            let study_test = fixture
                && !lab
                && game == arcade::SUDOKU
                && std::env::args().any(|s| s == "--study-test");
            let paid_test = study_test
                && std::env::var("PET_SUDOKU_LIVE_ONCE").as_deref() == Ok("1")
                && std::env::args().any(|s| s == "--live-once");
            if study_test {
                builder=builder.with_initialization_script("const tryResearch=setInterval(()=>{const b=document.querySelector('button.pet-research:not([hidden])');if(b){clearInterval(tryResearch);b.click()}},50)");
            }
            if fixture && game.plans() && !lab {
                // The isolated WebView may lose focus to another test window.
                // Resume via the ordinary P binding, without reclaiming OS focus.
                builder = builder.with_initialization_script(r#"
                    window.addEventListener("blur", () => setTimeout(() => {
                        const status = document.querySelector("output.pet-plan");
                        if (status?.textContent.includes("暂停"))
                            window.dispatchEvent(new KeyboardEvent("keydown",{code:"KeyP",key:"P"}));
                    }, 250));
                "#);
            }
            if fixture {
                builder=builder.with_initialization_script(r#"window.testLog=[];addEventListener('error',e=>window.testLog.push(String(e.message)));addEventListener('unhandledrejection',e=>window.testLog.push(String(e.reason)));addEventListener('securitypolicyviolation',e=>window.testLog.push(e.violatedDirective+':'+e.blockedURI))"#);
            }
            builder=builder.with_custom_protocol("arcade".into(),move|_,r|{let path=r.uri().path();
                if let Some(solver)=path.strip_prefix("/rust/").and_then(|code|rust_plugins.get(code)){
                    let text=rustlab::runtime::respond(solver,r.body()).unwrap_or_else(|err|serde_json::json!({"error":err.to_string()}).to_string());
                    return Response::builder().header("Content-Type","application/json").body(Cow::Owned(text.into_bytes())).unwrap()
                }
                if fixture{println!("local asset {}",r.uri());}
                if let Some(bytes)=path.strip_prefix("/solver/").and_then(|p|p.strip_suffix(".wasm")).and_then(|code|rust_plugins.get(code)).and_then(|p|p.table.as_ref()){
                    return Response::builder().header("Content-Type","application/wasm").body(Cow::Owned(bytes.clone())).unwrap()
                }
                if let Some(code)=path.strip_prefix("/solver/").and_then(|p|p.strip_suffix(".wasm"))&&game.accepts(code){
                    let bytes=match &installed{
                        Some((id,bytes)) if id==code=>Some(bytes.clone()),
                        None if lab||code=="W1D0000"=>crate::mine::compile(code).ok(),
                        _=>None
                    };
                    if let Some(bytes)=bytes{return Response::builder().header("Content-Type","application/wasm").body(Cow::Owned(bytes)).unwrap()}
                }
                asset(path)})
                .with_navigation_handler(move |u|{if fixture{println!("game navigation {u}");}u==https||u==expected})
                .with_initialization_script("addEventListener('DOMContentLoaded',()=>new MutationObserver(()=>{if(document.body.dataset.renderStatus==='failed')window.ipc.postMessage('failed:'+(document.body.dataset.renderError||document.getElementById('fatal')?.textContent||document.getElementById('status')?.textContent||'unknown')+JSON.stringify(window.testLog?.slice(0,3)??[]).slice(0,300))}).observe(document.body,{attributes:true,attributeFilter:['data-render-status']}))")
                .with_ipc_handler(move|req|{
                    let msg=req.body();
                    if !lab && game==arcade::SUDOKU && msg.len()<2048 {
                        if let Some(text)=msg.strip_prefix("sudoku-note:"){
                            if fixture && !text.is_empty(){println!("lesson {}",text.replace('\n'," "));}
                            let mut st=events.borrow_mut();
                            if study_test && text.contains("AI 提案 · 独立复核"){st.study_verified=true;}
                            st.lesson=text.into();
                            return
                        }
                        if msg=="sudoku-cancel"{events.borrow_mut().study=None;return}
                        if let Some(body)=msg.strip_prefix("sudoku-ai:"){
                            let mut st=events.borrow_mut();
                            if (!fixture||study_test&&!st.study_requested)&&st.study.is_none()&&let Ok(p)=serde_json::from_str(body){
                                st.study_requested=true;
                                if study_test{println!("study live={paid_test}")}
                                st.study=crate::sudoku::Study::start(p,fixture&&!paid_test)
                            }
                            return
                        }
                    }
                    if let Some(data)=msg.strip_prefix("checkpoint:"){
                        if let Some(db)=&checkpoints && let Err(e)=db.save(game,data){eprintln!("存档失败 {e}");}
                        return
                    }
                    if lab && msg.len()<32768 && let Some(data)=msg.strip_prefix("rust:"){
                        events.borrow_mut().rust.get_or_insert_with(||data.to_string());
                        return
                    }
                    if msg.len()>if (lab && game.evolves()) || crate::rhythm::supported(game) || game==arcade::MCR {6144}else{1024}{return}
                    let mut st=events.borrow_mut();
                    if msg.starts_with("failed:"){st.error=true;if fixture{eprintln!("{msg}");}return}
                    if lab {
                        if st.trial.is_none(){
                            st.trial=serde_json::from_str(msg).ok();
                            st.error=st.trial.is_none();
                        }
                        return
                    }
                    if let Ok(r)=serde_json::from_str::<Report>(msg) && r.valid(game,&policy){
                        if fixture && st.latest.as_ref().is_none_or(|(_,p)| p.phase!=r.phase || p.style!=r.style){println!("game event {r:?}");}
                        st.observe(game,r);
                    }
                });
        } else {
            if fixture {
                builder=builder.with_custom_protocol("sample".into(),|_,r|{
                    let html:&'static [u8]=if r.uri().path()=="/next"{b"<title>Next</title><p>second document</p>"}else{b"<title>Sample</title><a href='/next'>Result</a><p>first document</p><div style='height:5000px'></div>"};
                    Response::builder().header("Content-Type","text/html").body(Cow::Borrowed(html)).unwrap()
                });
            }
            let h = host.0 as isize;
            builder = builder.with_navigation_handler(move |u| {
                if !web_url(&u) {
                    return false;
                }
                let title = format!(
                    "海月 · 独立浏览器    {}",
                    u.chars().take(150).collect::<String>()
                );
                put(h as HWND, &title);
                true
            });
        }
        if fixture
            && !lab
            && game == Some(arcade::PATH)
            && !std::env::args().any(|s| s == "--duel-test")
        {
            // This game is human-first. Only in QA, supply a single real first move.
            builder=builder.with_initialization_script("const firstMove=setInterval(()=>{const v=window.__entanglementPath?.versus;if(v?.match&&!v.loading&&v.mode==='shared'&&!v.paused){v.place();if(v.match.turn==='machine'||v.match.winner)clearInterval(firstMove);}},100)");
        }
        let view = builder
            .with_url(location)
            .build(&host)
            .context("启动 WebView2 失败，请检查运行时")?;
        unsafe {
            ShowWindow(host.0, SW_SHOW);
            SetForegroundWindow(host.0);
        }
        view.focus()?;
        Ok(Self {
            game,
            fixture,
            view,
            host,
            status,
            began: Instant::now(),
            _context: context,
        })
    }
    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.host.0) != 0 }
    }
    fn active(&self) -> bool {
        self.visible()
            && unsafe { IsIconic(self.host.0) == 0 }
            && self.status.borrow().latest.as_ref().is_some_and(|(at, p)| {
                at.elapsed() < Duration::from_secs(2) && p.phase == "playing"
            })
    }
}

#[derive(Default)]
struct Series {
    done: u8,
    misses: u8,
}
impl Series {
    fn advance(&mut self, accepted: bool) -> bool {
        self.done += 1;
        self.misses = if accepted { 0 } else { self.misses + 1 };
        self.done < 3 && self.misses < 2
    }
}

#[derive(Default)]
pub struct Tools {
    pub quiet_tactics: bool,
    series: Option<Series>,
    rust: Option<batch::Batch>,
    game: Option<Frame>,
    lab: Option<(Frame, Job)>,
    designer: Option<crate::planner::Designer>,
    proposed: Vec<String>,
    example: bool,
    qa_dir: Option<std::path::PathBuf>,
    browser: Option<Frame>,
    reading: Option<(Receiver<String>, Instant, bool)>,
    links: Vec<String>,
    test_step: u8,
    qa_resume: Option<Instant>,
    play_owner: Option<String>,
    inspected: bool,
    qa_score: u32,
    pub verify_prior: Option<String>,
}
impl Tools {
    pub fn training(&self) -> bool {
        self.rust.is_some() || self.lab.is_some() || self.designer.is_some()
    }
    pub fn issue_order(&self, order: crate::tactics::Order) -> Result<String> {
        let Some(f) = &self.game else {
            return Ok("先开启坦克、前线交锋或墨白双生陪玩。".into());
        };
        let Some(game) = f.game.filter(|g| order.allowed(g.id)) else {
            return Ok("当前游戏不支持这个配合指令。".into());
        };
        let status = f.status.borrow();
        let Some((_, r)) = &status.latest else {
            return Ok("游戏还在加载，请稍后再试。".into());
        };
        if r.phase == "manual" || r.rhythm.as_ref().is_some_and(|v| v.locked) || r.coop.is_none() {
            return Ok("当前由你接管或已锁定战术。请先交回控制权，锁定局需新开动态陪玩。".into());
        }
        if !matches!(r.phase.as_str(), "playing" | "waiting" | "paused") {
            return Ok("这局已经结束，请重新开局。".into());
        }
        let paused = r.phase == "paused";
        drop(status);
        // Only a serialized enum can cross this boundary. Never insert chat text.
        let code = serde_json::to_string(&order)?;
        f.view.evaluate_script(&format!(
            "window.dispatchEvent(new CustomEvent('pet-order',{{detail:{code}}}))"
        ))?;
        let hint = if paused {
            "回到游戏并继续后生效。"
        } else {
            "快捷输入「自动配合」可取消。"
        };
        Ok(format!("已向{}发送「{}」。{hint}", game.name, order.name()))
    }
    pub fn battle_scene(&self) -> Option<String> {
        let game = self.game.as_ref()?;
        let state = game.status.borrow();
        let (at, report) = state.latest.as_ref()?;
        if at.elapsed().as_secs() >= 30 {
            return None;
        }
        let mut text = match &report.scene {
            Some(s) => crate::battle::describe(s),
            None if report.game == "fps-v1" && report.coop.is_some() => "**前线交锋**".to_string(),
            None if report.impact.is_some() => "**坦克大战**".to_string(),
            None => return None,
        };
        if let Some(impact) = &report.impact {
            text.push_str("\n\n");
            text.push_str(&impact.summary());
        }
        if let Some(c) = &report.coop {
            text.push_str("\n\n");
            text.push_str(&c.summary(&report.game));
        }
        if let Some(r) = &report.rhythm {
            text.push_str("\n\n");
            text.push_str(&r.describe(&report.style, &report.game));
            if let Some(p) = &r.profile
                && let Some(g) = game.game
                && !r.locked
                && p.n >= 6
            {
                text.push_str(&p.summary(g));
            }
        }
        Some(text)
    }
    pub fn observation(&self) -> Option<crate::rhythm::Rhythm> {
        let f = self.game.as_ref()?;
        let st = f.status.borrow();
        let (_, r) = st.latest.as_ref()?;
        if r.phase == "manual" {
            return None;
        }
        r.rhythm.clone()
    }
    pub fn motion(&self) -> Option<(HWND, crate::gesture::Motion)> {
        let f = self.game.as_ref()?;
        let h = f.host.0;
        if !f.visible() || unsafe { IsIconic(h) != 0 || (!f.fixture && GetForegroundWindow() != h) }
        {
            return None;
        }
        let status = f.status.borrow();
        let (at, r) = status.latest.as_ref()?;
        if at.elapsed() > Duration::from_millis(800)
            || matches!(r.phase.as_str(), "manual" | "paused")
        {
            return None;
        }
        Some((h, r.motion?))
    }
    pub fn callout(&self) -> Option<String> {
        let f = self.game.as_ref()?;
        if self.quiet_tactics
            || !f.visible()
            || unsafe { IsIconic(f.host.0) != 0 }
            || (!f.fixture && unsafe { GetForegroundWindow() != f.host.0 })
        {
            return None;
        }
        let status = f.status.borrow();
        if let Some((at, text)) = &status.recap {
            return (at.elapsed() < Duration::from_secs(4)).then(|| text.clone());
        }
        if status.latest.as_ref()?.0.elapsed() > Duration::from_millis(800) {
            return None;
        }
        if let Some((when, text)) = &status.ack
            && when.elapsed() < Duration::from_secs(3)
        {
            return Some(text.clone());
        }
        status.calls.note(Instant::now())
    }
    pub fn lesson(&self) -> Option<String> {
        let f = self.game.as_ref()?;
        if f.game != Some(arcade::SUDOKU) || self.motion().is_none() {
            return None;
        }
        let s = f.status.borrow();
        (!s.lesson.is_empty()).then(|| s.lesson.clone())
    }
    pub fn foreground(&self) -> bool {
        self.game.as_ref().is_some_and(|f| unsafe {
            GetForegroundWindow() == f.host.0 && IsIconic(f.host.0) == 0
        })
    }
    pub fn phase(&self) -> String {
        let Some(f) = &self.game else {
            return "closed".into();
        };
        let st = f.status.borrow();
        st.latest
            .as_ref()
            .map_or_else(|| "loading".into(), |(_, r)| r.phase.clone())
    }
    pub fn playing(&self) -> bool {
        self.game.as_ref().is_some_and(Frame::active)
    }
    pub fn take_result(&mut self) -> Option<Winner> {
        self.game.as_ref()?.status.borrow_mut().result.take()
    }
    pub fn duel_ended(&self) -> bool {
        self.game.as_ref().is_some_and(|f| {
            let s = f.status.borrow();
            !s.duel_live
                && s.latest
                    .as_ref()
                    .is_some_and(|(_, r)| matches!(r.phase.as_str(), "victory" | "gameover"))
        })
    }
    pub fn has_game(&self) -> bool {
        self.game.is_some()
    }
    fn policy_root(&self) -> Result<std::path::PathBuf> {
        if let Some(dir) = &self.qa_dir {
            return Ok(dir.clone());
        }
        Ok(crate::pipe::home()?.join("ArcadePolicies"))
    }
    fn store(&self) -> Result<Store> {
        if let Some(root) = &self.qa_dir {
            return Store::open(root);
        }
        Store::open(&crate::pipe::home()?.join("ArcadePolicies"))
    }
    fn train(&mut self, game: Game) -> Result<String> {
        ensure!(!self.training(), "已有一个训练任务。");
        let job = self.store()?.job(game)?;
        self.open_lab(job, vec![])
    }
    fn open_lab(&mut self, mut job: Job, mut codes: Vec<String>) -> Result<String> {
        let game = job.game;
        ensure!(
            !rustlab::id(&job.previous),
            "当前使用 Rust，请输入「Rust开发算法 {}」继续优化，或先回滚。",
            game.name
        );
        if game.evolves() && !codes.is_empty() && job.previous.is_empty() {
            let base = match game {
                arcade::SUDOKU => "P2La",
                arcade::GEMS => "P2Ga",
                _ if game.mine() => "W1D0000",
                _ => "P2Ga4Mc3MSbSdS",
            };
            codes.retain(|s| s != base);
            ensure!(
                codes.len() >= 2,
                "除内置基线外需至少两个候选程序，保留当前策略。"
            );
        }
        let mut uri = job.url();
        if codes.is_empty()
            && let Some(donor) = crate::transfer::select(&self.store()?, &job)?
        {
            uri.push_str("&transfer=");
            uri.push_str(&donor.adapted);
            job.donor = Some(donor);
        }
        for code in &codes {
            ensure!(
                game.accepts(code)
                    && (game.plans()
                        || (code.starts_with('0')
                            && !code[1..3].contains('0')
                            && code[3..5] != code[5..7])),
                "不支持的程序"
            );
            uri.push_str("&candidate=");
            uri.push_str(code);
        }
        let frame = Frame::open(&uri, Some(game), self.qa_dir.is_some())?;
        self.example = false;
        self.proposed = codes;
        self.lab = Some((frame, job));
        Ok(format!(
            "正在为 {} 开发策略… 输入「取消训练」可停止。",
            game.name
        ))
    }
    pub fn save_play(&self, db: &crate::memory::Memory) -> Result<()> {
        if self.play_owner.as_deref() != Some(db.scope.as_str()) {
            return Ok(());
        }
        if let Some(f) = &self.game
            && let Some(game) = f.game
            && let Some((_, r)) = &f.status.borrow().latest
            && let Some(signal) = &r.rhythm
            && r.phase != "manual"
        {
            db.remember_play(game, signal)?;
        }
        Ok(())
    }
    pub fn stop_learning(&mut self) {
        self.play_owner = None;
    }
    pub fn play(
        &mut self,
        db: Option<&crate::memory::Memory>,
        g: Game,
        spec: &str,
        explicit: bool,
    ) -> Result<String> {
        if !crate::rhythm::supported(g)
            || !matches!(spec, "guard" | "press" | "race-guard" | "race-press")
        {
            return self.run(Command::Game(g, spec.into()));
        }
        let fresh = !self.has_game();
        let selected = if explicit {
            format!("locked-{spec}")
        } else if let Some(m) = db {
            let _ = m.refresh_battle();
            let style = m.opening(g).unwrap_or("guard");
            if spec.starts_with("race-") {
                format!("race-{style}")
            } else {
                style.into()
            }
        } else {
            spec.into()
        };
        let prior = if fresh
            && !explicit
            && let Some(m) = db
        {
            m.team_wire(g)?
        } else {
            None
        };
        self.start_profile(g, &selected, false, prior.as_deref())?;
        let mut msg = Self::controls(g);
        if prior.is_some() {
            msg.push_str("已载入历史配合习惯。");
        }
        if fresh {
            self.play_owner = db
                .filter(|m| m.learns_play().unwrap_or(false))
                .map(|m| m.scope.clone());
            msg.push_str(if explicit {
                "本局已锁定指定战术。"
            } else {
                "根据本局操作调整战术，手动换战术后锁定。"
            });
        }
        Ok(msg)
    }
    pub fn start(&mut self, game: Game, spec: &str, fixture: bool) -> Result<()> {
        if fixture && std::env::args().any(|a| a == "--squad-test") {
            let db = team_fixture()?;
            db.play_command("开启陪玩学习")?;
            let wire = db.team_wire(game)?;
            self.start_profile(game, db.opening(game)?, true, wire.as_deref())?;
            self.play_owner = Some(db.scope.clone());
            return Ok(());
        }
        if fixture
            && game == TANK
            && std::env::args().any(|s| s == "--team-test" || s == "--tactics-test")
        {
            let db = team_fixture()?;
            db.play_command("开启陪玩学习")?;
            let wire = db.team_wire(TANK)?;
            let opening = if std::env::args().any(|s| s == "--short-drill") {
                "1 3 1985 防守"
            } else {
                db.opening(TANK)?
            };
            self.start_profile(game, opening, true, wire.as_deref())?;
            self.play_owner = Some(db.scope.clone());
            return Ok(());
        }
        self.start_profile(game, spec, fixture, None)
    }
    pub fn start_profile(
        &mut self,
        game: Game,
        spec: &str,
        fixture: bool,
        prior: Option<&str>,
    ) -> Result<()> {
        if !fixture && self.game.as_ref().is_some_and(|f| f.game == Some(game)) {
            self.resume()?;
            return Ok(());
        }
        if fixture && self.qa_dir.is_none() && std::env::args().any(|a| a == "--resume-test") {
            let dir = std::env::temp_dir().join(format!(
                "pet-resume-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
            std::fs::create_dir(&dir)?;
            self.qa_dir = Some(dir);
        }
        let locked = spec.strip_prefix("locked-");
        let spec = locked.unwrap_or(spec);
        let mut uri = game_url(game, spec)?;
        if let Some(numbers) = prior {
            ensure!(
                numbers.len() < 360
                    && numbers
                        .bytes()
                        .all(|c| c.is_ascii_digit() || c == b',' || c == b'-'),
                "无效的陪玩档案"
            );
            uri.push_str("&team=");
            uri.push_str(numbers);
        }
        if fixture && game == arcade::SUDOKU && std::env::args().any(|s| s == "--solve") {
            uri.push_str("&lessonQA=1");
        }
        if locked.is_some() && crate::rhythm::supported(game) {
            uri.push_str("&locked=1");
        }
        // Let ordinary tables draw a new wall, keeping native fixtures reproducible.
        if !fixture && game == arcade::MCR {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .subsec_nanos();
            uri.push_str(&format!("&seed={seed}"));
        }
        if game == arcade::PATH && spec == "guard" && std::env::args().any(|s| s == "--race") {
            uri.push_str("&mode=race");
        }
        if fixture
            && matches!(
                game,
                arcade::POOL | arcade::POOL3 | arcade::PATH | arcade::SPIDER
            )
        {
            uri.push_str("&verify=1");
        }
        if fixture && game == arcade::SPIDER && std::env::args().any(|s| s == "--spider-round") {
            uri.push_str("&fast=3");
        }
        if fixture && game == arcade::INK {
            uri.push_str("&verify=1&verifyDate=2026-12-26");
        }
        if (!fixture || self.qa_dir.is_some())
            && let Ok(code) = self.store().and_then(|db| db.code(game))
            && !code.is_empty()
        {
            uri.push_str("&policy=");
            uri.push_str(&code);
        }
        ensure!(!self.has_game(), "已有对局。请先停止陪玩。");
        let root = if !fixture || self.qa_dir.is_some() {
            Some(self.policy_root()?)
        } else {
            None
        };
        self.game = Some(Frame::launch(&uri, Some(game), fixture, root.as_deref())?);
        self.play_owner = None;
        Ok(())
    }
    pub fn resume(&mut self) -> Result<()> {
        if let Some(frame) = &self.game {
            return frame.control(false);
        }
        let game = crate::checkpoint::Checkpoints::open(&self.policy_root()?)?
            .latest()?
            .context("没有可继续的对局。")?;
        self.start(game, "guard", self.qa_dir.is_some())
    }
    pub fn takeover(&self) -> Result<String> {
        let f = self.game.as_ref().context("请先开启陪玩。")?;
        if f.status
            .borrow()
            .latest
            .as_ref()
            .is_some_and(|(_, r)| r.phase == "manual")
        {
            return Ok("已由你接管。".into());
        }
        f.view.evaluate_script("for(const type of ['keydown','keyup'])(document.querySelector('canvas')||window).dispatchEvent(new KeyboardEvent(type,{code:'F2',key:'F2',bubbles:true,cancelable:true}))")?;
        Ok("已向游戏发送 F2 接管请求。".into())
    }
    pub fn pause(&self) -> Result<()> {
        self.game.as_ref().context("目前没有对局。")?.control(true)
    }
    pub fn stop(&mut self) {
        self.play_owner = None;
        self.game = None;
    }
    pub fn resolve(&self, cmd: Command) -> Result<Command> {
        if let Command::Follow(i) = cmd {
            let url = self
                .links
                .get(i.wrapping_sub(1))
                .context("请先输入「网页链接」，再选择列表中的编号。")?;
            return Ok(Command::Web(url.clone()));
        }
        Ok(cmd)
    }
    pub fn closing_game(&self) -> bool {
        self.game.as_ref().is_some_and(|f| !f.visible())
    }
    fn controls(game: Game) -> String {
        format!(
            "我来陪你玩！你用{}。{}",
            game.controls,
            if game == arcade::FPS {
                "F3 换战术，F2 交还 AI，Esc 暂停，Enter 继续。"
            } else if game.mine() {
                "P 暂停，输入「继续游戏」可恢复。"
            } else {
                "G 换策略，F2 交接，P 暂停。"
            }
        )
    }
    pub fn run(&mut self, cmd: Command) -> Result<String> {
        use Command::*;
        match cmd {
            Help => return Ok(HELP.into()),
            List => {
                return Ok(arcade::CATALOG
                    .iter()
                    .map(|g| format!("- 陪我玩{} · {}", g.name, g.controls))
                    .collect::<Vec<_>>()
                    .join("\n"));
            }
            RustSample => {
                ensure!(!self.training(), "已有一个训练任务。");
                self.rust = Some(batch::Batch::start(
                    self.policy_root()?,
                    arcade::MERGE,
                    self.qa_dir.is_some(),
                    batch::Origin::Sample,
                )?);
                return Ok("正在离线编译并复测 Codex 编写的 2048 算法。".into());
            }
            Rust(g) => {
                ensure!(!self.training(), "已有一个训练任务。");
                self.rust = Some(batch::Batch::start(
                    self.policy_root()?,
                    g,
                    self.qa_dir.is_some(),
                    batch::Origin::Codex,
                )?);
                return Ok(format!(
                    "{} · 第 1/3 轮，正在编写 Rust 算法。可输入「取消训练」。",
                    g.name
                ));
            }
            Train(g) => return self.train(g),
            History(g) => return self.store()?.history(g),
            Improve(g) => {
                let info = self.train(g)?;
                self.series = Some(Series::default());
                return Ok(format!("第 1/3 批 · {info}"));
            }
            Reproduce(g) => {
                ensure!(!self.training(), "已有一个训练任务。");
                let job = self.store()?.job(g)?;
                let fixtures: serde_json::Value =
                    serde_json::from_str(include_str!("../brain/design-fixture.json"))?;
                let key = if g.plans() { g.id } else { "tactics" };
                let codes = crate::planner::parse(&fixtures[key].to_string(), &job.previous)?;
                let message = self.open_lab(job, codes)?;
                self.example = true;
                return Ok(message);
            }
            Design(g) => {
                ensure!(!self.training(), "已有一个训练任务。");
                let job = self.store()?.job(g)?;
                ensure!(
                    !rustlab::id(&job.previous),
                    "当前使用 Rust，请输入「Rust开发算法 {}」继续优化，或先回滚。",
                    g.name
                );
                self.designer = Some(crate::planner::Designer::start(job)?);
                return Ok(format!(
                    "正在根据 {} 规则设计算法，随后在本机测试。输入「取消训练」可停止。",
                    g.name
                ));
            }
            Status(g) => return self.store()?.status(g),
            Undo(g) => {
                ensure!(!self.training(), "请先取消训练。");
                return self.store()?.rollback(g);
            }
            Unknown => return Ok("请指定游戏名，例如「开发算法 坦克」或「查看算法 Pong」。".into()),
            Cancel => {
                ensure!(
                    self.rust.take().is_some()
                        || self.lab.take().is_some()
                        || self.designer.take().is_some(),
                    "没有训练任务。"
                );
                self.proposed.clear();
                self.series = None;
                return Ok("已取消本次及后续训练，保留已生效的策略。".into());
            }
            Game(game, spec) => {
                self.start(game, &spec, false)?;
                return Ok(Self::controls(game));
            }
            Pause => {
                self.pause()?;
                return Ok("已暂停，输入「继续游戏」可恢复。".into());
            }
            Resume => {
                self.resume()?;
                return Ok("继续这一局！".into());
            }
            Stop => {
                self.stop();
                return Ok("已结束陪玩。".into());
            }
            Draft(s) => {
                crate::links::draft(&format!(
                    "在 HaiyueStudio/Games 开发游戏。需求：{s}\n遵守 AGENTS.md。沿用 manifest 和 Engine，分离确定性规则与渲染，支持可选 2P 控制与人工接管，复用 shared/companion/Adapter.ts 的 Companion 和决策树接口，参考 tank-battle 与 pong，补齐 shared/companion/lab.mjs 模拟验收并注册 Pet/src/arcade.rs，补齐测试。"
                ))?;
                return Ok("已预填开发草稿，请到 Codex 核对项目和需求后发送。".into());
            }
            Web(url) => {
                ensure!(web_url(&url), "仅支持没有内嵌账号密码的 HTTPS 地址。");
                self.reading = None;
                self.links.clear();
                if let Some(f) = &self.browser {
                    f.view.load_url(&url)?;
                    unsafe {
                        ShowWindow(f.host.0, SW_RESTORE);
                        SetForegroundWindow(f.host.0);
                    }
                } else {
                    self.browser = Some(Frame::open(&url, None, false)?);
                }
                return Ok(
                    "正在打开网页。可以输入「读取网页」「网页链接」「下翻」或「后退」。".into(),
                );
            }
            Close => {
                self.browser = None;
                self.links.clear();
                self.reading = None;
                return Ok("已关闭独立浏览器。".into());
            }
            _ => {}
        }
        let f = self
            .browser
            .as_ref()
            .context("请先输入「搜索 关键词」或「打开 https://…」。")?;
        self.reading = None;
        self.links.clear();
        match cmd {
            Up => f
                .view
                .evaluate_script("window.scrollBy(0,-innerHeight*.8)")?,
            Down => f
                .view
                .evaluate_script("window.scrollBy(0,innerHeight*.8)")?,
            Back => f.view.go_back()?,
            Forward => f.view.go_forward()?,
            Refresh => f.view.reload()?,
            Read | Links => {
                let (tx, rx) = channel();
                let links = cmd == Links;
                let js = if links {
                    r#"Array.from(document.querySelectorAll(document.querySelector('#b_results h2 a')?'#b_results h2 a':'a[href]')).filter(a=>a.offsetWidth&&a.innerText.trim()&&a.href.startsWith('https://')).slice(0,8).map(a=>[a.innerText.trim().slice(0,72),a.href.slice(0,4097)])"#
                } else {
                    "(document.body?.innerText||'').trim().slice(0,1600)"
                };
                f.view.evaluate_script_with_callback(js, move |s| {
                    let _ = tx.send(s);
                })?;
                self.reading = Some((rx, Instant::now(), links));
                return Ok("正在读取当前网页…".into());
            }
            _ => bail!("未知网页操作"),
        }
        Ok("已向独立浏览器发送操作。".into())
    }
    fn collect_lab(&mut self) -> Result<Option<String>> {
        if let Some(mut batch) = self.rust.take() {
            let update = batch.poll()?;
            if !batch.finished {
                self.rust = Some(batch);
            }
            return Ok(update);
        }
        if let Some(designer) = self.designer.as_ref() {
            let result = designer.poll();
            if matches!(result, Ok(None)) {
                return Ok(None);
            }
            let design = self.designer.take().context("缺少设计任务")?;
            return self
                .open_lab(design.job.clone(), result?.context("缺少评分程序")?)
                .map(Some);
        }
        let Some((f, _)) = &self.lab else {
            return Ok(None);
        };
        let failed = f.status.borrow().error || f.began.elapsed() > Duration::from_secs(60);
        let closed = !f.visible();
        if !failed && !closed && f.status.borrow().trial.is_none() {
            return Ok(None);
        }
        let (f, job) = self.lab.take().unwrap();
        let series = self.series.take();
        ensure!(!failed, "训练失败或超时，保留原策略。");
        ensure!(!closed, "训练已取消，保留原策略。");
        let trial = f.status.borrow_mut().trial.take().context("没有训练结果")?;
        if self.qa_dir.is_some() {
            println!("QA {trial:?}")
        }
        let proposed = std::mem::take(&mut self.proposed);
        if job.game.evolves() {
            ensure!(
                trial
                    .evolution
                    .as_ref()
                    .is_some_and(|e| e.seeds == proposed),
                "首轮种子与提交程序不一致。"
            );
        } else if !job.game.plans() {
            ensure!(trial.tactics == proposed, "战术种子与提交程序不一致");
        } else if !proposed.is_empty() {
            ensure!(
                proposed.contains(&trial.code) && proposed.len() == trial.candidates as usize,
                "AI 候选与验收结果不一致。"
            );
        } else if job.game.plans() {
            ensure!(trial.candidates == 12, "本地候选数不符。");
        }
        let mut text = self.store()?.finish(&job, &trial)?;
        {
            let source = if proposed.is_empty() {
                "本地生成"
            } else if self.example {
                "随包 AI 样例"
            } else if job.game.evolves() {
                "Codex 提案与本机迭代"
            } else {
                "Codex 设计"
            };
            text.push_str(&format!(
                "\n\n{source} · 最佳候选 `{}`{}",
                trial.code,
                arcade::describe(job.game, &trial.code)
            ));
        }
        if let Some(mut batch) = series {
            let active = self.store()?.code(job.game)?;
            let again = batch.advance(active == trial.code);
            if again {
                let next = self.store()?.job(job.game)?;
                ensure!(
                    next.round == job.round + 1 && next.previous == active,
                    "策略版本已变化，停止连续优化。"
                );
                self.open_lab(next, vec![])?;
                text.push_str(&format!(
                    "\n\n已开始第 {}/3 批，输入「取消训练」可停止。",
                    batch.done + 1
                ));
                self.series = Some(batch);
            } else {
                let reason = if batch.misses == 2 {
                    "连续两批未提升"
                } else {
                    "已完成三批"
                };
                text.push_str(&format!(
                    "\n\n{reason}，持续优化结束。可输入「训练记录 {}」查看。",
                    job.game.name
                ));
            }
        }
        Ok(Some(text))
    }
    pub fn poll(&mut self) -> Option<String> {
        if let Some(message) = self.collect_lab().unwrap_or_else(|e| Some(e.to_string())) {
            return Some(message);
        }
        if self.browser.as_ref().is_some_and(|f| !f.visible()) {
            self.browser = None;
            self.reading = None;
            self.links.clear();
        }
        if self.game.as_ref().is_some_and(|f| !f.visible()) {
            self.stop();
            return Some("已结束陪玩。".into());
        }
        if self.game.as_ref().is_some_and(|f| {
            let s = f.status.borrow();
            s.error || (s.latest.is_none() && f.began.elapsed() > Duration::from_secs(45))
        }) {
            self.stop();
            return Some("游戏启动失败，请检查 WebGPU 和 WebView2 运行时。".into());
        }
        if let Some(f) = &self.game
            && f.game == Some(arcade::SUDOKU)
        {
            let answer = f
                .status
                .borrow()
                .study
                .as_ref()
                .and_then(crate::sudoku::Study::poll);
            if let Some(script) = answer {
                f.status.borrow_mut().study = None;
                let _ = f.view.evaluate_script(&script);
            }
        }
        let (rx, start, links) = self.reading.as_ref()?;
        let Ok(s) = rx.try_recv() else {
            if start.elapsed() < Duration::from_secs(8) {
                return None;
            }
            self.reading = None;
            return Some("读取超时，请等待页面加载后重试。".into());
        };
        let links = *links;
        self.reading = None;
        let mut result = String::new();
        if links {
            for (label, url) in serde_json::from_str::<Vec<(String, String)>>(&s)
                .unwrap_or_default()
                .into_iter()
                .take(8)
            {
                if web_url(&url) {
                    self.links.push(url);
                    result.push_str(&format!(
                        "{}. {}\n",
                        self.links.len(),
                        label.replace(['\r', '\n'], " ")
                    ));
                }
            }
        } else if let Ok(t) = serde_json::from_str::<String>(&s) {
            result = t;
        }
        if result.is_empty() {
            return Some("暂时没有可读内容，请等待加载后重试。".into());
        }
        Some(format!(
            "**网页摘录 · 仅本地显示**\n\n~~~\n{}\n~~~",
            result.replace('~', "～")
        ))
    }

    pub fn seed_duel(&self, winner: Winner) -> Result<bool> {
        let f = self.game.as_ref().context("no duel")?;
        let status = f.status.borrow();
        ensure!(!status.error, "duel boot failed");
        let Some((_, r)) = &status.latest else {
            return Ok(false);
        };
        ensure!(
            arcade::CATALOG
                .iter()
                .any(|g| g.id == r.game && g.control == arcade::Control::Duel)
        );
        if r.game == "path-v1" && r.phase == "paused" {
            return Ok(false);
        }
        let script = include_str!("../tools/duel-fixture.js").replace(
            "PET_WINS",
            if winner == Winner::Pet {
                "true"
            } else {
                "false"
            },
        );
        f.view.evaluate_script(&script)?;
        Ok(true)
    }
    pub fn spider_round(&mut self) -> Result<bool> {
        let game = self.game.as_ref().context("missing spider")?;
        let state = game.status.borrow();
        ensure!(
            !state.error && game.began.elapsed().as_secs() < 170,
            "spider round timed out {:?}",
            state.latest
        );
        let Some((_, r)) = &state.latest else {
            return Ok(false);
        };
        if self.test_step == 0 && r.phase == "victory" {
            ensure!(r.x == 107 && r.score == 8, "unexpected victory");
            self.test_step = 1;
            game.view
                .evaluate_script(include_str!("../tools/spider-fixture.js"))?;
        }
        Ok(self.test_step == 1 && r.phase == "gameover" && r.y == 4)
    }
    pub fn test_step(&mut self, frames: u32) -> Result<bool> {
        let f = self.game.as_ref().context("no game")?;
        if !self.inspected
            && f.status.borrow().latest.is_none()
            && f.began.elapsed().as_secs_f32() > 3.5
        {
            self.inspected = true;
            f.view.evaluate_script_with_callback("[location.href,typeof window.ipc,document.readyState,document.body?.dataset.renderStatus,document.body?.innerText?.slice(0,200),window.testLog?.slice(0,4)]",|s|println!("QA {s}"))?;
        }
        let status = f.status.borrow();
        ensure!(
            !status.error
                && f.began.elapsed()
                    < Duration::from_secs(
                        if f.game == Some(arcade::SUDOKU)
                            || std::env::args()
                                .any(|a| a == "--tactics-test" || a == "--squad-test")
                        {
                            200
                        } else {
                            35
                        }
                    ),
            "game test timeout step {} {:?}",
            self.test_step,
            status.latest
        );
        let Some((_, r)) = &status.latest else {
            return Ok(false);
        };
        // Foreground changes can pause these WebViews. Never resume an actual
        // user's game or the fixture's intentional pause at step four.
        if f.fixture
            && (matches!(
                r.game.as_str(),
                "tank-v1"
                    | "pong-v1"
                    | "fps-v1"
                    | "ink-v1"
                    | "pool-v1"
                    | "pool3-v1"
                    | "mcr-v1"
                    | "merge-v1"
                    | "crate-v1"
                    | "blocks-v1"
            ) || (r.game == "path-v1" && r.scene.is_some()))
            && (self.test_step < 4
                || std::env::args().any(|s| s == "--tactics-test" || s == "--squad-test"))
            && r.phase == "paused"
        {
            if self
                .qa_resume
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
            {
                self.qa_resume = Some(Instant::now());
                let code = if r.game == "fps-v1" { "Enter" } else { "KeyP" };
                f.view.evaluate_script(&format!("document.dispatchEvent(new KeyboardEvent('keydown',{{code:'{code}',key:'p',bubbles:true}}))"))?;
            }
            return Ok(false);
        }
        if f.fixture && std::env::args().any(|a| a == "--squad-test") {
            use crate::tactics::Order;
            let g = f.game.context("missing game")?;
            let c = r.coop.as_ref().context("no team channel")?;
            let signal = r.rhythm.as_ref().context("no profile")?;
            let profile = signal.profile.as_ref().context("no values")?;
            if std::env::args().any(|a| a == "--restore") {
                if std::env::args().any(|a| a == "--h2-actor") {
                    let prior = self.verify_prior.as_deref().context("no prior from host")?;
                    ensure!(
                        profile.n >= 6 && profile.wire() == prior,
                        "profile was not restored intact"
                    );
                    println!("PASS restored {} n={} from host lease", g.id, profile.n);
                    return Ok(true);
                }
                let prior = team_fixture()?.team_profile(g)?.context("missing prior")?;
                ensure!(
                    profile.values == prior.values && profile.n >= 6,
                    "profile restore"
                );
                println!("PASS restored {} {:?}", g.id, profile.values);
                return Ok(true);
            }
            if r.phase == "paused" {
                return Ok(false);
            }
            let words = if g == arcade::INK {
                ["白笔等我", "同步落笔", "白笔快点", "自动配合"]
            } else if g == TANK {
                ["帮我守家", "跟着我", "一起进攻", "自动配合"]
            } else {
                ["掩护我", "跟着我", "一起进攻", "自动配合"]
            };
            if self.test_step > 0 && self.test_step <= 4 {
                let prior = Order::parse(words[self.test_step as usize - 1]).unwrap();
                if c.order != prior || (prior != Order::Auto && c.action != prior) {
                    return Ok(false);
                }
                let since = self.qa_resume.get_or_insert_with(Instant::now);
                if since.elapsed() < Duration::from_millis(450) {
                    return Ok(false);
                }
                if prior == Order::Wait {
                    ensure!(
                        u32::from(r.x) == self.qa_score,
                        "white pen moved while waiting"
                    )
                }
                println!("ack {} {} {:?}", g.id, c.revision, c.action);
            }
            if self.test_step < 4 {
                let order = Order::parse(words[self.test_step as usize]).unwrap();
                self.qa_score = u32::from(r.x);
                self.qa_resume = None;
                println!("{}", self.issue_order(order)?);
                self.test_step += 1;
                return Ok(false);
            }
            self.test_step = 5;
            if g == arcade::INK {
                if self
                    .qa_resume
                    .is_none_or(|t| t.elapsed() > Duration::from_millis(280))
                {
                    f.view.evaluate_script("document.getElementById('board').dispatchEvent(new KeyboardEvent('keydown',{code:'KeyH',key:'h',bubbles:true}))")?;
                    self.qa_resume = Some(Instant::now());
                }
            } else {
                f.view.evaluate_script("document.dispatchEvent(new KeyboardEvent('keydown',{code:'KeyW',key:'w',bubbles:true}))")?;
            }
            if signal.count >= 6
                && c.windows > 0
                && profile.values.as_chunks::<4>().0.iter().any(|a| a[0] > 0)
            {
                if !std::env::args().any(|a| a == "--h2-actor") {
                    let db = team_fixture()?;
                    self.save_play(&db)?;
                    ensure!(
                        db.team_profile(g)?.as_ref() == Some(profile),
                        "persistence mismatch"
                    );
                }
                println!(
                    "PASS learned {} n={} tick={} {:?} {}",
                    g.id,
                    signal.count,
                    r.tick,
                    profile.values,
                    c.summary(g.id)
                );
                return Ok(true);
            }
            return Ok(false);
        }
        if f.fixture && f.game == Some(TANK) && std::env::args().any(|s| s == "--tactics-test") {
            if matches!(r.phase.as_str(), "cleared" | "gameover" | "victory") {
                let (at, note) = status.recap.as_ref().context("missing terminal recap")?;
                if at.elapsed() < Duration::from_millis(300) {
                    return Ok(false);
                }
                println!("recap {note}");
                let impact = r.impact.as_ref().context("missing final report")?;
                let profile = r
                    .rhythm
                    .as_ref()
                    .and_then(|v| v.profile.as_ref())
                    .context("missing final profile")?;
                ensure!(
                    impact.count() > 0 && profile.results.iter().any(|v| *v > 0),
                    "no tactics learned"
                );
                let db = team_fixture()?;
                self.save_play(&db)?;
                ensure!(
                    db.team_profile(TANK)?.as_ref() == Some(profile),
                    "reward persistence"
                );
                println!(
                    "PASS stage {} ticks {} rewards {:?} {}",
                    r.phase,
                    r.tick,
                    profile.results,
                    impact.summary()
                );
                return Ok(true);
            }
            let step = ((r.tick / 48) % 8) as u8;
            if self.test_step != step + 1 {
                let key = [
                    "KeyW", "KeyW", "KeyA", "KeyW", "KeyD", "KeyW", "KeyW", "KeyD",
                ][step as usize];
                f.view.evaluate_script(&format!("for (const code of ['KeyA','KeyW','KeyD','KeyJ'])document.dispatchEvent(new KeyboardEvent(code==='{key}'||(code==='KeyJ'&&'{key}'==='KeyW')?'keydown':'keyup',{{code,bubbles:true}}))"))?;
                self.test_step = step + 1;
            }
            return Ok(false);
        }
        if f.fixture && f.game == Some(TANK) && std::env::args().any(|s| s == "--team-test") {
            if r.phase != "playing" {
                return Ok(false);
            }
            let rhythm = r.rhythm.as_ref().context("no signal")?;
            let model = rhythm.profile.as_ref().context("no team model")?;
            let change = std::env::args().any(|a| a == "--change");
            if self.test_step == 0 {
                let db = team_fixture()?;
                if let Some(p) = db.team_profile(TANK)? {
                    ensure!(
                        model == &p && r.style == db.opening(TANK)?,
                        "wrong carried profile"
                    );
                    println!(
                        "restored {} samples, opening {}, {}",
                        model.n,
                        r.style,
                        p.summary(TANK)
                    );
                } else {
                    ensure!(!change && model.n == 0)
                }
                self.test_step = 1;
            }
            // A focus pause abandons the current replay window. Keep driving
            // until one uninterrupted comparison actually reaches settlement.
            if rhythm.count < 16 || r.impact.as_ref().is_none_or(|v| v.count() == 0) {
                let code = if change {
                    "KeyD"
                } else if rhythm.count % 4 < 2 {
                    "KeyW"
                } else {
                    "KeyJ"
                };
                f.view.evaluate_script(&format!("for(const code of ['KeyW','KeyD','KeyJ'])document.dispatchEvent(new KeyboardEvent(code==='{code}'?'keydown':'keyup',{{code,bubbles:true}}))"))?;
                return Ok(false);
            }
            ensure!(
                !rhythm.locked && r.style == if change { "guard" } else { "press" },
                "did not adapt"
            );
            let impact = r.impact.as_ref().context("missing credit")?;
            ensure!(impact.count() > 0 && model.credit == 1, "no paired outcome");
            println!("paired {}", impact.summary());
            let db = team_fixture()?;
            self.save_play(&db)?;
            self.save_play(&db)?;
            ensure!(
                db.team_profile(TANK)?.as_ref() == Some(model),
                "snapshot mismatch"
            );
            println!(
                "PASS team n={} fast={} slow={} choice={} next={} {}",
                model.n,
                model.fast,
                model.slow,
                r.style,
                db.opening(TANK)?,
                db.play_summary()?.unwrap_or_default()
            );
            return Ok(true);
        }
        if f.fixture && std::env::args().any(|a| a == "--adapt-test") {
            if r.phase != "playing" {
                return Ok(false);
            }
            let rhythm = r.rhythm.as_ref().context("missing play rhythm")?;
            if self.test_step == 0 && r.style == "guard" {
                // Send the ordinary 1P movement key, never inject a policy or profile.
                f.view.evaluate_script("document.dispatchEvent(new KeyboardEvent('keydown',{code:'KeyW',key:'w',bubbles:true}))")?;
                return Ok(false);
            }
            if self.test_step == 0 && r.style == "press" {
                ensure!(rhythm.count >= 6 && !rhythm.locked && rhythm.bias >= 35);
                if r.game == "tank-v1" {
                    ensure!(
                        matches!(
                            r.scene.as_ref().and_then(|s| s.objective.as_ref()),
                            Some(crate::sense::Objective::Support { .. })
                        ),
                        "missing team role"
                    );
                }
                println!("adapted {}", self.battle_scene().context("missing scene")?);
                let code = if r.game == "fps-v1" { "F3" } else { "KeyG" };
                self.test_step = 1;
                f.view.evaluate_script(&format!("document.dispatchEvent(new KeyboardEvent('keyup',{{code:'KeyW',key:'w',bubbles:true}}));window.dispatchEvent(new KeyboardEvent('keydown',{{code:'{code}',bubbles:true}}))"))?;
                return Ok(false);
            }
            if self.test_step == 1 && r.style == "guard" && rhythm.locked {
                println!(
                    "PASS {} adapted and locked after {} samples, frames={frames}",
                    r.game, rhythm.count
                );
                return Ok(true);
            }
            return Ok(false);
        }
        if std::env::args().any(|a| a == "--blast-test") {
            if r.phase == "gameover" {
                ensure!(r.x == 2 && r.score == 1);
                if self.test_step == 0 {
                    self.qa_score = r.tick;
                    self.test_step = 1;
                }
                if r.tick > self.qa_score + 36 {
                    println!("PASS {} real explosion, two taps", r.game);
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        if std::env::args().any(|a| a == "--resume-test") {
            let game = f.game.unwrap();
            match self.test_step {
                0 if r.score > 0 && r.x > 0 => {
                    let Some(data) =
                        crate::checkpoint::Checkpoints::open(self.qa_dir.as_ref().unwrap())?
                            .read(game)?
                    else {
                        return Ok(false);
                    };
                    if game == arcade::GEMS
                        && serde_json::from_str::<serde_json::Value>(&data)?["score"] != r.score
                    {
                        return Ok(false);
                    }
                    self.qa_score = r.score;
                    self.test_step = 1;
                    f.control(true)?;
                }
                1 if r.phase == "paused" => {
                    ensure!(r.score == self.qa_score);
                    drop(status);
                    self.stop();
                    self.test_step = 2;
                    self.resume()?;
                }
                2 => {
                    ensure!(
                        r.x == 0 && r.score == self.qa_score,
                        "checkpoint mismatch {r:?}"
                    );
                    println!("restored score={} before any new move", r.score);
                    self.test_step = 3;
                }
                3 if r.x > 0 => {
                    drop(status);
                    self.stop();
                    let root = self.qa_dir.take().unwrap();
                    for file in ["resume.sqlite3", "strategies.sqlite3"] {
                        std::fs::remove_file(root.join(file))?;
                    }
                    std::fs::remove_dir(root)?;
                    println!("PASS {} pause, close, restore and move", game.id);
                    return Ok(true);
                }
                _ => {}
            }
            return Ok(false);
        }
        if matches!(
            r.game.as_str(),
            "sudoku-v1" | "gems-v1" | "blocks-v1" | "mine-v1" | "globe-v1"
        ) && std::env::args().any(|s| s == "--solve")
        {
            let passed = match r.game.as_str() {
                "sudoku-v1" => {
                    r.phase == "victory"
                        && r.score == 81
                        && r.x >= 36
                        && status.lesson.contains("小天才")
                        && self.qa_resume.get_or_insert_with(Instant::now).elapsed()
                            > Duration::from_millis(850)
                }
                "mine-v1" | "globe-v1" => r.x >= 2 && r.score > 0,
                "gems-v1" => r.x >= 4 && r.score >= 120,
                _ => r.x >= 16 && r.score > 0,
            };
            if passed && frames > 3 {
                if std::env::args().any(|s| s == "--study-test") {
                    ensure!(
                        status.study_requested && status.study_verified,
                        "study did not yield a verified move"
                    );
                    println!("PASS verified research proposal");
                }
                println!(
                    "PASS {} moves={} score={} presented={frames}",
                    r.game, r.x, r.score
                );
                return Ok(true);
            }
            return Ok(false);
        }
        if r.game == "merge-v1" && std::env::args().any(|s| s == "--solve") {
            if r.x >= 16 {
                ensure!(r.score > 0 && frames > 3, "No merges in live game");
                println!(
                    "PASS merge-v1 16 moves with score {}, presented {frames}",
                    r.score
                );
                return Ok(true);
            }
            return Ok(false);
        }
        if r.game == "crate-v1" && std::env::args().any(|s| s == "--solve") {
            if r.phase == "victory" {
                ensure!(
                    r.score == 1 && r.x > 0 && frames > 3,
                    "Incomplete crate solve"
                );
                println!("PASS crate-v1 solved in {} moves, presented {frames}", r.x);
                return Ok(true);
            }
            return Ok(false);
        }
        if self.test_step == 0
            && r.tick >= 45
            && status.moved
            && matches!(
                r.game.as_str(),
                "ink-v1"
                    | "pool-v1"
                    | "pool3-v1"
                    | "mcr-v1"
                    | "path-v1"
                    | "merge-v1"
                    | "blocks-v1"
                    | "crate-v1"
            )
        {
            ensure!(
                r.scene.as_ref().is_some_and(|s| s.objective.is_some()),
                "missing game objective"
            );
            println!(
                "perception {}",
                self.battle_scene().context("scene expired")?
            );
        }
        if r.game == "tank-v1" && self.test_step == 0 && r.tick >= 150 {
            let scene = r.scene.as_ref().context("missing tank scene")?;
            ensure!(
                scene.skill(crate::sense::Ability::Fire).is_some(),
                "missing fire state"
            );
            println!("perception {}", crate::battle::describe(scene));
        }
        let key = match self.test_step {
            0 if status.moved
                && r.tick >= 45
                && frames >= 5
                && matches!(
                    r.game.as_str(),
                    "mcr-v1"
                        | "ink-v1"
                        | "pool-v1"
                        | "pool3-v1"
                        | "fps-v1"
                        | "path-v1"
                        | "merge-v1"
                        | "crate-v1"
                        | "sudoku-v1"
                        | "gems-v1"
                        | "blocks-v1"
                        | "mine-v1"
                        | "globe-v1"
                ) =>
            {
                if r.game == "fps-v1" {
                    "F3"
                } else {
                    "KeyG"
                }
            }
            0 if status.moved && r.tick >= 150 && frames >= 5 => "KeyG",
            1 if r.style == "press" => "F2",
            2 if r.phase == "manual" && !self.playing() => "F2",
            3 if matches!(r.phase.as_str(), "playing" | "waiting") => {
                if r.game == "fps-v1" {
                    "Escape"
                } else {
                    "KeyP"
                }
            }
            4 if r.phase == "paused" && !self.playing() && f.game.is_some_and(Game::saves) => {
                self.test_step = 5;
                f.control(false)?;
                return Ok(false);
            }
            4 | 5
                if (self.test_step == 4 && r.phase == "paused" && !self.playing())
                    || (self.test_step == 5 && r.phase == "playing") =>
            {
                println!(
                    "PASS {} presented={frames} tick={} score={} policy={} 2P moved, strategy, manual, pause",
                    r.game, r.tick, r.score, r.policy
                );
                return Ok(true);
            }
            _ => return Ok(false),
        };
        self.test_step += 1;
        if r.game == "fps-v1" {
            // Follow the real keyboard path through the canvas and document, including release.
            f.view.evaluate_script_with_callback(&format!(
                "(()=>{{const el=document.querySelector('canvas');for(const type of ['keydown','keyup'])el.dispatchEvent(new KeyboardEvent(type,{{code:'{key}',key:'{key}',bubbles:true,cancelable:true}}));return window.frontline.snapshot().phase;}})()"
            ),move |phase|println!("QA input {key} phase {phase}"))?;
        } else {
            f.view.evaluate_script(&format!(
                "window.dispatchEvent(new KeyboardEvent('keydown',{{code:'{key}',key:'{key}'.replace('Key','')}}))"
            ))?;
        }
        Ok(false)
    }
}
pub fn rust_check(game: Game) -> Result<()> {
    let _panel = crate::panel::Panel::new()?;
    let root = std::env::temp_dir().join(format!(
        "Pet-RustQA-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let live = std::env::args().any(|s| s == "--rust-live");
    ensure!(
        !live
            || (game == arcade::MERGE && std::env::var("PET_ALLOW_RUST_QA").as_deref() == Ok("3")),
        "未确认真实请求"
    );
    let mut t = Tools {
        qa_dir: Some(root.clone()),
        ..Default::default()
    };
    if live {
        t.run(Command::Rust(game))?;
    } else {
        if std::env::args().any(|s| s == "--rust-sample") {
            ensure!(game == arcade::MERGE);
            t.run(Command::RustSample)?;
        } else {
            t.rust = Some(batch::Batch::start(
                root.clone(),
                game,
                true,
                batch::Origin::Fixture,
            )?);
        }
    }
    println!("QA {} profile {} live={live}", game.id, root.display());
    let mut msg = MSG::default();
    let started = Instant::now();
    let mut resume = Instant::now();
    loop {
        ensure!(
            started.elapsed().as_secs() < if live { 2100 } else { 550 },
            "QA timeout"
        );
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if let Some(info) = t.collect_lab()? {
            println!("{info}");
            if !t.training() {
                let code = t.store()?.code(game)?;
                if code.is_empty() {
                    ensure!(
                        info.contains("三轮结束")
                            && !info.contains("对局失败")
                            && !info.contains("编译失败")
                            && !info.contains("超时"),
                        "候选未完成对测"
                    );
                    println!("PASS {} exhausted budget, original preserved", game.id);
                    return Ok(());
                }
                ensure!(rustlab::id(&code) && info.contains("已安装"));
                t.start(game, "guard", true)?;
            }
        }
        if let Some(f) = &t.game {
            ensure!(
                !f.status.borrow().error && f.began.elapsed().as_secs() < 40,
                "QA game failed"
            );
            if Instant::now() > resume
                && f.status
                    .borrow()
                    .latest
                    .as_ref()
                    .is_some_and(|(_, p)| p.phase == "paused")
            {
                f.control(false)?;
                resume = Instant::now() + Duration::from_secs(1);
            }
            if f.status.borrow().moved {
                let actual = f.status.borrow().latest.as_ref().unwrap().1.policy.clone();
                ensure!(actual == t.store()?.code(game)?);
                t.stop();
                t.store()?.rollback(game)?;
                ensure!(t.store()?.code(game)?.is_empty());
                println!(
                    "PASS {} {actual} installed, reopened, moved, rollback",
                    game.id
                );
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
pub fn lab_check(game: Game) -> Result<()> {
    let _panel = crate::panel::Panel::new()?;
    let root = std::env::temp_dir().join(format!(
        "Pet-Lab-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let mut t = Tools {
        qa_dir: Some(root.clone()),
        ..Default::default()
    };
    let model_fixture = std::env::args().any(|s| s == "--model-fixture");
    let series = std::env::args().any(|s| s == "--series");
    let transfer = std::env::args().any(|s| s == "--transfer");
    let source = match game {
        arcade::GLOBE => arcade::MINE,
        arcade::GEMS => arcade::MERGE,
        arcade::BLOCKS => arcade::GEMS,
        arcade::SUDOKU => arcade::GEMS,
        arcade::MERGE => arcade::GEMS,
        arcade::CRATE => arcade::MERGE,
        arcade::POOL3 => arcade::POOL,
        arcade::POOL => arcade::POOL3,
        arcade::FPS => TANK,
        arcade::PATH => arcade::INK,
        _ => arcade::GLOBE,
    };
    let mut sourcing = transfer;
    if sourcing {
        t.train(source)?;
    } else if series {
        t.run(Command::Improve(game))?;
    } else if model_fixture {
        t.run(Command::Reproduce(game))?;
    } else {
        t.train(game)?;
    }
    // Only this disposable QA profile explicitly exercises subsequent attempts.
    // The user's command still requests exactly one trial.
    let mut attempts = 1;
    let mut resume_after = Instant::now();
    let start = Instant::now();
    let mut msg = MSG::default();
    loop {
        ensure!(
            start.elapsed().as_secs()
                < if game == arcade::PATH || series {
                    180
                } else {
                    65
                },
            "timeout"
        );
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if let Some(status) = t.collect_lab()? {
            println!("{status}");
            if sourcing {
                ensure!(program_ready(&t, source)?);
                sourcing = false;
                t.train(game)?;
                continue;
            }
            if transfer {
                ensure!(status.contains(&format!("从{}迁移搜索程序", source.name)));
            }
            if game.evolves() {
                ensure!(status.contains("第 3 轮") && status.contains("6 局独立验收"));
            }
            if series {
                if t.training() {
                    continue;
                }
                ensure!(status.contains("持续优化结束") && t.store()?.job(game)?.round == 4);
                let history = t.run(Command::History(game))?;
                ensure!(history.contains("#3"));
                println!("PASS series {}", game.id);
            }
            if model_fixture {
                ensure!(status.contains("随包 AI 样例"));
            }
            if model_fixture && ((game.plans() && !game.evolves()) || !program_ready(&t, game)?) {
                ensure!(!program_ready(&t, game)?);
                if game == arcade::CRATE {
                    ensure!(status.contains("失去第 5 关"));
                }
                ensure!(status.contains("保留") && t.store()?.code(game)?.is_empty());
                std::fs::remove_file(root.join("strategies.sqlite3"))?;
                if root.join("wasm").exists() {
                    std::fs::remove_dir_all(root.join("wasm"))?;
                }
                std::fs::remove_dir(root)?;
                println!(
                    "PASS {} simulated model programs evaluated, rejected, active unchanged",
                    game.id
                );
                return Ok(());
            }
            if !series && !model_fixture && !program_ready(&t, game)? && attempts < 12 {
                ensure!(status.contains("保留"));
                println!("QA rejected attempt {attempts}, active unchanged");
                t.train(game)?;
                attempts += 1;
                continue;
            }
            ensure!(program_ready(&t, game)?);
            t.start(game, "guard", true)?;
        }
        if let Some(f) = &t.game {
            ensure!(
                !f.status.borrow().error && f.began.elapsed().as_secs() < 35,
                "QA game failed"
            );
            // Only the disposable smoke test may recover a focus-loss pause.
            if Instant::now() >= resume_after
                && !game.plans()
                && f.status
                    .borrow()
                    .latest
                    .as_ref()
                    .is_some_and(|(_, r)| r.phase == "paused")
            {
                resume_after = Instant::now() + Duration::from_secs(1);
                f.control(false)?;
            }
            if f.status.borrow().moved {
                let actual = f.status.borrow().latest.as_ref().unwrap().1.policy.clone();
                ensure!(actual == t.store()?.code(game)? && game.accepts(&actual));
                t.stop();
                t.store()?.rollback(game)?;
                if series {
                    if game.mine() || !game.evolves() {
                        for _ in 0..2 {
                            if program_ready(&t, game)? {
                                t.store()?.rollback(game)?;
                            }
                        }
                    } else {
                        ensure!(program_ready(&t, game)?);
                        t.store()?.rollback(game)?;
                    }
                }
                ensure!(t.store()?.code(game)?.is_empty());
                println!(
                    "PASS {} installed, reopened, active {}, moved, rollback",
                    game.id, actual
                );
                std::fs::remove_file(root.join("strategies.sqlite3"))?;
                if root.join("wasm").exists() {
                    std::fs::remove_dir_all(root.join("wasm"))?;
                }
                std::fs::remove_dir(root)?;
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn program_ready(t: &Tools, g: Game) -> Result<bool> {
    Ok(g.accepts(&t.store()?.code(g)?))
}

// Exercise a separate WebView2 against local documents, with no remote queries.
pub fn check_browser() -> Result<()> {
    let _panel = crate::panel::Panel::new()?;
    let mut t = Tools {
        browser: Some(Frame::open("sample://localhost/start", None, true)?),
        ..Default::default()
    };
    let wait = |tools: &mut Tools, cmd: fn() -> Command, needle: &str| -> Result<()> {
        let start = Instant::now();
        let mut msg = MSG::default();
        loop {
            ensure!(
                start.elapsed().as_secs() < 12,
                "browser fixture timeout: {needle}"
            );
            unsafe {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if let Some(text) = tools.poll()
                && text.contains(needle)
            {
                return Ok(());
            }
            if tools.reading.is_none() {
                tools.run(cmd())?;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    };
    wait(&mut t, || Command::Read, "first document")?;
    t.run(Command::Down)?;
    wait(&mut t, || Command::Links, "Result")?;
    t.run(t.resolve(Command::Follow(1))?)?;
    wait(&mut t, || Command::Read, "second document")?;
    t.run(Command::Back)?;
    wait(&mut t, || Command::Read, "first document")?;
    t.run(Command::Forward)?;
    wait(&mut t, || Command::Read, "second document")?;
    t.run(Command::Close)?;
    ensure!(t.browser.is_none());
    println!("PASS WebView2 local pages, read, scroll, links, follow, back/forward and close");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_result_per_duel() {
        for game in arcade::CATALOG.iter().copied() {
            let mut s = Status::default();
            let duel = matches!(
                game,
                arcade::PONG | arcade::POOL | arcade::POOL3 | arcade::PATH
            );
            for (phase, winner) in [
                ("victory", Some(Winner::Pet)),
                ("gameover", Some(Winner::Player)),
                ("cleared", None),
            ] {
                for p in ["waiting", "playing", "paused", "playing", phase, phase] {
                    s.observe(
                        game,
                        Report {
                            motion: None,
                            scene: None,
                            coop: None,
                            impact: None,
                            rhythm: None,
                            game: game.id.into(),
                            policy: String::new(),
                            phase: p.into(),
                            style: "guard".into(),
                            tick: 5,
                            x: 0,
                            y: 0,
                            score: 7,
                        },
                    );
                    if p == phase && s.result.is_some() {
                        break;
                    }
                    assert_eq!(s.result, None);
                }
                assert_eq!(s.result.take(), if duel { winner } else { None });
                for p in [phase, "paused", phase] {
                    s.observe(
                        game,
                        Report {
                            motion: None,
                            scene: None,
                            coop: None,
                            impact: None,
                            rhythm: None,
                            game: game.id.into(),
                            policy: String::new(),
                            phase: p.into(),
                            style: "press".into(),
                            tick: 17,
                            x: 0,
                            y: 0,
                            score: 7,
                        },
                    );
                    assert_eq!(s.result, None);
                }
            }
        }
    }
    #[test]
    fn mine_commands() {
        assert_eq!(
            Command::parse("陪我玩扫雷"),
            Some(Command::Game(arcade::MINE, "guard".into()))
        );
        assert_eq!(
            Command::parse("陪我玩球面扫雷"),
            Some(Command::Game(arcade::GLOBE, "guard".into()))
        );
        assert_eq!(
            Command::parse("持续优化 球面扫雷"),
            Some(Command::Improve(arcade::GLOBE))
        );
        assert_eq!(Command::parse("继续游戏"), Some(Command::Resume));
        assert_eq!(Command::parse("暂停陪玩"), Some(Command::Pause));
    }
    #[test]
    fn series_stops_at_plateau_or_limit() {
        let mut s = Series::default();
        assert!(s.advance(false));
        assert!(!s.advance(false));
        let mut s = Series::default();
        assert!(s.advance(false));
        assert!(s.advance(true));
        assert!(!s.advance(true));
        assert_eq!(
            Command::parse("持续优化 数独"),
            Some(Command::Improve(arcade::SUDOKU))
        );
        assert_eq!(
            Command::parse("训练记录 三消"),
            Some(Command::History(arcade::GEMS))
        );
    }
    #[test]
    fn squad_commands() {
        assert_eq!(
            Command::parse("复现实验 推箱子"),
            Some(Command::Reproduce(arcade::CRATE))
        );
        assert!(
            Command::Reproduce(arcade::MERGE)
                .confirmation()
                .unwrap()
                .contains("不联网")
        );
        assert_eq!(
            Command::parse("AI开发算法 2048"),
            Some(Command::Design(arcade::MERGE))
        );
        assert_eq!(
            Command::parse("AI 开发算法 推箱子"),
            Some(Command::Design(arcade::CRATE))
        );
        assert!(
            Command::Design(arcade::MERGE)
                .confirmation()
                .unwrap()
                .contains("额度")
        );
        assert_eq!(
            Command::parse("陪我玩阡陌交通 双盘竞分 进攻"),
            Some(Command::Game(arcade::PATH, "race-press".into()))
        );
        assert!(
            game_url(arcade::PATH, "race-guard")
                .unwrap()
                .ends_with("?buddy=guard&mode=race")
        );
        assert!(game_url(arcade::PATH, "race-guard&extra").is_err());
        for (name, game) in [
            ("前线交锋", arcade::FPS),
            ("台球", arcade::POOL),
            ("3D台球", arcade::POOL3),
            ("entanglement-path", arcade::PATH),
            ("蜘蛛纸牌", arcade::SPIDER),
            ("2048", arcade::MERGE),
            ("推箱子", arcade::CRATE),
            ("数独", arcade::SUDOKU),
            ("三消", arcade::GEMS),
            ("俄罗斯方块", arcade::BLOCKS),
        ] {
            assert_eq!(
                Command::parse(&format!("陪我玩{name} 进攻")),
                Some(Command::Game(game, "press".into()))
            );
            assert_eq!(
                Command::parse(&format!("开发算法 {name}")),
                Some(Command::Train(game))
            );
            assert_eq!(
                Command::parse(&format!("查看算法 {name}")),
                Some(Command::Status(game))
            );
            assert_eq!(
                Command::parse(&format!("回滚算法 {name}")),
                Some(Command::Undo(game))
            );
            assert!(game_url(game, "guard").unwrap().contains(game.entry));
            assert_eq!(asset(&format!("/{}", game.entry)).status(), 200);
        }
        assert_eq!(asset("/frontline-fps/assets/../x").status(), 404);
    }
    #[test]
    fn command_boundaries() {
        assert_eq!(
            Command::parse("陪我玩乒乓球"),
            Some(Command::Game(arcade::PONG, "guard".into()))
        );
        assert_eq!(
            Command::parse("陪我玩 Pong 进攻"),
            Some(Command::Game(arcade::PONG, "press".into()))
        );
        assert_eq!(Command::parse("开发算法 坦克"), Some(Command::Train(TANK)));
        assert_eq!(
            Command::parse("回滚算法 PONG"),
            Some(Command::Undo(arcade::PONG))
        );
        assert!(
            Command::parse("开发算法 Pong")
                .unwrap()
                .confirmation()
                .is_some()
        );
        assert!(game_url(arcade::PONG, "1 4").is_err());
        for g in [arcade::MCR, arcade::INK] {
            assert_eq!(
                Command::parse(&format!("陪我玩{}", g.name)),
                Some(Command::Game(g, "guard".into()))
            );
            assert_eq!(
                Command::parse(&format!("开发算法 {}", g.name)),
                Some(Command::Train(g))
            );
            assert_eq!(asset(&format!("/{}", g.entry)).status(), 200);
            assert!(game_url(g, "guard").unwrap().contains(g.entry));
        }
        assert!(Command::parse("帮我写一段搜索代码").is_none());
        assert!(Command::parse("怎么做双人游戏？").is_none());
        let Some(Command::Web(u)) = Command::parse("搜索 鲸鱼 & q=bad") else {
            panic!()
        };
        assert_eq!(url::Url::parse(&u).unwrap().query_pairs().count(), 1);
        for input in [
            "file:///D:/private",
            "javascript:alert(1)",
            "https://evil@example.org",
            "data:text/plain,x",
        ] {
            assert!(!web_url(input))
        }
        assert!(
            game_url(TANK, "3 8 42 进攻")
                .unwrap()
                .ends_with("buddy=press&drill=3-8-42")
        );
        assert!(game_url(TANK, "1 200").is_err());
        assert!(game_url(TANK, "1 4 1&x=2").is_err());
        assert_eq!(asset("/../Cargo.toml").status(), 404);
    }
    #[test]
    #[ignore = "one public Bing test query in an isolated WebView2"]
    fn search_live() -> Result<()> {
        let _panel = crate::panel::Panel::new()?;
        let Some(Command::Web(u)) = Command::parse("搜索 Rust programming language") else {
            bail!("search route")
        };
        let mut tools = Tools {
            browser: Some(Frame::open(&u, None, true)?),
            ..Default::default()
        };
        let start = Instant::now();
        let mut msg = MSG::default();
        while start.elapsed().as_secs() < 18 {
            unsafe {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if let Some(text) = tools.poll()
                && text.to_lowercase().contains("rust")
                && !tools.links.is_empty()
            {
                println!("PASS live search, {} numbered links", tools.links.len());
                return Ok(());
            }
            if tools.reading.is_none() {
                tools.run(Command::Links)?;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        bail!("No matching search results from Bing")
    }
    #[test]
    fn status_whitelist() {
        let mut report = Report {
            motion: None,
            scene: None,
            coop: None,
            impact: None,
            rhythm: None,
            game: "tank-v1".into(),
            policy: String::new(),
            phase: "playing".into(),
            style: "guard".into(),
            tick: 10,
            x: 123,
            y: 320,
            score: 150,
        };
        assert!(report.valid(TANK, ""));
        assert!(!report.valid(arcade::PONG, ""));
        assert!(!report.valid(TANK, "0102030"));
        report.motion =
            Some(serde_json::from_str(r#"{"kind":"run","x":0.5,"y":0.4,"left":false}"#).unwrap());
        assert!(!report.valid(TANK, ""));
        report.motion = None;
        report.phase = "exec".into();
        assert!(!report.valid(TANK, ""));
    }
}
