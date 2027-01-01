use crate::{
    model::*,
    policy::Runner,
    program,
    world::{World, explore},
};
use serde_json::{Value, json};
pub type Course = [(f64, f64); N];
pub fn course(seed: u32) -> Course {
    if seed == 0 {
        return GAPS;
    }
    let mut x = seed;
    let mut draw = || {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        x >> 16
    };
    std::array::from_fn(|i| {
        (
            GAPS[i].0 + (draw() % 3) as f64 - 1.,
            (2 + draw() % 4) as f64,
        )
    })
}
// Each edge is a simulated run-up, jump and landing. Verify at several takeoff offsets.
struct Traverse(Course);
impl World for Traverse {
    type State = (usize, i32);
    fn actions(&self) -> &[u8] {
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
    }
    fn won(&self, s: &Self::State) -> bool {
        s.0 == N
    }
    fn estimate(&self, s: &Self::State) -> i32 {
        s.1
    }
    fn step(&self, &(i, cost): &Self::State, a: u8) -> Option<Self::State> {
        let (edge, width) = self.0[i];
        let ticks = hold(width, a);
        let mut penalty = 0;
        for offset in [0., 0.32, 0.67] {
            let mut bot = Runner::new(edge - 3. - offset);
            let p = vec![ticks; N];
            for _ in 0..(HZ as usize * 3) {
                bot.drive_on(&self.0, &p, 1, false, true);
                if bot.failed {
                    return None;
                }
                if bot.jumps > 0 && bot.h == 0. {
                    break;
                }
            }
            let margin = bot.x - edge - width;
            if bot.h != 0. || margin < 0.2 {
                return None;
            }
            penalty += ((margin - 0.65).abs() * 100.) as i32;
        }
        Some((i + 1, cost + penalty))
    }
}
fn hold(width: f64, a: u8) -> i32 {
    (program::priority(width as i32, 0) + (a as i32 - 5) * 3).clamp(1, HZ as i32)
}
pub fn solve(gaps: Course) -> Option<(Vec<i32>, usize)> {
    let q = explore(&Traverse(gaps), (0, 0), 256, N as u16);
    if !q.solved {
        return None;
    }
    Some((
        q.path
            .iter()
            .enumerate()
            .map(|(i, &a)| hold(gaps[i].1, a))
            .collect(),
        q.discovered,
    ))
}
pub fn trace(seed: u32) -> Option<Value> {
    let gaps = course(seed);
    let (p, seen) = solve(gaps)?;
    let mut bot = Runner::new(4.);
    let mut frames = vec![];
    for t in 0..(12. * HZ) as usize {
        bot.drive_on(&gaps, &p, 1, false, true);
        if t % 4 == 0 || bot.failed || bot.arrived {
            frames.push(json!([t, bot.x, bot.h, bot.jumps]));
        }
        if bot.failed || bot.arrived {
            break;
        }
    }
    Some(
        json!({"seed":seed,"gaps":gaps,"seen":seen,"holds":p,"frames":frames,"solved":bot.arrived&&!bot.failed}),
    )
}
#[cfg(test)]
#[test]
fn generated_courses() {
    for seed in 1..=64 {
        assert_eq!(trace(seed).unwrap()["solved"], true, "seed {seed}");
    }
}
