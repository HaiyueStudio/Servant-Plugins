//! Host evaluator. No executable generation, networking, plug-in supplied labels or promotion.
use crate::coach::{Mode, Policy, Scene};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Feedback {
    pub scene: Scene,
    pub preferred: u8,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub current: Policy,
    pub proposed: Policy,
    pub before: usize,
    pub after: usize,
    pub examples: usize,
    pub retained: usize,
    pub held_before: usize,
    pub held_after: usize,
    pub regressions: usize,
    pub mode_changes: usize,
    pub passed: bool,
}
// This set is not used to search. Labels specify an acceptable action, not the candidate score.
fn holdout() -> Vec<(Scene, u8)> {
    let mut cases = vec![];
    for pet in 0..5 {
        for offset in 1..5 {
            let best = (pet + offset) % 5;
            let user = (best + 1) % 5;
            for danger in [0, 1 << user, 1 << ((best + 2) % 5)] {
                let mut rewards = [1; 5];
                rewards[best as usize] = 4;
                cases.push((
                    Scene {
                        rewards,
                        danger,
                        pet,
                        user,
                        manual: (user + 2) % 5,
                    },
                    best,
                ));
            }
        }
    }
    // Additional unseen layouts where the valuable lane is unsafe or already occupied.
    // These are evaluated against independent labels rather than using the tuned weights.
    for hazard in 0..5u8 {
        for offset in 1..5u8 {
            let best = (hazard + offset) % 5;
            let mut rewards = [1; 5];
            rewards[hazard as usize] = 4;
            rewards[best as usize] = 3;
            cases.push((
                Scene {
                    user: (best + 1) % 5,
                    pet: hazard,
                    manual: best,
                    rewards,
                    danger: 1 << hazard,
                },
                best,
            ));
            cases.push((
                Scene {
                    user: hazard,
                    pet: best,
                    manual: hazard,
                    rewards,
                    danger: 0,
                },
                best,
            ));
        }
    }
    cases
}
pub fn retained() -> Vec<Scene> {
    holdout().into_iter().map(|(s, _)| s).collect()
}
pub fn compare(current: Policy, proposed: Policy, data: &[Feedback]) -> Report {
    let score = |p: Policy| {
        data.iter()
            .filter(|x| x.scene.choose(p, Mode::Auto) == x.preferred)
            .count()
    };
    let before = score(current);
    let after = score(proposed);
    let held = holdout();
    let regressions = held
        .iter()
        .filter(|(s, expected)| {
            s.choose(current, Mode::Auto) == *expected
                && s.choose(proposed, Mode::Auto) != *expected
        })
        .count()
        + data
            .iter()
            .filter(|x| {
                x.scene.choose(current, Mode::Auto) == x.preferred
                    && x.scene.choose(proposed, Mode::Auto) != x.preferred
            })
            .count();
    let mode_changes = held
        .iter()
        .map(|(s, _)| {
            [Mode::Locked, Mode::Manual]
                .iter()
                .filter(|m| s.choose(current, **m) != s.choose(proposed, **m))
                .count()
        })
        .sum::<usize>();
    Report {
        current,
        proposed,
        before,
        after,
        examples: data.len(),
        retained: held.len(),
        held_before: held
            .iter()
            .filter(|(s, e)| s.choose(current, Mode::Auto) == *e)
            .count(),
        held_after: held
            .iter()
            .filter(|(s, e)| s.choose(proposed, Mode::Auto) == *e)
            .count(),
        regressions,
        mode_changes,
        passed: current.valid()
            && proposed.valid()
            && after > before
            && regressions == 0
            && mode_changes == 0,
    }
}
pub fn propose(current: Policy, data: &[Feedback]) -> Result<Report> {
    ensure!(
        current.valid()
            && (1..=128).contains(&data.len())
            && data.iter().all(|f| f.scene.valid() && f.preferred < 5),
        "需要有效的本地纠正样例"
    );
    let proposed = (0..=12)
        .flat_map(|avoid| (0..=12).map(move |yield_lane| Policy { avoid, yield_lane }))
        .max_by_key(|p| {
            let correct = data
                .iter()
                .filter(|x| x.scene.choose(*p, Mode::Auto) == x.preferred)
                .count();
            (
                correct,
                std::cmp::Reverse(
                    (p.avoid - current.avoid).abs() + (p.yield_lane - current.yield_lane).abs(),
                ),
            )
        })
        .unwrap();
    Ok(compare(current, proposed, data))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_wrong_feedback_that_overfits() {
        let data = [Feedback {
            scene: Scene {
                rewards: [1, 2, 4, 3, 1],
                danger: 4,
                user: 0,
                pet: 2,
                manual: 1,
            },
            preferred: 2,
        }];
        let r = propose(
            Policy {
                avoid: 3,
                yield_lane: 0,
            },
            &data,
        )
        .unwrap();
        assert!(r.after > r.before && r.regressions > 0 && !r.passed);
    }
    #[test]
    fn counterexample_and_no_gain() {
        let scene = Scene {
            rewards: [1, 2, 4, 3, 1],
            danger: 4,
            user: 0,
            pet: 2,
            manual: 0,
        };
        let data = [Feedback {
            scene,
            preferred: 3,
        }];
        let r = propose(Policy::default(), &data).unwrap();
        assert!(r.passed && r.after == 1 && r.before == 0 && r.mode_changes == 0);
        assert!(!propose(r.proposed, &data).unwrap().passed);
        assert!(
            !compare(
                r.current,
                Policy {
                    avoid: 30,
                    yield_lane: 0
                },
                &data
            )
            .passed
        );
    }
}
