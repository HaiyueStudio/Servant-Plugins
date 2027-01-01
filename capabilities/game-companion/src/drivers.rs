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
pub fn train(g: &Entry, actor: &str) -> Result<String> {
    let mut d = Driver::connect(&g.id, actor, Arc::default(), true)?;
    let proposed = d
        .rpc
        .call(json!({"op":"train","api":1,"budget":2048,"current":d.policy}))?;
    ensure!(valid_policy(&proposed), "策略参数越界");
    let seeds: Vec<_> = (0..24)
        .map(|_| crate::bridge::token())
        .collect::<Result<_>>()?;
    let score = |d: &mut Driver, p: &Value| -> Result<i64> {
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
            .sum()
    };
    let base = d.policy.clone();
    let before = score(&mut d, &base)?;
    let after = score(&mut d, &proposed)?;
    ensure!(after == score(&mut d, &proposed)?, "策略无法复现");
    let outcome = if after > before {
        db()?.execute(
            "INSERT OR REPLACE INTO skills VALUES(?,?,?,?)",
            params![
                actor,
                d._package.id,
                d._package.version,
                proposed.to_string()
            ],
        )?;
        "已采用"
    } else {
        "保留原策略"
    };
    Ok(format!(
        "{} · 24 局对照 {before} → {after} · {outcome}",
        g.name
    ))
}
