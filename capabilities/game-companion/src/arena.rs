//! Recompute the reward, the program tree and the donor comparison before publication.
use super::*;
use crate::policy_lab::{Program, Report};
use serde::Deserialize;
fn tree(code: usize) -> Value {
    const TERMS: [&str; 5] = ["zero", "flight", "frame", "interval", "reserve"];
    if code < 5 {
        return json!(TERMS[code]);
    }
    let n = code - 5;
    json!([
        (["plus", "minus", "mean", "min", "max"][n % 5]),
        tree(n / 25),
        TERMS[n / 5 % 5]
    ])
}
#[derive(Deserialize)]
struct Trial {
    seed: i64,
    hits: i64,
    kills: i64,
    shots: i64,
    health: i64,
    reward: i64,
}
impl Trial {
    fn valid(&self, id: i64) -> bool {
        self.seed == id
            && (0..=180).contains(&self.shots)
            && (0..=self.shots).contains(&self.hits)
            && (0..=self.hits / 3).contains(&self.kills)
            && (0..=100).contains(&self.health)
            && self.reward == 40 * self.hits + 160 * self.kills + self.health - self.shots
    }
    fn objective(&self, style: i64) -> i64 {
        self.reward
            + match style {
                2 => 3 * (self.health - self.shots),
                3 => 0,
                _ => -self.shots,
            }
    }
}
fn batch(epoch: i64) -> (Vec<i64>, Vec<i64>) {
    let offset = 4000 * epoch;
    (
        (0..6).map(|i| offset + 91 + 29 * i).collect(),
        (0..8).map(|i| offset + 2003 + 101 * i).collect(),
    )
}
pub(super) fn verify(c: &Value, old: &Program, ctx: &Value) -> Result<Report> {
    let r: Report = serde_json::from_value(c["score"].clone())?;
    let signal = &ctx["signal"]["weights"];
    let style = signal[2].as_i64().context("训练风格")?;
    let epoch = signal[0].as_i64().context("课程")? / 2;
    let donor = ctx["donor"].is_string() && old.weights[0] != 0;
    ensure!(
        c["stage"] == "arena"
            && c["old"] == json!(old.weights)
            && ctx["incumbent"]["weights"] == c["old"]
            && c["persona"] == style
            && (1..=3).contains(&style)
            && c["epoch"] == epoch
            && (0..=2).contains(&epoch)
            && c["prior"] == signal[1]
            && donor == c["warm"].is_object()
    );
    r.program.validate(3)?;
    let w = &r.program.weights;
    let adopted = c["accepted"].as_bool().context("迁移选择")?;
    let selected = if adopted { "warm" } else { "cold" };
    ensure!(c[selected]["weights"] == json!(w) && (!adopted || donor));
    if old.weights[0] == 0 {
        ensure!(w == &[1, 0, 0] && r.tried == 1 && c["ast"] == "zero");
    } else {
        ensure!(
            (2..=12).contains(&w[0])
                && (2..=96).contains(&r.tried)
                && c["ast"] == tree(((w[1] + 12) * 25 + w[2] + 12) as usize)
        );
    }
    let (a, b) = batch(epoch);
    let mut guard = vec![0x42a47, 805, 899, 956];
    for i in 0..epoch {
        let (x, y) = batch(i);
        guard.extend(x);
        guard.extend(y)
    }
    let duel = c["duel"].as_array().context("迁移回放")?;
    ensure!(
        duel.len()
            == if donor {
                a.len() + b.len() + guard.len()
            } else {
                0
            }
    );
    let (mut index, mut losses, mut wins, mut cold, mut warm, mut gain) = (0, 0, 0, 0, 0, 0);
    for (key, ids) in [("train", a), ("hold", b), ("guard", guard)] {
        let rows = c[key].as_array().context("场景")?;
        ensure!(rows.len() == ids.len());
        let (mut before, mut after) = (0, 0);
        for (row, id) in rows.iter().zip(ids) {
            let x: Trial = serde_json::from_value(row["before"].clone())?;
            let y: Trial = serde_json::from_value(row["after"].clone())?;
            ensure!(
                x.valid(id)
                    && y.valid(id)
                    && y.health > 0
                    && y.health >= x.health
                    && y.reward >= x.reward,
                "训练场场景 {id} 生命或回报退步，保留已批准版本"
            );
            before += x.reward;
            after += y.reward;
            if key == "hold" && y.reward > x.reward {
                wins += 1
            }
            if donor {
                let pair = &duel[index];
                index += 1;
                let l: Trial = serde_json::from_value(pair["before"].clone())?;
                let h: Trial = serde_json::from_value(pair["after"].clone())?;
                ensure!(
                    l.valid(id)
                        && h.valid(id)
                        && pair[if adopted { "after" } else { "before" }] == row["after"]
                );
                if h.reward < l.reward || h.health < l.health || h.health == 0 {
                    losses += 1
                }
                if key == "train" {
                    cold += l.objective(style);
                    warm += h.objective(style)
                }
                if key == "hold" {
                    gain += h.reward - l.reward
                }
            }
        }
        match key {
            "train" => ensure!(
                (before, after) == (r.before, r.after) && after > before,
                "训练未提升"
            ),
            "hold" => ensure!(
                (before, after) == (r.held_before, r.held_after) && after > before,
                "保留集未提升"
            ),
            _ => {}
        }
    }
    if donor {
        ensure!(
            c["losses"] == losses
                && c["cold"]["objective"] == cold
                && c["warm"]["objective"] == warm
                && adopted == (losses == 0 && warm > cold && gain > 0),
            "迁移证据不一致"
        );
    }
    ensure!(
        r.train == 6
            && r.hold == 8
            && c["wins"] == wins
            && wins >= 4
            && r.regressions == 0
            && r.passed
            && r.program != *old,
        "训练场无安全提升"
    );
    Ok(r)
}

// Paired, player-idle runs are checked separately from the shared-pad objective.
pub(super) fn verify_team(c: &Value, old: &Program, ctx: &Value) -> Result<Report> {
    let r = verify(c, old, ctx)?;
    let epoch = c["epoch"].as_i64().context("课程")?;
    let mut ids = batch(epoch).1;
    let strict = c["teamVersion"] == 2;
    if strict {
        ids.extend([0x42a47, 805, 899, 956]);
        for i in 0..epoch {
            let (a, b) = batch(i);
            ids.extend(a);
            ids.extend(b);
        }
        for seed in [2205, 87400, 922921, 2033852] {
            if !ids.contains(&seed) {
                ids.push(seed);
            }
        }
    }
    let rows = c["team"].as_array().context("缺少独立队友回放")?;
    ensure!(rows.len() == ids.len());
    let mut totals = [(0, 0, 0); 2];
    for (id, row) in ids.into_iter().zip(rows) {
        let mut before = None;
        for (index, key) in ["before", "after"].iter().enumerate() {
            let v = &row[*key];
            let a: Trial = serde_json::from_value(v.clone())?;
            let ally = v["ally"].as_i64().context("队友生命")?;
            ensure!(
                a.seed == id
                    && (0..=76).contains(&a.shots)
                    && (0..=a.shots).contains(&a.hits)
                    && (0..=a.hits / 3).contains(&a.kills)
                    && (0..=100).contains(&a.health)
                    && (0..=100).contains(&ally)
                    && a.reward == 40 * a.hits + 160 * a.kills + 2 * a.health + ally - a.shots
            );
            if index == 0 && old.weights[0] == 0 {
                ensure!(a.shots == 0 && ally == 100)
            }
            if strict && let Some((hp, points)) = before {
                // The H15 learned controller survived this seed at 16 HP even though
                // both solo and the untrained squad died. Keep its historical floor.
                let floor = if id == 2033852 && old.weights[0] != 0 {
                    16
                } else {
                    0
                };
                let hp = std::cmp::max(hp, floor);
                ensure!(
                    hp == 0 || a.health > 0,
                    "独立队友场景 {id} 新增阵亡，保留旧策略"
                );
                ensure!(
                    a.health + 12 >= hp && a.reward + 120 >= points,
                    "独立队友场景 {id} 生存或收益退步超限"
                );
            }
            before = Some((a.health, a.reward));
            let (reward, hp, hits) = &mut totals[index];
            *reward += a.reward;
            *hp += a.health;
            *hits += a.hits;
        }
    }
    ensure!(
        totals[1].0 > totals[0].0 && totals[1].1 >= totals[0].1 && totals[1].2 > 0,
        "独立队友未提升或玩家生存退步"
    );
    Ok(r)
}
