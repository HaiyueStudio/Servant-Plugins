use crate::model::*;
use anyhow::{Result, ensure};
pub type Policy = Vec<i32>;
pub fn validate(p: &Policy) -> Result<()> {
    ensure!(p.len() == N && p.iter().all(|&v| (0..=HZ as i32).contains(&v)));
    Ok(())
}
pub fn duration(p: &Policy, lane: usize) -> i32 {
    jump_program(p[lane])
}
#[derive(Clone, Copy)]
pub struct Runner {
    pub x: f64,
    pub h: f64,
    pub vx: f64,
    vy: f64,
    pub jumps: i32,
    held: i32,
    pub failed: bool,
    pub arrived: bool,
}
impl Runner {
    pub fn new(x: f64) -> Self {
        Self {
            x,
            h: 0.,
            vx: 0.,
            vy: 0.,
            held: 0,
            jumps: 0,
            failed: false,
            arrived: false,
        }
    }
    pub fn drive(&mut self, policy: &Policy, axis: i32, jump: bool, auto: bool) {
        self.drive_on(&GAPS, policy, axis, jump, auto)
    }
    pub fn drive_on(
        &mut self,
        gaps: &crate::navigation::Course,
        policy: &Policy,
        axis: i32,
        jump: bool,
        auto: bool,
    ) {
        if self.failed || self.arrived {
            return;
        }
        let dt = 1. / HZ;
        let target = axis as f64 * SPEED;
        self.vx += (target - self.vx).clamp(-ACCEL * dt, ACCEL * dt);
        if self.h == 0. && auto && axis > 0 {
            if FLAG_TICKS > 0 && self.x >= GOAL - FLAG_LEAD {
                self.held = FLAG_TICKS;
            }
            for (i, &(edge, _)) in gaps.iter().enumerate() {
                if (0.0..=LEAD).contains(&(edge - self.x)) {
                    self.held = duration(policy, i);
                    break;
                }
            }
        }
        let pressing = if auto { self.held > 0 } else { jump };
        if pressing && self.h == 0. {
            self.vy = JUMP;
            self.jumps += 1;
        }
        self.held = (self.held - 1).max(0);
        self.x = (self.x + self.vx * dt).clamp(0., GOAL);
        self.vy -= if self.vy > 0. {
            if pressing { RISE } else { CUT }
        } else {
            FALL
        } * dt;
        self.h = (self.h + self.vy * dt).max(0.);
        if self.h == 0. {
            self.vy = 0.;
            self.failed = gaps
                .iter()
                .any(|&(edge, w)| self.x >= edge && self.x < edge + w);
        }
        self.arrived = self.x >= GOAL && (FLAG_TICKS == 0 || self.h > 0.2);
    }
}
// Identical integration for the live partner, training samples and the release gate.
const PHASES: u32 = 47;
const FIT: [u32; 6] = [0, 7, 14, 21, 28, 35];
pub fn benchmark_split() -> Vec<bool> {
    (0..PHASES).map(|seed| FIT.contains(&seed)).collect()
}
fn landing(lane: usize, seed: u32, p: &Policy) -> f64 {
    let edge = GAPS[lane].0;
    let mut r = Runner::new(edge - 4. - (seed % PHASES) as f64 / PHASES as f64);
    for _ in 0..(HZ as usize * 3) {
        r.drive(p, 1, false, true);
        if r.failed || r.jumps > 0 && r.h == 0. {
            return r.x - edge - GAPS[lane].1;
        }
    }
    -20.
}
fn score(lane: usize, seed: u32, p: &Policy) -> i32 {
    let margin = landing(lane, seed, p);
    if margin < 0. {
        (margin * 100.) as i32
    } else {
        1000 - ((margin - 0.65).abs() * 160.) as i32
    }
}
pub fn episode(seed: u32, p: &Policy) -> i32 {
    (0..N).map(|i| score(i, seed, p)).sum()
}
pub fn train(p: &Policy, budget: u64) -> Result<Policy> {
    validate(p)?;
    let mut best = p.clone();
    let mut gain = 0;
    let mut spent = 0;
    for i in 0..N {
        let eval =
            |candidate: &Policy| -> i32 { FIT.iter().map(|&k| score(i, k, candidate)).sum() };
        let before = eval(p);
        for ticks in 1..=(HZ * JUMP / RISE).ceil() as i32 {
            spent += FIT.len() as u64;
            ensure!(spent <= budget, "training budget");
            let mut candidate = p.clone();
            candidate[i] = ticks;
            let delta = eval(&candidate) - before;
            if delta > gain {
                gain = delta;
                best = candidate;
            }
        }
    }
    Ok(best)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_gap() {
        let base = vec![0; N];
        let margin = landing(0, 0, &base);
        assert!(
            margin >= 0.,
            "SHORT_LANDING margin={margin:.3} gap={} ticks={}",
            GAPS[0].1,
            duration(&base, 0)
        );
    }
    #[test]
    fn partner_finishes() {
        let mut p = vec![0; N];
        for _ in 0..N {
            p = train(&p, 2048).unwrap();
        }
        for seed in 0..47 {
            for i in 0..N {
                assert!(
                    landing(i, seed, &p) > 0.2,
                    "UNSAFE_LANDING lane={i} seed={seed}"
                );
            }
        }
        let mut bot = Runner::new(4.);
        for _ in 0..(HZ * 12.) as usize {
            bot.drive(&p, 1, false, true);
        }
        println!("CANDIDATE {:?}", p);
        assert!(bot.arrived && !bot.failed && bot.jumps == if FLAG_TICKS > 0 { 4 } else { 3 });
        assert_eq!(p, train(&p, 2048).unwrap());
    }
    #[test]
    fn invalid_parameters() {
        assert!(validate(&vec![1]).is_err());
        assert!(train(&vec![0; N], 1).is_err());
    }
}
