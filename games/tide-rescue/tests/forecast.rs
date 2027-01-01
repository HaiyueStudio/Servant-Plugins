//! A frozen 1.1 oracle vs the actual 1.2 planner. The two arms get identical
//! pilot inputs, boards and training. Neither pilot sees the boat position.
#[path = "../src/tides.rs"]
mod tides;
use tides::{Policy, ROUNDS, Rhythm, Sea, train};

const FAST: [usize; 12] = [0, 3, 4, 2, 1, 0, 4, 2, 0, 4, 3, 2];
const SLOW: [usize; 12] = [0, 0, 0, 0, 0, 0, 0, 2, 2, 2, 2, 2];

fn legacy(
    sea: Sea,
    from: usize,
    pilot: usize,
    policy: Policy,
    forecast: Option<(Sea, u32)>,
) -> (usize, i32) {
    let (base, points) = sea.rescue(from, pilot, policy);
    let Some((next, change)) = forecast else {
        return (base, points);
    };
    let rank = |i: usize| {
        let cost = if from == i || (from < i) == sea.east {
            0
        } else {
            from.abs_diff(i) as i32
        };
        sea.buoys[i]
            - policy[0] * i32::from(i == sea.reef)
            - policy[1] * i32::from(i == pilot)
            - policy[2] * cost
    };
    let alternate = (0..5)
        .filter(|&i| i != pilot)
        .max_by_key(|&i| next.value(i))
        .unwrap();
    let rate = change.clamp(1, 99) as i32;
    let chosen = (0..5)
        .filter(|&i| {
            from.abs_diff(i) <= 2 && rank(i) == rank(base) && sea.resolve(from, pilot, i) >= points
        })
        .max_by_key(|&i| {
            let stay = next.rescue(i, pilot, policy).1;
            let switch = next.rescue(i, alternate, policy).1;
            ((100 - rate) * stay + rate * switch, i == base)
        })
        .unwrap();
    (chosen, sea.resolve(from, pilot, chosen))
}

#[derive(Debug, Copy, Clone)]
enum Route {
    Fixed([usize; 12]),
    Fast,
    Slow,
    Best,
    OnReef,
    Wander,
    Mixed,
}
impl Route {
    fn choose(self, step: u8, seed: u32, sea: Sea, prev: Option<usize>) -> usize {
        let index = usize::from(step);
        let next_best = || {
            (0..5)
                .filter(|&i| Some(i) != prev)
                .max_by_key(|&i| sea.value(i))
                .unwrap()
        };
        let wait = || prev.filter(|&i| i != sea.reef).unwrap_or_else(next_best);
        match self {
            Self::Fixed(lanes) => lanes[index],
            Self::Fast => FAST[index],
            Self::Slow => SLOW[index],
            Self::Best => next_best(),
            Self::OnReef => wait(),
            Self::Wander => {
                // Independent route generator, including occasional mistakes.
                let mut r = seed.wrapping_mul(0x9e3779b9) ^ u32::from(step);
                r = (r ^ (r >> 16)).wrapping_mul(0x7feb352d);
                r = (r ^ (r >> 15)).wrapping_mul(0x846ca68b);
                ((r ^ (r >> 16)) % 5) as usize
            }
            Self::Mixed => {
                if (step < 6) == (seed % 2 == 0) {
                    wait()
                } else {
                    next_best()
                }
            }
        }
    }
}
fn compare(seed: u32, policy: Policy, route: Route, prior: u32) -> [i32; 2] {
    let mut prev = None;
    let mut changes = 0;
    let mut track = Rhythm::default();
    let mut pos = [2, 2];
    let mut totals = [0; 2];
    for step in 0..ROUNDS {
        let sea = Sea::at(seed, step);
        let pilot = route.choose(step, seed, sea, prev);
        changes += u32::from(prev.is_some_and(|i| i != pilot));
        prev = Some(pilot);
        let next = (step + 1 < ROUNDS).then(|| Sea::at(seed, step + 1));
        let old_rate = (4 * prior + 100 * changes) / (4 + u32::from(step));
        let rate = track.observe(pilot, Some(prior), sea).unwrap();
        let old = legacy(sea, pos[0], pilot, policy, next.map(|n| (n, old_rate)));
        let (to, points, changed) = sea.plan(pos[1], pilot, policy, next.map(|n| (n, rate)));
        track.planned += u32::from(changed);
        assert!(pos[1].abs_diff(to) <= 2);
        assert!(points >= sea.rescue(pos[1], pilot, policy).1);
        totals[0] += old.1;
        totals[1] += points;
        pos = [old.0, to];
    }
    assert!(track.planned < u32::from(ROUNDS));
    assert_eq!(track.measured(), Some((changes * 100 + 5) / 11));
    totals
}

#[derive(Default, Debug)]
struct Difference {
    gain: i32,
    loss: i32,
    score: i32,
    saved: i32,
    dropped: i32,
}
impl Difference {
    fn add(&mut self, [a, b]: [i32; 2]) {
        self.gain += i32::from(b > a);
        self.loss += i32::from(b < a);
        self.score += b - a;
        self.saved += i32::from(a < 85 && b >= 85);
        self.dropped += i32::from(a >= 85 && b < 85);
    }
}
#[test]
fn paired_routes() {
    use Route::*;
    let policy = train(2048).unwrap();
    let mut total = Difference::default();
    // Development used 3_000_000..3_001_024. Keep the same eight arms,
    // paired acceptance gate and a disjoint, fixed regression sample.
    let seeds = 7_000_000..7_008_192;
    for (route, prior) in [
        (Fast, 82),
        (Slow, 27),
        (Slow, 82),
        (Fast, 27),
        (Best, 100),
        (OnReef, 20),
        (Wander, 80),
        (Mixed, 50),
    ] {
        let mut diff = Difference::default();
        for seed in seeds.clone() {
            let pair = compare(seed, policy, route, prior);
            total.add(pair);
            diff.add(pair);
        }
        println!("ROUTE {route:?}/{prior} {diff:?}");
    }
    println!("ROUTE total {total:?}");
    assert!(total.score > 0 && total.saved >= total.dropped);
}
// Two first-sea fixtures selected to exercise both signs in the archived
// binaries via check:tide -- --upgrade. Not part of the evaluation sample.
#[test]
fn first_sea() {
    let policy = train(2048).unwrap();
    for (route, scores) in [
        ([5, 1, 3, 4, 2, 3, 1, 1, 5, 4, 2, 5], [86, 87]),
        ([2, 4, 1, 3, 1, 1, 5, 5, 3, 3, 3, 2], [90, 89]),
    ] {
        assert_eq!(
            compare(171, policy, Route::Fixed(route.map(|i| i - 1)), 100),
            scores
        );
    }
}
