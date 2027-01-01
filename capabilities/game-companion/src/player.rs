//! Long-term player signals are shared by releases, never by actors or providers.
use super::*;

pub(super) fn init(db: &Connection) -> Result<()> {
    research::init(db)?;
    adaptive::init(db)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS pinned_strategy(
        hash TEXT REFERENCES builds ON DELETE CASCADE,actor TEXT,source TEXT REFERENCES builds ON DELETE CASCADE,PRIMARY KEY(hash,actor));
        CREATE TABLE IF NOT EXISTS player_profile(provider TEXT REFERENCES providers ON DELETE CASCADE,actor TEXT,
        plays INTEGER DEFAULT 0,best INTEGER DEFAULT 0,safe INTEGER DEFAULT 0,revision INTEGER DEFAULT 0,PRIMARY KEY(provider,actor));
        CREATE TABLE IF NOT EXISTS player_round(n INTEGER PRIMARY KEY AUTOINCREMENT,session TEXT UNIQUE,
        provider TEXT,actor TEXT,hash TEXT REFERENCES builds ON DELETE CASCADE,source TEXT REFERENCES builds ON DELETE CASCADE,
        score INTEGER,clean INTEGER,rating INTEGER DEFAULT 0,stamp INTEGER DEFAULT(unixepoch()),
        FOREIGN KEY(provider,actor) REFERENCES player_profile ON DELETE CASCADE);
        CREATE INDEX IF NOT EXISTS player_recent ON player_round(provider,actor,n);")?;
    // Old releases copied cumulative totals. Keep the longest safe lineage, never sum copies.
    db.execute_batch("INSERT OR IGNORE INTO player_profile(provider,actor,plays,best,safe)
        SELECT b.provider,c.actor,c.plays,c.best,c.safe FROM career c JOIN builds b USING(hash)
        JOIN providers p ON p.id=b.provider LEFT JOIN player_profile a ON a.provider=p.id AND a.actor=c.actor
        WHERE b.provider IN ('local.arena','local.cube','local.paper') AND NOT b.bad AND a.actor IS NULL
        ORDER BY c.plays DESC,c.best DESC,b.rowid DESC")?;
    Ok(())
}
pub(super) fn forget(db: &Connection, id: &str, a: &str) -> Result<()> {
    research::forget(db, id, a)?;
    db.execute("DELETE FROM dialogue WHERE provider=? AND actor=?", [id, a])?;
    db.execute("DELETE FROM pinned_strategy WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[a,id])?;
    db.execute(
        "DELETE FROM player_profile WHERE provider=? AND actor=?",
        [id, a],
    )?;
    Ok(())
}
pub(super) fn record(
    db: &Connection,
    r: &Route,
    a: &str,
    session: &str,
    source: &str,
    score: u64,
    clean: bool,
) -> Result<bool> {
    ensure!(
        source == research::plan(db, &r.hash, a)?.0,
        "对局中策略已变更"
    );
    db.execute(
        "INSERT OR IGNORE INTO player_profile(provider,actor) VALUES(?,?)",
        [&r.id, a],
    )?;
    let score = i64::try_from(score)?;
    if db.execute(
        "INSERT INTO player_round(session,provider,actor,hash,source,score,clean)
        VALUES(?,?,?,?,?,?,?) ON CONFLICT(session) DO NOTHING",
        params![session, r.id, a, r.hash, source, score, clean],
    )? == 0
    {
        return Ok(false);
    }
    db.execute("UPDATE player_profile SET plays=plays+1,best=max(best,?),safe=safe+? WHERE provider=? AND actor=?",params![score,clean,r.id,a])?;
    db.execute(
        "DELETE FROM player_round WHERE provider=?1 AND actor=?2 AND n NOT IN
        (SELECT n FROM player_round WHERE provider=?1 AND actor=?2 ORDER BY n DESC LIMIT 48)",
        [&r.id, a],
    )?;
    Ok(true)
}
pub(super) fn revision(db: &Connection, id: &str, a: &str) -> Result<i64> {
    Ok(db
        .query_row(
            "SELECT revision FROM player_profile WHERE provider=? AND actor=?",
            [id, a],
            |q| q.get(0),
        )
        .optional()?
        .unwrap_or_default())
}
pub(super) fn paused(db: &Connection, h: &str, a: &str) -> Result<bool> {
    if library::source(db, h, a)? != h || research::running(db, h, a)? {
        return Ok(true);
    }
    Ok(db.query_row("SELECT count(*)=2 AND min(rating)=1 AND max(rating)=1 FROM
        (SELECT rating FROM player_round WHERE hash=? AND source=hash AND actor=? ORDER BY n DESC LIMIT 2)",[h,a],|q|q.get(0))?)
}
pub(super) fn resume(db: &Connection, r: &Route, a: &str) -> Result<()> {
    if library::supported(&r.id)
        && !paused(db, &r.hash, a)?
        && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM autolearn WHERE provider=? AND actor=?)
        AND NOT EXISTS(SELECT 1 FROM observations WHERE hash=? AND actor=?)",
            [&r.id, a, &r.hash, a],
            |q| q.get::<_, bool>(0),
        )?
        && let Ok(e) = practice::lesson(db, &r.hash, a)
    {
        training::enqueue(db, &r.hash, a, &e.revision)?;
    }
    Ok(())
}
pub(super) fn changed(db: &Connection, r: &Route, a: &str) -> Result<()> {
    db.execute(
        "INSERT INTO player_profile(provider,actor,revision) VALUES(?,?,1)
        ON CONFLICT(provider,actor) DO UPDATE SET revision=revision+1",
        [&r.id, a],
    )?;
    db.execute(
        "DELETE FROM study_retry WHERE hash=? AND actor=?",
        [&r.hash, a],
    )?;
    db.execute(
        "UPDATE study SET lease=0,due=0,revision=NULL WHERE hash=? AND actor=?",
        [&r.hash, a],
    )?;
    db.execute(
        "DELETE FROM study_owner WHERE hash=? AND actor=?",
        [&r.hash, a],
    )?;
    db.execute("DELETE FROM cheers WHERE hash=? AND actor=?", [&r.hash, a])?;
    resume(db, r, a)
}
// Only arena's evaluator supports persona weights. Current danger and manual preferences win.
pub(super) fn arena_style(db: &Connection, h: &str, a: &str) -> Result<i32> {
    let base = academy::training_style(db, h, a)?;
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM trajectory WHERE hash=?1 AND actor=?2 AND cautious)
        OR EXISTS(SELECT 1 FROM course_pref WHERE hash=?1 AND actor=?2 AND style BETWEEN 1 AND 3)",
        [h, a],
        |q| q.get::<_, bool>(0),
    )? {
        return Ok(base);
    }
    let mut q=db.prepare("SELECT rating,clean FROM player_round WHERE provider='local.arena' AND actor=? ORDER BY n DESC LIMIT 8")?;
    let mut vote = 0;
    let mut failures = 0;
    for (i, row) in q
        .query_map([a], |q| Ok((q.get::<_, i32>(0)?, q.get::<_, bool>(1)?)))?
        .enumerate()
    {
        let (rating, clean) = row?;
        if i < 4 && !clean {
            failures += 1
        }
        vote += match rating {
            3 => 8 - i as i32,
            4 => i as i32 - 8,
            _ => 0,
        };
    }
    let profile = research::profile(db, a)?;
    if vote == 0 && profile.games >= 2 {
        vote = if profile.safety >= 55 {
            1
        } else if profile.safety <= 45 {
            -1
        } else {
            0
        };
    }
    Ok(if failures >= 3 || vote > 0 {
        2
    } else if vote < 0 {
        3
    } else {
        base
    })
}
const LABELS: [&str; 5] = ["未评价", "配合很好", "需要改进", "稳一点", "快一点"];
impl Store {
    pub fn rate_play(&mut self, a: &str, code: usize) -> Result<String> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let r = route(&tx)?.context("请先选择游戏")?;
        ensure!(
            library::supported(&r.id) && (code < 3 || (code < 5 && r.id == "local.arena")),
            "此游戏不支持该反馈"
        );
        let source = library::source(&tx, &r.hash, a)?;
        let trial = research::trial(&tx, &r.hash, a)?;
        let last_trial = trial.rows.last().filter(|_| trial.state != 4).map(|s| s.n);
        let (n,prev)=tx.query_row("SELECT n,rating FROM player_round WHERE provider=?1 AND actor=?2 AND hash=?3 AND (source=?4 OR n=?5)
            AND n=(SELECT max(n) FROM player_round WHERE provider=?1 AND actor=?2)",params![r.id,a,r.hash,source,last_trial],|q|Ok((q.get::<_,i64>(0)?,q.get::<_,u8>(1)? as usize))).optional()?.context("请先用当前策略完成一局有效陪玩")?;
        if prev != code {
            tx.execute(
                "UPDATE player_round SET rating=? WHERE n=?",
                params![code as i64, n],
            )?;
            if code == 2 {
                research::drift(&tx, &r, a)?;
            }
            changed(&tx, &r, a)?;
        }
        tx.commit()?;
        Ok(format!(
            "最近一局 · {}\n{}",
            LABELS[code],
            self.review_play(a, None)?
        ))
    }
}
pub(super) fn status(db: &Connection, r: &Route, a: &str) -> Result<String> {
    let (plays, best, safe) = db
        .query_row(
            "SELECT plays,best,safe FROM player_profile WHERE provider=? AND actor=?",
            [&r.id, a],
            |q| {
                Ok((
                    q.get::<_, i64>(0)?,
                    q.get::<_, i64>(1)?,
                    q.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?
        .unwrap_or_default();
    let (count,last)=db.query_row("SELECT count(*),coalesce((SELECT rating FROM player_round WHERE provider=?1 AND actor=?2 ORDER BY n DESC LIMIT 1),0)
        FROM player_round WHERE provider=?1 AND actor=?2 AND rating<>0",[&r.id,a],|q|Ok((q.get::<_,i64>(0)?,q.get::<_,u8>(1)? as usize)))?;
    let mut s = format!(
        "跨版本累计 {plays} 局 · 安全 {safe} · 最高 {best} · 近 48 局评价 {count} 次 · 上局 {}",
        LABELS.get(last).unwrap_or(&"未知")
    );
    if r.id == "local.arena" {
        s += &format!(
            " · 训练风格 {}",
            academy::label(arena_style(db, &r.hash, a)?)
        );
    }
    let state = if research::running(db, &r.hash, a)? {
        let t = research::trial(db, &r.hash, a)?;
        format!("策略对照 {}/4，暂停训练", t.rows.len())
    } else if library::source(db, &r.hash, a)? != r.hash {
        "固定历史策略，暂停研究".to_string()
    } else if paused(db, &r.hash, a)? {
        "连续两局好评，暂停研究".to_string()
    } else {
        training::status(db, &r.hash, a)?
    };
    Ok(format!("{s}\n{state}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_branches_and_bounded_player_history() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON;
            CREATE TABLE providers(id TEXT PRIMARY KEY,current TEXT);
            CREATE TABLE builds(hash TEXT PRIMARY KEY,provider TEXT,version TEXT,bad INTEGER);
            INSERT INTO builds VALUES('a','local.arena','1.0.0',0),('b','local.arena','1.1.0',0),
              ('c','local.arena','1.1.2',1),('d','local.arena','1.2.0',0);
            INSERT INTO providers VALUES('local.arena','a')",
        )?;
        practice::init(&db)?;
        db.execute_batch("INSERT INTO career(hash,actor,plays,best,safe) VALUES('a','whale',4,8,2),('b','whale',10,20,5),
        ('c','whale',40,50,30),('d','whale',10,20,5),('d','whale/A',1,2,0)")?;
        init(&db)?;
        init(&db)?;
        ensure!(library::highest(&db, "local.arena", [1, 1, 0], true)? == [1, 1, 2]);
        let r = Route {
            id: "local.arena".into(),
            hash: "a".into(),
            version: "1.0.0".into(),
            generation: 1,
            policy: false,
            catalog: Catalog::default(),
        };
        let a = "whale";
        for i in 0..60 {
            let key = format!("run-{i}");
            ensure!(record(&db, &r, a, &key, "a", i, true)?);
            ensure!(!record(&db, &r, a, &key, "a", i, false)?);
        }
        init(&db)?;
        let row=db.query_row("SELECT plays,safe,best,(SELECT count(*) FROM player_round) FROM player_profile WHERE actor='whale'",[],|q|Ok((q.get::<_,i64>(0)?,q.get::<_,i64>(1)?,q.get::<_,i64>(2)?,q.get::<_,i64>(3)?)))?;
        assert_eq!(row, (70, 65, 59, 48));
        db.execute(
            "UPDATE player_round SET rating=4 WHERE session='run-59'",
            [],
        )?;
        ensure!(arena_style(&db, "b", a)? == 3 && arena_style(&db, "b", "whale/A")? == 1);
        db.execute(
            "UPDATE player_round SET clean=0 WHERE session IN ('run-59','run-58','run-57')",
            [],
        )?;
        ensure!(arena_style(&db, "b", a)? == 2);
        db.execute("INSERT INTO pinned_strategy VALUES('a','whale','b')", [])?;
        ensure!(paused(&db, "a", a)? && !paused(&db, "a", "whale/A")?);
        ensure!(record(&db, &r, a, "outdated", "a", 0, true).is_err());
        practice::forget(&db, &r.id, a)?;
        forget(&db, &r.id, a)?;
        init(&db)?;
        ensure!(
            db.query_row("SELECT actor FROM player_profile", [], |q| q
                .get::<_, String>(0))?
                == "whale/A"
        );
        ensure!(
            db.query_row("SELECT count(*) FROM player_round", [], |q| q
                .get::<_, i64>(0))?
                == 0
        );
        Ok(())
    }
}
