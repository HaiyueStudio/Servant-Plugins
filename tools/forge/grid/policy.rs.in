use crate::{
    model::*,
    program,
    world::{Plan, World, explore},
};
use anyhow::{Result, ensure};
use std::collections::HashMap;
pub type Policy = Vec<i32>;
pub type State = Vec<Unit>;
pub const KEYS: &[u8] = b"RLUD";
pub const NAMES: [&str; 14] = [
    "鱼", "旗", "石", "墙", "火", "冰", "是", "我", "胜", "推", "阻", "热", "融", "险",
];
const YOU: u8 = 1;
const WIN: u8 = 2;
const PUSH: u8 = 4;
const STOP: u8 = 8;
const HOT: u8 = 16;
const MELT: u8 = 32;
const DEFEAT: u8 = 64;
type Rules = [u8; 32];
fn rules(s: &State) -> Rules {
    let mut r = [0; 32];
    r[16..].fill(PUSH);
    for &(k, p) in s {
        if k != 22 {
            continue;
        }
        for d in [1, 16] {
            if let Some(&(n, _)) = s
                .iter()
                .find(|&&(a, b)| (16..22).contains(&a) && b == p - d)
                && let Some(&(v, _)) = s.iter().find(|&&(a, b)| a >= 23 && b == p + d)
            {
                r[(n - 16) as usize] |= 1 << (v - 23);
            }
        }
    }
    r
}
pub fn controlled(s: &State, k: u8) -> bool {
    rules(s)[k as usize] & YOU != 0
}
pub fn size(i: usize) -> (u8, u8) {
    (ROOMS[i].0, ROOMS[i].1)
}
pub fn start(i: usize) -> State {
    ROOMS[i].2.to_vec()
}
pub struct Puzzle<'a> {
    pub level: usize,
    pub policy: &'a Policy,
}
fn push(s: &mut State, i: usize, d: i16, r: &Rules, w: u8, h: u8) -> bool {
    let p = (s[i].1 as i16 + d) as u8;
    if p % 16 == 0 || p % 16 >= w - 1 || p / 16 == 0 || p / 16 >= h - 1 {
        return false;
    }
    for j in 0..s.len() {
        if s[j].1 != p {
            continue;
        }
        let attr = r[s[j].0 as usize];
        if attr & STOP != 0 || (attr & PUSH != 0 && !push(s, j, d, r, w, h)) {
            return false;
        }
    }
    s[i].1 = p;
    true
}
fn dist(a: u8, b: u8) -> i32 {
    ((a % 16).abs_diff(b % 16) + (a / 16).abs_diff(b / 16)) as i32
}
impl World for Puzzle<'_> {
    type State = State;
    fn actions(&self) -> &[u8] {
        KEYS
    }
    fn step(&self, s: &State, a: u8) -> Option<State> {
        let r = rules(s);
        let d = match a {
            b'R' => 1,
            b'L' => -1,
            b'U' => -16,
            b'D' => 16,
            _ => return None,
        };
        let (w, h) = size(self.level);
        let mut next = s.clone();
        for (i, &(k, _)) in s.iter().enumerate() {
            if r[k as usize] & YOU == 0 {
                continue;
            }
            let mut tmp = next.clone();
            if push(&mut tmp, i, d, &r, w, h) {
                next = tmp
            }
        }
        if next == *s {
            return None;
        }
        let r = rules(&next);
        let mut at = [0u8; 160];
        for &(k, p) in &next {
            at[p as usize] |= r[k as usize]
        }
        next.retain(|&(k, p)| r[k as usize] & MELT == 0 || at[p as usize] & HOT == 0);
        let threats: Vec<_> = next
            .iter()
            .filter_map(|&(k, p)| (r[k as usize] & DEFEAT != 0).then_some(p))
            .collect();
        next.retain(|&(k, p)| r[k as usize] & YOU == 0 || !threats.contains(&p));
        next.iter()
            .any(|&(k, _)| r[k as usize] & YOU != 0)
            .then_some(next)
    }
    fn won(&self, s: &State) -> bool {
        let r = rules(s);
        s.iter().any(|&(k, p)| {
            r[k as usize] & YOU != 0 && s.iter().any(|&(a, b)| p == b && r[a as usize] & WIN != 0)
        })
    }
    fn estimate(&self, s: &State) -> i32 {
        let r = rules(s);
        let mut g = 32;
        let mut focus = 32;
        for &(k, p) in s {
            if r[k as usize] & YOU == 0 {
                continue;
            }
            for &(v, q) in s {
                if r[v as usize] & WIN != 0 {
                    g = g.min(dist(p, q))
                }
                if matches!(v, 22 | 23 | 24 | 26) {
                    focus = focus.min(dist(p, q))
                }
            }
        }
        let changes = s
            .iter()
            .filter(|&&(k, p)| k >= 16 && !ROOMS[self.level].2.contains(&(k, p)))
            .count()
            .min(4) as i32;
        if self.policy[0] == 0 {
            return 0;
        }
        let risk = if self.policy[1] > 0 { changes } else { 0 };
        program::priority(g, risk) + self.policy[2] * focus
    }
}
pub fn plan(i: usize, s: State, p: &Policy) -> Plan {
    explore(
        &Puzzle {
            level: i,
            policy: p,
        },
        s,
        18000,
        48,
    )
}
pub fn validate(p: &Policy) -> Result<()> {
    ensure!(p.len() == N && p.iter().all(|&x| (0..=1).contains(&x)));
    Ok(())
}
thread_local! {static CACHE:std::cell::RefCell<HashMap<(usize,usize,Policy),i32>>=std::cell::RefCell::new(HashMap::new());}
fn score(i: usize, p: &Policy) -> i32 {
    evaluate(i, 0, p)
}
fn evaluate(i: usize, prefix: usize, p: &Policy) -> i32 {
    CACHE.with(|c| {
        *c.borrow_mut()
            .entry((i, prefix, p.clone()))
            .or_insert_with(|| {
                let mut s = start(i);
                if prefix > 0 {
                    let w = Puzzle {
                        level: i,
                        policy: p,
                    };
                    if let Some(next) = w.step(&s, KEYS[prefix - 1]) {
                        s = next;
                    }
                }
                let q = plan(i, s, p);
                if !q.solved {
                    return -40000;
                }
                40000 - q.expanded as i32 - 100 * q.path.len() as i32
            })
    })
}
const FIT_ROOMS: usize = ROOMS.len() - 2;
pub fn benchmark_split() -> Vec<bool> {
    // Keep every start variant of a room on the same side of the split.
    (0..ROOMS.len() * 5)
        .map(|i| i % ROOMS.len() < FIT_ROOMS)
        .collect()
}
pub fn episode(seed: u32, p: &Policy) -> i32 {
    let i = seed as usize % ROOMS.len();
    evaluate(i, (seed as usize / ROOMS.len()) % 5, p)
}
pub fn train(p: &Policy, budget: u64) -> Result<Policy> {
    validate(p)?;
    ensure!(budget >= 8 * ROOMS.len() as u64);
    let quality = |v: &Policy| (0..FIT_ROOMS).map(|i| score(i, v)).sum::<i32>();
    let mut best = p.clone();
    for a in 0..8 {
        let v = vec![a & 1, (a >> 1) & 1, (a >> 2) & 1];
        if quality(&v) > quality(&best) {
            best = v
        }
    }
    Ok(best)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn holdout_and_replay() {
        let p = train(&vec![0; 3], 2048).unwrap();
        for i in 0..ROOMS.len() {
            for a in 0..5 {
                let before = evaluate(i, a, &vec![0; 3]);
                let after = evaluate(i, a, &p);
                assert!(after >= before && after > 0, "{i}:{a} {before}->{after}");
            }
            let world = Puzzle {
                level: i,
                policy: &p,
            };
            let mut s = start(i);
            let q = plan(i, s.clone(), &p);
            println!(
                "{i} {p:?} {} {} {:?} {}",
                q.expanded,
                q.discovered,
                String::from_utf8_lossy(&q.path),
                score(i, &p) - score(i, &vec![0; 3])
            );
            assert!(q.solved);
            for a in q.path {
                s = world.step(&s, a).unwrap()
            }
            assert!(world.won(&s));
        }
    }
    #[test]
    fn limits() {
        let p = vec![0; 3];
        assert!(
            !explore(
                &Puzzle {
                    level: 0,
                    policy: &p
                },
                start(0),
                0,
                0
            )
            .solved
        );
        assert!(train(&p, 1).is_err());
        assert!(validate(&vec![2; 3]).is_err());
    }
}
