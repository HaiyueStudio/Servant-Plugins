//! Shared between Mini and desktop. Never spawn an unapproved executable during discovery.
use crate::{
    depot::{Package, Review, Store, Ticket},
    package_files::regular,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    thread::{self, JoinHandle},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
pub type Repair = fn(&Value) -> Result<Value>;
pub const FIRST: usize = 20000;
enum Action {
    Edition(crate::depot::Edition, bool),
    Research,
    Compare(bool),
    Long,
    Preference(i64),
    Nominate,
    History,
    Rate(usize),
    Growth,
    Stars,
    Graph,
    Course(u8),
    Practice(Option<bool>),
    Generate(String),
    Pending(String),
    Discard(String),
    Inspect(PathBuf),
    Activate(String, bool),
    Disable,
    Remove(String),
    Review,
    Revert(bool),
    Command(Value),
    Log,
}
enum Output {
    Candidate(Box<Ticket>),
    Preview(Box<Package>),
    Ready(Box<Review>),
    Changed(String),
}
#[derive(Default)]
pub struct Panel {
    items: Vec<Action>,
    owner: String,
    task: Option<JoinHandle<Result<Output>>>,
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn say(hwnd: HWND, text: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(text).as_ptr(),
            wide("海月 · 插件管理").as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
pub fn confirm(h: HWND, text: &str) -> bool {
    unsafe {
        MessageBoxW(
            h,
            wide(text).as_ptr(),
            wide("海月 · 请确认").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
    }
}
pub fn line(m: HMENU, flags: u32, id: usize, text: &str) {
    unsafe {
        AppendMenuW(m, flags, id, wide(&text.replace('&', "&&")).as_ptr());
    }
}
pub fn sub(parent: HMENU, name: &str) -> HMENU {
    let m = unsafe { CreatePopupMenu() };
    line(parent, MF_POPUP, m as usize, name);
    m
}
impl Panel {
    pub fn generate_with(
        &mut self,
        name: &str,
        actor: &str,
        repair: Option<Repair>,
    ) -> Result<String> {
        ensure!(!self.busy(), "服务管理正在运行");
        let root = std::env::current_exe()?.with_file_name("game-kits");
        let options = Store::open()?.kit_names(&root);
        let Some((id, title, _)) = options.iter().find(|(id, t, _)| {
            name == id
                || name.eq_ignore_ascii_case(t)
                || matches!(
                    (name, id.as_str()),
                    ("水墨弹球" | "Ink Pinball" | "墨游", "local.ink")
                        | ("纸上弹球" | "Notebook Pinball" | "pinball", "local.paper")
                        | ("魔方" | "Cube" | "rubiks-cube", "local.cube")
                        | ("训练场" | "Arena" | "ak47-range", "local.arena")
                        | ("水果忍者" | "切水果" | "Fruit Ninja", "local.fruit")
                        | ("霓虹赛车" | "Neon Circuit", "local.race")
                        | ("重力迷宫", "local.maze")
                        | ("空袭", "local.strike")
                )
        }) else {
            return Ok(format!(
                "本机可用游戏模板为 {}。输入「自主开发陪玩插件 游戏名」。",
                options
                    .iter()
                    .map(|(_, t, _)| t.clone())
                    .collect::<Vec<_>>()
                    .join("、")
            ));
        };
        ensure!(
            repair.is_none() || matches!(id.as_str(), "local.maze" | "local.strike" | "local.ink"),
            "仅重力迷宫、墨游和空袭支持 AI 字段修复"
        );
        let action = if matches!(
            id.as_str(),
            "local.race"
                | "local.fruit"
                | "local.arena"
                | "local.cube"
                | "local.paper"
                | "local.jigsaw"
                | "local.glass"
                | "local.maze"
                | "local.strike"
                | "local.ink"
        ) {
            "分析源码、编译适配器、训练策略"
        } else {
            "生成候选"
        };
        let id = id.clone();
        self.owner = actor.to_owned();
        let actor = actor.to_owned();
        self.task = Some(thread::spawn(move || Self::submit(&id, &actor, repair)));
        Ok(format!(
            "正在为《{title}》{action}并离线试玩。通过后会放入本地待审列表，等你批准。"
        ))
    }
    fn submit(id: &str, actor: &str, repair: Option<Repair>) -> Result<Output> {
        let t = Store::open()?.submit_with(
            &std::env::current_exe()?.with_file_name("game-kits"),
            id,
            actor,
            repair,
        )?;
        Ok(Output::Changed(format!(
            "已提交到本地待审列表，尚未启用。请从「审查并安装候选」批准。\n{}",
            t.summary()
        )))
    }
    pub fn busy(&self) -> bool {
        self.task.is_some()
    }
    fn item(&mut self, parent: HMENU, label: &str, a: Action) {
        line(parent, MF_STRING, FIRST + self.items.len(), label);
        self.items.push(a);
    }
    pub fn build(&mut self, parent: HMENU, mini: bool, playing: bool) -> Result<()> {
        self.items.clear();
        let m = sub(parent, "服务管理与策略改进");
        if self.busy() {
            line(m, MF_GRAYED, 0, "正在验证，请稍候…");
            return Ok(());
        }
        let store = Store::open()?;
        self.item(m, "陪玩成长中心…", Action::Growth);
        self.item(m, "陪玩研究中心…", Action::Research);
        self.item(m, "技能星图…", Action::Stars);
        self.item(m, "跨游戏技能图谱…", Action::Graph);
        let route = store.selected()?;
        if let Some(r) = &route {
            line(m, MF_GRAYED, 0, &format!("当前 · {} {}", r.id, r.version));
            let editions = store.editions(r)?;
            if !playing && !editions.is_empty() {
                let compare = sub(m, "个人策略自动对照");
                self.item(compare, "长期对照 · 12 局与自动降级…", Action::Long);
                let prefs = sub(m, "陪玩偏好与询问");
                for (v, t) in [
                    (0, "自适应"),
                    (2, "稳健"),
                    (3, "迅捷"),
                    (-2, "关闭主动询问"),
                    (-1, "恢复主动询问"),
                ] {
                    self.item(prefs, t, Action::Preference(v));
                }
                self.item(compare, "四局对照与自动降级…", Action::Compare(true));
                self.item(compare, "按画像选择对照策略…", Action::Nominate);
                self.item(compare, "关闭自动对照", Action::Compare(false));
                self.item(m, "查看本角色策略战绩…", Action::History);
                let versions = sub(m, "游戏版本库 · 所有角色");
                let strategy = sub(m, "历史策略 · 仅本角色");
                self.item(
                    strategy,
                    "解除固定，使用当前版本",
                    Action::Edition(
                        editions
                            .iter()
                            .find(|e| e.hash == r.hash)
                            .context("版本列表变化")?
                            .clone(),
                        true,
                    ),
                );
                for group in editions.chunks(16) {
                    let page = |p| {
                        if editions.len() > 16 {
                            sub(
                                p,
                                &format!(
                                    "{} … {}",
                                    group[0].version,
                                    group.last().unwrap().version
                                ),
                            )
                        } else {
                            p
                        }
                    };
                    let all = page(versions);
                    let one = page(strategy);
                    for e in group {
                        let label = format!(
                            "{} · {}",
                            e.version,
                            e.hash.chars().take(8).collect::<String>()
                        );
                        if e.hash == r.hash {
                            line(all, MF_GRAYED, 0, &format!("{label} · 当前"));
                            continue;
                        }
                        self.item(all, &label, Action::Edition(e.clone(), false));
                        self.item(one, &label, Action::Edition(e.clone(), true));
                    }
                }
                let feedback = sub(m, "评价最近一局");
                for (i, label) in ["撤销评价", "配合很好", "需要改进", "稳一点", "快一点"]
                    .iter()
                    .enumerate()
                {
                    if i < 3 || r.id == "local.arena" {
                        self.item(feedback, label, Action::Rate(i));
                    }
                }
                self.item(m, "长期记忆与研究进度", Action::Practice(None));
            }
            if r.policy {
                if playing {
                    let f = sub(m, "纠正上一次自动配合");
                    for i in 0..5 {
                        self.item(
                            f,
                            &format!("应选第 {} 条航道", i + 1),
                            Action::Command(json!({"op":"correction","preferred":i})),
                        );
                    }
                    self.item(
                        m,
                        "自动 / 手动接管",
                        Action::Command(json!({"op":"takeover"})),
                    );
                    self.item(m, "自动 / 锁定策略", Action::Command(json!({"op":"lock"})));
                }
                self.item(m, "离线生成并比较策略…", Action::Review);
                self.item(m, "恢复上次策略…", Action::Revert(false));
                self.item(m, "清除此角色的纠正与策略…", Action::Revert(true));
            }
            self.item(
                m,
                if mini {
                    "停用当前服务"
                } else {
                    "切回原有陪玩配置"
                },
                Action::Disable,
            );
        }
        let kits = store.kit_names(&std::env::current_exe()?.with_file_name("game-kits"));
        if !kits.is_empty() {
            let lab = sub(m, "自主开发陪玩插件");
            for (id, name, goal) in kits {
                if playing {
                    if route.as_ref().is_some_and(|r| r.id == id) {
                        self.item(
                            lab,
                            &format!("记录偏好 · {goal}…"),
                            Action::Command(json!({"op":"learn"})),
                        );
                        if id != "local.race"
                            && id != "local.fruit"
                            && id != "local.arena"
                            && id != "local.cube"
                            && id != "local.paper"
                        {
                            self.item(
                                lab,
                                &format!("记录相反偏好 · 不{goal}…"),
                                Action::Command(json!({"op":"learn","reverse":true})),
                            );
                        }
                        self.item(
                            lab,
                            "自动 / 锁定初始策略",
                            Action::Command(json!({"op":"lock"})),
                        );
                    }
                } else {
                    let p = sub(lab, &name);
                    self.item(p, "生成、测试并提交候选", Action::Generate(id.clone()));
                    self.item(p, "审查并安装候选…", Action::Pending(id.clone()));
                    self.item(p, "丢弃待审候选…", Action::Discard(id.clone()));
                    if route.as_ref().is_some_and(|r| r.id == id) {
                        if matches!(
                            id.as_str(),
                            "local.strike"
                                | "local.ink"
                                | "local.maze"
                                | "local.race"
                                | "local.fruit"
                                | "local.arena"
                                | "local.cube"
                                | "local.paper"
                        ) {
                            if matches!(id.as_str(), "local.race" | "local.fruit" | "local.arena") {
                                let styles = sub(p, "本角色训练风格");
                                for (i, name) in
                                    ["角色默认", "均衡", "稳健", "迅捷"].iter().enumerate()
                                {
                                    self.item(styles, name, Action::Course(i as u8));
                                }
                                if id == "local.race" {
                                    self.item(p, "返回云端港湾", Action::Course(4));
                                    self.item(p, "进入反应堆回廊", Action::Course(5));
                                }
                            }
                            self.item(p, "查看多局复盘", Action::Practice(None));
                            self.item(p, "开启本角色离线自学", Action::Practice(Some(true)));
                            self.item(p, "关闭本角色离线自学", Action::Practice(Some(false)));
                        }
                        self.item(p, "清除此角色的偏好与策略…", Action::Revert(true));
                    }
                }
            }
            if playing {
                line(lab, MF_GRAYED, 0, "结束对局后可开发或审查候选");
            }
        }
        let install = sub(m, "从本机安装或升级…");
        if let Some(dir) = crate::adapters::native("orbital.relay", "provider")? {
            self.item(install, "轨道接力 · 已下载", Action::Inspect(dir));
        }
        let root = std::env::current_exe()?.with_file_name("game-providers");
        if regular(&root, true).is_ok() {
            let mut folders = std::fs::read_dir(&root)?
                .flatten()
                .filter(|e| regular(&e.path(), true).is_ok())
                .take(64)
                .map(|e| e.path())
                .collect::<Vec<_>>();
            folders.sort();
            for dir in folders {
                let name = dir.file_name().unwrap().to_string_lossy().into_owned();
                self.item(install, &name, Action::Inspect(dir));
            }
        }
        if mini {
            let original = std::env::current_exe()?
                .with_file_name("capabilities")
                .join("haiyue.partner");
            if regular(&original, true).is_ok() {
                self.item(install, "原版陪玩 · 16 款", Action::Inspect(original));
            }
        }
        line(
            install,
            MF_GRAYED,
            0,
            "将解压的插件目录放到程序旁 game-providers",
        );
        for (id, v, prior, bad) in store.list()? {
            let p = sub(
                m,
                &format!("{id} · {v}{}", if bad { " · 已隔离" } else { "" }),
            );
            if !bad {
                self.item(p, "切换到此服务", Action::Activate(id.clone(), false));
            }
            if prior {
                self.item(p, "回退程序和数据…", Action::Activate(id.clone(), true));
            }
            self.item(p, "卸载所有版本…", Action::Remove(id));
        }
        self.item(m, "查看最近一次验证或改进", Action::Log);
        Ok(())
    }
    pub fn choose(
        &mut self,
        h: HWND,
        id: usize,
        actor: &str,
        playing: bool,
    ) -> Result<Option<Value>> {
        ensure!(
            !self.busy() && (FIRST..FIRST + self.items.len()).contains(&id),
            "菜单过期"
        );
        let action = self.items.swap_remove(id - FIRST);
        match &action {
            Action::Command(p) => {
                ensure!(playing);
                if p["op"] == "learn"
                    && !confirm(
                        h,
                        "记录上一自动动作的可选特征和奖励，用于当前角色下一次离线开发？只保留最近一份。",
                    )
                {
                    return Ok(None);
                }
                if p["op"] == "correction"
                    && !confirm(
                        h,
                        "只保存上一回合的航道、奖励、危险标记与这次纠正，供当前角色本地比较。不会自动启用新策略。继续？",
                    )
                {
                    return Ok(None);
                }
                return Ok(Some(p.clone()));
            }
            Action::Stars => {
                Store::open()?.show_stars(actor)?;
                return Ok(None);
            }
            Action::Graph => {
                say(h, &Store::open()?.skill_graph(actor)?);
                return Ok(None);
            }
            Action::Growth => {
                Store::open()?.show_growth(actor)?;
                return Ok(None);
            }
            Action::Course(code) => {
                ensure!(!playing);
                say(h, &Store::open()?.course_setting(actor, *code)?);
                return Ok(None);
            }
            Action::Practice(toggle) => {
                say(h, &Store::open()?.review_play(actor, *toggle)?);
                return Ok(None);
            }
            Action::Research => {
                Store::open()?.show_research(actor)?;
                return Ok(None);
            }
            Action::History => {
                say(h, &Store::open()?.strategy_history(actor)?);
                return Ok(None);
            }
            Action::Log => {
                say(h, &Store::open()?.last_for(actor));
                return Ok(None);
            }
            _ => ensure!(!playing, "请先停止本局，再管理服务或比较策略。"),
        }
        let warning = match &action {
            Action::Nominate => {
                "从已批准且实玩至少两局的不同个人策略中，选择适配分最高的兼容对照，按当前设置开启对照与自动降级。继续？"
            }
            Action::Long => {
                "交替使用两个已批准策略，完成 12 局后按配对优势区间及安全记录判断是否自动降级。继续？"
            }
            Action::Compare(true) => {
                "开启后，会交替使用本角色两个已批准的策略。每次重新启动游戏收集一局，两组都明显退步时自动固定到对照策略。继续？"
            }
            Action::Edition(_, false) => {
                "切换所有角色的游戏版本与该版本的策略。长期记录保留，旧候选将失效。继续？"
            }
            Action::Edition(_, true) => {
                "只切换本角色策略。历史版本无个人策略时用初始策略。固定期间暂停研究，选择当前版本可解除。继续？"
            }
            Action::Discard(_) => "丢弃当前角色的待审包？",
            Action::Remove(_) => "将移除该提供者的所有版本、纠正样本与策略。继续？",
            Action::Activate(_, true) => "切回上一版及其数据快照。新版本期间的改进不会合并。继续？",
            Action::Revert(true) => "清除此角色在该服务全部版本的策略、反馈、长期记忆与研究记录？",
            Action::Revert(false) => "恢复上一版策略？",
            _ => "",
        };
        if !warning.is_empty() && !confirm(h, warning) {
            return Ok(None);
        }
        self.owner = actor.to_owned();
        let actor = actor.to_string();
        self.task = Some(thread::spawn(move || {
            let mut s = Store::open()?;
            match action {
                Action::Edition(e, personal) => s.switch_edition(&e, &actor, personal)?,
                Action::Nominate => return Ok(Output::Changed(s.nominate(&actor)?)),
                Action::Preference(v) => return Ok(Output::Changed(s.play_preference(&actor, v)?)),
                Action::Long => return Ok(Output::Changed(s.long_study(&actor)?)),
                Action::Compare(on) => return Ok(Output::Changed(s.compare(&actor, on)?)),
                Action::Rate(code) => return Ok(Output::Changed(s.rate_play(&actor, code)?)),
                Action::Generate(id) => return Self::submit(&id, &actor, None),
                Action::Pending(id) => {
                    return Ok(Output::Candidate(Box::new(
                        s.pending(&id, &actor)?.context("当前角色没有待审候选")?,
                    )));
                }
                Action::Discard(id) => s.discard(&id, &actor)?,
                Action::Inspect(path) => {
                    return Ok(Output::Preview(Box::new(Package::inspect(&path)?)));
                }
                Action::Activate(id, back) => s.select(Some(&id), back)?,
                Action::Disable => s.select(None, false)?,
                Action::Remove(id) => s.remove(&id)?,
                Action::Review => return Ok(Output::Ready(Box::new(s.review(&actor)?))),
                Action::Revert(forget) => s.revert(&actor, forget)?,
                _ => unreachable!(),
            }
            Ok(Output::Changed("操作完成，服务和策略已刷新。".into()))
        }));
        Ok(None)
    }
    pub fn tick(&mut self, h: HWND, actor: &str, playing: bool) -> Result<bool> {
        if !self.task.as_ref().is_some_and(|j| j.is_finished()) {
            return Ok(false);
        }
        if self.owner != actor {
            self.task.take();
            return Ok(false);
        }
        let result = self
            .task
            .take()
            .unwrap()
            .join()
            .map_err(|_| anyhow::anyhow!("管理任务异常"))??;
        match result {
            Output::Changed(s) => {
                say(h, &s);
                return Ok(true);
            }
            Output::Candidate(t) => {
                ensure!(!playing && t.matches_actor(actor), "角色或对局状态变化");
                if confirm(h, &format!("{}\n\n批准安装并切换到这个版本？", t.summary()))
                {
                    let actor = actor.to_owned();
                    self.task = Some(thread::spawn(move || {
                        let r = Store::open()?.approve_ticket(&t, &actor)?;
                        Ok(Output::Changed(format!(
                            "已批准并启用 {} {}。",
                            r.id, r.version
                        )))
                    }));
                }
            }
            Output::Preview(p) => {
                ensure!(!p.generated, "请通过自主开发的待审列表批准");
                ensure!(!playing, "已有游戏，取消安装");
                let digest = p.hash.clone();
                if confirm(
                    h,
                    &format!(
                        "安装或升级 {} {} 并设为当前服务？\n权限 {}\n数据版本 {}\nSHA-256 {}\n\n{}。确认后将运行契约探测，成功才切换。",
                        p.id,
                        p.version,
                        p.manifest["permissions"],
                        p.schema,
                        digest,
                        if p.pinned {
                            "发行版固定指纹程序，以当前用户权限运行"
                        } else {
                            "使用 Windows AppContainer，不授予网络能力，限制为单进程和 256 MiB 内存"
                        }
                    ),
                ) {
                    self.task = Some(thread::spawn(move || {
                        let r = Store::open()?.install(*p, &digest)?;
                        Ok(Output::Changed(format!(
                            "已启用 {} {}，共 {} 款游戏。",
                            r.id,
                            r.version,
                            r.catalog.games.len()
                        )))
                    }));
                }
            }
            Output::Ready(review) => {
                let r = &review.report;
                let summary = format!(
                    "当前角色 · 自动配合\n纠正命中 {}/{} → {}/{}\n避险权重 {} → {}，让道权重 {} → {}\n保留集命中 {} → {} / {}，新增失败 {}，手动或锁定变化 {}。\n不增加权限，不替换可执行程序。",
                    r.before,
                    r.examples,
                    r.after,
                    r.examples,
                    r.current.avoid,
                    r.proposed.avoid,
                    r.current.yield_lane,
                    r.proposed.yield_lane,
                    r.held_before,
                    r.held_after,
                    r.retained,
                    r.regressions,
                    r.mode_changes
                );
                if !r.passed {
                    say(h, &format!("{summary}\n未改善或出现退步，保留原策略。"))
                } else if !playing
                    && confirm(h, &format!("{summary}\n批准用于下局？可恢复上次策略。"))
                {
                    let actor = actor.to_string();
                    self.task = Some(thread::spawn(move || {
                        Store::open()?
                            .approve(*review, &actor)
                            .context("批准失效")?;
                        Ok(Output::Changed("策略已更新，下局生效。".into()))
                    }));
                }
            }
        }
        Ok(false)
    }
}
