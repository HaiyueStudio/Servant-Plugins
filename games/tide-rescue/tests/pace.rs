//! Replay both opening values observed by check:drift -- --upgrade on
//! independent seas. Neither the player's inputs nor the trained boat policy
//! depend on the experimental arm. Never use this holdout for training.
#[path = "../src/tides.rs"]
mod tides;
use tides::{Policy, ROUNDS, Rhythm, Sea, train};

const FAST: [usize; 12] = [1, 4, 5, 3, 2, 1, 5, 3, 1, 5, 4, 3];
const SLOW: [usize; 12] = [1, 1, 1, 1, 1, 1, 1, 3, 3, 3, 3, 3];

fn score(seed: u32, policy: Policy, lanes: &[usize; 12], prior: u32) -> i32 {
    let mut rhythm = Rhythm::default();
    let mut pos = 2;
    let mut score = 0;
    for turn in 0..ROUNDS {
        let pilot = lanes[usize::from(turn)] - 1;
        let sea = Sea::at(seed, turn);
        let change = rhythm.observe(pilot, Some(prior), sea);
        let next = change
            .filter(|_| turn + 1 < ROUNDS)
            .map(|r| (Sea::at(seed, turn + 1), r));
        let (to, points, planned) = sea.plan(pos, pilot, policy, next);
        rhythm.planned += u32::from(planned);
        assert!(pos.abs_diff(to) <= 2 && to < 5);
        assert_eq!(points, sea.resolve(pos, pilot, to));
        pos = to;
        score += points;
    }
    assert_eq!(
        rhythm.measured(),
        Some(if lanes == &FAST { 100 } else { 9 })
    );
    assert!(rhythm.planned < u32::from(ROUNDS));
    score
}

#[test]
fn paired_openings() {
    let policy = train(2048).unwrap();
    for (old, new, expected, opposite) in [(62, 82, FAST, SLOW), (47, 27, SLOW, FAST)] {
        for (continues, lanes) in [(true, expected), (false, opposite)] {
            let (mut gain, mut loss, mut delta) = (0, 0, 0);
            let (mut won, mut lost) = (0, 0);
            for seed in 2_000_000..2_008_192 {
                let a = score(seed, policy, &lanes, old);
                let b = score(seed, policy, &lanes, new);
                gain += i32::from(b > a);
                loss += i32::from(b < a);
                delta += b - a;
                won += i32::from(a < 85 && b >= 85);
                lost += i32::from(a >= 85 && b < 85);
            }
            println!(
                "OPENINGS {old}->{new} continues={continues} pairs=8192 score_gains={gain} losses={loss} delta={delta} rescued={won} dropped={lost}"
            );
            assert!(gain + loss <= 8192 && won <= gain && lost <= loss);
        }
    }
}
