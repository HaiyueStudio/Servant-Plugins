//! Independent audit of generated 2x2 operators and controller evidence.
//! The host replays a fixed curriculum without trusting the plugin's success flags.
use super::*;
use crate::policy_lab::{Program, Report};
use std::collections::{HashMap, VecDeque};
type State = [u8; 24];
const IDENTITY: State = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
];
fn rotate(i: usize) -> State {
    let a = i / 4;
    let b = (a + 1) % 3;
    let c = (a + 2) % 3;
    std::array::from_fn(|j| {
        let mut xyz = [j / 12, (j / 6) % 2, (j / 3) % 2];
        let mut normal = j % 3;
        if xyz[a] == i / 2 % 2 {
            xyz.swap(b, c);
            let flip = if i % 2 == 1 { b } else { c };
            xyz[flip] = 1 - xyz[flip];
            if normal != a {
                normal = 3 - a - normal
            }
        }
        (((xyz[0] * 2 + xyz[1]) * 2 + xyz[2]) * 3 + normal) as u8
    })
}
fn apply(s: State, k: usize, ops: &[State; 12]) -> State {
    s.map(|j| ops[k][j as usize])
}
fn challenge(mut seed: u32, length: usize, ops: &[State; 12]) -> State {
    let mut s = IDENTITY;
    let mut axis = 0;
    for i in 0..length {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        axis = if i == 0 {
            seed % 3
        } else {
            (axis + 1 + (seed >> 14) % 2) % 3
        };
        s = apply(s, (axis * 4 + (seed >> 18) % 4) as usize, ops);
    }
    s
}
fn explore(ops: &[State; 12], start: State, depth: i16) -> HashMap<State, i16> {
    let mut seen = HashMap::from([(start, 0)]);
    let mut queue = VecDeque::from([(start, 0)]);
    while let Some((s, d)) = queue.pop_front() {
        if d >= depth {
            continue;
        }
        for k in 0..12 {
            let next = apply(s, k, ops);
            if let std::collections::hash_map::Entry::Vacant(e) = seen.entry(next) {
                e.insert(d + 1);
                queue.push_back((next, d + 1));
            }
        }
    }
    seen
}
struct Audit<'a> {
    ops: &'a [State; 12],
    front: i16,
    library: HashMap<State, i16>,
}
impl<'a> Audit<'a> {
    fn new(ops: &'a [State; 12], p: &Program) -> Result<Self> {
        p.validate(3)?;
        ensure!(matches!(
            p.weights.as_slice(),
            [0, 0, 0] | [1..=3, 1..=3, 0 | 4 | 8]
        ));
        Ok(Self {
            ops,
            front: p.weights[0],
            library: explore(ops, IDENTITY, p.weights[1]),
        })
    }
    fn validate(&self, row: &Value, seed: u32, n: usize) -> Result<i64> {
        ensure!(row["seed"] == seed && row["length"] == n);
        let mut state = challenge(seed, n, self.ops);
        let reachable = explore(self.ops, state, self.front)
            .keys()
            .any(|s| self.library.contains_key(s));
        let reward = if let Some(path) = row["path"].as_array() {
            ensure!(reachable && path.len() <= 6);
            let mut met = false;
            for (i, op) in path.iter().enumerate() {
                if i <= self.front as usize
                    && self.library.get(&state) == Some(&((path.len() - i) as i16))
                {
                    met = true
                }
                let k = op.as_u64().filter(|k| *k < 12).context("非法操作")?;
                state = apply(state, k as usize, self.ops);
            }
            ensure!(state == IDENTITY && (met || path.len() <= self.front as usize));
            100 - path.len() as i64
        } else {
            ensure!(!reachable && row["path"].is_null());
            0
        };
        ensure!(row["reward"] == reward);
        Ok(reward)
    }
}
fn batch(epoch: u32, hold: bool) -> Vec<(u32, usize)> {
    (0..if hold { 12 } else { 8 })
        .map(|i| {
            (
                (if hold { 2121 } else { 71 }) + epoch * 4000 + i * 43,
                if epoch > 0 { 6 } else { (i % 4 + 2) as usize },
            )
        })
        .collect()
}
pub(super) fn verify(c: &Value, old: &Program, ctx: &Value) -> Result<Report> {
    let r: Report = serde_json::from_value(c["score"].clone())?;
    let epoch = ctx["signal"]["weights"][0].as_u64().context("课程")? / 2;
    ensure!(
        epoch <= 2
            && c["stage"] == "cube"
            && c["old"] == json!(old.weights)
            && ctx["incumbent"]["weights"] == c["old"]
            && c["epoch"] == epoch
            && c["persona"] == ctx["signal"]["weights"][2]
    );
    let ops: [State; 12] = std::array::from_fn(rotate);
    ensure!(
        c["operators"] == json!(ops)
            && c["inverse"] == json!((0..12).map(|i| i ^ 1).collect::<Vec<_>>()),
        "控制算子与格点旋转不符"
    );
    let x = Audit::new(&ops, old)?;
    let y = Audit::new(&ops, &r.program)?;
    let depth = if old.weights[0] == 0 {
        3
    } else if epoch == 0 {
        5
    } else {
        6
    };
    ensure!(
        r.program.weights[0] + r.program.weights[1] == depth && c["macros"] == y.library.len() - 1
    );
    ensure!(
        c["choices"][0]["weights"] == json!(r.program.weights)
            && c["choices"].as_array().is_some_and(|v| v.len() == r.tried)
            && r.tried == if depth == 6 { 3 } else { 6 }
    );
    let mut guard = vec![(19, 2), (21, 3), (23, 2), (25, 3)];
    let epoch = epoch as u32;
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
        let rows = c[key].as_array().context("场景")?;
        ensure!(rows.len() == ids.len());
        let (mut before, mut after) = (0, 0);
        for (row, (seed, n)) in rows.iter().zip(ids) {
            let a = x.validate(&row["before"], seed, n)?;
            let b = y.validate(&row["after"], seed, n)?;
            ensure!(b >= a, "旧局面退步");
            if key == "hold" && b > a {
                wins += 1
            }
            before += a;
            after += b;
        }
        match key {
            "train" => ensure!(
                after > before && (before, after) == (r.before, r.after),
                "训练没有提升"
            ),
            "hold" => ensure!(
                after > before && (before, after) == (r.held_before, r.held_after),
                "保留局面没有提升"
            ),
            _ => {}
        }
    }
    ensure!(
        r.train == 8
            && r.hold == 12
            && r.regressions == 0
            && wins >= 4
            && c["wins"] == wins
            && r.passed
            && r.program != *old
    );
    Ok(r)
}

pub(super) fn operators(c: &Value) -> Result<()> {
    let ops: [State; 12] = std::array::from_fn(rotate);
    ensure!(
        c["operators"] == json!(ops)
            && c["inverse"] == json!((0..12).map(|i| i ^ 1).collect::<Vec<_>>())
    );
    Ok(())
}
pub(super) fn replay_long(v: &Value, seed: u32, length: usize, w: &[i16]) -> Result<i64> {
    let ops = std::array::from_fn(rotate);
    let mut state = challenge(seed, length, &ops);
    ensure!(v["length"] == length && v["seed"] == seed);
    let bound = match w[0] {
        0..=3 => w[0] + w[1],
        6 | 10 => w[0],
        12 => 14,
        _ => bail!("程序无效"),
    };
    let cost = v["cost"].as_u64().context("开销")?;
    ensure!(cost <= if bound == 14 { 2500001 } else { 100001 });
    let reward = if let Some(path) = v["path"].as_array() {
        ensure!(path.len() <= bound as usize);
        for k in path {
            let i = k.as_u64().filter(|i| *i < 12).context("非法转层")?;
            state = apply(state, i as usize, &ops);
        }
        ensure!(state == IDENTITY, "还原校验失败");
        100 - path.len() as i64
    } else {
        ensure!(v["path"].is_null() && ((bound as usize) < length || cost >= 100000));
        0
    };
    ensure!(v["reward"] == reward);
    Ok(reward)
}
