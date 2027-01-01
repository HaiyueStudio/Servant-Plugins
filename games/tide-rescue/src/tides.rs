//! A rescue boat can move at most two lanes per turn. The current changes the
//! cost of a move. The human pilot has a helicopter and picks any beacon first.
use anyhow::{Result, ensure};
pub type Policy = [i32; 3];
pub const ROUNDS: u8 = 12;
#[derive(Clone, Copy)]
pub struct Sea {
    pub buoys: [i32; 5],
    pub reef: usize,
    pub east: bool,
}
impl Sea {
    pub fn at(seed: u32, turn: u8) -> Self {
        let mut rng = seed.wrapping_add((turn as u32).wrapping_mul(0x9e3779b9));
        let mut sample = || {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            rng >> 15
        };
        Sea {
            buoys: std::array::from_fn(|_| (sample() % 6) as i32 + 1),
            reef: (sample() % 5) as usize,
            east: sample() % 2 == 0,
        }
    }
    pub fn value(&self, lane: usize) -> i32 {
        if self.reef == lane {
            -4
        } else {
            self.buoys[lane]
        }
    }
    fn cost(&self, from: usize, to: usize) -> i32 {
        if from == to || (from < to) == self.east {
            0
        } else {
            from.abs_diff(to) as i32
        }
    }
    pub fn rescue(&self, from: usize, human: usize, p: Policy) -> (usize, i32) {
        let dest = (0..5)
            .filter(|&to| from.abs_diff(to) <= 2)
            .max_by_key(|&to| {
                self.buoys[to]
                    - p[0] * i32::from(self.reef == to)
                    - p[1] * i32::from(to == human)
                    - p[2] * self.cost(from, to)
            })
            .unwrap();
        (dest, self.resolve(from, human, dest))
    }
    pub fn resolve(&self, from: usize, human: usize, dest: usize) -> i32 {
        let points = self.value(human) + if dest == human { 0 } else { self.value(dest) }
            - self.cost(from, dest);
        points
    }
}
pub fn episode(seed: u32, p: Policy) -> i32 {
    let mut pos = 2;
    let mut total = 0;
    for turn in 0..ROUNDS {
        let sea = Sea::at(seed, turn);
        let human = if (turn as u32 + seed % 4) % 4 == 0 {
            (seed % 5) as usize
        } else {
            (0..5).max_by_key(|&j| sea.value(j)).unwrap()
        };
        let (to, points) = sea.rescue(pos, human, p);
        total += points;
        pos = to;
    }
    total
}
pub fn train(budget: u64) -> Result<Policy> {
    let mut best = ([0; 3], i32::MIN);
    ensure!((1280..=2048).contains(&budget));
    for reef in [0, 3, 7, 10] {
        for share in [0, 2, 4, 6, 8] {
            for cost in 0..4 {
                let p = [reef, share, cost];
                let score = (1..=16).map(|i| episode(557 * i, p)).sum();
                if score > best.1 {
                    best = (p, score)
                }
            }
        }
    }
    Ok(best.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn training_generalizes() {
        let p = train(2048).unwrap();
        let gain: i32 = (100..200).map(|s| episode(s, p) - episode(s, [0; 3])).sum();
        assert!(gain > 500);
        assert!(train(1).is_err());
    }
    #[test]
    fn reachable_and_no_double_count() {
        let s = Sea {
            reef: 0,
            buoys: [3, 1, 2, 1, 6],
            east: true,
        };
        assert!(s.rescue(0, 2, [7, 8, 1]).0 <= 2);
        assert_eq!(s.rescue(2, 4, [0; 3]), (4, 6));
    }
}
