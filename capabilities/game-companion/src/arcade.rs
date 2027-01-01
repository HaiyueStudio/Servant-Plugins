//! Catalog, installation gate and version history for local game companions.
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    Controller,
    Duel,
    Pointer,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Game {
    pub control: Control,
    pub id: &'static str,
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub entry: &'static str,
    pub title: &'static str,
    pub controls: &'static str,
    pub spawn: (u16, u16),
    pub bounds: (u16, u16),
    pub(crate) predicates: [&'static str; 4],
    pub(crate) actions: [&'static str; 4],
}
pub const TANK: Game = Game {
    control: Control::Controller,
    id: "tank-v1",
    name: "铁甲前线",
    aliases: &["坦克", "铁甲前线", "tank", "tank-battle"],
    entry: "index.html",
    title: "铁甲前线　·　1P WASD 移动，J 开火　 /　G 换策略　F2 接管　P 暂停",
    controls: "WASD 移动，J 开火",
    spawn: (272, 400),
    bounds: (416, 416),
    predicates: ["防守", "敌人进入下半场", "有补给", "我在上半场"],
    actions: ["守基地", "追击", "拦截", "争取补给"],
};
pub const PONG: Game = Game {
    control: Control::Duel,
    id: "pong-v1",
    name: "Pong",
    aliases: &["pong", "乒乓球", "乒乓"],
    entry: "pong/index.html",
    title: "Pong　·　1P W / S　 /　G 换策略　F2 接管　P 暂停　R 重开",
    controls: "W / S 操作左侧球拍，R 重开",
    spawn: (372, 220),
    bounds: (372, 374),
    predicates: ["防守", "预计碰壁", "不足 0.45 秒", "纵向球速高"],
    actions: ["短预判", "提前移动", "预测落点", "偏拍回击"],
};
pub const MCR: Game = Game {
    control: Control::Controller,
    id: "mcr-v1",
    name: "国标雀局",
    aliases: &[
        "国标雀局",
        "麻将",
        "国标麻将",
        "mahjong",
        "mcr",
        "guobiao-mahjong",
    ],
    entry: "guobiao-mahjong/index.html",
    title: "国标雀局　·　你坐南位，桌宠坐东位　 /　G 换策略　F2 切换内置 AI　P 暂停",
    controls: "南位手牌，点击两次出牌，F2 在桌宠和内置 AI 之间交接东位",
    spawn: (0, 0),
    bounds: (65535, 0),
    predicates: ["防守", "牌墙不足 36 张", "至少两对", "有字牌"],
    actions: ["参考牌河避险", "优先顺子", "保留对子", "保留搭子"],
};
pub const INK: Game = Game {
    control: Control::Controller,
    id: "ink-v1",
    name: "墨白双生",
    aliases: &["墨白双生", "墨白", "ink", "ink-twin"],
    entry: "ink-twin/index.html",
    title: "墨白双生　·　你执墨笔，桌宠执白笔　 /　G 换策略　F2 接管　P 暂停　H 提示",
    controls: "方向键或拖动走墨线，H 提示，F2 手动接管白笔",
    spawn: (1, 0),
    bounds: (100, 0),
    predicates: ["防守", "剩余不足一半", "绕路空间少", "白笔有岔路"],
    actions: [
        "先靠近数字",
        "优先绕行",
        "优先窄路再靠近数字",
        "优先窄路再绕行",
    ],
};
pub const FPS: Game = Game {
    control: Control::Controller,
    id: "fps-v1",
    name: "前线交锋",
    aliases: &["前线交锋", "fps", "frontline", "frontline-fps"],
    entry: "frontline-fps/index.html",
    title: "前线交锋　·　离线友军　 /　点击锁定鼠标　F3 换战术　F2 交还 AI　Esc 暂停　Enter 继续",
    controls: "WASD 移动，点击画面锁定鼠标，左键射击，我控制离线队友",
    spawn: (0, 0),
    bounds: (65535, 0),
    predicates: ["防守", "距离玩家超过 8", "发现敌人", "生命低于 55"],
    actions: ["跟随", "推进", "掩护", "侧移"],
};
pub const POOL: Game = Game {
    control: Control::Duel,
    id: "pool-v1",
    name: "台球",
    aliases: &[
        "台球",
        "桌球",
        "2D台球",
        "2D 台球",
        "台球2D",
        "2D桌球",
        "pool",
        "billiards",
    ],
    entry: "billiards/index.html",
    title: "台球　·　桌宠开球，轮流一杆　 /　拖动白球反向击出　G 换策略　F2 接管　P 暂停",
    controls: "鼠标向后拖白球击出，我先开球，每人一杆，等球停稳后换手",
    spawn: (0, 0),
    bounds: (65535, 0),
    predicates: [
        "防守",
        "剩余不超过 3 球",
        "最近红球超过 200",
        "白球靠近长边",
    ],
    actions: ["就近击球", "优先近袋", "优先直线", "降低瞄准误差"],
};
pub const POOL3: Game = Game {
    control: Control::Duel,
    id: "pool3-v1",
    name: "3D台球",
    aliases: &[
        "3D台球",
        "3D 台球",
        "台球3D",
        "台球 3D",
        "3D桌球",
        "pool3",
        "pool3d",
        "billiards-3d",
    ],
    entry: "billiards-3d/index.html",
    title: "3D 台球　·　桌宠开球，轮流一杆　 /　转动视角，向下拖白球　G 换策略　F2 接管　P 暂停",
    controls: "鼠标旋转视角瞄准，向下拖白球击出，我先开球，球停后换手",
    ..POOL
};
pub const PATH: Game = Game {
    control: Control::Duel,
    id: "path-v1",
    name: "阡陌交通",
    aliases: &[
        "阡陌交通",
        "阡陌",
        "entanglement-path",
        "entanglement",
        "path",
        "qianmo",
    ],
    entry: "entanglement-path/index.html",
    title: "阡陌交通　·　← → 旋转　B 换牌　空格落笔　M 换模式　G 换策略　F2 交还机器　P 暂停",
    controls: "左右键旋转，B 换牌，空格落笔。你先手，可在上方切到双盘竞分",
    spawn: (0, 0),
    bounds: (1024, 0),
    predicates: ["防守", "双盘竞分", "安全摆法不超过五种", "可连通多段"],
    actions: [
        "优先本手得分",
        "兼顾得分和出口",
        "优先限制对手或给自己留路",
        "侧重出口兼顾连段",
    ],
};
pub const SPIDER: Game = Game {
    control: Control::Pointer,
    id: "spider-v1",
    name: "蜘蛛纸牌",
    aliases: &[
        "蜘蛛纸牌",
        "蜘蛛纸牌游戏",
        "蜘蛛牌",
        "蜘蛛",
        "spider",
        "spider-solitaire",
        "spider solitaire",
    ],
    entry: "spider-solitaire/index.html",
    title: "蜘蛛纸牌　·　桌宠自动理牌　F2 交接　P 暂停　G 切换策略　N 新局",
    controls: "桌宠会自己跑去搬牌。F2 交接，P 暂停，G 换策略，N 新局",
    spawn: (0, 0),
    bounds: (4096, 4),
    predicates: ["稳守", "有空列", "发牌已用完", "多花色"],
    actions: ["优先翻牌", "优先同花连段", "尽快揭开暗牌", "兼顾翻牌与同花"],
};
pub const MERGE: Game = Game {
    id: "merge-v1",
    name: "2048",
    aliases: &["2048", "merge", "2048锻造"],
    entry: "2048/index.html",
    title: "2048 · 桌宠推演　F2 交接　G 切换风格　P 暂停",
    controls: "方向键接管，F2 交回桌宠",
    control: Control::Controller,
    spawn: (0, 0),
    bounds: (65535, 0),
    predicates: [""; 4],
    actions: [""; 4],
};
pub const CRATE: Game = Game {
    id: "crate-v1",
    name: "暖仓推箱子",
    aliases: &[
        "暖仓",
        "暖仓推箱子",
        "推箱子",
        "立体推箱子",
        "3D推箱子",
        "sokoban",
        "sokoban-3d",
        "crate",
    ],
    entry: "sokoban-3d/index.html",
    title: "暖仓推箱子 · 桌宠规划　L 选关　F2 交接　G 切换风格　P 暂停",
    controls: "L 选关，方向键接管，F2 重新规划",
    control: Control::Controller,
    spawn: (0, 0),
    bounds: (65535, 0),
    predicates: [""; 4],
    actions: [""; 4],
};
pub const SUDOKU: Game = Game {
    id: "sudoku-v1",
    name: "数独",
    aliases: &["数独", "sudoku"],
    entry: "sudoku/index.html",
    title: "数独 · 桌宠推理　F2 交接　G 切换风格　P 暂停",
    controls: "点击格子接管，F2 交还桌宠",
    ..MERGE
};
pub const GEMS: Game = Game {
    id: "gems-v1",
    name: "晶核消消乐",
    aliases: &["三消", "消消乐", "晶核消消乐", "match-3", "match3", "gems"],
    entry: "match-3/index.html",
    title: "晶核消消乐 · 桌宠连锁　F2 交接　G 切换风格　P 暂停",
    controls: "点击接管，R 重开，F2 交还桌宠",
    ..MERGE
};
pub const BLOCKS: Game = Game {
    id: "blocks-v1",
    name: "俄罗斯方块",
    aliases: &["俄罗斯方块", "方块", "tetris", "blocks"],
    entry: "tetris/index.html",
    title: "俄罗斯方块 · 桌宠落点规划　F2 交接　G 切换风格　P 暂停",
    controls: "方向键接管，空格硬降，F2 交还桌宠",
    ..MERGE
};
pub const MINE: Game = Game {
    id: "mine-v1",
    name: "扫雷",
    aliases: &["扫雷", "经典扫雷", "mine", "minesweeper"],
    entry: "minesweeper/index.html",
    title: "扫雷 · 桌宠排雷　F2 交接　P 暂停",
    controls: "点击接管，F2 交还桌宠",
    ..MERGE
};
pub const GLOBE: Game = Game {
    id: "globe-v1",
    name: "球面扫雷",
    aliases: &["球面扫雷", "球形扫雷", "globe", "icosahedron-minesweeper"],
    entry: "icosahedron-minesweeper/index.html",
    title: "球面扫雷 · 桌宠排雷　F2 交接　P 暂停",
    controls: "拖动旋转，点击接管，F2 交还桌宠",
    ..MERGE
};
pub const CATALOG: &[Game] = &[
    TANK, PONG, MCR, INK, FPS, POOL, POOL3, PATH, SPIDER, MERGE, CRATE, SUDOKU, GEMS, BLOCKS, MINE,
    GLOBE,
];
impl Game {
    pub fn mine(self) -> bool {
        matches!(self, MINE | GLOBE)
    }
    pub fn saves(self) -> bool {
        self.mine() || self == GEMS
    }
    pub fn evolves(self) -> bool {
        self.mine() || matches!(self, SUDOKU | GEMS | BLOCKS)
    }
    pub fn plans(self) -> bool {
        self.evolves() || matches!(self, MERGE | CRATE)
    }
    pub fn accepts(self, code: &str) -> bool {
        if self.mine() {
            return crate::mine::valid(code);
        }
        if self.plans() {
            code.starts_with(if self.evolves() { "P2" } else { "P1" })
                && crate::planner::valid(code)
        } else {
            program(code)
        }
    }
}
pub fn selected() -> Game {
    std::env::args()
        .skip(2)
        .find_map(|s| s.strip_prefix("--").and_then(lookup))
        .unwrap_or(TANK)
}
pub fn lookup(name: &str) -> Option<Game> {
    CATALOG.iter().copied().find(|g| {
        g.aliases
            .iter()
            .any(|s| s.eq_ignore_ascii_case(name.trim()))
    })
}
pub fn program(s: &str) -> bool {
    let s = if let Some((tree, anchors)) = s.split_once('K') {
        if !matches!(
            anchors.as_bytes(),
            [
                b'0'..=b'7',
                b'0'..=b'7',
                b'0'..=b'7',
                b'0'..=b'7',
                b'1'..=b'3'
            ]
        ) {
            return false;
        }
        tree
    } else {
        s
    };
    s.len() == 7 && s.bytes().all(|b| matches!(b, b'0'..=b'3'))
}
pub(crate) fn describe(g: Game, code: &str) -> String {
    if crate::rustlab::id(code) {
        return "\n- 独立 Rust → WASM · 已通过对测与重放".into();
    }
    if g.plans() && g.accepts(code) {
        return crate::planner::describe(g, code);
    }
    if !program(code) {
        return String::new();
    }
    let op = |i: usize| usize::from(code.as_bytes()[i] - b'0');
    let branch = |i: usize| {
        let a = g.actions[op(2 * i + 1)];
        let b = g.actions[op(2 * i + 2)];
        if a == b {
            a.to_owned()
        } else {
            format!("{}时{}，否则{}", g.predicates[op(i)], a, b)
        }
    };
    let method = if code.contains('K') {
        "近邻搜索，等距时使用条件树"
    } else {
        "条件树"
    };
    format!(
        "\n- 独立 WASM · {method}\n- 稳健 · {}\n- 积极 · {}",
        branch(1),
        branch(2)
    )
}
#[derive(serde::Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Trial {
    #[serde(default)]
    pub tactics: Vec<String>,
    pub game: String,
    pub previous: String,
    pub round: u32,
    pub code: String,
    pub candidates: u32,
    pub initial: u32,
    pub score: u32,
    pub before: u32,
    pub after: u32,
    pub replay: u32,
    pub coverage: Option<[u32; 2]>,
    pub evolution: Option<crate::planner::Evolution>,
    pub breakdown: Option<Breakdown>,
    pub confirmation: Option<Breakdown>,
}
// [2*wins + draws, path points, wins], grouped by shared/race.
// Validate integer ranges before multiplying any worker-supplied values.
type Modes = [[u32; 3]; 2];
#[derive(serde::Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Breakdown {
    baseline: Modes,
    candidate: Modes,
    replay: Modes,
}
impl Breakdown {
    fn score(v: [u32; 3]) -> u32 {
        100 * v[0] + v[1]
    }
    fn valid(pair: Modes) -> bool {
        pair.iter().enumerate().all(|(i, &[units, points, wins])| {
            wins <= 192
                && (2 * wins..=192 + wins).contains(&units)
                && points < 500_000
                && (i != 0 || points == 0)
        })
    }
    fn total(pair: Modes) -> u32 {
        pair.into_iter().map(Self::score).sum()
    }
    fn check_pair(pair: Modes, total: u32) -> bool {
        Self::valid(pair) && Self::total(pair) == total
    }
    fn valid_counts(&self) -> bool {
        [self.baseline, self.candidate, self.replay]
            .into_iter()
            .all(Self::valid)
    }
    fn check(&self, t: &Trial) -> bool {
        Self::check_pair(self.baseline, t.before)
            && Self::check_pair(self.candidate, t.after)
            && Self::check_pair(self.replay, t.replay)
    }
    fn rejection(&self) -> Option<&'static str> {
        if self.candidate != self.replay {
            return Some("复测结果不一致");
        }
        for (i, (new, old)) in self.candidate.iter().zip(&self.baseline).enumerate() {
            if new[0] < old[0] {
                return Some(["共盘胜加半平下降", "双盘胜加半平下降"][i]);
            }
            if Self::score(*new) < Self::score(*old) {
                return Some(["共盘得分下降", "双盘得分下降"][i]);
            }
        }
        let before = Self::total(self.baseline);
        let after = Self::total(self.candidate);
        if after <= before || after * 100 < before * 102 {
            return Some("总分增幅未达 2%");
        }
        None
    }
    fn improves(&self) -> bool {
        self.rejection().is_none()
    }
    fn summary(&self) -> String {
        let line = |i: usize| {
            let a = self.baseline[i];
            let b = self.candidate[i];
            format!(
                "{} → {} 分，胜加半平 {:.1} → {:.1}",
                Self::score(a),
                Self::score(b),
                f64::from(a[0]) / 2.0,
                f64::from(b[0]) / 2.0
            )
        };
        format!(
            "每种模式 192 局，含两张地图和两种风格。\n- 共盘　{}\n- 双盘　{}",
            line(0),
            line(1)
        )
    }
}
impl Trial {
    fn validated_summary(&self, game: Game) -> Result<Option<String>> {
        ensure!(
            self.coverage.is_some() == (game == CRATE),
            "实局复测数据与游戏不匹配。"
        );
        if let Some([old, new]) = self.coverage {
            ensure!(old < (1 << 20) && new < (1 << 20), "实局复测关卡越界。");
        }
        ensure!(
            game.evolves() == self.evolution.is_some(),
            "缺少迭代评测或协议错误"
        );
        if let Some(report) = &self.evolution {
            ensure!(self.breakdown.is_none() && self.confirmation.is_none());
            return Ok(Some(report.summary(game, self)?));
        }
        match (&self.breakdown, game == PATH) {
            (Some(group), true)
                if (239..=240).contains(&self.candidates)
                    && self.code.starts_with('0')
                    && group.check(self) =>
            {
                let rejection = if self.score < self.initial {
                    Some("训练分下降")
                } else {
                    group.rejection()
                };
                let review = match (&self.confirmation, rejection) {
                    (Some(extra), None) if extra.valid_counts() => {
                        let verdict = extra.rejection().map_or_else(
                            || "通过".to_owned(),
                            |reason| format!("未通过，{reason}"),
                        );
                        format!(
                            "独立确认 · {verdict}　{} → {} 分\n{}",
                            Breakdown::total(extra.baseline),
                            Breakdown::total(extra.candidate),
                            extra.summary()
                        )
                    }
                    (None, Some(reason)) => format!("初验未通过，{reason}。未启动额外确认。"),
                    _ => anyhow::bail!("独立确认数据不完整，已保留现有算法。"),
                };
                Ok(Some(format!("初验 · {}\n\n{review}", group.summary())))
            }
            (None, false)
                if self.confirmation.is_none()
                    && (if game.plans() {
                        (2..=8).contains(&self.candidates) || self.candidates == 12
                    } else {
                        (10..=20).contains(&self.candidates)
                    }) =>
            {
                Ok(None)
            }
            _ => anyhow::bail!("验收分组或候选数不符合约定，已保留现有算法。"),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Job {
    pub donor: Option<crate::transfer::Donor>,
    pub game: Game,
    pub round: u32,
    pub previous: String,
}
impl Job {
    pub fn url(&self) -> String {
        format!(
            "arcade://localhost/lab.html?game={}&round={}&previous={}",
            self.game.id, self.round, self.previous
        )
    }
}
pub struct Store(pub(crate) Connection, Option<std::path::PathBuf>);
fn tag(game: Game, code: &str, rev: u32) -> String {
    format!("{:x}", Sha256::digest(format!("{}:{rev}:{code}", game.id)))
}
impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut store = Self::init(Connection::open(dir.join("strategies.sqlite3"))?)?;
        store.1 = Some(dir.to_owned());
        Ok(store)
    }
    pub(crate) fn init(db: Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS trials(
         game TEXT NOT NULL, rev INTEGER NOT NULL, code TEXT NOT NULL, stamp TEXT NOT NULL,
         accepted INTEGER NOT NULL, active INTEGER NOT NULL, baseline INTEGER NOT NULL, result INTEGER NOT NULL,
         PRIMARY KEY(game,rev));
         CREATE TABLE IF NOT EXISTS trial_notes(
            game TEXT NOT NULL,rev INTEGER NOT NULL,note TEXT NOT NULL,
            PRIMARY KEY(game,rev));")?;
        Ok(Self(db, None))
    }
    fn current(db: &Connection, g: Game) -> Result<(u32, String)> {
        let row=db.query_row("SELECT rev,code,stamp FROM trials WHERE game=? AND active=1 ORDER BY rev DESC LIMIT 1",[g.id],
            |r| Ok((r.get::<_,u32>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).optional()?;
        if let Some((rev, code, stamp)) = row {
            ensure!(
                (g.accepts(&code) || crate::rustlab::id(&code)) && tag(g, &code, rev) == stamp,
                "策略损坏，请回滚算法。"
            );
            return Ok((rev, code));
        }
        Ok((0, String::new()))
    }
    pub fn code(&self, g: Game) -> Result<String> {
        Ok(Self::current(&self.0, g)?.1)
    }
    fn next(db: &Connection, g: Game) -> Result<u32> {
        Ok(db.query_row(
            "SELECT coalesce(max(rev),0)+1 FROM trials WHERE game=?",
            [g.id],
            |r| r.get(0),
        )?)
    }
    pub fn job(&self, g: Game) -> Result<Job> {
        Ok(Job {
            donor: None,
            game: g,
            round: Self::next(&self.0, g)?,
            previous: self.code(g)?,
        })
    }
    pub fn history(&self, g: Game) -> Result<String> {
        let (current, _) = Self::current(&self.0, g)?;
        let mut stmt = self.0.prepare(
            "SELECT t.rev,t.baseline,t.result,t.accepted,t.code,coalesce(n.note,'')
            FROM trials t LEFT JOIN trial_notes n ON t.game=n.game AND t.rev=n.rev
            WHERE t.game=? ORDER BY t.rev DESC LIMIT 3",
        )?;
        let mut text = format!("### {} · 最近三次训练", g.name);
        let mut rows = stmt.query([g.id])?;
        let mut any = false;
        while let Some(row) = rows.next()? {
            any = true;
            let rev = row.get::<_, u32>(0)?;
            let code = row.get::<_, String>(4)?;
            ensure!(g.accepts(&code) || crate::rustlab::id(&code));
            let verdict = if rev == current {
                "当前使用"
            } else if row.get::<_, bool>(3)? {
                "通过"
            } else {
                "未通过"
            };
            text.push_str(&format!(
                "\n\n**#{rev} · {verdict}**　{} → {}\n\n\x60{code}\x60{}",
                row.get::<_, u32>(1)?,
                row.get::<_, u32>(2)?,
                row.get::<_, String>(5)?
            ));
        }
        if !any {
            text.push_str("\n\n还没有训练记录。")
        }
        Ok(text)
    }
    pub fn status(&self, g: Game) -> Result<String> {
        let (rev, code) = Self::current(&self.0, g)?;
        let version = if rev == 0 {
            if g.evolves() {
                "内置基线".into()
            } else if g.plans() {
                "开局自动推演（临时策略）".into()
            } else {
                "内置策略".into()
            }
        } else {
            format!("第 {rev} 版 · {code}{}", describe(g, &code))
        };
        let last=self.0.query_row("SELECT rev,baseline,result,accepted FROM trials WHERE game=? ORDER BY rev DESC LIMIT 1",[g.id],
            |r|Ok(format!("\n上次试验 #{}　{} → {} · {}",r.get::<_,u32>(0)?,r.get::<_,u32>(1)?,r.get::<_,u32>(2)?,if r.get::<_,bool>(3)?{"通过"}else{"未通过"}))).optional()?.unwrap_or_default();
        let note=self.0.query_row("SELECT note FROM trial_notes WHERE game=?1 AND rev=(SELECT max(rev) FROM trials WHERE game=?1)",
            [g.id],|r|r.get::<_,String>(0)).optional()?.unwrap_or_default();
        Ok(format!("{}　当前使用{version}{last}{note}", g.name))
    }
    pub fn rollback(&mut self, g: Game) -> Result<String> {
        let affected=self.0.execute("UPDATE trials SET active=0 WHERE game=?1 AND rev=(SELECT max(rev) FROM trials WHERE game=?1 AND active=1)",[g.id])?;
        ensure!(affected == 1, "已经在使用内置策略。");
        Ok(format!("已回滚，下局生效。\n{}", self.status(g)?))
    }
    pub fn rust_result(
        &mut self,
        job: &Job,
        code: &str,
        report: &crate::rustlab::Report,
    ) -> Result<crate::rustlab::Verdict> {
        let g = job.game;
        let v = report.assess(job, code)?;
        let root = self.1.as_deref().context("没有安装目录")?;
        if v.passed {
            crate::rustlab::runtime::load(root, g, code)?;
        }
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        ensure!(
            Self::next(&tx, g)? == job.round && Self::current(&tx, g)?.1 == job.previous,
            "当前算法已变化，拒绝过期结果"
        );
        tx.execute(
            "INSERT INTO trials VALUES(?1,?2,?3,?4,?5,?5,?6,?7)",
            params![
                g.id,
                job.round,
                code,
                tag(g, code, job.round),
                v.passed,
                v.before,
                v.after
            ],
        )?;
        tx.execute(
            "INSERT INTO trial_notes VALUES(?1,?2,?3)",
            params![g.id, job.round, format!("\nRust · {}", v.detail)],
        )?;
        tx.commit()?;
        Ok(v)
    }
    pub fn finish(&mut self, job: &Job, t: &Trial) -> Result<String> {
        let g = job.game;
        ensure!(
            g.id == t.game
                && job.round == t.round
                && job.previous == t.previous
                && g.accepts(&t.code)
                && (g.plans()
                    || (t.code.starts_with('0')
                        && !t.code[1..3].contains('0')
                        && t.code[3..5] != t.code[5..7]))
                && t.code != t.previous
                && [t.initial, t.score, t.before, t.after, t.replay]
                    .iter()
                    .all(|&s| s < 1_000_000),
            "试验报告无效，已保留现有算法。"
        );
        ensure!(
            t.tactics.is_empty()
                || (!g.plans()
                    && (2..=8).contains(&t.tactics.len())
                    && t.tactics.iter().all(|c| g.accepts(c)))
        );
        let summary = t.validated_summary(g)?;
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        ensure!(
            Self::next(&tx, g)? == t.round && Self::current(&tx, g)?.1 == t.previous,
            "当前版本已变化，未安装过期结果。"
        );
        if let Some(code) = t.evolution.as_ref().and_then(|e| e.transfer.as_ref()) {
            let donor = if g == MINE { GLOBE } else { MINE };
            ensure!(
                Self::current(&tx, donor)?.1 == *code,
                "迁移源策略已变化，请重新训练。"
            );
        }
        if let Some(d) = &job.donor {
            ensure!(
                Self::current(&tx, d.game)?.1 == d.original,
                "迁移源已更换，请重试。"
            );
        }
        let ok = t.score >= t.initial
            && t.after > t.before
            && t.replay == t.after
            && t.evolution.as_ref().is_none_or(|e| e.preserved())
            && t.coverage.is_none_or(|[old, new]| old & !new == 0)
            && t.breakdown.as_ref().is_none_or(|b| {
                b.improves() && t.confirmation.as_ref().is_some_and(Breakdown::improves)
            });
        if ok && let Some(root) = &self.1 {
            crate::mine::install(root, g.id, &t.code)?;
        }
        tx.execute(
            "INSERT INTO trials VALUES(?1,?2,?3,?4,?5,?5,?6,?7)",
            params![
                g.id,
                t.round,
                t.code,
                tag(g, &t.code, t.round),
                ok,
                t.before,
                t.after
            ],
        )?;
        let summary = if g.evolves() {
            summary
        } else if let Some([old, new]) = t.coverage {
            let lost = (0..20)
                .filter(|i| (old & !new) & (1u32 << i) != 0)
                .map(|i| (i + 1).to_string())
                .collect::<Vec<_>>();
            let reason = if lost.is_empty() {
                String::new()
            } else {
                format!("，失去第 {} 关的解法，未安装", lost.join("、"))
            };
            Some(format!(
                "实局预算复测前 20 关 · 解出 {} → {} 关{reason}。",
                old.count_ones(),
                new.count_ones()
            ))
        } else {
            summary.map(|s| {
                format!("{s}\n每组总分至少提升 2%。两种模式各自的分数和胜加半平都不能下降。")
            })
        };
        let summary = if let Some(d) = &job.donor
            && !g.mine()
        {
            Some(format!(
                "从{}迁移搜索程序 {} → {}，已按{}规则测试。\n{}",
                d.game.name,
                d.original,
                d.adapted,
                g.name,
                summary.unwrap_or_default()
            ))
        } else {
            summary
        };
        let note = if let Some(summary) = summary {
            let note = format!("\n\n{summary}");
            tx.execute(
                "INSERT INTO trial_notes VALUES(?1,?2,?3)",
                params![g.id, t.round, note],
            )?;
            note
        } else {
            String::new()
        };
        tx.commit().context("保存策略")?;
        let outcome = if ok {
            format!("已自动安装第 {} 版，下局生效。", t.round)
        } else {
            "没有通过验收，保留当前策略。".into()
        };
        Ok(format!(
            "### {} · {outcome}\n生成 {} 个候选 · 训练 {} → {}\n\n独立验收 {} → {} · 复测 {}{note}",
            g.name, t.candidates, t.initial, t.score, t.before, t.after, t.replay
        ))
    }
}

#[cfg(test)]
pub fn key(id: &str) -> Option<Game> {
    CATALOG.iter().copied().find(|g| g.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn result(job: &Job, code: &str) -> Trial {
        Trial {
            tactics: vec![],
            game: job.game.id.to_owned(),
            round: job.round,
            previous: job.previous.clone(),
            code: code.into(),
            candidates: 20,
            initial: 360,
            score: 370,
            before: 420,
            after: 440,
            replay: 440,
            coverage: None,
            evolution: None,
            breakdown: None,
            confirmation: None,
        }
    }
    #[test]
    fn path_gate_rejects_a_hidden_regression_and_small_lifts() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("pet-mode-{}", std::process::id()));
        let mut db = Store::open(&dir)?;
        let mut submit = |pair: Modes, replay: Modes| -> Result<String> {
            let job = db.job(PATH)?;
            let mut t = result(&job, "0112232");
            t.candidates = 240;
            t.before = 40000;
            t.after = pair.into_iter().map(Breakdown::score).sum();
            t.replay = replay.into_iter().map(Breakdown::score).sum();
            t.breakdown = Some(Breakdown {
                baseline: [[200, 0, 100], [150, 5000, 60]],
                candidate: pair,
                replay,
            });
            if t.breakdown
                .as_ref()
                .is_some_and(|b| b.valid_counts() && b.improves())
            {
                let mut extra = t.breakdown.clone().unwrap();
                assert!(db.finish(&job, &t).is_err());
                extra.candidate = [[250, 0, 125], [140, 6000, 60]];
                extra.replay = extra.candidate;
                t.confirmation = Some(extra);
                assert!(db.finish(&job, &t)?.contains("未通过，双盘胜加半平下降"));
                assert!(
                    db.status(PATH)?
                        .contains("独立确认 · 未通过，双盘胜加半平下降")
                );
                assert_eq!(db.code(PATH)?, "");
                let fresh = db.job(PATH)?;
                t.round = fresh.round;
                t.confirmation = t.breakdown.clone();
                return db.finish(&fresh, &t);
            }
            db.finish(&job, &t)
        };
        let worse = [[240, 0, 120], [130, 6000, 55]];
        let worse_record = [[240, 0, 120], [140, 7000, 60]];
        let tiny = [[204, 0, 102], [150, 5000, 60]];
        let better = [[230, 0, 115], [160, 5100, 70]];
        let bad = [[500, 0, 250], [160, 5100, 70]];
        for (pair, why) in [
            (worse, "双盘胜加半平下降"),
            (worse_record, "双盘胜加半平下降"),
            (tiny, "总分增幅未达 2%"),
            ([[240, 0, 120], [150, 4800, 60]], "双盘得分下降"),
        ] {
            let outcome = submit(pair, pair)?;
            assert!(outcome.contains("保留") && outcome.contains(why));
        }
        assert!(submit(better, [[228, 0, 114], [162, 5100, 72]])?.contains("复测结果不一致"));
        assert!(submit(bad, bad).is_err());
        assert!(submit(better, better)?.contains("自动安装"));
        assert!(db.status(PATH)?.contains("192 局"));
        assert_eq!(db.code(PATH)?, "0112232");
        db.rollback(PATH)?;
        assert_eq!(db.code(PATH)?, "");
        drop(db);
        std::fs::remove_file(dir.join("strategies.sqlite3"))?;
        if dir.join("wasm").exists() {
            std::fs::remove_dir_all(dir.join("wasm"))?;
        }
        std::fs::remove_dir(dir)?;
        Ok(())
    }
    #[test]
    fn install_isolated_repeatable_and_reversible() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "PetPolicyTest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let mut db = Store::open(&dir)?;
        let j = db.job(CRATE)?;
        let mut candidate = result(&j, "P1Ga");
        candidate.candidates = 4;
        assert!(db.finish(&j, &candidate).is_err());
        candidate.coverage = Some([1, 1 << 20]);
        assert!(db.finish(&j, &candidate).is_err());
        candidate.coverage = Some([17, 7]);
        assert!(db.finish(&j, &candidate)?.contains("失去第 5 关"));
        assert!(db.code(CRATE)?.is_empty());
        assert!(db.status(CRATE)?.contains("失去第 5 关"));
        for g in [FPS, POOL, POOL3] {
            let j = db.job(g)?;
            let t = result(&j, "0313322");
            db.finish(&j, &t)?;
            assert_eq!(db.code(g)?, t.code);
        }
        db.rollback(POOL)?;
        assert_eq!(db.code(POOL)?, "");
        assert_eq!(db.code(POOL3)?, "0313322");
        assert_eq!(db.code(FPS)?, "0313322");
        let j = db.job(PONG)?;
        let t = result(&j, "0123332");
        db.finish(&j, &t)?;
        drop(db);
        let mut db = Store::open(&dir)?;
        assert_eq!(db.code(PONG)?, t.code);
        assert!(db.status(PONG)?.contains("偏拍回击"));
        assert_eq!(db.code(TANK)?, "");
        assert!(db.finish(&j, &t).is_err());
        for i in 0..3 {
            let j = db.job(PONG)?;
            let mut t = result(&j, "0130012");
            match i {
                0 => t.replay += 1,
                1 => t.score = 0,
                _ => {
                    t.after = t.before;
                    t.replay = t.before
                }
            };
            assert!(db.finish(&j, &t)?.contains("保留"));
            assert_eq!(db.code(PONG)?, "0123332");
        }
        let j = db.job(PONG)?;
        let mut bad = result(&j, "../../x");
        assert!(db.finish(&j, &bad).is_err());
        bad.code = "2131123".into();
        bad.game = TANK.id.into();
        assert!(db.finish(&j, &bad).is_err());
        db.finish(&j, &result(&j, "0312201"))?;
        let stale = db.job(PONG)?;
        db.rollback(PONG)?;
        assert_eq!(db.code(PONG)?, "0123332");
        assert!(db.finish(&stale, &result(&stale, "0330211")).is_err());
        db.0.execute("UPDATE trials SET code='2222222' WHERE active=1", [])?;
        assert!(db.code(PONG).is_err());
        db.rollback(PONG)?;
        assert_eq!(db.code(PONG)?, "");
        assert!(db.rollback(PONG).is_err());
        drop(db);
        std::fs::remove_file(dir.join("strategies.sqlite3"))?;
        if dir.join("wasm").exists() {
            std::fs::remove_dir_all(dir.join("wasm"))?;
        }
        std::fs::remove_dir(dir)?;
        Ok(())
    }
}
