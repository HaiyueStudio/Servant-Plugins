//! Deterministic bounded exploration. States contain all data affecting the next step.
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::hash::Hash;

pub trait World {
    type State: Clone + Eq + Hash;
    fn actions(&self) -> &[u8];
    fn step(&self, s: &Self::State, a: u8) -> Option<Self::State>;
    fn won(&self, s: &Self::State) -> bool;
    fn estimate(&self, s: &Self::State) -> i32;
}
pub struct Plan {
    pub path: Vec<u8>,
    pub expanded: usize,
    pub discovered: usize,
    pub solved: bool,
}
pub fn explore<W: World>(world: &W, start: W::State, budget: usize, horizon: u16) -> Plan {
    let mut nodes = vec![(start.clone(), 0usize, 0u8, 0u16)];
    let mut seen = HashMap::from([(start, 0u16)]);
    let mut open = BinaryHeap::from([Reverse((0, 0usize))]);
    let mut expanded = 0;
    while let Some(Reverse((_, mut idx))) = open.pop() {
        let (state, _, _, depth) = nodes[idx].clone();
        if depth > seen[&state] {
            continue;
        }
        if world.won(&state) {
            let mut path = vec![];
            while idx > 0 {
                path.push(nodes[idx].2);
                idx = nodes[idx].1
            }
            path.reverse();
            return Plan {
                path,
                expanded,
                discovered: seen.len(),
                solved: true,
            };
        }
        if expanded >= budget {
            break;
        }
        if depth >= horizon {
            continue;
        }
        expanded += 1;
        for &a in world.actions() {
            if let Some(next) = world.step(&state, a) {
                if seen.get(&next).is_some_and(|d| *d <= depth + 1) {
                    continue;
                }
                let priority = world.estimate(&next).saturating_add(i32::from(depth) + 1);
                seen.insert(next.clone(), depth + 1);
                open.push(Reverse((priority, nodes.len())));
                nodes.push((next, idx, a, depth + 1));
            }
        }
    }
    Plan {
        path: vec![],
        expanded,
        discovered: seen.len(),
        solved: false,
    }
}
