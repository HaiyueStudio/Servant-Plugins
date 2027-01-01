//! Validate the numeric evidence independently of the embedded simulator.
use super::*;
use crate::policy_lab::{Program, Report};
use serde::Deserialize;
use std::collections::HashSet;
#[derive(Deserialize)]
struct Run {
    pose: u16,
    meters: i64,
    hits: i64,
    loss: i64,
    reward: i64,
}
#[derive(Deserialize)]
struct Pair {
    before: Run,
    after: Run,
}
impl Run {
    fn valid(&self) -> bool {
        (0..=15000).contains(&self.meters)
            && (0..=100).contains(&self.loss)
            && (0..=100).contains(&self.hits)
            && self.reward
                == self.meters
                    - self.hits * 1200
                    - self.loss * 100
                    - if self.loss == 100 { 10000 } else { 0 }
    }
}
pub(super) fn verify(proof: &Value, prior: &Program) -> Result<Report> {
    let r: Report = serde_json::from_value(proof["score"].clone())?;
    ensure!(proof["old"] == json!(prior.weights) && proof["seconds"] == 10);
    r.program.validate(3)?;
    ensure!(matches!(
        r.program.weights.as_slice(),
        [1..=4, 0..=7, 0..=7]
    ));
    let mut seen = HashSet::new();
    for (key, n, before, after) in [
        ("train", 12, r.before, r.after),
        ("hold", 10, r.held_before, r.held_after),
    ] {
        let pairs: Vec<Pair> = serde_json::from_value(proof[key].clone())?;
        ensure!(pairs.len() == n);
        let (mut b, mut a, mut wins) = (0, 0, 0);
        for Pair {
            before: x,
            after: y,
        } in pairs
        {
            ensure!(x.valid() && y.valid() && x.pose == y.pose && seen.insert(x.pose));
            ensure!(if key == "train" {
                x.pose < 12
            } else {
                (201..=210).contains(&x.pose)
            });
            ensure!(
                y.hits <= x.hits
                    && y.loss <= x.loss
                    && y.meters >= x.meters
                    && y.reward >= x.reward,
                "起点 {} 有退步，保留当前策略",
                x.pose
            );
            b += x.reward;
            a += y.reward;
            wins += usize::from(y.meters > x.meters);
        }
        ensure!(b == before && a == after && a > b, "收益未提高");
        if key == "hold" {
            ensure!(wins >= 8 && proof["wins"] == wins, "保留路段胜率不足");
        }
    }
    ensure!(r.train == 12 && r.hold == 10 && r.regressions == 0 && r.passed && r.program != *prior);
    Ok(r)
}
pub(super) fn options(s: &Store, h: &str, actor: &str) -> Result<Value> {
    let pkg = s.package(h)?;
    let personal = candidates::settings(&s.db, h, actor)?;
    let incumbent = if personal.is_null() {
        pkg.manifest["ranker"]["base"].clone()
    } else {
        personal
    };
    let manual: Option<String> =
        s.db.query_row(
            "SELECT sample FROM observations WHERE hash=? AND actor=?",
            [h, actor],
            |q| q.get(0),
        )
        .optional()?;
    let signal = if let Some(data) = manual {
        ensure!(
            serde_json::from_str::<Value>(&data)?[1] == false,
            "赛车当前仅支持提高安全巡航速度"
        );
        [0, 0, 1]
    } else {
        let proof = practice::lesson(&s.db, h, actor)?.proof;
        [
            i32::from(proof["damage"].as_u64().unwrap_or(0) > 0),
            i32::from(proof["wide"].as_u64().unwrap_or(0) > 120),
            0,
        ]
    };
    Ok(json!({"incumbent":incumbent,"signal":{"weights":signal}}))
}

pub(super) fn already_failed(db: &Connection, h: &str, actor: &str, ctx: &Value) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM failed_probe WHERE hash=? AND actor=? AND context=?)",
        params![h, actor, ctx.to_string()],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn evidence() -> Value {
        let pairs = |span: std::ops::Range<i32>| {
            span.map(|pose|json!({"before":{"pose":pose,"meters":20,"reward":20,"loss":0,"hits":0},"after":{"pose":pose,"meters":30,"reward":30,"loss":0,"hits":0}})).collect::<Vec<_>>()
        };
        json!({"old":[4,0,0],"seconds":10,"wins":10,"train":pairs(0..12),"hold":pairs(201..211),
        "score":{"train":12,"hold":10,"before":240,"after":360,"held_before":200,"held_after":300,"tried":30,"program":{"weights":[4,7,3]},"passed":true,"regressions":0}})
    }
    #[test]
    fn rejects_overlap_fabricated_returns_and_damage() {
        let p = Program {
            weights: vec![4, 0, 0],
        };
        assert!(verify(&evidence(), &p).is_ok());
        for (key, v) in [
            ("pose", 205),
            ("reward", 999),
            ("hits", 1),
            ("loss", 50),
            ("meters", 19),
        ] {
            let mut x = evidence();
            x["hold"][0]["after"][key] = json!(v);
            assert!(verify(&x, &p).is_err());
        }
        let mut x = evidence();
        x["hold"][0] = x["train"][0].clone();
        assert!(verify(&x, &p).is_err());
        assert!(
            verify(
                &evidence(),
                &Program {
                    weights: vec![4, 1, 0]
                }
            )
            .is_err()
        );
    }
    #[test]
    fn long_term_and_failed_experiments_follow_data_lifecycle() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("PRAGMA foreign_keys=ON;CREATE TABLE providers(id TEXT PRIMARY KEY);CREATE TABLE builds(hash TEXT PRIMARY KEY,provider TEXT);INSERT INTO builds VALUES('v1','local.race'),('v2','local.race');")?;
        practice::init(&db)?;
        db.execute(
            "INSERT INTO practice(hash,actor,origin,data) VALUES('v1','whale','v1',?)",
            [json!({"score":300}).to_string()],
        )?;
        practice::init(&db)?;
        for n in 0..21 {
            growth::play(&db, "v1", "whale", n, true)?;
        }
        let stats = |h: &str| {
            db.query_row(
                "SELECT plays,best,safe FROM career WHERE actor='whale' AND hash=?",
                [h],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                },
            )
        };
        let context = json!({"signal":[0,0,0]});
        db.execute(
            "INSERT INTO failed_probe VALUES('v1','whale',?)",
            [context.to_string()],
        )?;
        assert!(already_failed(&db, "v1", "whale", &context)?);
        assert!(!already_failed(&db, "v1", "maple", &context)?);
        assert!(!already_failed(
            &db,
            "v1",
            "whale",
            &json!({"signal":[1,0,0]})
        )?);
        practice::migrate(&db, "v2", Some("v1"))?;
        assert!(!already_failed(&db, "v2", "whale", &context)?);
        growth::play(&db, "v2", "whale", 400, false)?;
        assert_eq!(stats("v1")?, (22, 300, 21));
        assert_eq!(stats("v2")?, (23, 400, 21));
        practice::forget(&db, "local.race", "whale")?;
        assert!(stats("v1").optional()?.is_none() && stats("v2").optional()?.is_none());
        assert!(!already_failed(&db, "v1", "whale", &context)?);
        Ok(())
    }
}
