//! Select an approved package or borrow only this actor's program from it.
use super::*;

pub(super) fn compatible(x: &Package, y: &Package) -> bool {
    x.generated
        && y.generated
        && x.id == y.id
        && x.code == y.code
        && ["features", "adapter", "base"]
            .iter()
            .all(|k| x.manifest["ranker"][*k] == y.manifest["ranker"][*k])
}
pub(super) fn supported(id: &str) -> bool {
    matches!(id, "local.arena" | "local.cube" | "local.paper")
}

#[derive(Clone)]
pub struct Edition {
    pub hash: String,
    pub version: String,
    generation: i64,
}

pub(super) fn source(db: &Connection, hash: &str, actor: &str) -> Result<String> {
    Ok(db.query_row("SELECT source FROM pinned_strategy p JOIN builds b ON b.hash=p.source
        JOIN builds c ON c.hash=p.hash WHERE p.hash=? AND actor=? AND NOT b.bad AND b.provider=c.provider",
        [hash,actor], |q| q.get(0)).optional()?.unwrap_or_else(|| hash.to_owned()))
}

// After restoring an older branch, never recycle a released version number.
pub(super) fn highest(db: &Connection, id: &str, mut v: [u32; 3], patch: bool) -> Result<[u32; 3]> {
    let mut q = db.prepare("SELECT version FROM builds WHERE provider=?")?;
    for s in q.query_map([id], |r| r.get::<_, String>(0))? {
        let x = version(&s?)?;
        if x[0] == v[0] && (!patch || x[1] == v[1]) {
            v = v.max(x);
        }
    }
    Ok(v)
}

impl Store {
    pub fn editions(&self, r: &Route) -> Result<Vec<Edition>> {
        if !supported(&r.id) {
            return Ok(vec![]);
        }
        let mut q = self.db.prepare(
            "SELECT hash,version FROM builds WHERE provider=? AND NOT bad ORDER BY rowid DESC",
        )?;
        Ok(q.query_map([&r.id], |row| {
            Ok(Edition {
                hash: row.get(0)?,
                version: row.get(1)?,
                generation: r.generation,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }

    pub fn strategy_history(&self, actor: &str) -> Result<String> {
        let r = self.selected()?.context("尚未启用游戏")?;
        let editions = self.editions(&r)?;
        ensure!(!editions.is_empty(), "当前游戏没有多版本策略库");
        let active = source(&self.db, &r.hash, actor)?;
        let mut lines = vec![format!(
            "{} · 当前版本 {} · 本档案近 48 局，按策略来源统计",
            r.id, r.version
        )];
        let mut q=self.db.prepare("SELECT coalesce((SELECT version FROM release_policy WHERE hash=?1 AND actor=?2),
            (SELECT version FROM builds JOIN personal USING(hash) WHERE hash=?1 AND actor=?2),'初始'),
            count(*),coalesce(sum(clean),0),coalesce(sum(rating=1),0),coalesce(sum(rating=2),0)
            FROM player_round WHERE source=?1 AND actor=?2")?;
        for e in editions
            .iter()
            .filter(|e| e.hash == active)
            .chain(editions.iter().filter(|e| e.hash != active))
            .take(16)
        {
            let (policy, n, safe, good, poor) = q.query_row([&e.hash, actor], |q| {
                Ok((
                    q.get::<_, String>(0)?,
                    q.get::<_, i64>(1)?,
                    q.get::<_, i64>(2)?,
                    q.get::<_, i64>(3)?,
                    q.get::<_, i64>(4)?,
                ))
            })?;
            let marker = if active == e.hash { "使用中" } else { "" };
            lines.push(format!(
                "{} · 策略 {policy} · {n} 局，安全 {safe}，好评 {good}，需改进 {poor} {marker}",
                e.version
            ));
        }
        if editions.len() > 16 {
            lines.push("仅列使用中及最近 15 个来源。完整版本见右键菜单。".into());
        }
        Ok(lines.join("\n"))
    }
    pub fn switch_edition(&mut self, e: &Edition, actor: &str, personal: bool) -> Result<()> {
        let r = self.selected()?.context("没有启用的游戏")?;
        ensure!(
            supported(&r.id) && e.generation == r.generation,
            "版本列表已变化"
        );
        let available = |db: &Connection| -> Result<()> {
            valid_route(db, &r)?;
            ensure!(db.query_row("SELECT EXISTS(SELECT 1 FROM builds WHERE hash=? AND provider=? AND version=? AND NOT bad)",params![e.hash,r.id,e.version],|q|q.get::<_,bool>(0))?,"版本不可用");
            Ok(())
        };
        available(&self.db)?;
        let p = self.package(&e.hash)?;
        ensure!(p.generated && p.id == r.id && p.version == e.version);
        let catalog = if personal {
            let current = self.package(&r.hash)?;
            ensure!(
                compatible(&p, &current),
                "运行时或策略接口不同，请切换整个版本"
            );
            None
        } else {
            ensure!(r.hash != e.hash, "已启用此版本");
            Some(p.probe()?)
        };
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        available(&tx)?;
        if let Some(c) = catalog {
            tx.execute(
                "UPDATE builds SET catalog=? WHERE hash=?",
                params![c.to_string(), e.hash],
            )?;
            tx.execute(
                "UPDATE providers SET prior=current,current=? WHERE id=?",
                [&e.hash, &r.id],
            )?;
            tx.execute("UPDATE routing SET generation=generation+1", [])?;
            tx.execute(
                "INSERT INTO journal(id,hash,event,detail) VALUES(?,?,'启用',?)",
                [&r.id, &e.hash, &e.version],
            )?;
        } else {
            if source(&tx, &r.hash, actor)? == e.hash && !research::running(&tx, &r.hash, actor)? {
                return Ok(());
            }
            tx.execute(
                "DELETE FROM pinned_strategy WHERE hash=? AND actor=?",
                [&r.hash, actor],
            )?;
            if r.hash != e.hash {
                tx.execute(
                    "INSERT INTO pinned_strategy VALUES(?,?,?)",
                    [&r.hash, actor, &e.hash],
                )?;
            }
            research::cancel(&tx, &r.hash, actor)?;
            player::changed(&tx, &r, actor)?;
            tx.execute(
                "INSERT INTO journal(id,hash,event,detail,actor) VALUES(?,?,'个人策略选择',?,?)",
                params![r.id, r.hash, e.version, actor],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
