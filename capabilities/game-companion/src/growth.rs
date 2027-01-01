//! Per-character career totals survive the rolling detail window. All writes are
//! scoped to a version and participate in the same publication/erasure transaction.
use super::*;
#[path = "growth_window.rs"]
mod window;

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS course_pref(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,style INTEGER NOT NULL DEFAULT 0,harbor INTEGER NOT NULL DEFAULT 0,PRIMARY KEY(hash,actor));
        CREATE TABLE IF NOT EXISTS trajectory(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,risk INTEGER NOT NULL,cautious INTEGER NOT NULL,PRIMARY KEY(hash,actor));
        CREATE TABLE IF NOT EXISTS failed_probe(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,context TEXT,PRIMARY KEY(hash,actor,context));
        CREATE TABLE IF NOT EXISTS career(
        hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,plays INTEGER NOT NULL DEFAULT 0,
        best INTEGER NOT NULL DEFAULT 0,safe INTEGER NOT NULL DEFAULT 0,upgrades INTEGER NOT NULL DEFAULT 0,
        experiment TEXT NOT NULL DEFAULT '',PRIMARY KEY(hash,actor));")?;
    // Import only surviving H10 session summaries, once per character/version.
    db.execute_batch(
        "INSERT OR IGNORE INTO career(hash,actor,plays,best)
      SELECT p.hash,p.actor,count(*),max(CAST(json_extract(p.data,'$.score') AS INTEGER))
      FROM practice p LEFT JOIN career c ON c.hash=p.hash AND c.actor=p.actor
      WHERE c.hash IS NULL AND json_valid(p.data) GROUP BY p.hash,p.actor;",
    )?;
    Ok(())
}
pub(super) fn migrate(db: &Connection, hash: &str, prior: Option<&str>) -> Result<()> {
    db.execute("DELETE FROM course_pref WHERE hash=?", [hash])?;
    db.execute("DELETE FROM trajectory WHERE hash=?", [hash])?;
    db.execute("DELETE FROM failed_probe WHERE hash=?", [hash])?;
    db.execute("DELETE FROM career WHERE hash=?", [hash])?;
    if let Some(old) = prior {
        db.execute(
            "INSERT INTO course_pref SELECT ?,actor,style,harbor FROM course_pref WHERE hash=?",
            [hash, old],
        )?;
        db.execute(
            "INSERT INTO trajectory SELECT ?,actor,risk,cautious FROM trajectory WHERE hash=?",
            [hash, old],
        )?;
        db.execute("INSERT INTO career SELECT ?,actor,plays,best,safe,upgrades,experiment FROM career WHERE hash=?", [hash,old])?;
    }
    Ok(())
}
pub(super) fn play(db: &Connection, h: &str, actor: &str, score: u64, clean: bool) -> Result<()> {
    db.execute("INSERT INTO trajectory VALUES(?1,?2,?3,0)
        ON CONFLICT(hash,actor) DO UPDATE SET risk=(risk*7+4)/8+?3,
        cautious=CASE WHEN (risk*7+4)/8+?3>=350 THEN 1 WHEN (risk*7+4)/8+?3<=150 THEN 0 ELSE cautious END",
        params![h,actor,if clean{0}else{125}])?;
    db.execute("INSERT INTO career(hash,actor,plays,best,safe) VALUES(?,?,1,?,?)
        ON CONFLICT(hash,actor) DO UPDATE SET plays=plays+1,best=max(best,excluded.best),safe=safe+excluded.safe",
        params![h,actor,i64::try_from(score)?,clean])?;
    Ok(())
}
pub(super) fn result(
    db: &Connection,
    h: &str,
    actor: &str,
    proof: &Value,
    upgrade: bool,
) -> Result<()> {
    let summary = if proof["family"] == "table" {
        format!(
            "{} 种方案 · {} / 12 组提升 · 双挡板预测",
            proof["calibration"]["score"]["tried"], proof["calibration"]["wins"]
        )
    } else if proof["family"] == "cube" {
        let c = &proof["calibration"];
        format!(
            "{} 种方案 · {} 个投影状态 · {} / 12 提升",
            c["score"]["tried"], c["patterns"], c["wins"]
        )
    } else if proof["family"] == "arena" {
        let c = &proof["calibration"];
        format!(
            "训练场  ·  {} 种方案  ·  {} / 8 提升  ·  {}",
            c["score"]["tried"],
            c["wins"],
            if !upgrade && c["old"][0] != 0 {
                "保留原版"
            } else if c["accepted"] == true {
                "预判迁移"
            } else if c["warm"].is_object() {
                "迁移无优势"
            } else {
                "独立训练"
            }
        )
    } else if proof["family"] == "blade" {
        let c = &proof["calibration"];
        format!(
            "{}  ·  {} 种方案  ·  {} / 10 组提分  ·  {}",
            c["cause"].as_str().unwrap_or(""),
            c["score"]["tried"],
            c["wins"],
            if c["accepted"] == true {
                "赛车预判迁移"
            } else {
                "本地挥刀"
            }
        )
    } else if proof["calibration"]["stage"] == "reactor" {
        let c = &proof["calibration"];
        format!(
            "反应堆回廊   ·   {}   ·   {}   ·   {} / 8",
            c["cause"].as_str().unwrap_or(""),
            c["causeDetail"].as_str().unwrap_or(""),
            c["wins"]
        )
    } else if proof["family"] == "race" {
        let c = &proof["calibration"];
        format!(
            "{}   /   {} 次探索   ·   {}   ·   提速 {} / 10",
            c["cause"].as_str().unwrap_or(""),
            c["score"]["tried"],
            c["causeDetail"].as_str().unwrap_or(""),
            c["wins"]
        )
    } else {
        format!(
            "实机试跑   ·   {} 秒   /   {}   ·   已批准",
            proof["validation"]["seconds"], proof["moves"]
        )
    };
    db.execute("INSERT INTO career(hash,actor,upgrades,experiment) VALUES(?,?,?,?)
        ON CONFLICT(hash,actor) DO UPDATE SET upgrades=upgrades+excluded.upgrades,experiment=excluded.experiment",
        params![h,actor,upgrade,summary])?;
    Ok(())
}
#[derive(Default, Debug)]
struct Page {
    active: String,
    fits: Vec<strategy_fit::Fit>,
    trial: research::Trial,
    long: Option<confidence::Stats>,
    axes: adaptive::Axes,
    profile: research::Profile,
    comparing: bool,
    pinned: bool,
    results: Vec<(i64, i64, bool)>,
    id: String,
    link: Option<(String, bool)>,
    research: String,
    name: String,
    style: &'static str,
    version: String,
    unit: &'static str,
    plays: i64,
    best: i64,
    upgrades: i64,
    clean: i64,
    outcomes: Vec<u64>,
    experiment: String,
    lesson: String,
    skills: Vec<(String, String, bool)>,
}
impl Store {
    fn growth_pages(&self, actor: &str) -> Result<Vec<Page>> {
        let mut statement=self.db.prepare("SELECT b.provider,b.version,b.hash,b.catalog,coalesce(a.plays,c.plays,0),coalesce(a.best,c.best,0),coalesce(a.safe,c.safe,0),coalesce(c.upgrades,0),coalesce(c.experiment,'')
            FROM providers p JOIN builds b ON p.current=b.hash LEFT JOIN career c ON c.hash=b.hash AND c.actor=?1 LEFT JOIN player_profile a ON a.provider=p.id AND a.actor=?1 CROSS JOIN routing r
            WHERE b.bad=0 AND b.provider IN ('local.race','local.maze','local.strike','local.ink','local.fruit','local.arena','local.cube','local.paper') ORDER BY b.provider=r.selected DESC,b.provider")?;
        let mut output = vec![];
        let profile = research::profile(&self.db, actor)?;
        let mut query = statement.query([actor])?;
        while let Some(row) = query.next()? {
            let id: String = row.get(0)?;
            let h: String = row.get(2)?;
            let catalog: Value = serde_json::from_str(&row.get::<_, String>(3)?)?;
            let active = library::source(&self.db, &h, actor)?;
            let mut page = Page {
                id:id.clone(),
                link:self.db.query_row("SELECT p.id,l.used FROM skill_link l JOIN providers p ON l.source=p.current JOIN builds b ON b.hash=l.source WHERE NOT b.bad AND l.actor=? AND l.hash=?", [actor,&active],|r| Ok((r.get(0)?,r.get(1)?))).optional()?,
                research:self.db.query_row("SELECT count(*),coalesce(sum(q.proposed),0) FROM research q JOIN builds b ON b.hash=q.hash WHERE b.provider=? AND q.actor=?", [&id,actor],|r| Ok(format!("自动研究  {} 次    提交  {} 次",r.get::<_,i64>(0)?,r.get::<_,i64>(1)?)))?,
                style: academy::label(if id=="local.arena" {player::arena_style(&self.db,&h,actor)?} else {academy::preferred(&self.db, &h, actor)?}),
                name: if id=="local.paper"{"纸上弹球".into()}else{catalog["games"][0]["name"].as_str().unwrap_or(&id).into()},
                version: row.get(1)?,
                plays: row.get(4)?,
                best: row.get(5)?,
                clean: row.get(6)?,
                upgrades: row.get(7)?,
                experiment: row.get(8)?,
                ..Page::default()
            };
            let mut q = self.db.prepare(
                "SELECT data FROM practice WHERE hash=? AND actor=? ORDER BY n DESC LIMIT 12",
            )?;
            let detail = q
                .query_map([&h, actor], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut last = Value::Null;
            for raw in detail.iter().rev() {
                last = serde_json::from_str(raw)?;
                page.outcomes.push(last["score"].as_u64().unwrap_or(0));
            }
            let mut weights = self
                .db
                .prepare("SELECT skill,weight FROM learned_skills WHERE hash=? AND actor=?")?;
            let skills = weights
                .query_map([&active, actor], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })?
                .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()?;
            let has = |k: &str| skills.contains_key(k);
            let n = |k: &str| last[k].as_u64().unwrap_or(0);
            let (unit, root, branch, key, tip) = match id.as_str() {
                "local.paper" => (
                    "得分",
                    "发球与接球",
                    "落点预测",
                    "intercept",
                    "对照真实反弹高度与剩球",
                ),
                "local.cube" => (
                    "还原",
                    "转层算子",
                    "搜索深度",
                    "frontier",
                    if n("negative") > 0 {
                        "尝试更深的搜索，复查旧局面"
                    } else {
                        "复测不同打乱顺序"
                    },
                ),
                "local.arena" => (
                    "得分",
                    if has("wingman") {
                        "独立队友"
                    } else if has("navigation") {
                        "空间导航"
                    } else {
                        "视野搜索"
                    },
                    "响应节奏",
                    "rhythm",
                    if has("tracking") {
                        "已掌握动态跟踪，复测命中与生存"
                    } else {
                        "观察移动目标，减少受击与空发"
                    },
                ),
                "local.fruit" => (
                    "得分",
                    "滑动拦截",
                    "连切时机",
                    "tempo",
                    if n("damaged") > 0 {
                        "误碰炸弹，复查挥刀安全距离"
                    } else if has("anticipate") {
                        "已采用提前判断，继续对照多目标出现时机"
                    } else {
                        "观察同屏水果，比较单切与连切"
                    },
                ),
                "local.race" if has("corner_brake") => (
                    "赛程",
                    "赛道居中",
                    "弯道前视",
                    "preview",
                    "已掌握急弯制动，观察护栏与弯道偏离",
                ),
                "local.race" => (
                    "赛程",
                    "赛道居中",
                    "弯道前视",
                    "preview",
                    if n("damaged") > 0 {
                        "撞到护栏，尝试提前转向、降低巡航速度"
                    } else if n("wide") > 120 {
                        "偏离中线，优先比较更长的前视距离"
                    } else if n("limited") > 0 {
                        "触发巡航限速，比较不同速度下的过弯安全性"
                    } else {
                        "观察更多弯道"
                    },
                ),
                "local.maze" => (
                    "路点",
                    "避开陷阱",
                    "提前制动",
                    "early_brake",
                    if n("positive") > 0 {
                        "检查高速进弯，尝试提前制动"
                    } else {
                        "观察转角停滞与跌落"
                    },
                ),
                "local.ink" => (
                    "得分",
                    "拦截来球",
                    "提前挥板",
                    "early_flip",
                    if n("positive") > 0 {
                        "出现漏球，比较挥板提前量"
                    } else {
                        "继续观察回弹时机"
                    },
                ),
                _ => (
                    "得分",
                    "安全规避",
                    "预判瞄准",
                    "lead",
                    if n("damaged") > 0 {
                        "发生受击，检查弹道与激光预警"
                    } else {
                        "对照直瞄与预瞄的误差"
                    },
                ),
            };
            page.unit = unit;
            let basic = has(if id == "local.paper" {
                "serve"
            } else if id == "local.cube" {
                "permutation"
            } else if id == "local.arena" {
                "sight"
            } else if id == "local.fruit" {
                "sweep"
            } else if id == "local.race" {
                "center"
            } else {
                "safe_pass"
            });
            let timing = basic && has(key) && (id != "local.arena" || has("tracking"));
            let mastery = timing
                && page.clean >= 3
                && page.upgrades > 0
                && (id != "local.race" || has("pace"));
            page.skills = vec![
                (root.into(), "基础控制".into(), basic),
                (
                    branch.into(),
                    if timing {
                        format!("参数  {}", skills[key])
                    } else {
                        "待验证".into()
                    },
                    timing,
                ),
                (
                    if id == "local.race" {
                        if has("corner_brake") {
                            "急弯制动"
                        } else {
                            "安全提速"
                        }
                    } else {
                        "稳定配合"
                    }
                    .into(),
                    format!("低风险对局  {} / 3", page.clean.min(3)),
                    mastery,
                ),
            ];
            page.lesson = if self.pending(&id, actor)?.is_some() {
                "新候选待审查，批准后才会启用".into()
            } else if last.is_null() {
                "完成一局自动操作，记录近期表现".into()
            } else {
                tip.into()
            };
            if matches!(id.as_str(), "local.fruit" | "local.race" | "local.arena")
                && academy::training_style(&self.db, &h, actor)? == 2
                && page.style != "稳健"
            {
                page.lesson = format!("近期风险偏高，训练暂用稳健型 · {}", page.lesson);
            }
            page.active = active.clone();
            page.profile = profile.clone();
            if library::supported(&id) {
                page.fits = strategy_fit::ranked(&self.db, actor, &id, page.profile.safety)?;
                page.trial = research::trial(&self.db, &h, actor)?;
                page.long = confidence::stats(&self.db, page.trial.id)?;
                page.axes = adaptive::axes(&self.db, &id, actor)?;
                page.pinned = active != h;
                page.comparing = research::enabled(&self.db, &id, actor)?;
                page.results=self.db.prepare("SELECT tried,gain,proposed FROM research q JOIN builds b ON b.hash=q.hash WHERE b.provider=? AND actor=? ORDER BY q.n DESC LIMIT 8")?.query_map([&id,actor],|q|Ok((q.get(0)?,q.get(1)?,q.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().rev().collect();
                if research::running(&self.db, &h, actor)? {
                    page.lesson = format!(
                        "策略对照 {}/4 · 暂停训练，重新启动游戏进入下组",
                        page.trial.rows.len()
                    );
                } else if active != h {
                    page.lesson = "已固定历史策略，解除固定后恢复研究".into();
                } else if player::paused(&self.db, &h, actor)? {
                    page.lesson = "连续两局好评，暂时保留当前配合".into();
                }
                let recent:Vec<_>=self.db.prepare("SELECT score FROM player_round WHERE provider=? AND actor=? ORDER BY n DESC LIMIT 12")?
                    .query_map([&id,actor],|q|q.get::<_,u32>(0))?.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().rev().map(u64::from).collect();
                if !recent.is_empty() {
                    page.outcomes = recent;
                }
            }
            output.push(page);
        }
        Ok(output)
    }
    pub fn show_research(&self, actor: &str) -> Result<()> {
        window::open_view(actor.to_owned(), self.growth_pages(actor)?, false, true).map(|_| ())
    }
    pub fn show_stars(&self, actor: &str) -> Result<()> {
        window::open(actor.to_owned(), self.growth_pages(actor)?, true).map(|_| ())
    }
    pub fn show_growth(&self, actor: &str) -> Result<()> {
        let pages = self.growth_pages(actor)?;
        window::show(actor.to_owned(), pages).map(|_| ())
    }
}

#[cfg(test)]
pub(super) fn check_window(s: &Store, actor: &str) -> Result<()> {
    let pages = s.growth_pages(actor)?;
    ensure!(
        pages[0].plays == 3
            && pages[0].upgrades == 1
            && pages[0].best > 0
            && pages[0].skills.iter().all(|x| x.2)
    );
    ensure!(s.growth_pages("maple")?[0].plays == 0);
    window::capture(actor.to_owned(), pages)
}

#[cfg(test)]
pub(super) fn capture_blade(s: &Store, actor: &str) -> Result<()> {
    let pages = s.growth_pages(actor)?;
    ensure!(
        pages.len() == 2 && pages[0].plays == 3 && pages[0].upgrades == 1 && pages[1].upgrades == 2
    );
    window::capture(actor.to_owned(), pages)
}

#[cfg(test)]
#[test]
fn risk_follows_versions_and_recovers() -> Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE providers(id TEXT PRIMARY KEY); CREATE TABLE builds(hash TEXT PRIMARY KEY,provider TEXT); INSERT INTO builds VALUES('one','local.race'),('two','local.race');")?;
    practice::init(&db)?;
    for _ in 0..18 {
        play(&db, "one", "whale", 10, false)?;
    }
    assert_eq!(academy::training_style(&db, "one", "whale")?, 2);
    assert_eq!(
        academy::training_style(&db, "one", "pet-00000000000000000000000000000000")?,
        3
    );
    migrate(&db, "two", Some("one"))?;
    assert_eq!(academy::training_style(&db, "two", "whale")?, 2);
    for _ in 0..18 {
        play(&db, "two", "whale", 40, true)?;
    }
    assert_eq!(academy::training_style(&db, "two", "whale")?, 1);
    assert_eq!(academy::training_style(&db, "one", "whale")?, 2);
    practice::forget(&db, "local.race", "whale")?;
    assert_eq!(academy::training_style(&db, "one", "whale")?, 1);
    Ok(())
}

#[cfg(test)]
pub(super) fn capture_course(s: &Store, actor: &str) -> Result<()> {
    let pages = s.growth_pages(actor)?;
    ensure!(pages[0].upgrades == 2 && pages[0].skills.iter().all(|x| x.2));
    window::capture(actor.to_owned(), pages)
}

#[cfg(test)]
pub(super) fn capture_arena(s: &Store, actor: &str) -> Result<()> {
    let pages = s.growth_pages(actor)?;
    ensure!(pages[0].plays == 3 && pages[0].upgrades == 1 && pages[0].skills[1].2);
    window::capture(actor.to_owned(), pages)
}

#[cfg(test)]
pub(super) fn capture_stars(s: &Store, actor: &str) -> Result<()> {
    let pages = s.growth_pages(actor)?;
    ensure!(pages.len() >= 3 && pages.iter().any(|p| p.link.is_some()));
    window::capture_mode(actor.into(), pages, true)
}

#[cfg(test)]
pub(super) fn check_profile_page(s: &Store, actor: &str, plays: i64, pinned: bool) -> Result<()> {
    let pages = s.growth_pages(actor)?;
    let page = pages.first().context("缺少成长页")?;
    ensure!(
        page.plays == plays
            && page.outcomes.len() == plays as usize
            && page.lesson.contains("固定历史策略") == pinned
    );
    Ok(())
}

#[cfg(test)]
pub(super) fn capture_research(store: &Store, actor: &str, id: &str, path: &str) -> Result<()> {
    let mut pages = store.growth_pages(actor)?;
    let i = pages
        .iter()
        .position(|p| p.id == id)
        .context("游戏不可见")?;
    pages.swap(0, i);
    ensure!(pages[0].trial.rows.len() == 4 || pages[0].long.is_some());
    window::capture_view(actor.into(), pages, false, Some(path))
}
