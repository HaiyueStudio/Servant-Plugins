//! Sandboxed third-party game drivers. Only versioned, bounded policy data crosses sessions.
mod chart_offer;
pub mod charts;
mod report;
mod validation;
use crate::{
    adapters,
    bridge::Process,
    depot::Package,
    game_catalog::Catalog,
    wire::{Entry, Snapshot},
};
use anyhow::{Context, Result, ensure};
pub use report::report;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicBool};
use validation::{Paired, Split};
/// Travels only on the internal reply channel. No plugin may supply its own
/// grant or choose a storage scope. Commit only after the session accepts it.
pub struct Feedback {
    game: String,
    version: String,
    grant: Vec<u8>,
    applied: Option<i64>,
    data: Value,
}
impl Feedback {
    pub fn commit(self, m: &Memory) -> Result<()> {
        record_with_pace(
            m,
            &self.game,
            &self.version,
            &self.grant,
            &self.data,
            self.applied,
        )
    }

    #[cfg(test)]
    pub fn fixture(m: &Memory) -> Result<Self> {
        Ok(Self {
            game: "fixture".into(),
            version: "1".into(),
            grant: prior(m, "fixture", "1")?.unwrap().0,
            applied: None,
            data: json!({"won":true,"samples":5,"pace":72}),
        })
    }
}
pub struct Driver {
    _package: Package,
    rpc: Process,
    policy: Value,
    split: Option<Split>,
    game: String,
    actor: String,
    grant: Option<Vec<u8>>,
    applied: Option<i64>,
    feedback: bool,
    recorded: u64,
}
fn db() -> Result<Connection> {
    let db = Connection::open(crate::pipe::home()?.join("adapters/skills.sqlite3"))?;
    setup(&db)?;
    Ok(db)
}
fn setup(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS skills(actor TEXT,driver TEXT,version TEXT,params TEXT NOT NULL,PRIMARY KEY(actor,driver,version))")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS driver_trials(
        id INTEGER PRIMARY KEY,actor TEXT,driver TEXT,version TEXT,
        baseline TEXT,candidate TEXT,before INTEGER,after INTEGER,
        control INTEGER,held INTEGER,status TEXT,created DEFAULT CURRENT_TIMESTAMP);
        CREATE INDEX IF NOT EXISTS trial_scope ON driver_trials(actor,driver,version,id);
        CREATE TABLE IF NOT EXISTS driver_evidence(
        trial INTEGER PRIMARY KEY REFERENCES driver_trials(id) ON DELETE CASCADE,
        exhaustive INTEGER NOT NULL, fit_n INTEGER NOT NULL, fit_wins INTEGER NOT NULL,
        fit_losses INTEGER NOT NULL, held_n INTEGER NOT NULL, held_wins INTEGER NOT NULL,
        held_losses INTEGER NOT NULL)",
    )?;
    Ok(())
}
fn valid_policy(p: &Value) -> bool {
    p.as_array().is_some_and(|a| {
        (1..=64).contains(&a.len())
            && a.iter()
                .all(|n| n.as_i64().is_some_and(|x| (-32768..=32767).contains(&x)))
    })
}
fn package(game: &str) -> Result<Package> {
    let id = format!("adapter.{game}");
    let dir = adapters::native(&id, "driver")?.context("游戏驱动未安装")?;
    let pkg = Package::inspect(&dir)?;
    ensure!(!pkg.pinned && !pkg.generated && !pkg.policy && pkg.id == id);
    Ok(pkg)
}
impl Driver {
    pub fn connect(game: &str, actor: &str, stop: Arc<AtomicBool>, training: bool) -> Result<Self> {
        let pkg = package(game)?;
        let id = &pkg.id;
        let mut rpc = pkg.start(stop, training)?;
        let mut request = json!({"op":"catalog","cooperation_api":1});
        if training {
            request["benchmark_api"] = json!(1);
        }
        let mut response = rpc.call(request)?;
        let split = response
            .as_object_mut()
            .and_then(|o| o.remove("benchmark_fit"))
            .as_ref()
            .map(Split::parse)
            .transpose()?;
        let feedback = response
            .as_object_mut()
            .and_then(|o| o.remove("cooperation_api"))
            == Some(json!(1));
        let catalog = Catalog::parse(response)?;
        ensure!(
            catalog.games.len() == 1
                && catalog.games[0].id == game
                && !catalog.games[0].adaptive
                && !catalog.games[0].tactical,
            "非法驱动目录"
        );
        let saved: Option<String> = db()?
            .query_row(
                "SELECT params FROM skills WHERE actor=? AND driver=? AND version=?",
                params![actor, id, pkg.version],
                |r| r.get(0),
            )
            .optional()?;
        let policy = saved
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or(Value::Null);
        ensure!(policy.is_null() || valid_policy(&policy));
        Ok(Self {
            _package: pkg,
            rpc,
            policy,
            split,
            game: game.into(),
            actor: actor.into(),
            applied: None,
            grant: None,
            feedback,
            recorded: 0,
        })
    }
    pub fn pid(&self) -> u32 {
        self.rpc.pid()
    }
    pub fn request(&mut self, mut p: Value) -> Result<(Snapshot, Option<Feedback>)> {
        ensure!(
            matches!(
                p["op"].as_str(),
                Some("start" | "poll" | "pause" | "resume" | "takeover" | "scene" | "stop")
            ),
            "驱动只接受对局指令"
        );
        p.as_object_mut().context("session")?.retain(|key, _| {
            matches!(
                key.as_str(),
                "op" | "command_id" | "session" | "game" | "after" | "ack"
            )
        });
        if p["op"] == "start" {
            ensure!(p["game"] == self.game);
            self.grant = None;
            self.applied = None;
            self.recorded = 0;
            p["parameters"] = self.policy.clone();
            if self.feedback {
                p["cooperation_api"] = json!(1);
            }
            let m = crate::memory::Memory::local(&self.actor)?;
            if self.feedback
                && let Some((grant, pace)) = prior(&m, &self.game, &self._package.version)?
            {
                self.grant = Some(grant);
                self.applied = pace;
                if let Some(v) = pace {
                    p["pace"] = json!(v);
                }
            }
        }
        let mut raw = self.rpc.call(p)?;
        let outcome = raw.as_object_mut().and_then(|o| o.remove("cooperation"));
        let mut s: Snapshot = serde_json::from_value(raw)?;
        ensure!(s.stats.is_none() && s.lease.is_none() && !s.training);
        let feedback = if s.ended
            && s.open
            && !s.playing
            && s.phase == "ended"
            && s.done
            && s.round > self.recorded
            && let (Some(grant), Some(data)) = (&self.grant, outcome)
        {
            self.recorded = s.round;
            Some(Feedback {
                game: self.game.clone(),
                version: self._package.version.clone(),
                grant: grant.clone(),
                applied: self.applied,
                data,
            })
        } else {
            None
        };
        s.target = None;
        s.callout = None;
        s.lesson = None;
        Ok((s, feedback))
    }
}
fn scores(d: &mut Driver, p: &Value, seeds: &[String]) -> Result<Vec<i64>> {
    let result = d
        .rpc
        .call(json!({"op":"benchmark","api":1,"seeds":seeds,"parameters":p}))?;
    let scores = result.as_array().context("需要逐局分数")?;
    ensure!(scores.len() == seeds.len());
    scores
        .iter()
        .map(|n| {
            n.as_i64()
                .filter(|x| (-100000..=100000).contains(x))
                .context("成绩越界")
        })
        .collect()
}
fn compare(d: &mut Driver, proposal: &Value, seeds: &[String]) -> Result<Paired> {
    let base = d.policy.clone();
    let a = scores(d, &base, seeds)?;
    let b = scores(d, proposal, seeds)?;
    ensure!(
        a == scores(d, &base, seeds)? && b == scores(d, proposal, seeds)?,
        "逐局成绩无法复现"
    );
    Ok(Paired::new(&a, &b))
}
fn rollback_target(
    db: &Connection,
    actor: &str,
    id: &str,
    version: &str,
    current: &Value,
) -> Result<(i64, String)> {
    let (row, baseline, expected):(i64,String,String)=db.query_row(
        "SELECT id,baseline,candidate FROM driver_trials WHERE actor=? AND driver=? AND version=? AND status='accepted' ORDER BY id DESC LIMIT 1",
        params![actor,id,version], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?.context("没有可回退的训练")?;
    ensure!(
        &serde_json::from_str::<Value>(&expected)? == current,
        "当前策略与训练记录不一致，无法安全回退"
    );
    Ok((row, baseline))
}

pub fn train(g: &Entry, actor: &str, action: &str) -> Result<String> {
    let mut d = Driver::connect(&g.id, actor, Arc::default(), true)?;
    let mut conn = db()?;
    let id = d._package.id.clone();
    let version = d._package.version.clone();
    let mut report = vec![g.name.clone()];
    for _ in 0..if action == "自迭代游戏" { 8 } else { 1 } {
        let rollback = action == "回退训练";
        let previous = if rollback {
            Some(rollback_target(&conn, actor, &id, &version, &d.policy)?)
        } else {
            None
        };
        let proposed = if let Some((_, ref old)) = previous {
            serde_json::from_str(old)?
        } else {
            d.rpc
                .call(json!({"op":"train","api":1,"budget":2048,"current":d.policy}))?
        };
        ensure!(
            valid_policy(&proposed) || (rollback && proposed.is_null()),
            "策略参数越界"
        );
        let [fit_seeds, held_seeds] = validation::groups(d.split.as_ref())?;
        let exhaustive = d.split.is_some();
        let fit = compare(&mut d, &proposed, &fit_seeds)?;
        let test = compare(&mut d, &proposed, &held_seeds)?;
        let (before, after, control, held) = (fit.before, fit.after, test.before, test.after);
        let reason = validation::rejection(proposed == d.policy, exhaustive, &fit, &test);
        let accept = rollback || reason.is_none();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current: Option<String> = tx
            .query_row(
                "SELECT params FROM skills WHERE actor=? AND driver=? AND version=?",
                params![actor, id, version],
                |r| r.get(0),
            )
            .optional()?;
        ensure!(
            serde_json::from_str::<Value>(current.as_deref().unwrap_or("null"))? == d.policy,
            "训练期间策略已改变"
        );
        if let Some((row, baseline)) = previous {
            // A second process can undo and reapply the same policy while we benchmark.
            ensure!(
                rollback_target(&tx, actor, &id, &version, &d.policy)? == (row, baseline),
                "回退目标已改变"
            );
            ensure!(
                tx.execute(
                    "UPDATE driver_trials SET status='reverted' WHERE id=? AND status='accepted'",
                    [row]
                )? == 1
            );
        }
        let status = if rollback {
            "rollback"
        } else if accept {
            "accepted"
        } else {
            "rejected"
        };
        tx.execute("INSERT INTO driver_trials(actor,driver,version,baseline,candidate,before,after,control,held,status) VALUES(?,?,?,?,?,?,?,?,?,?)",
            params![actor,id,version,d.policy.to_string(),proposed.to_string(),before,after,control,held,status])?;
        tx.execute("INSERT INTO driver_evidence(trial,exhaustive,fit_n,fit_wins,fit_losses,held_n,held_wins,held_losses)
            VALUES(?,?,?,?,?,?,?,?)",params![tx.last_insert_rowid(),exhaustive,fit.total,fit.gains,fit.losses,test.total,test.gains,test.losses])?;
        if accept {
            tx.execute(
                "INSERT OR REPLACE INTO skills VALUES(?,?,?,?)",
                params![actor, id, version, proposed.to_string()],
            )?;
        }
        tx.commit()?;
        let outcome = if rollback {
            "已回退"
        } else if accept {
            "已采用"
        } else {
            "保留原策略"
        };
        report.push(format!(
            "{} 局对照 {before} → {after}，{} 局留出 {control} → {held}，提升 {} 局、退步 {} 局 · {outcome}",
            fit.total,test.total,fit.gains+test.gains,fit.losses+test.losses
        ));
        if !accept {
            if let Some(reason) = reason {
                report.push(reason);
            }
            break;
        }
        d.policy = proposed;
    }
    Ok(report.join(" · "))
}

use crate::memory::Memory;
fn prior(m: &Memory, game: &str, version: &str) -> Result<Option<(Vec<u8>, Option<i64>)>> {
    use crate::rhythm::pace::History;
    if !m.learns_play()? {
        return Ok(None);
    }
    let tx = m.db.unchecked_transaction()?;
    tx.execute(
        "INSERT OR IGNORE INTO pace_grant SELECT scope,randomblob(16) FROM play_opt WHERE scope=?",
        [&m.scope],
    )?;
    let grant: Option<Vec<u8>> = tx
        .query_row(
            "SELECT grant_id FROM pace_grant JOIN play_opt USING(scope) WHERE scope=?",
            [&m.scope],
            |r| r.get(0),
        )
        .optional()?;
    let Some(grant) = grant else { return Ok(None) };
    let pace = History::read(&tx, &m.scope, game, version)?.and_then(|h| h.next(true));
    tx.commit()?;
    Ok(Some((grant, pace)))
}
#[cfg(test)]
fn record(m: &Memory, game: &str, version: &str, grant: &[u8], v: &Value) -> Result<()> {
    record_with_pace(m, game, version, grant, v, None)
}
use crate::rhythm::pace::LIMIT as RECENT_LIMIT;
fn record_with_pace(
    m: &Memory,
    game: &str,
    version: &str,
    grant: &[u8],
    v: &Value,
    applied: Option<i64>,
) -> Result<()> {
    let (Some(pace @ 0..=100), Some(samples @ 3..=100000), Some(won)) = (
        v["pace"].as_i64(),
        v["samples"].as_i64(),
        v["won"].as_bool(),
    ) else {
        return Ok(());
    };
    let tx = m.db.unchecked_transaction()?;
    if tx.execute("INSERT INTO driver_pace SELECT scope,?,?,1,?,? FROM pace_grant WHERE scope=? AND grant_id=?
        ON CONFLICT(scope,driver,version) DO UPDATE SET rounds=rounds+1,
        pace=CASE WHEN excluded.success=0 THEN pace
                  WHEN success=0 THEN excluded.pace
                  ELSE (pace*3+excluded.pace+2)/4 END,
        success=(success*3+excluded.success+2)/4",
        params![game,version,if won { pace } else { 50 },100*(won as i64),m.scope,grant])? == 1 {
        tx.execute("INSERT INTO pace_recent(scope,driver,version,round_no,won,samples,measured,applied)
            SELECT scope,driver,version,rounds,?,?,?,? FROM driver_pace WHERE scope=? AND driver=? AND version=?",
            params![won,samples,pace,applied,m.scope,game,version])?;
        tx.execute("DELETE FROM pace_recent WHERE scope=?1 AND driver=?2 AND version=?3 AND round_no <=
            (SELECT rounds-?4 FROM driver_pace WHERE scope=?1 AND driver=?2 AND version=?3)",
            params![m.scope,game,version,RECENT_LIMIT])?;
    }
    tx.commit()?;
    Ok(())
}
#[test]
fn scoped_feedback() -> Result<()> {
    let m = Memory::open(std::path::Path::new(":memory:"), "test")?;
    assert!(prior(&m, "g", "1")?.is_none());
    m.play_command("开启陪玩学习")?;
    let key = prior(&m, "g", "1")?.unwrap().0;
    let add = |pace| {
        record(
            &m,
            "g",
            "1",
            &key,
            &json!({"pace":pace,"samples":5,"won":true}),
        )
    };
    add(1000)?;
    add(20)?;
    assert_eq!(prior(&m, "g", "1")?.unwrap().1, None);
    add(100)?;
    assert_eq!(prior(&m, "g", "1")?.unwrap().1, Some(40));
    assert_eq!(prior(&m, "g", "2")?.unwrap().1, None);
    let off = m.play_command("关闭陪玩学习")?;
    assert!(off.contains("已停用") && !off.contains("可用于新局"));
    m.play_command("开启陪玩学习")?;
    add(100)?;
    assert_eq!(prior(&m, "g", "1")?.unwrap().1, Some(40));
    m.play_command("忘记陪玩习惯")?;
    assert_eq!(
        m.db.query_row("SELECT count(*) FROM driver_pace", [], |r| r
            .get::<_, i32>(0))?,
        0
    );
    Ok(())
}

#[test]
fn pace_follows_actor_and_project_even_when_appearances_are_shared() -> Result<()> {
    let mut memory = Memory::open(std::path::Path::new(":memory:"), "whale/studio")?;
    let game = "whale-maker";
    let revision = "1.2.0";
    let event = |pace| json!({"pace":pace, "samples":12, "won":true});
    memory.play_command("开启陪玩学习")?;
    let whale = prior(&memory, game, revision)?.unwrap().0;
    for _ in 0..2 {
        record(&memory, game, revision, &whale, &event(32))?;
    }
    // Same database as a switch in the host. No skin id is part of the key.
    memory.scope = "maple/studio".into();
    assert!(prior(&memory, game, revision)?.is_none());
    memory.play_command("开启陪玩学习")?;
    let maple = prior(&memory, game, revision)?.unwrap().0;
    assert_ne!(whale, maple);
    for _ in 0..2 {
        record(&memory, game, revision, &whale, &event(95))?;
    }
    assert_eq!(prior(&memory, game, revision)?.unwrap().1, None);
    for _ in 0..2 {
        record(&memory, game, revision, &maple, &event(74))?;
    }
    assert_eq!(prior(&memory, game, revision)?.unwrap().1, Some(74));
    memory.scope = "whale/other".into();
    assert!(prior(&memory, game, revision)?.is_none());
    memory.scope = "whale/studio".into();
    assert_eq!(prior(&memory, game, revision)?.unwrap().1, Some(32));
    memory.play_command("忘记陪玩习惯")?;
    memory.scope = "maple/studio".into();
    assert_eq!(prior(&memory, game, revision)?.unwrap().1, Some(74));
    Ok(())
}

#[test]
fn stop_using_pace_when_outcomes_decline() -> Result<()> {
    let m = Memory::open(std::path::Path::new(":memory:"), "whale/project")?;
    m.play_command("开启陪玩学习")?;
    let key = prior(&m, "runner", "2")?.unwrap().0;
    let report = |pace: i64, won: bool| -> Result<Option<i64>> {
        record(
            &m,
            "runner",
            "2",
            &key,
            &json!({"pace":pace,"samples":6,"won":won}),
        )?;
        Ok(prior(&m, "runner", "2")?.unwrap().1)
    };
    assert_eq!(report(23, true)?, None);
    assert_eq!(report(23, true)?, Some(23));
    assert_eq!(report(100, false)?, Some(23));
    assert_eq!(report(100, false)?, None);
    assert!(m.play_command("陪玩习惯")?.contains("恢复默认"));
    assert_eq!(report(23, true)?, Some(23));
    assert_eq!(report(95, true)?, Some(41));
    for _ in 0..12 {
        report(95, true)?;
    }
    assert!(prior(&m, "runner", "2")?.unwrap().1.unwrap() >= 90);
    assert!(m.play_command("陪玩习惯")?.contains("可用于新局"));
    Ok(())
}
