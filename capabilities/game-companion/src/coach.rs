//! Pure, bounded controller. Training examples and acceptance labels stay in the host.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub avoid: i16,
    pub yield_lane: i16,
}
impl Policy {
    pub fn valid(self) -> bool {
        (0..=12).contains(&self.avoid) && (0..=12).contains(&self.yield_lane)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Auto,
    Manual,
    Locked,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    // Positive reward and danger flags belong to the same column.
    pub rewards: [u8; 5],
    pub danger: u8,
    pub user: u8,
    pub pet: u8,
    pub manual: u8,
}
impl Scene {
    pub fn valid(self) -> bool {
        self.rewards.iter().all(|v| *v <= 4)
            && self.danger < 32
            && self.user < 5
            && self.pet < 5
            && self.manual < 5
    }
    pub fn choose(self, p: Policy, mode: Mode) -> u8 {
        if mode == Mode::Manual {
            return self.manual;
        }
        // Locked play is a fixed policy and cannot be overridden by a learned preference.
        let p = if mode == Mode::Locked {
            Policy {
                avoid: 12,
                yield_lane: 0,
            }
        } else {
            p
        };
        (0..5u8)
            .max_by_key(|i| {
                let value = i16::from(self.rewards[*i as usize])
                    - i16::from(self.danger & (1 << i) != 0) * p.avoid
                    - i16::from(self.user == *i) * p.yield_lane;
                (
                    value,
                    std::cmp::Reverse(self.pet.abs_diff(*i)),
                    std::cmp::Reverse(*i),
                )
            })
            .unwrap()
    }
}
