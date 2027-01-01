//! Bounded lessons shared by endpoint discovery, course selection and publication.
use super::*;
use crate::policy_lab::{Program, Report};
use serde::Deserialize;
use std::collections::HashSet;

fn style(actor: &str) -> i32 {
    match actor.split('/').next().unwrap_or(actor) {
        "maple" => 2,
        "rin" => 3,
        a if a.starts_with("pet-") => 3,
        _ => 1,
    }
}
pub(super) fn personality(actor: &str) -> &'static str {
    label(style(actor))
}
pub(super) fn label(code: i32) -> &'static str {
    match code {
        2 => "稳健",
        3 => "迅捷",
        _ => "均衡",
    }
}
// Exponentially weighted risk (per mille) bridges the 12-round observation window.
// Two thresholds prevent a single clean race from undoing a cautious adaptation.
pub(super) fn training_style(db: &Connection, h: &str, actor: &str) -> Result<i32> {
    let assist: bool = db
        .query_row(
            "SELECT cautious FROM trajectory WHERE hash=? AND actor=?",
            [h, actor],
            |q| q.get(0),
        )
        .optional()?
        .unwrap_or(false);
    Ok(if assist { 2 } else { preferred(db, h, actor)? })
}
pub(super) fn options(s: &Store, h: Option<&str>, actor: &str, id: &str) -> Result<Value> {
    let mut ctx = if let Some(h) = h {
        racing::options(s, h, actor)?
    } else {
        json!({"incumbent":{"weights":[0,0,0]},"signal":{"weights":[0,0,0]}})
    };
    let current = if let Some(hash) = h
        && id == "local.arena"
    {
        player::arena_style(&s.db, hash, actor)?
    } else if let Some(hash) = h {
        training_style(&s.db, hash, actor)?
    } else {
        style(actor)
    };
    ctx["signal"]["weights"][2] = json!(current);
    ctx["profile"] = json!(style(actor));
    if id == "local.arena" {
        training::context(s, h, actor, &mut ctx)?;
    } else if id == "local.cube" || id == "local.paper" {
        training::course_epoch(s, h, actor, &mut ctx)?;
    }
    if let Some(hash) = h
        && library::supported(id)
    {
        adaptive::personalize(&s.db, id, hash, actor, &mut ctx)?;
    }
    if id == "local.fruit" {
        // Only an approved, active, same-actor course may supply a timing prior.
        let donor:Option<(String,i32)>=s.db.query_row("SELECT b.hash,k.weight FROM learned_skills k JOIN builds b ON k.hash=b.hash JOIN providers p ON p.current=b.hash WHERE k.actor=? AND b.provider='local.race' AND b.bad=0 AND k.skill='corner_brake'",[actor],|q|Ok((q.get(0)?,q.get(1)?))).optional()?;
        ctx["signal"]["weights"][1] = json!(donor.as_ref().map_or(0, |v| v.1));
        ctx["donor"] = json!(donor.map(|v| v.0));
    }
    Ok(ctx)
}

#[derive(Deserialize)]
struct Lap {
    pose: i32,
    hits: i64,
    hp: i64,
    time: i64,
    brakes: u32,
    finished: bool,
    reward: i64,
}
impl Lap {
    fn validate(&self) -> Result<()> {
        ensure!(
            (0..=100).contains(&self.hp)
                && (0..=200).contains(&self.hits)
                && (1..=24001).contains(&self.time)
        );
        ensure!(
            self.reward
                == if self.finished { 100000 } else { 0 } + 100 * self.hp
                    - 1200 * self.hits
                    - self.time
        );
        Ok(())
    }
}
#[derive(Deserialize)]
struct Pair<T> {
    before: T,
    after: T,
}

pub(super) fn course(c: &Value, old: &Program, actor: &str, ctx: &Value) -> Result<Report> {
    ensure!(
        c["stage"] == "reactor"
            && c["old"] == json!(old.weights)
            && c["persona"] == ctx["signal"]["weights"][2]
            && ctx["profile"] == style(actor)
    );
    let r: Report = serde_json::from_value(c["score"].clone())?;
    ensure!(matches!(old.weights.as_slice(), [4..=12, 7, 0..=7]));
    ensure!(
        matches!(r.program.weights.as_slice(), [5..=12, 7, 0..=7])
            && r.program.weights[2] == old.weights[2]
    );
    let mode = (r.program.weights[0] - 5) as usize;
    ensure!(
        c["rate"] == json!([0.48, 0.6, 0.7, 0.8][mode / 2]) && c["decel"] == [550, 850][mode % 2]
    );
    ensure!(
        r.train == 4
            && r.hold == 8
            && r.tried == 8
            && r.passed
            && r.regressions == 0
            && r.program != *old,
        "急弯制动没有进一步改善，保留原版"
    );
    let mut seen = HashSet::new();
    for (key, poses, b, a) in [
        ("train", &[0, -8, 8, 16][..], r.before, r.after),
        (
            "hold",
            &[-25, 25, -10, 10, -18, 18, -30, 30][..],
            r.held_before,
            r.held_after,
        ),
    ] {
        let pairs: Vec<Pair<Lap>> = serde_json::from_value(c[key].clone())?;
        ensure!(pairs.len() == poses.len());
        let (mut before, mut after) = (0, 0);
        for Pair {
            before: x,
            after: y,
        } in pairs
        {
            x.validate()?;
            y.validate()?;
            ensure!(x.pose == y.pose && poses.contains(&x.pose) && seen.insert(x.pose));
            ensure!(
                y.finished && y.hp == 100 && y.hits == 0 && y.brakes > 0 && y.reward > x.reward,
                "急弯回放未满耐久完赛或回报退步"
            );
            before += x.reward;
            after += y.reward;
        }
        ensure!((before, after) == (b, a) && a > b);
    }
    Ok(r)
}

#[derive(Deserialize)]
struct Wave {
    seed: i64,
    score: i64,
    bombs: i64,
    chains: i64,
    strokes: i64,
}
impl Wave {
    fn valid(&self) -> bool {
        (0..=5000).contains(&self.score)
            && self.bombs == 0
            && (0..=110).contains(&self.strokes)
            && (0..=self.strokes).contains(&self.chains)
    }
}
pub(super) fn waves(c: &Value, old: &Program, actor: &str, ctx: &Value) -> Result<Report> {
    let r: Report = serde_json::from_value(c["score"].clone())?;
    ensure!(
        c["stage"] == "waves"
            && c["old"] == json!(old.weights)
            && c["persona"] == ctx["signal"]["weights"][2]
            && ctx["profile"] == style(actor)
    );
    let first = old.weights == [0, 0, 0];
    let warm = c["accepted"] == true;
    if first {
        ensure!(r.program.weights == [1, 0, 0] && !warm && r.tried == 1);
    } else {
        ensure!(matches!(
            r.program.weights.as_slice(),
            [2..=4, 2 | 4 | 6, 0..=8]
        ));
        let cold = &c["cold"][0];
        let transfer = &c["warm"][0];
        if warm {
            let signal = ctx["signal"]["weights"][1].as_i64().context("制动偏好")?;
            ensure!(
                (1..=8).contains(&signal)
                    && ctx["donor"].is_string()
                    && c["horizon"] == (10 - signal) / 2
            );
            ensure!(
                r.tried == 27
                    && transfer["weights"] == json!(r.program.weights)
                    && transfer["score"].as_i64().context("迁移分")?
                        >= cold["score"].as_i64().context("基准分")?
                    && transfer["objective"].as_i64().context("迁移目标")?
                        > cold["objective"].as_i64().context("冷启动目标")?
            );
            let mut baseline = 0;
            let check = c["comparison"].as_array().context("对照")?;
            ensure!(check.len() == 10);
            for (i, p) in check.iter().enumerate() {
                let from: Wave = serde_json::from_value(p["cold"].clone())?;
                ensure!(
                    from.valid()
                        && from.seed == 1009 + 31 * i as i64
                        && p["warm"] == c["hold"][i]["after"]
                );
                baseline += from.score;
            }
            ensure!(r.held_after >= baseline, "迁移在保留集退步，保留原版");
        } else {
            ensure!(cold["weights"] == json!(r.program.weights) && r.program.weights[2] == 0);
        }
    }
    ensure!(
        r.train == 12 && r.hold == 10 && r.passed && r.regressions == 0 && r.program != *old,
        "当前连切课程没有进一步收益"
    );
    for (key, n, start, step, old_sum, new_sum) in [
        ("train", 12, 101, 17, r.before, r.after),
        ("hold", 10, 1009, 31, r.held_before, r.held_after),
    ] {
        let rows: Vec<Pair<Wave>> = serde_json::from_value(c[key].clone())?;
        ensure!(rows.len() == n);
        let (mut a, mut b, mut wins) = (0, 0, 0);
        for (
            i,
            Pair {
                before: x,
                after: y,
            },
        ) in rows.into_iter().enumerate()
        {
            ensure!(
                x.valid()
                    && y.valid()
                    && x.seed == y.seed
                    && x.seed == start + step * i as i64
                    && y.score >= x.score,
                "波次或得分异常"
            );
            wins += usize::from(y.score > x.score);
            a += x.score;
            b += y.score;
        }
        ensure!(a == old_sum && b == new_sum && b > a);
        if key == "hold" {
            ensure!(wins >= 8 && c["wins"] == wins)
        }
    }
    Ok(r)
}

pub(super) fn preferred(db: &Connection, h: &str, actor: &str) -> Result<i32> {
    let choice: Option<i32> = db
        .query_row(
            "SELECT style FROM course_pref WHERE hash=? AND actor=?",
            [h, actor],
            |r| r.get(0),
        )
        .optional()?;
    Ok(choice
        .filter(|x| (1..=3).contains(x))
        .unwrap_or_else(|| style(actor)))
}
pub(super) fn harbor(db: &Connection, h: &str, actor: &str) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT harbor FROM course_pref WHERE hash=? AND actor=?",
            [h, actor],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(false))
}
impl Store {
    pub fn course_setting(&mut self, actor: &str, choice: u8) -> Result<String> {
        let r = self.selected()?.context("请先选择游戏")?;
        ensure!(matches!(
            r.id.as_str(),
            "local.race" | "local.fruit" | "local.arena" | "local.cube" | "local.paper"
        ));
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        valid_route(&tx, &r)?;
        let msg = match choice {
            0..=3 => {
                ensure!(
                    !tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM pending WHERE id=? AND actor=?)",
                        [&r.id, actor],
                        |q| q.get::<_, bool>(0)
                    )?,
                    "请先处理待审候选"
                );
                tx.execute("INSERT INTO course_pref(hash,actor,style) VALUES(?,?,?) ON CONFLICT(hash,actor) DO UPDATE SET style=excluded.style",params![r.hash,actor,choice])?;
                if r.id == "local.arena" {
                    player::changed(&tx, &r, actor)?;
                }
                format!(
                    "当前角色训练偏好为{}型。下次训练生效，连续失误时暂用稳健型。",
                    label(preferred(&tx, &r.hash, actor)?)
                )
            }
            4 | 5 if r.id == "local.race" => {
                ensure!(tx.query_row("SELECT EXISTS(SELECT 1 FROM learned_skills WHERE hash=? AND actor=? AND skill='corner_brake')",[&r.hash,actor],|q|q.get::<_,bool>(0))?,"需要先通过急弯课程");
                tx.execute("INSERT INTO course_pref(hash,actor,harbor) VALUES(?,?,?) ON CONFLICT(hash,actor) DO UPDATE SET harbor=excluded.harbor",params![r.hash,actor,choice==4])?;
                if choice == 4 {
                    "下次返回云端港湾，保留已掌握的急弯技能。"
                } else {
                    "下次前往反应堆回廊。"
                }
                .to_owned()
            }
            _ => bail!("不支持的训练设置"),
        };
        tx.execute("UPDATE routing SET generation=generation+1", [])?;
        tx.commit()?;
        Ok(msg)
    }
}
