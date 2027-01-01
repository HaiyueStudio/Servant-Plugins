//! The UI never waits for game IPC. A new channel pair is a new instance epoch.
pub use crate::wire::Winner;
use crate::{
    arcade::key,
    bridge::token,
    capability::{self, State},
    memory::Memory,
    wire::{Entry, Snapshot},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
#[derive(Default)]
pub struct Display {
    pub playing: bool,
    pub training: bool,
    pub ended: bool,
    pub winner: Option<Winner>,
    pub target: Option<(HWND, crate::gesture::Motion)>,
    pub callout: Option<String>,
    pub lesson: Option<String>,
}
type GameReply = (u32, Snapshot, Option<crate::drivers::Feedback>);
struct Link {
    tx: mpsc::SyncSender<Value>,
    rx: mpsc::Receiver<Result<GameReply>>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl Link {
    fn start(
        provider: Option<crate::depot::Route>,
        actor: String,
        driver: Option<String>,
    ) -> Result<Self> {
        let (tx, pending) = mpsc::sync_channel::<Value>(1);
        let (send, rx) = mpsc::sync_channel(2);
        let cancel = Arc::<AtomicBool>::default();
        let stop = cancel.clone();
        let thread = std::thread::Builder::new()
            .name("game.session".into())
            .spawn(move || {
                let worker = || -> Result<()> {
                    if let Some(game) = driver {
                        let mut d =
                            crate::drivers::Driver::connect(&game, &actor, stop.clone(), false)?;
                        while let Ok(p) = pending.recv() {
                            if stop.load(Ordering::Acquire) {
                                break;
                            }
                            let (reply, feedback) = d.request(p)?;
                            if send.send(Ok((d.pid(), reply, feedback))).is_err() {
                                break;
                            }
                        }
                        return Ok(());
                    }
                    if let Some(r) = provider {
                        let mut client = crate::depot::Session::open(r, actor, stop.clone())?;
                        while let Ok(p) = pending.recv() {
                            if stop.load(Ordering::Acquire) {
                                break;
                            }
                            let data = client.request(p)?;
                            if send.send(Ok((client.pid(), data, None))).is_err() {
                                break;
                            }
                        }
                        return Ok(());
                    }
                    let mut client = capability::connect(stop.clone())?;
                    while let Ok(p) = pending.recv() {
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                        let reply = client.call(p)?;
                        let data: Snapshot = serde_json::from_value(reply)?;
                        if send.send(Ok((client.pid(), data, None))).is_err() {
                            break;
                        }
                    }
                    Ok(())
                };
                if let Err(e) = worker() {
                    let _ = send.try_send(Err(e));
                }
            })?;
        Ok(Self {
            tx,
            rx,
            cancel,
            thread: Some(thread),
        })
    }
}
struct Lease {
    owner: String,
    grant: String,
    game: crate::arcade::Game,
    saved: Option<String>,
}
#[derive(Default)]
pub struct Tools {
    pub state: State,
    pub providers: std::cell::RefCell<crate::provider_menu::Panel>,
    actor: String,
    link: Option<Link>,
    retired: Vec<JoinHandle<()>>,
    session: String,
    cmd: u64,
    queue: std::collections::VecDeque<Value>,
    busy: bool,
    pending: bool,
    latest: Snapshot,
    pid: u32,
    at: Option<Instant>,
    ack: u64,
    celebrated: u64,
    winner: Option<Winner>,
    lease: Option<Lease>,
    pub quiet_tactics: bool,
    frames: u32,
    seed: Option<Winner>,
    seeded: bool,
    closing: bool,
}
impl Drop for Tools {
    fn drop(&mut self) {
        self.clear();
        for h in self.retired.drain(..) {
            let _ = h.join();
        }
    }
}
impl Tools {
    pub fn clear(&mut self) {
        if let Some(mut link) = self.link.take() {
            link.cancel.store(true, Ordering::Release);
            self.retired.push(link.thread.take().unwrap());
        }
        self.queue.clear();
        self.latest = Snapshot::default();
        self.busy = false;
        self.pending = false;
        self.frames = 0;
        self.winner = None;
        self.seed = None;
        self.seeded = false;
        self.lease = None;
        self.at = None;
        self.ack = 0;
        self.celebrated = 0;
        self.closing = false;
    }
    pub fn revoke(&mut self) {
        self.clear();
        self.state.catalog = Default::default();
        self.state.game.enabled = false;
    }
    pub fn stop_learning(&mut self) {
        if self.lease.take().is_some() && self.link.is_some() {
            let _ = self.command(json!({"op":"revoke"}));
        }
    }
    pub fn managing_session(&self) -> bool {
        self.has_game() || self.latest.training || !self.queue.is_empty()
    }
    pub fn has_game(&self) -> bool {
        self.pending || self.latest.open
    }
    pub fn list(&self) -> &[Entry] {
        &self.state.catalog.games
    }
    pub fn enabled(&self) -> Result<()> {
        ensure!(
            self.state.game.enabled && !self.list().is_empty(),
            "暂无可玩游戏，请输入 /play 可用游戏 或 /play 安装游戏 pong。"
        );
        Ok(())
    }
    pub(crate) fn command(&mut self, mut p: Value) -> Result<()> {
        self.enabled()?;
        ensure!(self.queue.len() < 8 && !self.closing, "请稍后重试");
        if self.link.is_none() {
            self.session = token()?;
            ensure!(!self.providers.borrow().busy(), "正在切换陪玩服务");
            if self.state.provider.is_some() {
                ensure!(p["op"] == "start", "请先开局。第三方服务不提供原版实验室");
            }
            self.link = Some(Link::start(
                self.state.provider.as_deref().cloned(),
                self.actor.clone(),
                p["game"]
                    .as_str()
                    .filter(|id| self.state.drivers.iter().any(|g| g == id))
                    .map(String::from),
            )?);
        }
        self.cmd += 1;
        p["command_id"] = json!(self.cmd);
        p["session"] = json!(self.session);
        self.queue.push_back(p);
        Ok(())
    }
    pub fn start_cli(&mut self, db: Option<&Memory>) -> Result<()> {
        self.enabled()?;
        let g = std::env::args()
            .skip(2)
            .find_map(|s| {
                s.strip_prefix("--")
                    .and_then(|v| self.state.catalog.lookup(v))
            })
            .unwrap_or(&self.list()[0])
            .clone();
        self.play(db, &g, "guard", false)
    }
    pub fn play(
        &mut self,
        db: Option<&Memory>,
        g: &Entry,
        spec: &str,
        explicit: bool,
    ) -> Result<()> {
        self.enabled()?;
        ensure!(!self.has_game(), "已有对局，请先停止陪玩。");
        self.actor = db
            .map(|m| m.scope.clone())
            .unwrap_or_else(|| "offline".into());
        let mut spec = spec.to_owned();
        let mut lease = None;
        let mut prior = None;
        if g.adaptive
            && matches!(
                spec.as_str(),
                "guard" | "press" | "race-guard" | "race-press"
            )
        {
            if explicit {
                spec = format!("locked-{spec}")
            } else if let Some(m) = db
                && let Some(k) = key(&g.id)
                && m.learns_play()?
            {
                let style = m.opening(k)?;
                spec = if spec.starts_with("race-") {
                    format!("race-{style}")
                } else {
                    style.into()
                };
                prior = m.team_wire(k)?;
                lease = Some(Lease {
                    owner: m.scope.clone(),
                    grant: token()?,
                    game: k,
                    saved: None,
                });
            }
        }
        self.command(json!({"op":"start","game":g.id,"spec":spec,"prior":prior,"lease":lease.as_ref().map(|l|&l.grant)}))?;
        self.pending = true;
        self.lease = lease;
        Ok(())
    }
    pub fn menu(&mut self, db: Option<&Memory>, id: usize) -> Result<()> {
        let i = if id >= 400 { id - 400 } else { (id - 300) / 2 };
        let g = self.list().get(i).context("游戏已移除")?.clone();
        self.play(
            db,
            &g,
            if id < 400 && id % 2 == 1 {
                "press"
            } else {
                "guard"
            },
            id < 400 && g.tactical,
        )
    }
    pub fn pause(&mut self) -> Result<()> {
        ensure!(self.has_game(), "目前没有对局");
        self.command(json!({"op":"pause"}))
    }
    pub fn resume(&mut self) -> Result<()> {
        self.command(json!({"op":"resume"}))?;
        self.pending = true;
        Ok(())
    }
    pub fn stop(&mut self) {
        if self.has_game() && self.command(json!({"op":"stop"})).is_ok() {
            self.closing = true;
        } else {
            self.clear()
        }
    }
    pub fn issue_order(&mut self, order: crate::tactics::Order) -> Result<String> {
        self.enabled()?;
        ensure!(self.has_game(), "请先开始陪玩。");
        self.command(json!({"op":"order","order":order}))?;
        Ok("正在传达战术。".into())
    }
    pub fn scene(&mut self) -> Result<String> {
        self.command(json!({"op":"scene"}))?;
        Ok("正在查看战况。".into())
    }
    pub fn save_play(&mut self, db: &Memory) -> Result<()> {
        if let Some(l) = &mut self.lease {
            if l.owner != db.scope || !db.learns_play()? {
                self.stop_learning();
                return Ok(());
            }
            if let Some(r) = &self.latest.stats
                && self.latest.lease.as_ref() == Some(&l.grant)
            {
                ensure!(r.valid(), "无效统计");
                let stamp = serde_json::to_string(r)?;
                if l.saved.as_ref() != Some(&stamp) {
                    db.remember_play(l.game, r)?;
                    l.saved = Some(stamp);
                }
            }
        }
        Ok(())
    }
    pub fn tick(&mut self, db: Option<&Memory>) -> Result<Option<String>> {
        self.retired.retain(|h| !h.is_finished());
        if self.link.is_none() {
            return Ok(None);
        }
        let mut notice = None;
        if self.busy {
            let (pid, mut s, feedback) = match self.link.as_ref().unwrap().rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return Ok(None),
                Err(_) => bail!("陪玩已断开"),
                Ok(v) => v?,
            };
            ensure!(
                s.session == self.session
                    && s.seq > self.latest.seq
                    && s.round >= self.latest.round
                    && s.round > 0,
                "旧的游戏会话"
            );
            ensure!(
                s.target.is_none_or(|(_, m)| m.valid())
                    && s.stats.as_ref().is_none_or(|r| r.valid())
                    && [&s.notice, &s.callout, &s.lesson]
                        .iter()
                        .all(|s| s.as_ref().is_none_or(|t| t.len() <= 32768))
            );
            if let Some((id, w)) = s.outcome
                && id > self.ack
            {
                ensure!(id == self.ack + 1 && s.ended);
                self.ack = id;
                if self.celebrated != s.round {
                    self.winner = Some(w);
                    self.celebrated = s.round;
                }
            }
            if !self.closing
                && let (Some(m), Some(feedback)) = (db, feedback)
                && m.scope == self.actor
            {
                feedback.commit(m)?;
            }
            if s.seeded {
                self.seeded = true;
                self.seed = None;
            }
            self.busy = false;
            self.pid = pid;
            self.pending = self
                .queue
                .iter()
                .any(|x| x["op"] == "start" || x["op"] == "resume");
            notice = s.notice.take().filter(|n| !n.is_empty());
            if !s.open {
                self.closing = false;
                self.winner = None;
            }
            self.latest = s;
            self.at = Some(Instant::now());
            if let Some(m) = db {
                self.save_play(m)?;
            }
            if !self.has_game() && !self.latest.training && self.queue.is_empty() {
                self.clear();
                return Ok(notice);
            }
        }
        let p = if let Some(p) = self.queue.pop_front() {
            p
        } else {
            if self
                .at
                .is_some_and(|i| i.elapsed() < Duration::from_millis(8))
            {
                return Ok(notice);
            }
            json!({"op":"poll","session":self.session,"after":self.latest.seq,"ack":self.ack,"frames":self.frames,"seed":self.seed})
        };
        self.link
            .as_ref()
            .unwrap()
            .tx
            .try_send(p)
            .map_err(|_| anyhow::anyhow!("陪玩会话失联"))?;
        self.busy = true;
        Ok(notice)
    }
    pub fn seed_duel(&mut self, w: Winner) -> Result<bool> {
        if self.seeded {
            self.seeded = false;
            return Ok(true);
        }
        self.seed = Some(w);
        Ok(false)
    }
    pub fn test_step(&mut self, frames: u32) -> bool {
        self.frames = frames;
        self.latest.done
    }
    pub fn display(&mut self, notify: bool) -> Display {
        if self
            .at
            .is_none_or(|t| t.elapsed() > Duration::from_millis(800))
            || self.closing
        {
            return Display::default();
        }
        let s = &self.latest;
        let target = s.target.and_then(|(handle, m)| unsafe {
            let h = handle as HWND;
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            (pid == self.pid
                && pid != 0
                && IsWindowVisible(h) != 0
                && IsIconic(h) == 0
                && GetAncestor(h, GA_ROOT) == h
                && (GetForegroundWindow() == h
                    || std::env::args().nth(1).as_deref() == Some("--buddy-test")))
            .then_some((h, m))
        });
        Display {
            playing: s.playing,
            training: s.training,
            ended: s.ended,
            winner: self.winner.take(),
            target,
            callout: if notify && !self.quiet_tactics {
                s.callout.clone()
            } else {
                None
            },
            lesson: if notify { s.lesson.clone() } else { None },
        }
    }
}

const PLAY: &[&str] = &["陪我玩一局", "陪我玩", "一起玩", "陪玩 ", "制作关卡"];
const LAB: &[(&str, &str)] = &[
    ("Rust开发算法", "rust"),
    ("Rust 开发算法", "rust"),
    ("rust开发算法", "rust"),
    ("自主开发算法", "rust"),
    ("AI开发算法", "design"),
    ("AI 开发算法", "design"),
    ("复现实验", "reproduce"),
    ("开发算法", "train"),
    ("训练算法", "train"),
    ("优化算法", "train"),
    ("迭代算法", "train"),
    ("持续优化", "improve"),
    ("训练记录", "history"),
    ("查看算法", "status"),
    ("回滚算法", "undo"),
    ("Rust复现实验", "sample"),
];
pub(crate) fn codex_fields(d: &Value) -> Result<Value> {
    use crate::conversation::{Request, Session, Update};
    let session = Session::new("你负责 TypeScript 游戏适配器的字段匹配。仅返回 JSON。".into())?;
    let formula = if d["family"] == "pinball" {
        "额外生成 predictX 和 predictY 两个字符串字段，分别为匀速水平、恒定竖直加速度的质点经过 t 秒后的位置表达式。变量 x y 是起点，vx vy 是初速度，g 是带符号的竖直加速度。仅用加法、乘法、除以 2 和括号，显式相乘。"
    } else {
        ""
    };
    session.send(Request{input:format!("将 TS2339 中每个语义角色映射到 available 中唯一对应的实际成员名。{formula}只输出一层 JSON 对象，不带解释。{d}"),memory:None})?;
    let until = std::time::Instant::now() + std::time::Duration::from_secs(55);
    loop {
        match session
            .updates
            .recv_timeout(until.saturating_duration_since(std::time::Instant::now()))?
        {
            Update::Answer(s) => {
                return Ok(serde_json::from_str(
                    s.trim()
                        .trim_start_matches("```json")
                        .trim_matches('`')
                        .trim(),
                )?);
            }
            Update::Error(e) => bail!("{e}"),
            Update::Cancelled => bail!("取消字段修复"),
            _ => {}
        }
    }
}
impl Tools {
    pub fn route(
        &mut self,
        s: &str,
        m: &Memory,
        confirm: impl FnOnce(&str) -> bool,
    ) -> Result<Option<(String, bool)>> {
        if matches!(s, "陪玩研究中心" | "打开陪玩研究中心") {
            crate::depot::Store::open()?.show_research(&m.scope)?;
            return Ok(Some(("已打开当前角色的陪玩研究中心。".into(), false)));
        }
        if s == "按画像选择对照策略" {
            ensure!(self.link.is_none(), "请先结束对局");
            return Ok(Some((
                crate::depot::Store::open()?.nominate(&m.scope)?,
                false,
            )));
        }
        if s == "开启长期陪玩对照" {
            ensure!(self.link.is_none(), "请先结束对局");
            return Ok(Some((
                crate::depot::Store::open()?.long_study(&m.scope)?,
                false,
            )));
        }
        if let Some(cmd) = s.strip_prefix("陪玩偏好") {
            ensure!(self.link.is_none(), "请先结束对局");
            let mode = match cmd.trim() {
                "稳健" => 2,
                "迅捷" => 3,
                "自适应" => 0,
                "关闭询问" => -2,
                "恢复询问" => -1,
                _ => anyhow::bail!("可选稳健、迅捷、自适应、关闭询问、恢复询问"),
            };
            return Ok(Some((
                crate::depot::Store::open()?.play_preference(&m.scope, mode)?,
                false,
            )));
        }
        if matches!(s, "开启陪玩对照" | "关闭陪玩对照") {
            ensure!(self.link.is_none(), "请先结束对局");
            return Ok(Some((
                crate::depot::Store::open()?.compare(&m.scope, s == "开启陪玩对照")?,
                false,
            )));
        }
        if matches!(s, "陪玩画像" | "陪玩对照") {
            return Ok(Some((
                crate::depot::Store::open()?.research_status(&m.scope)?,
                false,
            )));
        }
        if matches!(s, "陪玩版本库" | "陪玩策略库") {
            return Ok(Some((
                crate::depot::Store::open()?.strategy_history(&m.scope)?,
                false,
            )));
        }
        if let Some(text) = s.strip_prefix("陪玩反馈") {
            ensure!(self.link.is_none(), "请先结束本局，再评价最近的陪玩");
            let code = ["撤销", "配合很好", "需要改进", "稳一点", "快一点"]
                .iter()
                .position(|x| *x == text.trim())
                .context(
                    "请输入陪玩反馈 加 配合很好、需要改进、撤销。前线训练场还支持稳一点、快一点",
                )?;
            return Ok(Some((
                crate::depot::Store::open()?.rate_play(&m.scope, code)?,
                false,
            )));
        }
        if matches!(
            s,
            "陪玩长期记忆" | "陪玩研究状态" | "陪玩复盘" | "开启陪玩自学" | "关闭陪玩自学"
        ) {
            let toggle = match s {
                "开启陪玩自学" => Some(true),
                "关闭陪玩自学" => Some(false),
                _ => None,
            };
            return Ok(Some((
                crate::depot::Store::open()?.review_play(&m.scope, toggle)?,
                false,
            )));
        }
        if matches!(s, "陪玩成长中心" | "成长中心" | "陪玩技能树") {
            crate::depot::Store::open()?.show_growth(&m.scope)?;
            return Ok(Some(("已打开当前角色的陪玩成长中心。".into(), false)));
        }
        if matches!(s, "技能星图" | "陪玩技能星图") {
            crate::depot::Store::open()?.show_stars(&m.scope)?;
            return Ok(Some(("已打开当前角色的技能星图。".into(), false)));
        }
        if matches!(s, "技能图谱" | "陪玩技能图谱" | "跨游戏技能图谱") {
            return Ok(Some((
                crate::depot::Store::open()?.skill_graph(&m.scope)?,
                false,
            )));
        }
        if s == "陪玩技能库" {
            let skills = crate::depot::Store::open()?.learned_skills(&m.scope)?;
            return Ok(Some((
                if skills.is_empty() {
                    "这个角色还没有已批准的游戏技能。".into()
                } else {
                    skills.join("\n")
                },
                false,
            )));
        }
        let ai = s.strip_prefix("AI修复陪玩插件");
        if let Some(game) = ai.or_else(|| s.strip_prefix("自主开发陪玩插件")) {
            ensure!(!self.has_game(), "请先结束对局");
            if ai.is_some()
                && !confirm(
                    "向本机 Codex 发送游戏类别、缺失字段名和候选成员名进行匹配，墨游还将请求物理预测公式。继续吗？会使用订阅额度，不发送源码、聊天或记忆。",
                )
            {
                return Ok(Some(("已取消修复。".into(), false)));
            }
            let response = self.providers.borrow_mut().generate_with(
                game.trim(),
                &m.scope,
                ai.map(|_| codex_fields as crate::provider_menu::Repair),
            )?;
            return Ok(Some((response, false)));
        }
        let play = PLAY
            .iter()
            .find_map(|p| s.strip_prefix(p).map(|t| (*p, t.trim())));
        let lab = LAB
            .iter()
            .find_map(|(p, a)| s.strip_prefix(p).map(|t| (*a, t.trim())));
        if play.is_none()
            && lab.is_none()
            && !matches!(
                s,
                "陪玩"
                    | "开始陪玩"
                    | "陪玩列表"
                    | "游戏列表"
                    | "陪玩帮助"
                    | "游戏开发"
                    | "手动接管"
                    | "暂停陪玩"
                    | "暂停游戏"
                    | "继续游戏"
                    | "继续陪玩"
                    | "恢复陪玩"
                    | "停止陪玩"
                    | "结束陪玩"
                    | "取消训练"
                    | "取消开发算法"
            )
        {
            return Ok(None);
        }
        self.enabled()?;
        let mut opening = false;
        let msg = match s {
            "陪玩列表" | "游戏列表" => self
                .list()
                .iter()
                .map(|g| format!("- 陪我玩{} · {}", g.name, g.controls))
                .collect::<Vec<_>>()
                .join("\n"),
            "陪玩帮助" | "游戏开发" => self.state.catalog.help.clone(),
            "手动接管" => {
                ensure!(self.has_game(), "请先开启陪玩。");
                self.command(json!({"op":"takeover"}))?;
                "正在交接。".into()
            }
            "暂停陪玩" | "暂停游戏" => {
                self.pause()?;
                "正在暂停。".into()
            }
            "继续游戏" | "继续陪玩" | "恢复陪玩" => {
                self.resume()?;
                "正在继续对局。".into()
            }
            "停止陪玩" | "结束陪玩" => {
                self.stop();
                "正在结束陪玩。".into()
            }
            "取消训练" | "取消开发算法" => {
                self.command(json!({"op":"lab","action":"cancel"}))?;
                "正在取消训练。".into()
            }
            _ if lab.is_some() => {
                ensure!(
                    self.state.provider.is_none(),
                    "请在服务管理中使用当前提供者的策略改进功能"
                );
                let (action, title) = lab.unwrap();
                let g = self
                    .state
                    .catalog
                    .lookup(title)
                    .context("请指定已安装的游戏。")?;
                ensure!(
                    !self.state.drivers.contains(&g.id),
                    "独立驱动请使用 /play 训练游戏 加游戏名"
                );
                if !matches!(action, "status" | "history") {
                    let hint = match action {
                        "rust" => {
                            "最多请求 Codex 三轮，发送游戏规则、算法接口、候选及测试反馈，会消耗额度。"
                        }
                        "design" => "发起一次 Codex 请求，发送游戏规则和策略接口，会消耗额度。",
                        "undo" => "回滚上一版策略。",
                        _ => "仅在本机复测，不调用模型。",
                    };
                    if !confirm(&format!(
                        "{} · {s}\n{hint} 陪玩插件可编译和测试本地算法，通过后自动安装，下局生效。继续吗？",
                        g.name
                    )) {
                        return Ok(Some(("已取消。".into(), false)));
                    }
                }
                self.command(json!({"op":"lab","action":action,"game":g.id}))?;
                "已提交给陪玩实验室。".into()
            }
            _ => {
                let (prefix, title) = play.unwrap_or(("", ""));
                let custom = prefix == "制作关卡";
                let mut base = title
                    .trim_end_matches("进攻")
                    .trim_end_matches("防守")
                    .trim();
                let race = base.ends_with("双盘竞分");
                base = base
                    .trim_end_matches("双盘竞分")
                    .trim_end_matches("共盘对弈")
                    .trim();
                let g = if custom {
                    self.list()
                        .iter()
                        .find(|g| g.id == "tank-v1")
                        .context("请先安装 tank-battle")?
                } else if matches!(base, "" | "游戏") {
                    &self.list()[0]
                } else {
                    self.state
                        .catalog
                        .lookup(base)
                        .context("游戏未安装，请输入「陪玩列表」。")?
                }
                .clone();
                ensure!(!race || g.modes, "这款游戏没有双盘模式");
                let spec = if custom {
                    ensure!(
                        title.len() <= 80
                            && title
                                .chars()
                                .all(|c| c.is_ascii_digit() || " 进攻防守".contains(c)),
                        "关卡参数无效"
                    );
                    title.into()
                } else {
                    format!(
                        "{}{}",
                        if race { "race-" } else { "" },
                        if title.ends_with("进攻") {
                            "press"
                        } else {
                            "guard"
                        }
                    )
                };
                self.play(
                    Some(m),
                    &g,
                    &spec,
                    title.ends_with("进攻") || title.ends_with("防守"),
                )?;
                opening = true;
                format!("正在启动{}。", g.name)
            }
        };
        Ok(Some((msg, opening)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arcade::TANK, rhythm::Rhythm};
    #[test]
    fn only_a_valid_live_session_can_persist_feedback() -> Result<()> {
        let db = Memory::open(":memory:".as_ref(), "whale/A")?;
        db.play_command("开启陪玩学习")?;
        let deliver =
            |session: &str, seq: u64, closing: bool, actor: &str| -> Result<Option<String>> {
                let (tx, _pending) = mpsc::sync_channel(1);
                let (send, rx) = mpsc::sync_channel(1);
                let mut t = Tools::default();
                t.actor = actor.into();
                t.session = "live".into();
                t.busy = true;
                t.closing = closing;
                t.link = Some(Link {
                    tx,
                    rx,
                    cancel: Arc::default(),
                    thread: Some(std::thread::spawn(|| {})),
                });
                let scene = Snapshot {
                    session: session.into(),
                    seq,
                    round: 1,
                    ended: true,
                    done: true,
                    open: true,
                    phase: "ended".into(),
                    ..Snapshot::default()
                };
                send.send(Ok((
                    42,
                    scene,
                    Some(crate::drivers::Feedback::fixture(&db)?),
                )))
                .unwrap();
                t.tick(Some(&db))
            };
        assert!(deliver("old", 1, false, "whale/A").is_err());
        assert!(deliver("live", 0, false, "whale/A").is_err());
        deliver("live", 1, true, "whale/A")?;
        deliver("live", 1, false, "maple/A")?;
        assert!(!db.play_command("陪玩习惯")?.contains("fixture"));
        deliver("live", 1, false, "whale/A")?;
        assert!(db.play_command("陪玩习惯")?.contains("fixture v1 · 1 局"));
        Ok(())
    }
    #[test]
    fn lease_cannot_cross_project_actor_or_reenable() -> Result<()> {
        let db = Memory::open(":memory:".as_ref(), "whale/A")?;
        let other = Memory::open(":memory:".as_ref(), "maple/A")?;
        for m in [&db, &other] {
            m.play_command("开启陪玩学习")?;
        }
        let mut t = Tools::default();
        let grant = || Lease {
            owner: "whale/A".into(),
            grant: "grant".into(),
            game: TANK,
            saved: None,
        };
        t.lease = Some(grant());
        t.latest.stats = Some(Rhythm {
            bias: 75,
            count: 7,
            locked: false,
            profile: None,
        });
        t.latest.lease = Some("old".into());
        t.save_play(&db)?;
        ensure!(db.play_summary()?.is_none());
        t.latest.lease = Some("grant".into());
        t.save_play(&other)?;
        ensure!(other.play_summary()?.is_none() && t.lease.is_none());
        t.lease = Some(grant());
        t.save_play(&db)?;
        ensure!(db.opening(TANK)? == "press");
        let changes = db.db.total_changes();
        t.save_play(&db)?;
        ensure!(db.db.total_changes() == changes);
        db.play_command("关闭陪玩学习")?;
        t.save_play(&db)?;
        db.play_command("开启陪玩学习")?;
        t.latest.stats.as_mut().unwrap().bias = -90;
        t.save_play(&db)?;
        ensure!(db.opening(TANK)? == "press");
        t.lease = Some(grant());
        t.clear();
        ensure!(t.latest.stats.is_none() && t.lease.is_none());
        Ok(())
    }
}
