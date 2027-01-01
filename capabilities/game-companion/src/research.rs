//! Within-actor ABBA crossover. Both programs must already be approved.
//! Freeze the trade-off before observing outcomes and never mix trial rows into training.
use super::*;
use serde::{Deserialize, Serialize};

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS comparison_pref(
      provider TEXT REFERENCES providers ON DELETE CASCADE,actor TEXT,PRIMARY KEY(provider,actor));
      CREATE TABLE IF NOT EXISTS comparison(
      n INTEGER PRIMARY KEY AUTOINCREMENT,hash TEXT REFERENCES builds ON DELETE CASCADE,
      actor TEXT,baseline TEXT REFERENCES builds ON DELETE CASCADE,state INTEGER DEFAULT 0,
      safety INTEGER,samples TEXT DEFAULT '[]',stamp INTEGER DEFAULT(unixepoch()),UNIQUE(hash,actor));
      CREATE INDEX IF NOT EXISTS comparison_actor ON comparison(actor,n);")?;
    confidence::init(db)
}
pub(super) fn forget(db: &Connection, id: &str, a: &str) -> Result<()> {
    db.execute(
        "DELETE FROM comparison_pref WHERE provider=? AND actor=?",
        [id, a],
    )?;
    db.execute("DELETE FROM comparison WHERE actor=? AND hash IN (SELECT hash FROM builds WHERE provider=?)",[a,id])?;
    Ok(())
}

#[derive(Default, Clone, Debug)]
pub(super) struct Profile {
    pub games: i64,
    pub rounds: i64,
    pub lifetime: i64,
    pub ratings: i64,
    pub safety: i64,
}
pub(super) fn profile(db: &Connection, a: &str) -> Result<Profile> {
    // Equal game weights. A high score in pinball cannot outweigh a whole cube history.
    let mut q=db.prepare("SELECT rating,clean FROM player_round WHERE provider=? AND actor=? ORDER BY n DESC LIMIT 48")?;
    let mut p = Profile::default();
    let mut sum = 0;
    for id in ["local.arena", "local.paper", "local.cube"] {
        let mut weight = 0;
        let mut bias = 0;
        let mut count = 0;
        for (i, row) in q
            .query_map([id, a], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)))?
            .enumerate()
        {
            let (vote, clean) = row?;
            let w = 8 - (i as i64 / 6);
            let signal = match vote {
                3 => 35,
                4 => -35,
                1 if clean => -4,
                1 => -12,
                2 if !clean => 26,
                2 => 0,
                _ if !clean => 12,
                _ => 0,
            };
            bias += signal * w;
            weight += w;
            count += 1;
            p.ratings += i64::from(vote != 0);
        }
        p.rounds += count;
        let (plays, safe) = db
            .query_row(
                "SELECT plays,safe FROM player_profile WHERE provider=? AND actor=?",
                [id, a],
                |q| Ok((q.get::<_, i64>(0)?, q.get::<_, i64>(1)?)),
            )
            .optional()?
            .unwrap_or_default();
        p.lifetime += plays;
        if plays >= 2 {
            let recent = if weight == 0 { 0 } else { bias / weight };
            // Historical risk is a weak prior. Cap its contribution so old habits can fade.
            let older = plays - count;
            let historical = if older > 0 {
                let recent_safe: i64 = db.query_row(
                    "SELECT coalesce(sum(clean),0) FROM player_round WHERE provider=? AND actor=?",
                    [id, a],
                    |q| q.get(0),
                )?;
                12 * (older - safe + recent_safe).clamp(0, older) / older
            } else {
                0
            };
            sum += if count == 0 {
                historical
            } else if older > 0 {
                (recent * 4 + historical) / 5
            } else {
                recent
            };
            p.games += 1;
        }
    }
    p.safety = if p.games == 0 {
        50
    } else {
        (50 + sum / p.games).clamp(20, 80)
    };
    Ok(p)
}
impl Profile {
    pub fn label(&self) -> String {
        format!(
            "{} 款有效 · 累计 {} 局 · 近期 {} 局 · {} 条评价 · 安全权重 {}%",
            self.games, self.lifetime, self.rounds, self.ratings, self.safety
        )
    }
}
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub(super) struct Sample {
    pub n: i64,
    pub score: i64,
    pub clean: bool,
    pub frames: i64,
}
#[derive(Default, Clone, Debug)]
pub(super) struct Trial {
    pub id: i64,
    pub base: String,
    pub version: String,
    pub state: i64,
    pub safety: i64,
    pub rows: Vec<Sample>,
}
const ORDER: [bool; 4] = [true, false, false, true];
impl Trial {
    pub fn label(&self) -> &'static str {
        match self.state {
            0 if self.id == 0 => "等待可比较版本",
            0 => "交叉对照中",
            1 => "当前策略胜出",
            2 => "已降级到对照策略",
            3 => "差异不足，保留当前",
            4 => "已停止对照",
            6 => "参与差异过大，保留当前",
            _ => "时长差异过大，保留当前",
        }
    }
    pub fn delta(&self, pair: usize) -> Option<i64> {
        let (x, y) = if pair == 0 { (0, 1) } else { (3, 2) };
        let (a, b) = (self.rows.get(x)?, self.rows.get(y)?);
        let performance = 100 * (a.score - b.score) / a.score.max(b.score).max(1);
        let safe = 100 * (i64::from(a.clean) - i64::from(b.clean));
        Some((performance * (100 - self.safety) + safe * self.safety) / 100)
    }
    fn verdict(&self, cube: bool) -> i64 {
        if self.rows.len() < 4 {
            return 0;
        }
        if !cube
            && self.rows.as_chunks::<2>().0.iter().any(|pair| {
                let (x, y) = (pair[0].frames, pair[1].frames);
                x.min(y) * 4 < x.max(y) * 3
            })
        {
            return 5;
        }
        let (x, y) = (self.delta(0).unwrap(), self.delta(1).unwrap());
        let safe = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, s)| s.clean)
            .map(|(i, _)| if ORDER[i] { 1 } else { -1 })
            .sum::<i32>();
        if x <= -10 && y <= -10 && safe <= 0 {
            2
        } else if x >= 10 && y >= 10 && safe >= 0 {
            1
        } else {
            3
        }
    }
}
pub(super) fn trial(db: &Connection, h: &str, a: &str) -> Result<Trial> {
    let mut t = Trial::default();
    if let Some((id, base, version, state, safety, rows, bad)) = db
        .query_row(
            "SELECT c.n,c.baseline,b.version,c.state,c.safety,c.samples,b.bad
        FROM comparison c JOIN builds b ON b.hash=c.baseline WHERE c.hash=? AND c.actor=?",
            [h, a],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, bool>(6)?,
                ))
            },
        )
        .optional()?
    {
        t = Trial {
            id,
            base,
            version,
            state: if bad { 4 } else { state },
            safety,
            rows: serde_json::from_str(&rows)?,
        };
        ensure!(t.rows.len() <= 4 && (t.state != 0 || t.rows.len() < 4));
    }
    Ok(t)
}
pub(super) fn running(db: &Connection, h: &str, a: &str) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM comparison c JOIN builds b ON b.hash=c.baseline WHERE c.hash=? AND c.actor=? AND state=0 AND NOT b.bad)",[h,a],|q|q.get(0))?)
}
type Assignment = (String, Option<(i64, usize)>);
pub(super) fn plan(db: &Connection, h: &str, a: &str) -> Result<Assignment> {
    let source = library::source(db, h, a)?;
    if source == h && running(db, h, a)? {
        let t = trial(db, h, a)?;
        let i = t.rows.len();
        return Ok((if ORDER[i] { source } else { t.base }, Some((t.id, i))));
    }
    Ok((source, None))
}
pub(super) fn enabled(db: &Connection, id: &str, a: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM comparison_pref WHERE provider=? AND actor=?)",
        [id, a],
        |q| q.get(0),
    )?)
}
pub(super) fn available(db: &Connection, id: &str, a: &str) -> Result<()> {
    ensure!(
        !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pending WHERE id=? AND actor=?)",
            [id, a],
            |q| q.get::<_, bool>(0)
        )?,
        "已有待审方案，请先审查或丢弃"
    );
    Ok(())
}
pub(super) fn arm(db: &Connection, h: &str, base: &str, a: &str) -> Result<()> {
    let p = profile(db, a)?;
    db.execute(
        "INSERT OR REPLACE INTO comparison(hash,actor,baseline,safety) VALUES(?,?,?,?)",
        params![h, a, base, p.safety],
    )?;
    confidence::start(db, h, a)
}
pub(super) fn cancel(db: &Connection, h: &str, a: &str) -> Result<()> {
    db.execute(
        "UPDATE comparison SET state=4 WHERE hash=? AND actor=? AND state IN (0,2)",
        [h, a],
    )?;
    Ok(())
}
pub(super) fn finish(
    db: &Connection,
    r: &Route,
    a: &str,
    session: &str,
    frames: i64,
) -> Result<()> {
    let mut t = trial(db, &r.hash, a)?;
    let row = db.query_row(
        "SELECT n,score,clean FROM player_round WHERE session=?",
        [session],
        |q| {
            Ok(Sample {
                n: q.get(0)?,
                score: q.get(1)?,
                clean: q.get(2)?,
                frames,
            })
        },
    )?;
    t.rows.push(row);
    let Some(state) = confidence::advance(db, r, a, &t, t.verdict(r.id == "local.cube"))? else {
        return Ok(());
    };
    ensure!(
        db.execute(
            "UPDATE comparison SET samples=?,state=? WHERE n=? AND state=0",
            params![serde_json::to_string(&t.rows)?, state, t.id]
        )? == 1
    );
    if state == 2 {
        db.execute(
            "INSERT INTO pinned_strategy VALUES(?,?,?)",
            [&r.hash, a, &t.base],
        )?;
        player::changed(db, r, a)?;
        training::notify(db, &r.hash, a, 4)?;
    }
    if state != 0 {
        if state != 2 && confidence::stats(db, t.id)?.is_some() {
            training::notify(
                db,
                &r.hash,
                a,
                match state {
                    1 => 5,
                    3 => 6,
                    _ => 7,
                },
            )?;
        }
        t.state = state;
        db.execute(
            "INSERT INTO journal(id,hash,event,detail,actor) VALUES(?,?,'个人策略对照',?,?)",
            params![r.id, r.hash, t.label(), a],
        )?;
    }
    Ok(())
}
// Re-open a fresh comparison only on new, sustained evidence. Failures alone never pin.
pub(super) fn drift(db: &Connection, r: &Route, a: &str) -> Result<bool> {
    if !enabled(db, &r.id, a)? || library::source(db, &r.hash, a)? != r.hash {
        return Ok(false);
    }
    let t = trial(db, &r.hash, a)?;
    if !matches!(t.state, 1 | 3) || t.rows.len() != 4 {
        return Ok(false);
    }
    let (count,unsafe_rounds,negative)=db.query_row("SELECT count(*),coalesce(sum(1-clean),0),coalesce(sum(rating=2),0)
        FROM (SELECT clean,rating FROM player_round WHERE hash=? AND actor=? AND source=hash AND n>? ORDER BY n DESC LIMIT 3)",
        params![r.hash,a,t.rows[3].n],|q|Ok((q.get::<_,i64>(0)?,q.get::<_,i64>(1)?,q.get::<_,i64>(2)?)))?;
    if count != 3 || (unsafe_rounds < 3 && negative < 2) {
        return Ok(false);
    }
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pending WHERE id=? AND actor=?)",
        [&r.id, a],
        |q| q.get::<_, bool>(0),
    )? {
        return Ok(false);
    }
    arm(db, &r.hash, &t.base, a)?;
    db.execute("INSERT INTO journal(id,hash,event,detail,actor) VALUES(?,?,'复测','近期表现变化，重新开始对照',?)",params![r.id,r.hash,a])?;
    Ok(true)
}
impl Store {
    pub fn compare(&mut self, a: &str, on: bool) -> Result<String> {
        self.set_comparison(a, on, false)
    }
    pub fn long_study(&mut self, a: &str) -> Result<String> {
        self.set_comparison(a, true, true)
    }
    fn set_comparison(&mut self, a: &str, on: bool, long: bool) -> Result<String> {
        let r = self.selected()?.context("请选择游戏")?;
        ensure!(library::supported(&r.id), "此游戏暂不支持对照");
        let mut prior: Option<String> =
            self.db
                .query_row("SELECT prior FROM providers WHERE id=?", [&r.id], |q| {
                    q.get(0)
                })?;
        if on && let Some(h) = &prior {
            let (x, y) = (self.package(&r.hash)?, self.package(h)?);
            if !library::compatible(&x, &y) {
                // After a runtime-only migration the old build is never a valid control.
                // Let users opt into the next compatible upgrade without running it now.
                ensure!(long, "请等待同运行时的策略升级");
                prior = None;
            }
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        valid_route(&tx, &r)?;
        if on {
            ensure!(library::source(&tx, &r.hash, a)? == r.hash, "请先解除固定");
            tx.execute(
                "INSERT OR IGNORE INTO comparison_pref VALUES(?,?)",
                [&r.id, a],
            )?;
            if running(&tx, &r.hash, a)? {
                ensure!(
                    long == confidence::stats(&tx, trial(&tx, &r.hash, a)?.id)?.is_some(),
                    "请先关闭进行中的对照"
                );
            }
            if long {
                tx.execute("INSERT OR IGNORE INTO long_pref VALUES(?,?)", [&r.id, a])?;
            } else {
                tx.execute(
                    "DELETE FROM long_pref WHERE provider=? AND actor=?",
                    [&r.id, a],
                )?;
            }
            if let Some(h) = prior
                && !running(&tx, &r.hash, a)?
            {
                ensure!(tx.query_row("SELECT EXISTS(SELECT 1 FROM builds WHERE hash=? AND provider=? AND NOT bad)",[&h,&r.id],|q|q.get::<_,bool>(0))?,"旧版已隔离");
                if candidates::settings(&tx, h.as_str(), a)?
                    != candidates::settings(&tx, &r.hash, a)?
                {
                    available(&tx, &r.id, a)?;
                    arm(&tx, &r.hash, &h, a)?;
                    player::changed(&tx, &r, a)?;
                }
            }
        } else {
            tx.execute(
                "DELETE FROM comparison_pref WHERE provider=? AND actor=?",
                [&r.id, a],
            )?;
            tx.execute("UPDATE comparison SET state=4 WHERE actor=? AND state=0 AND hash IN (SELECT hash FROM builds WHERE provider=?)",[a,&r.id])?;
        }
        tx.commit()?;
        self.research_status(a)
    }
    pub fn research_status(&self, a: &str) -> Result<String> {
        let r = self.selected()?.context("尚未选择游戏")?;
        let t = trial(&self.db, &r.hash, a)?;
        let control = if t.id == 0 {
            String::new()
        } else {
            format!(" · 对照版 {}", t.version)
        };
        let next = if t.id != 0 && t.state == 0 {
            if ORDER[t.rows.len()] {
                " · 下局当前策略"
            } else {
                " · 下局对照策略"
            }
        } else {
            ""
        };
        let long = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM long_pref WHERE provider=? AND actor=?)",
            [&r.id, a],
            |q| q.get::<_, bool>(0),
        )?;
        Ok(format!(
            "{}{control}\n{} · {} · {}/4{}\n{}",
            r.id,
            if long {
                "长期对照已开启 · 3 轮"
            } else if enabled(&self.db, &r.id, a)? {
                "自动对照已开启"
            } else {
                "自动对照已关闭"
            },
            t.label(),
            t.rows.len(),
            next,
            format_args!(
                "{}\n{}\n{}",
                profile(&self.db, a)?.label(),
                adaptive::axes(&self.db, &r.id, a)?.label(&r.id),
                confidence::stats(&self.db, t.id)?
                    .map(|s| s.label())
                    .unwrap_or_default()
            )
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_block(scores: [i64; 4], safe: [bool; 4], safety: i64) -> Trial {
        let rows = scores
            .into_iter()
            .zip(safe)
            .enumerate()
            .map(|(i, (score, clean))| Sample {
                n: i as i64 + 1,
                score,
                clean,
                frames: 600,
            })
            .collect();
        Trial {
            rows,
            safety,
            id: 1,
            ..Trial::default()
        }
    }
    #[test]
    fn personal_crossover_is_paired_safe_and_exposure_matched() {
        let mut t = test_block([120, 200, 200, 120], [true; 4], 50);
        assert_eq!(t.verdict(false), 2);
        t.rows[1].frames = 400;
        assert_eq!(t.verdict(false), 5);
        assert_eq!(t.verdict(true), 2);
        t.rows.pop();
        assert_eq!(t.verdict(false), 0);
        assert_eq!(test_block([0, 0, 0, 0], [true; 4], 50).verdict(false), 3);
        assert_eq!(test_block([0, 2, 2, 3], [false; 4], 50).verdict(true), 3);
        assert_eq!(
            test_block([0, 100, 100, 0], [true, false, false, true], 20).verdict(false),
            3
        );
        assert_eq!(
            test_block([90, 100, 100, 90], [true; 4], 50).verdict(false),
            3
        );
        assert_eq!(
            test_block([100, 90, 90, 100], [false, true, true, false], 65).verdict(false),
            2
        );
        assert_eq!(
            test_block([100, 90, 90, 100], [false, true, true, false], 20).verdict(false),
            2
        );
        // Same two policies, different preferences. A safety-first player benefits from switching.
        assert_eq!(
            test_block([100, 45, 45, 100], [false, true, true, false], 65).verdict(false),
            2
        );
        assert_eq!(
            test_block([100, 45, 45, 100], [false, true, true, false], 20).verdict(false),
            3
        );
    }
    #[test]
    fn transfer_is_scoped_and_publication_sees_updated_profile() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("personal-{}", token()?));
        let s = Store::at(dir.clone())?;
        let db = &s.db;
        db.execute_batch("INSERT INTO builds(hash,provider,version) VALUES ('a','local.arena','1.0.0'),('b','local.paper','1.0.0'),('c','local.cube','1.0.0'),('d','local.cube','1.1.0');
            INSERT INTO providers VALUES('local.arena','a',NULL),('local.paper','b',NULL),('local.cube','d','c');")?;
        for (id, h) in [("local.paper", "b"), ("local.cube", "d")] {
            let r = Route {
                hash: h.into(),
                id: id.into(),
                version: "1.0.0".into(),
                policy: false,
                generation: 1,
                catalog: Catalog::default(),
            };
            for i in 0..3 {
                player::record(db, &r, "whale", &format!("{id}{i}"), h, 1, false)?;
            }
        }
        assert_eq!(profile(db, "whale")?.safety, 62);
        assert_eq!(player::arena_style(db, "a", "whale")?, 2);
        assert_eq!(player::arena_style(db, "a", "whale/p")?, 1);
        db.execute(
            "INSERT INTO course_pref(hash,actor,style) VALUES('a','whale',3)",
            [],
        )?;
        assert_eq!(player::arena_style(db, "a", "whale")?, 3);
        db.execute("INSERT INTO trajectory VALUES('a','whale',600,1)", [])?;
        assert_eq!(player::arena_style(db, "a", "whale")?, 2);
        let r = Route {
            hash: "d".into(),
            id: "local.cube".into(),
            version: "1.1.0".into(),
            policy: false,
            generation: 1,
            catalog: Catalog::default(),
        };
        db.execute(
            "INSERT INTO comparison_pref VALUES('local.cube','whale')",
            [],
        )?;
        arm(db, "d", "c", "whale")?;
        let old = plan(db, "d", "whale")?;
        for (i, h) in ["d", "c", "c", "d"].iter().enumerate() {
            let session = format!("sample{i}");
            assert_eq!(plan(db, "d", "whale")?.0, *h);
            player::record(
                db,
                &r,
                "whale",
                &session,
                h,
                if *h == "d" { 3 } else { 1 },
                true,
            )?;
            finish(db, &r, "whale", &session, 650)?;
        }
        assert_eq!(trial(db, "d", "whale")?.state, 1);
        for i in 0..3 {
            player::record(db, &r, "whale", &format!("drift{i}"), "d", 0, false)?;
            assert_eq!(drift(db, &r, "whale")?, i == 2);
        }
        assert_ne!(plan(db, "d", "whale")?, old);
        assert_eq!(plan(db, "d", "whale/p")?.1, None);
        db.execute("UPDATE builds SET bad=1 WHERE hash='c'", [])?;
        assert!(!running(db, "d", "whale")?);
        assert_eq!(trial(db, "d", "whale")?.state, 4);
        player::forget(db, "local.cube", "whale")?;
        ensure!(
            profile(db, "whale")?.games == 1
                && trial(db, "d", "whale")?.id == 0
                && !enabled(db, "local.cube", "whale")?
        );
        drop(s);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
