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
            .max_by_key(|&to| self.rank(from, human, to, p))
            .unwrap();
        (dest, self.resolve(from, human, dest))
    }
    pub fn resolve(&self, from: usize, human: usize, dest: usize) -> i32 {
        self.value(human) + if dest == human { 0 } else { self.value(dest) } - self.cost(from, dest)
    }
}
// Retain only the last lane and aggregate counters in the live game. On
// completion the bridge receives a percentage, sample count and outcome.
#[derive(Default, Clone, Copy)]
pub struct Rhythm {
    last: Option<usize>,
    changes: u32,
    predicted: u32,
    samples: u32,
    pub planned: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outlook {
    rate: u32,
    radius: u32,
    greedy: u32,
}

impl Outlook {
    pub fn bounds(self) -> (u32, u32) {
        (
            self.rate.saturating_sub(self.radius),
            (self.rate + self.radius).min(100),
        )
    }
}

impl Rhythm {
    pub fn measured(&self) -> Option<u32> {
        (self.samples == u32::from(ROUNDS - 1))
            .then(|| (self.changes * 100 + self.samples / 2) / self.samples)
    }

    // A successful prior is worth four transitions. The current round can
    // outweigh it. Neither paused frames nor the boat's moves are observations.
    pub fn observe(&mut self, lane: usize, prior: Option<u32>, sea: Sea) -> Option<Outlook> {
        if let Some(previous) = self.last {
            self.samples += 1;
            if previous != lane {
                self.changes += 1;
                if prior.is_some() && sea.alternate(previous) == lane {
                    self.predicted += 1;
                }
            }
        }
        self.last = Some(lane);
        prior.map(|p| self.outlook(p))
    }

    pub fn outlook(&self, p: u32) -> Outlook {
        // One of the four switches coincides with the greedy guess even
        // for a uniform pilot. Smooth with 2 matches / 3 pseudo-switches.
        let trials = self.changes + 3;
        let greedy = 100 * (4 * (self.predicted + 2)).saturating_sub(trials) / (3 * trials);
        let denominator = 4 + self.samples;
        Outlook {
            rate: (4 * p + 100 * self.changes) / denominator,
            // Cover either direction of a 20-point opening adjustment,
            // reduced as actual transitions replace the prior.
            radius: 80_u32.div_ceil(denominator),
            greedy,
        }
    }
}

impl Sea {
    fn alternate(&self, human: usize) -> usize {
        (0..5)
            .filter(|&i| i != human)
            .max_by_key(|&i| self.value(i))
            .unwrap()
    }

    // Predicted next-turn reward if the pilot stays or switches. Both
    // estimates are in 1/400 point units. A switch can go to any other lane.
    fn estimate(&self, boat: usize, human: usize, p: Policy, greedy: u32) -> [i32; 2] {
        let scores: [i32; 5] = std::array::from_fn(|i| self.rescue(boat, i, p).1);
        let uniform = scores.iter().sum::<i32>() - scores[human];
        let preferred = 4 * scores[self.alternate(human)];
        [
            400 * scores[human],
            100 * uniform + greedy as i32 * (preferred - uniform),
        ]
    }

    fn rank(&self, from: usize, human: usize, to: usize, p: Policy) -> i32 {
        self.buoys[to]
            - p[0] * i32::from(self.reef == to)
            - p[1] * i32::from(to == human)
            - p[2] * self.cost(from, to)
    }
    // The pilot sees exactly the same next tide in the lane cards. No future
    // player input is used. Tie-break only: never sacrifice immediate team
    // points or overrule a strict policy preference to hedge the next turn.
    pub fn plan(
        &self,
        from: usize,
        human: usize,
        p: Policy,
        forecast: Option<(Sea, Outlook)>,
    ) -> (usize, i32, bool) {
        let (base, points) = self.rescue(from, human, p);
        let Some((next, change)) = forecast else {
            return (base, points, false);
        };
        let best = self.rank(from, human, base, p);
        let (low, high) = change.bounds();
        let [stay, switch] = next.estimate(base, human, p, change.greedy);
        let chosen = (0..5)
            .filter(|&i| {
                i != base
                    && from.abs_diff(i) <= 2
                    && self.rank(from, human, i, p) == best
                    && self.resolve(from, human, i) >= points
            })
            .filter_map(|i| {
                let [a, b] = next.estimate(i, human, p, change.greedy);
                // Difference is affine in the switching rate: its worst
                // value anywhere in this band is at one of the endpoints.
                let gain = |r: i32| (100 - r) * (a - stay) + r * (b - switch);
                let a = gain(low as i32);
                let b = gain(high as i32);
                let worst = a.min(b);
                (worst >= 0 && a + b > 0).then_some((worst, a + b, i))
            })
            .max()
            .map_or(base, |(_, _, i)| i);
        (chosen, self.resolve(from, human, chosen), chosen != base)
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

#[cfg(test)]
mod planning_tests {
    use super::*;

    #[test]
    fn switch_rate_has_eleven_transitions_and_prior_decays() {
        let mut tracker = Rhythm::default();
        let sea = Sea::at(1, 0);
        assert_eq!(tracker.observe(3, Some(100), sea).unwrap().rate, 100);
        for _ in 0..10 {
            tracker.observe(3, Some(100), sea);
        }
        assert_eq!(tracker.measured(), None);
        assert_eq!(tracker.observe(2, Some(100), sea).unwrap().rate, 33);
        assert_eq!(tracker.measured(), Some(9));
        let mut tracker = Rhythm::default();
        for step in 0..12 {
            assert_eq!(tracker.observe(step % 2, None, sea), None);
        }
        assert_eq!(tracker.measured(), Some(100));
    }

    #[test]
    fn switch_target_is_learned_only_from_actual_switches() {
        let mut high = Rhythm::default();
        let mut low = Rhythm::default();
        let sea = Sea {
            buoys: [1, 2, 3, 4, 5],
            reef: 0,
            east: true,
        };
        let prior = Some(90);
        assert_eq!(high.observe(1, prior, sea).unwrap().bounds(), (70, 100));
        low.observe(1, prior, sea);
        let first = high.outlook(90);
        for k in 0..5 {
            let a = high.observe(4 - k % 2, prior, sea).unwrap();
            let b = low.observe(2 - k % 2, prior, sea).unwrap();
            assert_eq!(a.rate, b.rate);
            assert!(a.greedy > first.greedy && b.greedy < first.greedy);
            assert!(a.radius < first.radius);
        }
        let before = high.outlook(90);
        let after = high.observe(4, prior, sea).unwrap();
        assert_eq!(before.greedy, after.greedy);
        assert!(before.rate > after.rate);
        assert_eq!(low.outlook(90).greedy, 0);
    }

    #[test]
    fn every_adjustment_preserves_estimated_value_across_the_whole_band() {
        let p = train(2048).unwrap();
        let mut changed = 0;
        for seed in 0..256 {
            let sea = Sea::at(seed, 0);
            let next = Sea::at(seed, 1);
            for pilot in 0..5 {
                let base = sea.rescue(2, pilot, p).0;
                for (rate, greedy) in [(0, 0), (10, 100), (50, 50), (90, 0), (100, 100)] {
                    let model = Outlook {
                        rate,
                        greedy,
                        radius: 20,
                    };
                    let (to, _, adjusted) = sea.plan(2, pilot, p, Some((next, model)));
                    if !adjusted {
                        continue;
                    }
                    let (low, high) = model.bounds();
                    let mut improved = false;
                    for r in low..=high {
                        let mut gain = 0;
                        for lane in 0..5 {
                            let probability = if lane == pilot {
                                (100 - r) * 400
                            } else {
                                r * (100 - greedy
                                    + 4 * greedy * u32::from(lane == next.alternate(pilot)))
                            };
                            gain += probability as i32
                                * (next.rescue(to, lane, p).1 - next.rescue(base, lane, p).1);
                        }
                        assert!(gain >= 0);
                        improved |= gain > 0;
                    }
                    assert!(improved);
                    changed += 1;
                }
            }
        }
        assert!(changed > 0);
    }

    #[test]
    fn proposal_is_reachable_tied_and_preserves_current_points() {
        let mut adjusted = 0;
        for seed in 0..128 {
            let board = Sea::at(seed, 3);
            let next = Sea::at(seed, 4);
            for p in [[0; 3], [7, 6, 2], [12; 3]] {
                for pos in 0..5 {
                    for pilot in 0..5 {
                        let baseline = board.rescue(pos, pilot, p);
                        assert_eq!(
                            board.plan(pos, pilot, p, None),
                            (baseline.0, baseline.1, false)
                        );
                        for rate in [0, 20, 50, 80, 100] {
                            let (lane, reward, changed) = board.plan(
                                pos,
                                pilot,
                                p,
                                Some((
                                    next,
                                    Outlook {
                                        rate,
                                        radius: 20,
                                        greedy: 50,
                                    },
                                )),
                            );
                            assert!(lane.abs_diff(pos) <= 2);
                            assert_eq!(
                                board.rank(pos, pilot, lane, p),
                                board.rank(pos, pilot, baseline.0, p)
                            );
                            assert!(reward >= baseline.1);
                            assert_eq!(changed, lane != baseline.0);
                            adjusted += usize::from(changed);
                        }
                    }
                }
            }
        }
        assert!(adjusted > 0);
    }

    // Two synthetic controllers, not personal logs. Each paired comparison
    // reuses the same public boards and independent helicopter inputs.
    fn journey(seed: u32, p: Policy, switch: bool, prior: Option<u32>) -> i32 {
        let mut track = Rhythm::default();
        let mut pos = 2;
        let mut score = 0;
        for step in 0..ROUNDS {
            let s = Sea::at(seed, step);
            let strongest = || {
                (0..5)
                    .filter(|&j| !switch || track.last != Some(j))
                    .max_by_key(|&j| s.value(j))
                    .unwrap()
            };
            let human = if switch {
                strongest()
            } else {
                track
                    .last
                    .filter(|&j| s.value(j) >= 1)
                    .unwrap_or_else(strongest)
            };
            let rate = track.observe(human, prior, s);
            let forecast = rate
                .filter(|_| step + 1 < ROUNDS)
                .map(|n| (Sea::at(seed, step + 1), n));
            let (to, points, _) = s.plan(pos, human, p, forecast);
            score += points;
            pos = to;
        }
        score
    }
    #[test]
    fn paired_unseen_seas() {
        let policy = train(2048).unwrap();
        for switch in [false, true] {
            let matched = if switch { 100 } else { 20 };
            let mut totals = [0; 4];
            let mut wins = [0; 4];
            let mut improved = 0;
            let mut lost = 0;
            for seed in 1_000_000..1_004_096 {
                let outcomes = [None, Some(50), Some(120 - matched), Some(matched)]
                    .map(|prior| journey(seed, policy, switch, prior));
                for (i, score) in outcomes.iter().enumerate() {
                    totals[i] += score;
                    wins[i] += i32::from(*score >= 85);
                }
                improved += i32::from(outcomes[3] > outcomes[0]);
                lost += i32::from(outcomes[3] < outcomes[0]);
            }
            println!(
                "switch={switch} n=4096 [base,neutral,opposite,matched] totals={totals:?} wins={wins:?} vs_base_gains={improved} vs_base_losses={lost}"
            );
            assert!(totals[3] > totals[0] && totals[3] > totals[2] && improved > lost);
        }
    }
}
