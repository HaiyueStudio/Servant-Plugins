//! game.policy/v2. Bounded linear action-ranking programs, no code loading or host calls.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub key: String,
    pub actions: Vec<Vec<i16>>,
    pub reward: Vec<i16>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Curriculum {
    pub features: Vec<String>,
    pub train: Vec<Case>,
    pub hold: Vec<Case>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub weights: Vec<i16>,
}
impl Program {
    pub fn validate(&self, n: usize) -> Result<()> {
        ensure!(
            (1..=12).contains(&n)
                && self.weights.len() == n
                && self.weights.iter().all(|w| (-12..=12).contains(w)),
            "策略维度或权重越界"
        );
        Ok(())
    }
    pub fn choose(&self, actions: &[Vec<i16>]) -> usize {
        actions
            .iter()
            .enumerate()
            .max_by_key(|(i, a)| {
                let score = self
                    .weights
                    .iter()
                    .zip(a.iter())
                    .map(|(w, x)| i32::from(*w) * i32::from(*x))
                    .sum::<i32>();
                (score, std::cmp::Reverse(*i))
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    }
}
impl Case {
    pub fn validate(&self, n: usize) -> Result<()> {
        ensure!(
            !self.key.is_empty()
                && self.key.len() <= 96
                && (1..=64).contains(&self.actions.len())
                && self.actions.len() == self.reward.len()
        );
        ensure!(
            self.actions
                .iter()
                .all(|a| a.len() == n && a.iter().all(|x| (-1024..=1024).contains(x)))
        );
        Ok(())
    }
    fn score(&self, p: &Program) -> i16 {
        self.reward[p.choose(&self.actions)]
    }
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Report {
    pub tried: usize,
    pub train: usize,
    pub hold: usize,
    pub before: i64,
    pub after: i64,
    pub held_before: i64,
    pub held_after: i64,
    pub regressions: usize,
    pub program: Program,
    pub passed: bool,
}
impl Curriculum {
    pub fn validate(&self) -> Result<()> {
        let n = self.features.len();
        ensure!(
            (1..=12).contains(&n)
                && self.features.iter().all(|s| !s.is_empty()
                    && s.len() <= 48
                    && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
                && self.features.iter().collect::<HashSet<_>>().len() == n
        );
        ensure!((1..=128).contains(&self.train.len()) && (8..=128).contains(&self.hold.len()));
        let mut ids = HashSet::new();
        for row in self.train.iter().chain(&self.hold) {
            row.validate(n)?;
            ensure!(ids.insert(&row.key), "训练与验收场景 ID 重叠");
        }
        ensure!(
            !self
                .train
                .iter()
                .any(|a| self.hold.iter().any(|b| a.actions == b.actions)),
            "验收集重复"
        );
        Ok(())
    }
    pub fn fit(&self, base: &Program) -> Result<Report> {
        self.optimize(base, base)
    }
    // Start from a public source-game policy; never copy actor settings or observations.
    // Compare an independent cold fit. A weak prior or a worse final solution loses.
    #[allow(dead_code)]
    pub fn transfer(
        &self,
        base: &Program,
        names: &[String],
        source: &Program,
    ) -> Result<(Report, serde_json::Value)> {
        source.validate(names.len())?;
        ensure!(names.iter().collect::<HashSet<_>>().len() == names.len());
        let cold = self.fit(base)?;
        let mut seed = base.clone();
        let mut shared = vec![];
        for (i, f) in self.features.iter().enumerate() {
            if let Some(j) = names.iter().position(|n| n == f) {
                seed.weights[i] = source.weights[j];
                shared.push(f);
            }
        }
        let train: i64 = self.train.iter().map(|r| i64::from(r.score(&seed))).sum();
        let eligible =
            train > cold.before && self.train.iter().all(|r| r.score(&seed) >= r.score(base));
        let warm = if eligible {
            Some(self.optimize(base, &seed)?)
        } else {
            None
        };
        let held: i64 = self.hold.iter().map(|r| i64::from(r.score(&seed))).sum();
        let accepted = warm.as_ref().is_some_and(|w| {
            w.passed
                && w.after >= cold.after
                && w.held_after >= cold.held_after
                && (w.after > cold.after || w.tried < cold.tried)
                && self
                    .hold
                    .iter()
                    .all(|r| r.score(&w.program) >= r.score(&cold.program))
        });
        let info = serde_json::json!({"shared":shared,"seed":seed,"zero_train":train,"zero_hold":held,
            "cold":cold,"warm":warm,"accepted":accepted});
        Ok((warm.filter(|_| accepted).unwrap_or(cold), info))
    }
    fn optimize(&self, base: &Program, seed: &Program) -> Result<Report> {
        self.validate()?;
        base.validate(self.features.len())?;
        let total =
            |rows: &[Case], p: &Program| rows.iter().map(|r| i64::from(r.score(p))).sum::<i64>();
        let before = total(&self.train, base);
        let mut best = seed.clone();
        let mut tried = 0;
        // Three coordinate-descent passes. Test set is only consulted once search has stopped.
        for _ in 0..3 {
            let prior = best.clone();
            for axis in 0..best.weights.len() {
                let mut preferred = (
                    total(&self.train, &best),
                    std::cmp::Reverse(best.weights[axis].abs()),
                );
                for w in -12..=12 {
                    // The safety feature survives preference fitting even when clearance
                    // happens to correlate perfectly with safe passage on this sample.
                    if self.features[axis] == "safe_pass"
                        && base.weights[axis] > 0
                        && w < base.weights[axis]
                    {
                        continue;
                    }
                    tried += 1;
                    let mut candidate = best.clone();
                    candidate.weights[axis] = w;
                    let metric = (total(&self.train, &candidate), std::cmp::Reverse(w.abs()));
                    if metric > preferred {
                        preferred = metric;
                        best = candidate
                    }
                }
            }
            if prior == best {
                break;
            }
        }
        let regressions = self
            .hold
            .iter()
            .chain(&self.train)
            .filter(|r| r.score(&best) < r.score(base))
            .count();
        let after = total(&self.train, &best);
        let held_before = total(&self.hold, base);
        let held_after = total(&self.hold, &best);
        Ok(Report {
            tried,
            train: self.train.len(),
            hold: self.hold.len(),
            before,
            after,
            held_before,
            held_after,
            regressions,
            program: best,
            passed: after > before && held_after > held_before && regressions == 0,
        })
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    protocol: String,
    base: Program,
    data: Curriculum,
}
pub fn run_file(path: &std::path::Path) -> Result<()> {
    let v: Request = serde_json::from_slice(&crate::package_files::read(path, 1024 * 1024)?)?;
    ensure!(v.protocol == "game.policy/v2");
    let report = v.data.fit(&v.base)?;
    println!("{}", serde_json::to_string(&report)?);
    ensure!(report.passed, "候选未通过");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variable_dimensions_and_regression_gate() -> Result<()> {
        for n in [1, 4, 12] {
            let row = |i: i16| Case {
                key: i.to_string(),
                actions: vec![vec![i; n], vec![i + 1; n]],
                reward: vec![0, 1],
            };
            let mut d = Curriculum {
                features: (0..n).map(|i| format!("a{i}")).collect(),
                train: vec![row(0)],
                hold: (1..=8).map(row).collect(),
            };
            let zero = Program {
                weights: vec![0; n],
            };
            ensure!(d.fit(&zero)?.passed);
            let names = vec!["unknown".to_string(), "a0".to_string()];
            for (weight, accept) in [(1, true), (-1, false), (0, false)] {
                let (report, info) = d.transfer(
                    &zero,
                    &names,
                    &Program {
                        weights: vec![7, weight],
                    },
                )?;
                ensure!(report.passed && info["accepted"] == accept);
            }
            d.hold[1].reward.reverse();
            ensure!(!d.fit(&zero)?.passed);
            d.hold[1] = row(0);
            ensure!(d.fit(&zero).is_err());
        }
        ensure!(Program { weights: vec![13] }.validate(1).is_err());
        ensure!(serde_json::from_str::<Program>(r#"{"weights":[1],"exec":"bad"}"#).is_err());
        Ok(())
    }
}
