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

// Keep a run-up in reserve until the player commits to a crossing.
#[derive(Default)]
pub struct Escort {
    moving: bool,
    commit_until: f64,
    recent: f64,
    steps: usize,
}
impl Escort {
    pub fn axis(&mut self, gaps: &Course, a: Runner, b: Runner, prior: Option<u64>) -> i32 {
        self.steps += 1;
        let intent = (a.vx.abs() / SPEED).min(1.);
        let trend = self.recent;
        self.recent = trend + (intent - trend) * 0.025;
        let weight = (self.steps as f64 / (HZ * 2.)).min(1.) * 0.5;
        let pace =
            (prior.unwrap_or(85).min(100) as f64 / 100.) * (1. - weight) + weight * self.recent;
        let lead = 0.6 + 1.45 * pace;
        if b.h > 0. || b.x < self.commit_until {
            return 1;
        }
        let mut target = a.x + lead;
        if let Some(&(edge, width)) = gaps.iter().find(|(edge, _)| *edge > b.x) {
            if a.x > edge - 2.1 && b.x >= edge - 4.5 {
                self.commit_until = edge + width + 0.2;
                return 1;
            }
            target = target.min(edge - 2.0);
        }
        if a.x >= GOAL - 2.0 {
            return 1;
        }
        let distance = target - b.x;
        if self.moving {
            self.moving = distance > 0.12
        } else {
            self.moving = distance > 0.6
        }
        self.moving as i32
    }
}
#[test]
fn waits_then_finishes_after_player_hesitates() {
    for seed in 1..=64 {
        let gaps = course(seed);
        let (p, _) = solve(gaps).unwrap();
        for pace in [0, 50, 100] {
            let mut leader = Runner::new(3.);
            let mut partner = Runner::new(4.);
            let mut escort = Escort::default();
            let mut pauses = 0;
            let mut wait = 0;
            for _ in 0..2400 {
                if pauses < N && leader.x >= gaps[pauses].0 - 3.4 && wait == 0 {
                    wait = 120;
                    pauses += 1;
                }
                if wait > 0 {
                    wait -= 1;
                    if wait == 0 {
                        assert_eq!(partner.jumps, pauses as i32 - 1, "early jump {seed}")
                    }
                    leader.drive_on(&gaps, &p, 0, false, false);
                } else {
                    leader.drive_on(&gaps, &p, 1, false, true);
                }
                let axis = escort.axis(&gaps, leader, partner, Some(pace));
                partner.drive_on(&gaps, &p, axis, false, true);
                if leader.arrived && partner.arrived {
                    break;
                }
            }
            assert!(
                leader.arrived && partner.arrived && pauses == N,
                "{seed} {pace} {} {}",
                leader.x,
                partner.x
            );
        }
    }
}
