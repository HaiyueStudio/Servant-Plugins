//! Sandboxed third-party game drivers. Only versioned, bounded policy data crosses sessions.
use crate::{
    adapters,
    bridge::Process,
    depot::Package,
    game_catalog::Catalog,
    wire::{Entry, Snapshot},
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicBool};
pub struct Driver {
    _package: Package,
    rpc: Process,
    policy: Value,
    game: String,
}
fn db() -> Result<Connection> {
    let db = Connection::open(crate::pipe::home()?.join("adapters/skills.sqlite3"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS skills(actor TEXT,driver TEXT,version TEXT,params TEXT NOT NULL,PRIMARY KEY(actor,driver,version))")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS driver_trials(
        id INTEGER PRIMARY KEY,actor TEXT,driver TEXT,version TEXT,
        baseline TEXT,candidate TEXT,before INTEGER,after INTEGER,
        control INTEGER,held INTEGER,status TEXT,created DEFAULT CURRENT_TIMESTAMP);
        CREATE INDEX IF NOT EXISTS trial_scope ON driver_trials(actor,driver,version,id)",
    )?;
    Ok(db)
}
fn valid_policy(p: &Value) -> bool {
    p.as_array().is_some_and(|a| {
        (1..=64).contains(&a.len())
            && a.iter()
                .all(|n| n.as_i64().is_some_and(|x| (-32768..=32767).contains(&x)))
    })
}
impl Driver {
    pub fn connect(game: &str, actor: &str, stop: Arc<AtomicBool>, training: bool) -> Result<Self> {
        let id = format!("adapter.{game}");
        let dir = adapters::native(&id, "driver")?.context("游戏驱动未安装")?;
        let pkg = Package::inspect(&dir)?;
        ensure!(!pkg.pinned && !pkg.generated && !pkg.policy && pkg.id == id);
        let mut rpc = pkg.start(stop, training)?;
        let catalog = Catalog::parse(rpc.call(json!({"op":"catalog"}))?)?;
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
            game: game.into(),
        })
    }
    pub fn pid(&self) -> u32 {
        self.rpc.pid()
    }
    pub fn request(&mut self, mut p: Value) -> Result<Snapshot> {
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
            p["parameters"] = self.policy.clone();
        }
        let mut s: Snapshot = serde_json::from_value(self.rpc.call(p)?)?;
        ensure!(s.stats.is_none() && s.lease.is_none() && !s.training);
        s.target = None;
        s.callout = None;
        s.lesson = None;
        Ok(s)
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
fn compare(d: &mut Driver, proposal: &Value) -> Result<(i64, i64, usize)> {
    let seeds: Vec<_> = (0..24)
        .map(|_| crate::bridge::token())
        .collect::<Result<_>>()?;
    let base = d.policy.clone();
    let a = scores(d, &base, &seeds)?;
    let b = scores(d, proposal, &seeds)?;
    ensure!(
        a == scores(d, &base, &seeds)? && b == scores(d, proposal, &seeds)?,
        "逐局成绩无法复现"
    );
    Ok((
        a.iter().sum(),
        b.iter().sum(),
        a.iter().zip(&b).filter(|(x, y)| x > y).count(),
    ))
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
            Some(conn.query_row("SELECT id,baseline FROM driver_trials WHERE actor=? AND driver=? AND version=? AND status='accepted' ORDER BY id DESC LIMIT 1",
                params![actor,id,version], |r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).optional()?.context("没有可回退的训练")?)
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
        let (before, after, loss) = compare(&mut d, &proposed)?;
        let (control, held, regressed) = compare(&mut d, &proposed)?;
        let accept = rollback
            || (after > before
                && held > control
                && loss <= 6
                && regressed <= 6
                && proposed != d.policy);
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current: Option<String> = tx
            .query_row(
                "SELECT params FROM skills WHERE actor=? AND driver=? AND version=?",
                params![actor, id, version],
                |r| r.get(0),
            )
            .optional()?;
        ensure!(
            current.as_deref().unwrap_or("null") == d.policy.to_string(),
            "训练期间策略已改变"
        );
        if let Some((row, _)) = previous {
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
            "24 局对照 {before} → {after}，留出 {control} → {held} · {outcome}"
        ));
        if !accept {
            break;
        }
        d.policy = proposed;
    }
    Ok(report.join(" · "))
}
