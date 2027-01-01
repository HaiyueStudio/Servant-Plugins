use crate::model::*;
use anyhow::{Result, ensure};
pub type Policy = Vec<i32>;

pub fn validate(p: &Policy) -> Result<()> {
    ensure!(p.len() == N && p.iter().all(|v| (0..=100).contains(v)));
    Ok(())
}
// One bounded Bellman sweep per generation. Unvisited states have value zero.
pub fn train(current: &Policy, budget: u64) -> Result<Policy> {
    validate(current)?;
    ensure!(budget >= N as u64 * 4);
    Ok((0..N)
        .map(|s| {
            if GOAL[s] {
                100
            } else {
                NEXT[s]
                    .iter()
                    .map(|&n| if GOAL[n] { 99 } else { (current[n] - 1).max(0) })
                    .max()
                    .unwrap()
            }
        })
        .collect())
}
pub fn choose(s: usize, p: &Policy) -> usize {
    if GOAL[s] {
        return 4;
    }
    (0..4)
        .max_by_key(|&k| {
            let n = NEXT[s][k];
            (p[n], LINKS[n], n != s, std::cmp::Reverse(k))
        })
        .unwrap()
}
pub fn episode(seed: u32, p: &Policy) -> i32 {
    // Sample distinct starts in a random rotation, reward completion and fewer inputs.
    let mut total = 0;
    for i in 0..12.min(N) {
        let mut s = (seed as usize % N + i) % N;
        for step in 0..=N {
            let k = choose(s, p);
            if k == 4 {
                total += 100 - step as i32;
                break;
            }
            s = NEXT[s][k];
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn learns_shortest_paths_from_every_start() {
        let mut p = vec![0; N];
        let base: i32 = (0..N).map(|s| episode(s as u32, &p)).sum();
        let mut gains = 0;
        for _ in 0..N {
            let candidate = train(&p, 2048).unwrap();
            if p == candidate {
                break;
            }
            assert!((0..N).all(|s| episode(s as u32, &candidate) >= episode(s as u32, &p)));
            gains += 1;
            p = candidate;
        }
        assert!(gains > 1 && (0..N).map(|s| episode(s as u32, &p)).sum::<i32>() > base);
        assert_eq!(train(&p, 2048).unwrap(), p);
        for start in 0..N {
            let mut s = start;
            assert!(p[s] > 0);
            for _ in p[s]..100 {
                let next = NEXT[s][choose(s, &p)];
                assert_eq!(p[next], p[s] + 1);
                s = next;
            }
            assert!(GOAL[s] && choose(s, &p) == 4);
        }
    }
    #[test]
    fn bounds() {
        assert!(train(&vec![0; N], 1).is_err());
        assert!(validate(&vec![101; N]).is_err());
        assert!(validate(&vec![]).is_err());
    }
}
