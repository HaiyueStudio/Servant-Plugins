//! Paired validation. Finite worlds enumerate all declared cases, keeping the
//! entire fitting group out of the holdout. Older drivers use random probes.
use anyhow::{Result, ensure};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug)]
pub struct Split {
    fit: Vec<bool>,
}
impl Split {
    pub fn parse(value: &Value) -> Result<Self> {
        let fit = serde_json::from_value::<Vec<bool>>(value.clone())?;
        let used = fit.iter().filter(|&&flag| flag).count();
        ensure!(
            fit.len() <= 64 && used >= 3 && fit.len() - used >= 3,
            "对照或留出样本数不合规"
        );
        Ok(Self { fit })
    }
}

pub fn groups(split: Option<&Split>) -> Result<[Vec<String>; 2]> {
    let mut groups = [vec![], vec![]];
    if let Some(split) = split {
        for (seed, &fit) in split.fit.iter().enumerate() {
            groups[usize::from(!fit)].push(format!("{seed:08x}{:024x}", 0));
        }
    } else {
        let mut seen = HashSet::new();
        for group in &mut groups {
            for _ in 0..24 {
                let token = crate::bridge::token()?;
                ensure!(seen.insert(token[..8].to_owned()), "重复的对照种子");
                group.push(token);
            }
        }
    }
    Ok(groups)
}

#[derive(Debug)]
pub struct Paired {
    pub before: i64,
    pub after: i64,
    pub total: i64,
    pub gains: i64,
    pub losses: i64,
}
impl Paired {
    pub fn new(a: &[i64], b: &[i64]) -> Self {
        assert_eq!(a.len(), b.len());
        Self {
            before: a.iter().sum(),
            after: b.iter().sum(),
            total: a.len() as i64,
            gains: a.iter().zip(b).filter(|(x, y)| x < y).count() as i64,
            losses: a.iter().zip(b).filter(|(x, y)| x > y).count() as i64,
        }
    }
    fn issue(&self, exhaustive: bool) -> Option<&'static str> {
        if self.after <= self.before {
            Some("总分未提高")
        } else if exhaustive && self.losses != 0 {
            Some("枚举关卡出现退步")
        } else if !exhaustive && self.losses > self.total / 4 {
            Some("退步超过四分之一")
        } else if !exhaustive && self.gains < 2 {
            Some("提升不足两局")
        } else if !exhaustive && self.gains <= self.losses {
            Some("提升局数未超过退步局数")
        } else {
            None
        }
    }

    #[cfg(test)]
    pub fn passes(&self, exhaustive: bool) -> bool {
        self.issue(exhaustive).is_none()
    }
}

pub fn rejection(unchanged: bool, exhaustive: bool, fit: &Paired, held: &Paired) -> Option<String> {
    if unchanged {
        return Some("候选策略未变化".into());
    }
    fit.issue(exhaustive)
        .map(|reason| format!("对照组{reason}"))
        .or_else(|| {
            held.issue(exhaustive)
                .map(|reason| format!("留出组{reason}"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn split_is_complete_and_disjoint() -> Result<()> {
        let split = Split::parse(&json!([true, false, true, false, true, false]))?;
        let [fit, held] = groups(Some(&split))?;
        assert_eq!(fit.len(), 3);
        assert_eq!(held.len(), 3);
        let mut all = fit
            .iter()
            .chain(&held)
            .map(|s| u32::from_str_radix(&s[..8], 16).unwrap())
            .collect::<Vec<_>>();
        all.sort();
        assert_eq!(all, (0..6).collect::<Vec<_>>());
        let random = groups(None)?;
        assert_eq!(
            random
                .iter()
                .flatten()
                .map(|s| &s[..8])
                .collect::<HashSet<_>>()
                .len(),
            48
        );
        Ok(())
    }
    #[test]
    fn reject_bad_or_overlapping_evidence() {
        for value in [
            json!([true, true, true]),
            json!([true, false, false, false]),
            json!(vec![true; 65]),
            json!([true, 0, 1, "0"]),
        ] {
            assert!(Split::parse(&value).is_err());
        }
        let before = [0; 8];
        let one = Paired::new(&before, &[99, 0, 0, 0, 0, 0, 0, 0]);
        assert!(!one.passes(false));
        let masked = Paired::new(&before, &[99, 1, 0, 0, 0, 0, -1, -1]);
        assert!(!masked.passes(true) && !masked.passes(false));
        let broad = Paired::new(&before, &[2, 1, 1, 1, 0, 0, 0, -1]);
        assert!(!broad.passes(true) && broad.passes(false));
        let clean = Paired::new(&before, &[1, 1, 0, 0, 0, 0, 0, 0]);
        assert!(clean.passes(true) && clean.passes(false));
    }
}
