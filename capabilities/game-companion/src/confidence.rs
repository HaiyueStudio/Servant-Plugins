//! Fixed horizon. Treat ties as non-wins on both sides, never peek to stop early.
use super::*;
use serde::{Deserialize, Serialize};
pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS long_pref(provider TEXT,actor TEXT,
        PRIMARY KEY(provider,actor), FOREIGN KEY(provider,actor) REFERENCES comparison_pref ON DELETE CASCADE);
        CREATE TABLE IF NOT EXISTS long_run(n INTEGER PRIMARY KEY REFERENCES comparison ON DELETE CASCADE,
        history TEXT DEFAULT '[]');")?;
    Ok(())
}
pub(super) fn start(db: &Connection, h: &str, a: &str) -> Result<()> {
    db.execute(
        "INSERT INTO long_run(n) SELECT c.n FROM comparison c JOIN builds b ON c.hash=b.hash
        JOIN long_pref p ON p.provider=b.provider AND p.actor=c.actor WHERE c.hash=? AND c.actor=?",
        [h, a],
    )?;
    Ok(())
}
#[derive(Serialize, Deserialize, Debug)]
struct Pair {
    delta: i64,
    safety: i64,
}
#[derive(Default, Debug, Serialize)]
pub(super) struct Stats {
    pairs: Vec<Pair>,
}
pub(super) fn stats(db: &Connection, id: i64) -> Result<Option<Stats>> {
    let value: Option<String> = db
        .query_row("SELECT history FROM long_run WHERE n=?", [id], |q| q.get(0))
        .optional()?;
    value
        .map(|s| {
            Ok(Stats {
                pairs: serde_json::from_str(&s)?,
            })
        })
        .transpose()
}
fn interval(wins: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (0., 1.);
    }
    let n = n as f64;
    let p = wins as f64 / n;
    let z = 1.959963984540054;
    let k = z * z / n;
    let m = (p + k / 2.) / (1. + k);
    let d = z * ((p * (1. - p) + k / 4.) / n).sqrt() / (1. + k);
    ((m - d).max(0.), (m + d).min(1.))
}
impl Stats {
    fn counts(&self) -> (usize, usize, usize) {
        let w = self.pairs.iter().filter(|p| p.delta >= 10).count();
        let l = self.pairs.iter().filter(|p| p.delta <= -10).count();
        (w, l, self.pairs.len() - w - l)
    }
    pub fn label(&self) -> String {
        let n = self.pairs.len();
        let (w, l, t) = self.counts();
        if n == 0 {
            return "长期对照 0/6 对 · 暂无区间".into();
        }
        let (lo, hi) = interval(w, n);
        format!(
            "长期 {n}/6 对 · 胜 {w} 负 {l} 平 {t} · 优势比例 95% 区间 {:.0}–{:.0}%",
            100. * lo,
            100. * hi
        )
    }
    fn decide(&self) -> i64 {
        let n = self.pairs.len();
        if n < 6 {
            return 0;
        }
        let (w, l, _) = self.counts();
        let safe = self.pairs.iter().map(|p| p.safety).sum::<i64>();
        if safe >= 0 && interval(w, n).0 > 0.5 {
            1
        } else if safe <= 0 && interval(l, n).0 > 0.5 {
            2
        } else {
            3
        }
    }
}
// A paired score is hard to interpret if manual control dominated only one side.
// Old kits may lack this field on both sides. Never impute zero for unknown input.
fn exposure(db: &Connection, id: &str, n: i64) -> Result<Option<i64>> {
    Ok(db
        .query_row("SELECT human,auto FROM participation WHERE n=?", [n], |q| {
            let (h, k) = (q.get::<_, i64>(0)?, q.get::<_, i64>(1)?);
            Ok(if id == "local.cube" {
                i64::from(h > 0) * 100
            } else {
                100 * h / (h + k).max(1)
            })
        })
        .optional()?)
}
fn matched(x: Option<i64>, y: Option<i64>) -> bool {
    match (x, y) {
        (None, None) => true,
        (Some(a), Some(b)) => a.abs_diff(b) <= 20,
        _ => false,
    }
}
// Re-key the next block so a late process from the preceding block cannot fill slot zero.
pub(super) fn advance(
    db: &Connection,
    r: &Route,
    a: &str,
    t: &research::Trial,
    state: i64,
) -> Result<Option<i64>> {
    if state == 0 || state == 5 {
        return Ok(Some(state));
    }
    let Some(mut s) = stats(db, t.id)? else {
        return Ok(Some(state));
    };
    ensure!(s.pairs.len() <= 4 && s.pairs.len().is_multiple_of(2));
    for (i, x, y) in [(0, 0, 1), (1, 3, 2)] {
        if !matched(
            exposure(db, &r.id, t.rows[x].n)?,
            exposure(db, &r.id, t.rows[y].n)?,
        ) {
            return Ok(Some(6));
        }
        s.pairs.push(Pair {
            delta: t.delta(i).context("缺失对照")?,
            safety: i64::from(t.rows[x].clean) - i64::from(t.rows[y].clean),
        });
    }
    let decision = s.decide();
    let id = if decision == 0 {
        db.execute(
            "INSERT OR REPLACE INTO comparison(hash,actor,baseline,safety) VALUES(?,?,?,?)",
            params![r.hash, a, t.base, t.safety],
        )?;
        db.last_insert_rowid()
    } else {
        t.id
    };
    db.execute(
        "INSERT OR REPLACE INTO long_run VALUES(?,?)",
        params![id, serde_json::to_string(&s.pairs)?],
    )?;
    Ok((decision != 0).then_some(decision))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn participation_mismatch_stops_instead_of_treating_it_as_a_loss() {
        assert!(matched(None, None));
        assert!(!matched(None, Some(0)));
        assert!(matched(Some(10), Some(30)));
        assert!(!matched(Some(10), Some(31)));
    }
    #[test]
    fn exhaustive_horizon_and_safety() {
        assert_eq!(interval(0, 0), (0., 1.));
        assert!((interval(6, 6).0 - 0.6096657).abs() < 1e-6);
        for mut code in 0..729 {
            let mut s = Stats::default();
            for _ in 0..6 {
                assert_eq!(s.decide(), 0);
                s.pairs.push(Pair {
                    delta: (code % 3 - 1) * 10,
                    safety: 0,
                });
                code /= 3;
            }
            let (w, l, _) = s.counts();
            let expected = if w == 6 {
                1
            } else if l == 6 {
                2
            } else {
                3
            };
            assert_eq!(s.decide(), expected);
            s.pairs[2].safety = if w == 6 { -1 } else { 1 };
            assert_eq!(s.decide(), 3);
        }
    }
    #[test]
    fn repeated_restart_and_private_rollback() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("long-pet-{}", token()?));
        let mut s = Store::at(dir.clone())?;
        let r = Route {
            hash: "b".into(),
            id: "local.cube".into(),
            version: "1.1.0".into(),
            generation: 1,
            policy: false,
            catalog: Catalog::default(),
        };
        let a = "whale/p";
        s.db.execute_batch("INSERT INTO builds(hash,provider,version) VALUES ('a','local.cube','1.0.0'),('b','local.cube','1.1.0');
       INSERT INTO providers VALUES('local.cube','b','a');
       INSERT INTO comparison_pref VALUES('local.cube','whale/p');
       INSERT INTO long_pref VALUES('local.cube','whale/p');")?;
        research::arm(&s.db, "b", "a", a)?;
        let mut ids = std::collections::HashSet::new();
        for i in 0..12 {
            drop(s);
            s = Store::at(dir.clone())?;
            let tx = s.db.transaction()?;
            let (source, slot) = research::plan(&tx, "b", a)?;
            assert!(ids.insert(slot.unwrap()));
            assert_eq!(source, if matches!(i % 4, 0 | 3) { "b" } else { "a" });
            let key = format!("k{i}");
            player::record(
                &tx,
                &r,
                a,
                &key,
                &source,
                if source == "a" { 3 } else { 1 },
                true,
            )?;
            research::finish(&tx, &r, a, &key, 300)?;
            let t = research::trial(&tx, "b", a)?;
            assert_eq!(t.safety, 50);
            assert_eq!(t.state, if i == 11 { 2 } else { 0 });
            assert_eq!(stats(&tx, t.id)?.unwrap().pairs.len(), (i + 1) / 4 * 2);
            assert_eq!(
                library::source(&tx, "b", a)?,
                if i == 11 { "a" } else { "b" }
            );
            assert_eq!(library::source(&tx, "b", "whale")?, "b");
            tx.commit()?;
        }
        player::forget(&s.db, "local.cube", a)?;
        for table in ["long_pref", "long_run", "pinned_strategy", "comparison"] {
            assert_eq!(
                s.db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                    .get::<_, i64>(0))?,
                0
            );
        }
        drop(s);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
