//! Versioned evidence links and resumable, opt-in practice. No model or raw input data.
use super::*;
use crate::daily::Action;
use std::time::{Duration, Instant};

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS study(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,epoch INTEGER DEFAULT 0,due INTEGER DEFAULT 0,lease INTEGER DEFAULT 0,revision TEXT,PRIMARY KEY(hash,actor));
    CREATE TABLE IF NOT EXISTS study_retry(hash TEXT,actor TEXT,attempts INTEGER,PRIMARY KEY(hash,actor),FOREIGN KEY(hash,actor) REFERENCES study(hash,actor) ON DELETE CASCADE);
    CREATE TABLE IF NOT EXISTS study_owner(hash TEXT,actor TEXT,nonce TEXT NOT NULL,PRIMARY KEY(hash,actor),FOREIGN KEY(hash,actor) REFERENCES study(hash,actor) ON DELETE CASCADE);
    CREATE TABLE IF NOT EXISTS study_budget(provider TEXT REFERENCES providers ON DELETE CASCADE,actor TEXT,day INTEGER,runs INTEGER,PRIMARY KEY(provider,actor));
    CREATE TABLE IF NOT EXISTS skill_link(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,source TEXT REFERENCES builds ON DELETE CASCADE,skill TEXT,used INTEGER,losses INTEGER,PRIMARY KEY(hash,actor));
    CREATE TABLE IF NOT EXISTS research(n INTEGER PRIMARY KEY,hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,epoch INTEGER,tried INTEGER,gain INTEGER,proposed INTEGER,stamp INTEGER DEFAULT(unixepoch()));
    CREATE INDEX IF NOT EXISTS research_owner ON research(hash,actor,n);
    CREATE TABLE IF NOT EXISTS cheers(hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,kind INTEGER,stamp INTEGER DEFAULT(unixepoch()),PRIMARY KEY(hash,actor));")?;
    Ok(())
}
pub(super) fn erase(db: &Connection, id: &str, actor: &str) -> Result<()> {
    for table in ["study", "cheers", "research"] {
        db.execute(&format!("DELETE FROM {table} WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)"),[actor,id])?;
    }
    db.execute(
        "DELETE FROM study_budget WHERE provider=? AND actor=?",
        [id, actor],
    )?;
    db.execute("DELETE FROM skill_link WHERE actor=? AND (hash IN (SELECT hash FROM builds WHERE provider=?) OR source IN (SELECT hash FROM builds WHERE provider=?))",[actor,id,id])?;
    Ok(())
}
pub(super) fn donors(db: &Connection, actor: &str) -> Result<Vec<Value>> {
    let mut q=db.prepare("SELECT b.provider,b.hash,s.skill,s.weight FROM learned_skills s JOIN builds b ON s.hash=b.hash JOIN providers p ON p.current=b.hash WHERE s.actor=? AND NOT b.bad AND b.provider<>'local.arena' AND s.skill IN ('lead','anticipate','early_flip','early_brake','corner_brake','preview','intercept') ORDER BY CASE s.skill WHEN 'lead' THEN 1 WHEN 'anticipate' THEN 2 WHEN 'early_flip' THEN 3 WHEN 'corner_brake' THEN 4 WHEN 'early_brake' THEN 5 ELSE 6 END,b.provider")?;
    Ok(q.query_map([actor],|r|Ok(json!({"provider":r.get::<_,String>(0)?,"hash":r.get::<_,String>(1)?,"skill":r.get::<_,String>(2)?,"weight":r.get::<_,i32>(3)?.unsigned_abs().clamp(1,12)})))?.collect::<rusqlite::Result<_>>()?)
}
pub(super) fn course_epoch(s: &Store, h: Option<&str>, actor: &str, c: &mut Value) -> Result<()> {
    let epoch = if let Some(hash) = h {
        s.db.query_row(
            "SELECT epoch FROM study WHERE hash=? AND actor=?",
            [hash, actor],
            |r| r.get::<_, i32>(0),
        )
        .optional()?
        .unwrap_or(0)
    } else {
        0
    };
    c["signal"]["weights"][0] =
        json!(2 * i64::from(epoch) + c["signal"]["weights"][0].as_i64().unwrap_or(0));
    Ok(())
}
pub(super) fn context(s: &Store, h: Option<&str>, actor: &str, c: &mut Value) -> Result<()> {
    course_epoch(s, h, actor, c)?;
    let epoch = c["signal"]["weights"][0].as_u64().unwrap_or(0) / 2;
    let list = donors(&s.db, actor)?;
    let slot = (epoch as usize) % list.len().max(1);
    if let Some(v) = list.get(slot) {
        c["donor"] = v["hash"].clone();
        c["skill"] = v["skill"].clone();
        c["signal"]["weights"][1] = v["weight"].clone();
    }
    Ok(())
}
pub(super) fn check_source(db: &Connection, actor: &str, d: &Value) -> Result<()> {
    if let Some(h) = d["context"]["donor"].as_str() {
        let skill = if d["family"] == "blade" {
            "corner_brake"
        } else {
            d["context"]["skill"].as_str().context("预判来源")?
        };
        ensure!(
            donors(db, actor)?.iter().any(|v| v["hash"] == h
                && v["skill"] == skill
                && v["weight"] == d["context"]["signal"]["weights"][1]),
            "来源技能已变化，请重新评测"
        );
    }
    Ok(())
}
pub(super) fn publish(
    db: &Connection,
    h: &str,
    prior: Option<&str>,
    actor: &str,
    d: &Value,
) -> Result<()> {
    db.execute("DELETE FROM skill_link WHERE hash=?", [h])?;
    db.execute("DELETE FROM study WHERE hash=?", [h])?;
    if let Some(prev) = prior {
        db.execute("INSERT INTO skill_link SELECT ?,actor,source,skill,used,losses FROM skill_link WHERE hash=? AND actor<>?",[h,prev,actor])?;
        db.execute("INSERT INTO study(hash,actor,epoch) SELECT ?,actor,epoch FROM study WHERE hash=? AND actor<>?",[h,prev,actor])?;
        db.execute("DELETE FROM cheers WHERE hash=?", [prev])?;
        db.execute("UPDATE study SET due=0,lease=0 WHERE hash=?", [prev])?;
    }
    let c = &d["calibration"];
    if (d["family"] == "arena" || d["family"] == "cube" || d["family"] == "table")
        && prior.is_some()
    {
        // Every batch mastered by this character remains in future retention checks.
        let next = (c["epoch"].as_i64().context("训练轮次")? + 1).min(2);
        db.execute(
            "INSERT INTO study(hash,actor,epoch) VALUES(?,?,?)",
            params![h, actor, next],
        )?;
    }
    if let Some(source) = d["context"]["donor"]
        .as_str()
        .filter(|_| c["warm"].is_object() || c["warm"].as_array().is_some_and(|v| !v.is_empty()))
    {
        db.execute(
            "INSERT INTO skill_link VALUES(?,?,?,?,?,?)",
            params![
                h,
                actor,
                source,
                d["context"]["skill"].as_str().unwrap_or("corner_brake"),
                c["accepted"] == true,
                c["losses"].as_i64().unwrap_or_default()
            ],
        )?;
    }
    if prior.is_some() {
        notify(db, h, actor, 2)?
    }
    Ok(())
}
pub(super) fn notify(db: &Connection, h: &str, actor: &str, kind: u8) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO cheers(hash,actor,kind) VALUES(?,?,?)",
        params![h, actor, kind],
    )?;
    Ok(())
}
fn reaction(style: i32, kind: u8) -> (Action, &'static str) {
    match (style, kind) {
        (_, 5) => (
            Action::Clap,
            "12 局对照完成。这次新策略持续领先，我会继续用它。",
        ),
        (_, 6) => (
            Action::Ponder,
            "12 局对照完成。两套策略还分不出高下，我会保留当前方案。",
        ),
        (_, 7) => (
            Action::Think,
            "这次两边的操作条件差异较大，我已停止对照并保留原策略。",
        ),
        (_, 4) => (
            Action::Ponder,
            "对照结果显示退步。我已恢复之前的个人策略，可以在研究中心查看。",
        ),
        (2, 1) => (
            Action::Think,
            "我把容易失误的地方又试了一遍。新方案等你检查。",
        ),
        (3, 1) => (Action::Ready, "新招练成了！等你批准，我就上场。"),
        (_, 1) => (Action::Ponder, "我试出了更好的配合，去开发菜单看看候选吧。"),
        (2, 2) => (Action::Praise, "练习通过啦。我会先照顾好你的安全。"),
        (3, 2) => (Action::Win, "新招已就位！再来一局试试手感？"),
        (_, 2) => (Action::Clap, "配合升级啦！下局我来试试新学的节奏。"),
        (2, _) => (Action::Think, "新方案还不够稳，我先保留熟悉的打法。"),
        (3, _) => (Action::Ponder, "这次没超过纪录。让我换个思路！"),
        _ => (Action::Think, "这轮练习没通过，我会保留之前的配合。"),
    }
}
fn title(s: &str) -> &str {
    match s {
        "local.race" => "极速新星",
        "local.paper" => "纸上弹球",
        "intercept" => "预测落点",
        "local.arena" => "前线训练场",
        "local.fruit" => "水果忍者",
        "local.strike" => "空袭",
        "local.ink" => "墨游",
        "local.maze" => "重力迷宫",
        "early_flip" => "提前挥板",
        "early_brake" => "提前制动",
        "corner_brake" => "急弯制动",
        "lead" => "预判瞄准",
        "anticipate" => "提前判断",
        "preview" => "弯道前视",
        other => other,
    }
}
impl Store {
    pub fn skill_graph(&self, actor: &str) -> Result<String> {
        let mut lines = vec![];
        for d in donors(&self.db, actor)? {
            lines.push(format!(
                "{} · {} → 预判时机 ({})",
                title(d["provider"].as_str().unwrap_or_default()),
                title(d["skill"].as_str().unwrap_or_default()),
                d["weight"]
            ));
        }
        let mut q=self.db.prepare("SELECT a.id,b.id,l.skill,l.used,l.losses FROM skill_link l JOIN providers a ON a.current=l.source JOIN providers b ON b.current=l.hash JOIN builds s ON s.hash=l.source JOIN builds t ON t.hash=l.hash WHERE l.actor=? AND NOT s.bad AND NOT t.bad ORDER BY b.id")?;
        for row in q.query_map([actor], |r| {
            Ok(format!(
                "{} · {} → {} · {}",
                title(&r.get::<_, String>(0)?),
                title(&r.get::<_, String>(2)?),
                title(&r.get::<_, String>(1)?),
                if r.get::<_, bool>(3)? {
                    "已采用".to_owned()
                } else {
                    match r.get::<_, i64>(4)? {
                        0 => "迁移没有优势，保留独立训练".to_owned(),
                        n => format!("{} 组退步，保留独立训练", n),
                    }
                }
            ))
        })? {
            lines.push(row?)
        }
        if lines.is_empty() {
            lines.push("当前角色暂无可迁移技能。".into())
        }
        Ok(lines.join("\n"))
    }
    pub(super) fn next_cheer(&mut self, actor: &str) -> Result<Option<(Action, &'static str)>> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let row:Option<(String,u8)>=tx.query_row("SELECT h.hash,h.kind FROM cheers h JOIN providers p ON p.current=h.hash JOIN builds b ON b.hash=h.hash WHERE h.actor=? AND h.stamp>unixepoch()-600 AND NOT b.bad AND (h.kind<>1 OR EXISTS(SELECT 1 FROM pending WHERE actor=h.actor AND id=p.id)) ORDER BY h.stamp DESC LIMIT 1",[actor],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
        let Some((h, kind)) = row else {
            return Ok(None);
        };
        let style = academy::training_style(&tx, &h, actor)?;
        tx.execute("DELETE FROM cheers WHERE hash=? AND actor=?", [&h, actor])?;
        tx.commit()?;
        Ok(Some(reaction(style, kind)))
    }
}
#[cfg(test)]
const ID: &str = "local.arena";
pub(super) fn status(db: &Connection, h: &str, a: &str) -> Result<String> {
    let (epoch,delay,held,tries)=db.query_row("SELECT epoch,due-unixepoch(),lease>unixepoch(),coalesce(attempts,0) FROM study LEFT JOIN study_retry USING(hash,actor) WHERE hash=? AND actor=?",[h,a],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,bool>(2)?,r.get::<_,i64>(3)?))).optional()?.unwrap_or_default();
    let msg = if held {
        "研究中".into()
    } else if tries >= 3 {
        "多次未能启动，等待新对局或反馈".into()
    } else if delay > 0 {
        format!("等待 {delay} 秒 · 重试 {tries}/3")
    } else if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM study WHERE hash=? AND actor=? AND due>0)",
        [h, a],
        |q| q.get::<_, bool>(0),
    )? {
        "已排队".into()
    } else {
        "暂无排队任务".into()
    };
    Ok(format!("研究课程 {} · {msg}", epoch + 1))
}
pub(super) fn enqueue(db: &Connection, h: &str, actor: &str, rev: &str) -> Result<()> {
    if db.execute("INSERT INTO study(hash,actor,due,revision) VALUES(?,?,unixepoch(),?) ON CONFLICT(hash,actor) DO UPDATE SET due=unixepoch(),lease=0,revision=excluded.revision WHERE study.revision IS NOT excluded.revision",params![h,actor,rev])?>0 {
        db.execute("DELETE FROM study_retry WHERE hash=? AND actor=?",[h,actor])?;
    }
    Ok(())
}
#[derive(Debug)]
pub(super) struct Observation;
impl std::fmt::Display for Observation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("已记录未通过的研究")
    }
}
pub(super) struct Job {
    pub(super) hash: String,
    pub(super) id: String,
    day: i64,
    nonce: String,
    generation: i64,
    epoch: i64,
    revision: Option<String>,
}
fn claim(db: &mut Connection, actor: &str) -> Result<Option<Job>> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let key:Option<String>=tx.query_row("SELECT j.hash FROM study j JOIN providers p ON p.current=j.hash JOIN builds b ON b.hash=j.hash JOIN autolearn a ON a.provider=p.id AND a.actor=j.actor JOIN routing r ON r.selected=p.id WHERE p.id IN ('local.arena','local.cube','local.paper') AND j.actor=? AND j.due BETWEEN 1 AND unixepoch() AND j.lease<unixepoch() AND NOT b.bad AND NOT EXISTS(SELECT 1 FROM pending WHERE id=p.id AND actor=j.actor)",[actor],|r|r.get(0)).optional()?;
    let Some(h) = key else { return Ok(None) };
    let id: String = tx.query_row("SELECT provider FROM builds WHERE hash=?", [&h], |r| {
        r.get(0)
    })?;
    if player::paused(&tx, &h, actor)? {
        return Ok(None);
    }
    if tx.execute("INSERT INTO study_budget VALUES(?,?,unixepoch()/86400,1) ON CONFLICT(provider,actor) DO UPDATE SET runs=CASE WHEN day=excluded.day THEN runs+1 ELSE 1 END,day=excluded.day WHERE day<>excluded.day OR runs<3",[id.as_str(),actor])?==0{return Ok(None)}
    let day = tx.query_row(
        "SELECT day FROM study_budget WHERE provider=? AND actor=?",
        [id.as_str(), actor],
        |q| q.get(0),
    )?;
    let (epoch, revision) = tx.query_row(
        "UPDATE study SET lease=unixepoch()+300 WHERE hash=? AND actor=? RETURNING epoch,revision",
        [&h, actor],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let generation = tx.query_row("SELECT generation FROM routing", [], |r| r.get(0))?;
    let nonce = token()?;
    tx.execute(
        "INSERT OR REPLACE INTO study_owner VALUES(?,?,?)",
        params![h, actor, nonce],
    )?;
    tx.commit()?;
    Ok(Some(Job {
        day,
        hash: h,
        id,
        nonce,
        generation,
        epoch,
        revision,
    }))
}

impl Job {
    // Always called in the same IMMEDIATE transaction as the associated side effects.
    pub(super) fn settle(
        &self,
        tx: &Connection,
        actor: &str,
        outcome: Option<(i64, i64, bool)>,
    ) -> Result<()> {
        let failed = outcome.is_some_and(|(_, _, ok)| !ok);
        let accepted = outcome.is_some_and(|(_, _, ok)| ok);
        let n=tx.execute("UPDATE study SET lease=0,
          due=CASE WHEN ?1 THEN 0 WHEN ?2 AND epoch>=2 THEN 0 ELSE unixepoch()+120 END,
          epoch=CASE WHEN ?2 THEN min(2,epoch+1) ELSE epoch END
          WHERE hash=?3 AND actor=?4 AND lease>unixepoch() AND revision IS ?5 AND epoch=?6
          AND EXISTS(SELECT 1 FROM study_owner WHERE hash=?3 AND actor=?4 AND nonce=?7)
          AND EXISTS(SELECT 1 FROM autolearn a JOIN providers p ON p.id=a.provider JOIN routing r ON r.selected=p.id
              JOIN builds b ON b.hash=p.current WHERE p.id=?8 AND a.actor=?4 AND p.current=?3 AND NOT b.bad AND r.generation=?9)",
          params![accepted,failed,self.hash,actor,self.revision,self.epoch,self.nonce,self.id,self.generation])?;
        ensure!(n == 1, "研究已失效，丢弃迟到结果");
        tx.execute("DELETE FROM study_owner WHERE nonce=?", [&self.nonce])?;
        if let Some((tried, gain, proposed)) = outcome {
            tx.execute(
                "DELETE FROM study_retry WHERE hash=? AND actor=?",
                [&self.hash, actor],
            )?;
            tx.execute(
                "INSERT INTO research(hash,actor,epoch,tried,gain,proposed) VALUES(?,?,?,?,?,?)",
                params![self.hash, actor, self.epoch, tried, gain, proposed],
            )?;
            tx.execute("DELETE FROM research WHERE actor=?1 AND hash=?2 AND n NOT IN (SELECT n FROM research WHERE actor=?1 AND hash=?2 ORDER BY n DESC LIMIT 12)",params![actor,self.hash])?;
            if failed {
                notify(tx, &self.hash, actor, 0)?;
            }
        } else {
            // A preflight skip or I/O failure is not a completed experiment.
            tx.execute(
                "UPDATE study_budget SET runs=max(0,runs-1) WHERE provider=? AND actor=? AND day=?",
                params![self.id, actor, self.day],
            )?;
            let tries:i64=tx.query_row("INSERT INTO study_retry VALUES(?,?,1) ON CONFLICT(hash,actor) DO UPDATE SET attempts=attempts+1 RETURNING attempts",[&self.hash,actor],|q|q.get(0))?;
            tx.execute("UPDATE study SET due=CASE WHEN ?1>=3 THEN 0 ELSE unixepoch()+120*?1 END WHERE hash=?2 AND actor=?3",params![tries,self.hash,actor])?;
        }
        Ok(())
    }
}
pub(super) fn train(s: &mut Store, actor: &str, kits: &Path) -> Result<()> {
    if let Some(r) = s.selected()?
        && s.pending(&r.id, actor)?.is_some()
    {
        return Ok(());
    }
    let Some(job) = claim(&mut s.db, actor)? else {
        return Ok(());
    };
    if let Err(err) = s.auto_propose(kits, &job.id, actor, Some(&job)) {
        // A measured refusal has already been settled with its failed-probe record.
        if err.downcast_ref::<Observation>().is_none() {
            let tx =
                s.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if job.settle(&tx, actor, None).is_ok() {
                tx.execute("INSERT INTO journal(id,hash,event,detail,actor) VALUES(?,?,'离线研究暂缓',?,?)",
                    params![job.id,job.hash,err.to_string(),actor])?;
                tx.commit()?;
            }
        }
    }
    Ok(())
}
// UI polling only drains the result channel. No compilation or database calls on a render tick.
#[derive(Default)]
pub struct Mentor {
    next: Option<Instant>,
    task: Option<std::thread::JoinHandle<Notice>>,
}
type Notice = Option<(String, Action, &'static str)>;
impl Mentor {
    pub fn poll(&mut self, actor: &str) -> Option<(Action, &'static str)> {
        if self.task.as_ref().is_some_and(|t| t.is_finished()) {
            let (a, k, text) = self.task.take()?.join().ok()??;
            return (a == actor).then_some((k, text));
        }
        if self.task.is_none() && self.next.is_none_or(|t| Instant::now() >= t) {
            self.next = Some(Instant::now() + Duration::from_secs(6));
            let a = actor.to_owned();
            self.task = std::thread::Builder::new()
                .name("pet-mentor".into())
                .spawn(move || {
                    let home = crate::provider_home().ok()?;
                    if !home.join("providers.db").is_file() {
                        return None;
                    }
                    let mut s = Store::at(home).ok()?;
                    if let Some((k, text)) = s.next_cheer(&a).ok()? {
                        return Some((a, k, text));
                    }
                    if let Ok(Some(text)) = adaptive::ask(&mut s.db, &a) {
                        return Some((a, Action::Think, text));
                    }
                    let path = std::env::current_exe().ok()?.with_file_name("game-kits");
                    train(&mut s, &a, &path).ok()?;
                    s.next_cheer(&a).ok()?.map(|(k, t)| (a, k, t))
                })
                .ok();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resumes_expired_claims_and_enforces_actor_daily_quota() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON;
   CREATE TABLE builds(hash TEXT PRIMARY KEY,provider TEXT,bad INTEGER);
   CREATE TABLE providers(id TEXT PRIMARY KEY,current TEXT);
   CREATE TABLE routing(selected TEXT,generation INTEGER);
   INSERT INTO builds VALUES('a','local.arena',0),('r','local.race',0);
   INSERT INTO providers VALUES('local.arena','a'),('local.race','r');
   INSERT INTO routing VALUES('local.arena',1);",
        )?;
        candidates::init(&db)?;
        practice::init(&db)?;
        player::init(&db)?;
        db.execute_batch("INSERT INTO study(hash,actor,due) VALUES('a','whale',unixepoch());")?;
        assert!(claim(&mut db, "whale")?.is_none());
        db.execute_batch("INSERT INTO autolearn VALUES('local.arena','whale')")?;
        assert!(claim(&mut db, "maple")?.is_none());
        let mut expired: Option<Job> = None;
        for _ in 0..3 {
            let current = claim(&mut db, "whale")?.unwrap();
            assert_eq!(current.hash, "a");
            if let Some(old) = expired {
                assert_ne!(old.nonce, current.nonce);
                let tx = db.transaction()?;
                assert!(old.settle(&tx, "whale", Some((23, 4, true))).is_err());
                assert!(current.settle(&tx, "whale/A", Some((23, 4, true))).is_err());
                tx.execute("UPDATE routing SET generation=2", [])?;
                assert!(current.settle(&tx, "whale", Some((23, 4, true))).is_err());
                tx.execute("UPDATE routing SET generation=1", [])?;
                current.settle(&tx, "whale", Some((23, 4, true)))?;
                assert!(current.settle(&tx, "whale", Some((23, 4, true))).is_err());
                tx.rollback()?;
                assert_eq!(
                    db.query_row("SELECT count(*) FROM research", [], |r| r.get::<_, i64>(0))?,
                    0
                );
            }
            expired = Some(current);
            assert!(claim(&mut db, "whale")?.is_none());
            db.execute("UPDATE study SET lease=unixepoch()-1", [])?;
        }
        assert!(claim(&mut db, "whale")?.is_none());
        db.execute("UPDATE study_budget SET day=day-1", [])?;
        db.execute("UPDATE builds SET bad=1 WHERE hash='a'", [])?;
        assert!(claim(&mut db, "whale")?.is_none());
        db.execute("UPDATE builds SET bad=0", [])?;
        let canceled = claim(&mut db, "whale")?.unwrap();
        db.execute_batch("DELETE FROM autolearn; UPDATE study SET lease=0; INSERT INTO autolearn VALUES('local.arena','whale');")?;
        let retry = claim(&mut db, "whale")?.unwrap();
        let tx = db.transaction()?;
        assert!(canceled.settle(&tx, "whale", Some((7, 2, true))).is_err());
        retry.settle(&tx, "whale", None)?;
        tx.commit()?;
        assert_eq!(
            db.query_row("SELECT runs FROM study_budget", [], |r| r.get::<_, i64>(0))?,
            1
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM research", [], |r| r.get::<_, i64>(0))?,
            0
        );
        db.execute(
            "INSERT INTO learned_skills VALUES('r','whale','corner_brake',7,'{}')",
            [],
        )?;
        let sample = json!({"family":"arena","context":{"donor":"r","skill":"corner_brake","signal":{"weights":[0,7,1]}}});
        check_source(&db, "whale", &sample)?;
        assert!(check_source(&db, "maple", &sample).is_err());
        db.execute("UPDATE builds SET bad=1 WHERE hash='r'", [])?;
        assert!(check_source(&db, "whale", &sample).is_err());
        db.execute_batch(
            "INSERT INTO builds VALUES('p','local.paper',0);
            INSERT INTO providers VALUES('local.paper','p');
            INSERT INTO learned_skills VALUES('p','whale','intercept',11,'{}');",
        )?;
        let aim = json!({"family":"arena","context":{"donor":"p","skill":"intercept","signal":{"weights":[0,11,1]}}});
        check_source(&db, "whale", &aim)?;
        assert!(check_source(&db, "maple", &aim).is_err());
        db.execute(
            "UPDATE providers SET current=NULL WHERE id='local.paper'",
            [],
        )?;
        assert!(check_source(&db, "whale", &aim).is_err());
        practice::forget(&db, ID, "whale")?;
        assert_eq!(
            db.query_row("SELECT count(*) FROM study", [], |r| r.get::<_, i32>(0))?,
            0
        );
        Ok(())
    }
    #[test]
    fn personality_reactions_are_distinct() {
        for k in [0, 1, 2] {
            assert_ne!(reaction(1, k).1, reaction(2, k).1);
            assert_ne!(reaction(2, k).1, reaction(3, k).1);
        }
        assert_eq!(reaction(1, 2).0, Action::Clap);
        assert_eq!(reaction(2, 2).0, Action::Praise);
        assert_eq!(reaction(3, 2).0, Action::Win);
    }
}

#[cfg(test)]
mod stability {
    use super::*;
    #[test]
    fn ninety_restarts_retry_cap_and_day_rollover() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("research-{}", token()?));
        let actor = "whale/project";
        let mut s = Store::at(dir.clone())?;
        s.db.execute_batch(
            "INSERT INTO builds(hash,provider,version) VALUES('h','local.paper','1.0.0');
            INSERT INTO providers VALUES('local.paper','h',NULL);
            INSERT INTO autolearn VALUES('local.paper','whale/project');
            UPDATE routing SET selected='local.paper'",
        )?;
        enqueue(&s.db, "h", actor, "start")?;
        for attempt in 1..=3 {
            let j = claim(&mut s.db, actor)?.unwrap();
            let tx = s.db.transaction()?;
            j.settle(&tx, actor, None)?;
            tx.commit()?;
            let (delay, runs): (i64, i64) = s.db.query_row(
                "SELECT max(0,due-unixepoch()),runs FROM study CROSS JOIN study_budget",
                [],
                |q| Ok((q.get(0)?, q.get(1)?)),
            )?;
            ensure!(runs == 0);
            if attempt < 3 {
                ensure!((120 * attempt - 3..=120 * attempt).contains(&delay));
                s.db.execute("UPDATE study SET due=1", [])?;
            } else {
                enqueue(&s.db, "h", actor, "start")?;
                ensure!(claim(&mut s.db, actor)?.is_none());
                ensure!(status(&s.db, "h", actor)?.contains("多次未能启动"));
            }
        }
        enqueue(&s.db, "h", actor, "new")?;
        let j = claim(&mut s.db, actor)?.unwrap();
        s.db.execute("UPDATE study_budget SET day=day+1,runs=2", [])?;
        let tx = s.db.transaction()?;
        j.settle(&tx, actor, None)?;
        tx.commit()?;
        ensure!(s.db.query_row("SELECT runs FROM study_budget", [], |q| q.get::<_, i64>(0))? == 2);
        for day in 0..90 {
            drop(s);
            s = Store::at(dir.clone())?;
            s.db.execute("UPDATE study_budget SET day=unixepoch()/86400-1", [])?;
            for run in 0..4 {
                enqueue(&s.db, "h", actor, &format!("{day}-{run}"))?;
                ensure!(claim(&mut s.db, "whale")?.is_none());
                let next = claim(&mut s.db, actor)?;
                if run == 3 {
                    ensure!(next.is_none());
                    continue;
                }
                let tx = s.db.transaction()?;
                next.unwrap().settle(&tx, actor, Some((8, 1, false)))?;
                tx.commit()?;
            }
        }
        for (table, expected) in [
            ("research", 12),
            ("study_owner", 0),
            ("study_retry", 0),
            ("study_budget", 1),
            ("cheers", 1),
        ] {
            ensure!(
                s.db.query_row(&format!("SELECT count(*) FROM {table}"), [], |q| q
                    .get::<_, i64>(0))?
                    == expected
            );
        }
        drop(s);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
