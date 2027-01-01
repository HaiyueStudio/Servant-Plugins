//! Audit both fixed-step table experiments and long-horizon spatial programs.
use super::*;
use crate::policy_lab::{Program, Report};

fn drop_result(v: &Value, id: i64) -> Result<(i64, bool, i64)> {
    let balls = v["balls"].as_i64().context("剩球")?;
    let peak = v["peak"].as_i64().context("反弹高度")?;
    let returned = v["returned"].as_bool().context("回击")?;
    ensure!(v["id"] == id && (2..=3).contains(&balls) && (-450..=500).contains(&peak));
    ensure!(v["cost"].as_i64().is_some_and(|k| (0..=6).contains(&k)));
    // JS rounds the peak only after detecting the crossing.
    ensure!(if returned { peak >= -140 } else { peak <= -140 });
    let value = balls * 100 + if returned { 1000 } else { 0 } + ((peak + 350) / 10).max(0);
    ensure!(v["reward"] == value);
    Ok((balls, returned, value))
}

pub(super) fn verify(c: &Value, old: &Program, ctx: &Value, table: bool) -> Result<Report> {
    let r: Report = serde_json::from_value(c["score"].clone())?;
    let epoch = ctx["signal"]["weights"][0].as_i64().context("研究轮次")? / 2;
    ensure!(
        (0..=2).contains(&epoch)
            && c["epoch"] == epoch
            && c["old"] == json!(old.weights)
            && ctx["incumbent"]["weights"] == c["old"]
    );
    r.program.validate(3)?;
    let w = &r.program.weights;
    let first = old.weights[0] == 0;
    let bias = ctx["signal"]["weights"][1]
        .as_i64()
        .context("个人搜索参数")?;
    let extra = !first
        && if table {
            (2..=12).contains(&bias) && bias % 2 == 0
        } else {
            (0..12).contains(&bias) && bias % 4 != 0
        };
    let valid = |v: [i16; 3]| {
        matches!(v, [2, 3 | 5 | 7 | 9 | 11, -4 | 0 | 4])
            || (extra && matches!(v,[2,k,-4|0|4] if i64::from(k)==bias))
    };
    let order = |k: i16| matches!(k, 0 | 4 | 8) || extra && i64::from(k) == bias;
    if table {
        ensure!(c["stage"] == "table");
        if first {
            ensure!(w == &[1, 0, 12] && r.tried == 1)
        } else {
            ensure!(valid([w[0], w[1], w[2]]) && r.tried == if extra { 18 } else { 15 })
        }
    } else {
        ensure!(
            c["stage"] == "expedition"
                && r.tried == 3 + usize::from(extra)
                && order(w[2])
                && c["patterns"] == 544320
        );
        let depth = if first {
            6
        } else if old.weights[0] < 9 {
            10
        } else {
            12
        };
        ensure!(w[0] == depth && w[1] == if depth == 12 { 3 } else { 1 });
        cube::operators(c)?;
    }
    let choices = c["choices"].as_array().context("候选")?;
    ensure!(
        choices.len() == r.tried
            && choices[0]["weights"] == json!(w)
            && choices[0]["objective"] == r.after
    );
    let mut weights = std::collections::BTreeSet::new();
    for choice in choices {
        let v: [i16; 3] = serde_json::from_value(choice["weights"].clone())?;
        ensure!(weights.insert(v), "重复候选");
        ensure!(
            if table {
                if first { v == [1, 0, 12] } else { valid(v) }
            } else {
                v[0] == w[0] && v[1] == w[1] && order(v[2])
            },
            "未知候选"
        );
        ensure!(
            choice["cost"]
                .as_u64()
                .is_some_and(|n| n <= if table { 48 } else { 8 * 2500001 })
        );
        ensure!(
            choice["objective"]
                .as_i64()
                .is_some_and(|n| (0..=if table { 8 * 1385 } else { 800 }).contains(&n))
        );
    }
    for pair in choices.windows(2) {
        let objective = |x: &Value| -> Result<(i64, std::cmp::Reverse<u64>)> {
            Ok((
                x["objective"].as_i64().context("目标")?,
                std::cmp::Reverse(x["cost"].as_u64().context("开销")?),
            ))
        };
        ensure!(objective(&pair[0])? >= objective(&pair[1])?);
    }
    let batch = |e: i64, hold: bool| -> Vec<(i64, usize)> {
        (0..if hold { 12 } else { 8 })
            .map(|i| {
                if table {
                    (e * 120 + if hold { 40 } else { 0 } + i, 0)
                } else {
                    (
                        e * 4000 + if hold { 2321 } else { 171 } + i * 47,
                        if e == 0 {
                            [4, 6, 8, 9][i as usize % 4]
                        } else {
                            18 + i as usize % 6
                        },
                    )
                }
            })
            .collect()
    };
    let mut guard = if table {
        (96..100).map(|i| (i, 0)).collect()
    } else {
        vec![(19, 2), (21, 3), (23, 2), (25, 3)]
    };
    for i in 0..epoch {
        guard.extend(batch(i, false));
        guard.extend(batch(i, true))
    }
    let mut wins = 0;
    for (key, ids) in [
        ("train", batch(epoch, false)),
        ("hold", batch(epoch, true)),
        ("guard", guard),
    ] {
        let rows = c[key].as_array().context("实验")?;
        ensure!(rows.len() == ids.len());
        let (mut before, mut after) = (0, 0);
        let mut cost = 0;
        for (row, (id, length)) in rows.iter().zip(ids) {
            let (a, b) = if table {
                let x = drop_result(&row["before"], id)?;
                let y = drop_result(&row["after"], id)?;
                ensure!(y.0 >= x.0 && (!x.1 || y.1), "落球场景 {id} 丢球或失去回击");
                (x.2, y.2)
            } else {
                let a = cube::replay_long(&row["before"], id as u32, length, &old.weights)?;
                let b = cube::replay_long(&row["after"], id as u32, length, w)?;
                ensure!(b >= a, "旧盘面退步");
                (a, b)
            };
            cost += row["after"]["cost"].as_u64().context("成本")?;
            before += a;
            after += b;
            if key == "hold" && b > a {
                wins += 1
            }
        }
        match key {
            "train" => ensure!(
                (before, after) == (r.before, r.after)
                    && after > before
                    && choices[0]["cost"] == cost,
                "训练未提升"
            ),
            "hold" => ensure!(
                (before, after) == (r.held_before, r.held_after) && after > before,
                "保留集未提升"
            ),
            _ => {}
        }
    }
    ensure!(
        r.train == 8
            && r.hold == 12
            && r.passed
            && r.regressions == 0
            && r.program != *old
            && wins >= 3
            && c["wins"] == wins
    );
    Ok(r)
}
