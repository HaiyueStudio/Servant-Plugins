//! Game-local logical pixels. Positions are centres; bounds are [left,top,right,bottom].
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Surface {
    Gap,
    Wall,
    Water,
    Brick,
    Floor,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Ability {
    Strike,
    Roll,
    Guard,
    Jump,
    Fire,
    Reload,
    Return,
    Shoot,
    Draw,
    Place,
    Swap,
    Discard,
    Claim,
    Slide,
    Drop,
    Walk,
    Push,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub kind: Surface,
    pub bounds: [f32; 4],
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enemy {
    pub kind: u8,
    pub at: [f32; 2],
    pub hp: u16,
    pub windup: Option<f32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: Ability,
    pub range: f32,
    pub ready: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rally {
    pub ball: [f32; 2],
    pub velocity: [f32; 2],
    pub opponent: [f32; 2],
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<Objective>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rally: Option<Rally>,
    pub v: u8,
    pub game: String,
    pub tick: u64,
    pub me: [f32; 2],
    pub terrain: Vec<Zone>,
    pub enemies: Vec<Enemy>,
    pub skills: Vec<Skill>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Cover,
    Lead,
    Rescue,
    Base,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Objective {
    Merge {
        largest: u32,
        empty: u8,
        pairs: u8,
    },
    Blocks {
        height: u8,
        rows: u8,
        holes: u16,
        piece: String,
    },
    Crate {
        boxes: u16,
        placed: u16,
        pushes: u8,
        exits: u8,
    },
    Path {
        human: [i16; 2],
        scores: [u32; 2],
        race: bool,
        machine: bool,
        exits: u8,
    },
    Mahjong {
        turn: u8,
        wall: u16,
        rivers: [u8; 4],
        melds: [u8; 4],
        responding: bool,
    },
    Support {
        ally: [f32; 2],
        role: Role,
    },
    Table {
        balls: Vec<[f32; 2]>,
        turn: u8,
        moving: bool,
    },
    Ink {
        black: [u8; 2],
        size: u8,
        remaining: u16,
        delay: u16,
        waiting: bool,
    },
}
impl Scene {
    pub fn valid(&self, game: &str) -> bool {
        let coord = |n: &f32| n.is_finite() && n.abs() <= 1_000_000.;
        self.v == 1
            && self.game == game
            && !game.is_empty()
            && match &self.objective {
                Some(Objective::Merge {
                    largest,
                    empty,
                    pairs,
                }) => {
                    // Slide range is the side length. The desktop edition ships
                    // with a six-by-six board, while smaller variants also exist.
                    game == "merge-v1"
                        && self.skill(Ability::Slide).is_some_and(|v| {
                            if v.range.fract() != 0. || !(2.0..=10.0).contains(&v.range) {
                                return false;
                            }
                            let n = v.range as u8;
                            *empty <= n * n
                                && *pairs <= 2 * n * (n - 1)
                                && ((*largest == 0 && *empty == n * n && *pairs == 0)
                                    || (*largest >= 2
                                        && largest.is_power_of_two()
                                        && *empty < n * n))
                                && self
                                    .me
                                    .iter()
                                    .all(|p| p.fract() == 0. && (0.0..v.range).contains(p))
                                && v.ready == (*pairs > 0 || (*empty > 0 && *largest > 0))
                        })
                }
                Some(Objective::Blocks {
                    height,
                    rows,
                    holes,
                    piece,
                }) => {
                    game == "blocks-v1"
                        && (1..=64).contains(rows)
                        && height <= rows
                        && *holes <= u16::from(*height) * 10
                        && matches!(piece.as_str(), "I" | "J" | "L" | "O" | "S" | "T" | "Z")
                        && self.skill(Ability::Drop).is_some()
                }
                Some(Objective::Crate {
                    boxes,
                    placed,
                    pushes,
                    exits,
                }) => {
                    game == "crate-v1"
                        && (1..=1024).contains(boxes)
                        && placed <= boxes
                        && u16::from(*pushes) + u16::from(*exits) <= 4
                        && u16::from(*pushes) <= *boxes
                        && self
                            .skill(Ability::Walk)
                            .is_some_and(|v| v.ready == (*exits > 0))
                        && self
                            .skill(Ability::Push)
                            .is_some_and(|v| v.ready == (*pushes > 0))
                }
                Some(Objective::Path { human, exits, .. }) => {
                    game == "path-v1"
                        && *exits <= 6
                        && human.iter().all(|v| (-2048..=2048).contains(v))
                        && self.me.iter().all(|x| x.fract() == 0. && x.abs() <= 2048.)
                        && self.skill(Ability::Place).is_some()
                        && self.skill(Ability::Swap).is_some()
                }
                Some(Objective::Mahjong {
                    turn,
                    wall,
                    rivers,
                    melds,
                    ..
                }) => {
                    game == "mcr-v1"
                        && *turn < 4
                        && *wall <= 144
                        && rivers.iter().all(|n| *n <= 144)
                        && melds.iter().all(|n| *n <= 4)
                        && self.enemies.is_empty()
                        && self.terrain.is_empty()
                        && self.skill(Ability::Discard).is_some()
                        && self.skill(Ability::Claim).is_some()
                }
                Some(Objective::Support { ally, .. }) => {
                    game == "tank-v1" && ally.iter().all(coord)
                }
                Some(Objective::Table { balls, turn, .. }) => {
                    matches!(game, "pool-v1" | "pool3-v1")
                        && matches!(turn, 1 | 2)
                        && balls.len() <= 10
                        && balls.iter().flatten().all(coord)
                        && self.skill(Ability::Shoot).is_some()
                }
                Some(Objective::Ink {
                    black,
                    size,
                    remaining,
                    delay,
                    ..
                }) => {
                    game == "ink-v1"
                        && (2..=32).contains(size)
                        && black.iter().all(|p| p < size)
                        && self
                            .me
                            .iter()
                            .all(|x| *x >= 0. && *x < f32::from(*size) && x.fract() == 0.)
                        && *remaining <= u16::from(*size).pow(2)
                        && (100..=3000).contains(delay)
                        && self.skill(Ability::Draw).is_some()
                }
                None => !matches!(
                    game,
                    "ink-v1"
                        | "pool-v1"
                        | "pool3-v1"
                        | "path-v1"
                        | "mcr-v1"
                        | "merge-v1"
                        | "blocks-v1"
                        | "crate-v1"
                ),
            }
            && ((game == "pong-v1") == self.rally.is_some())
            && self.rally.as_ref().is_none_or(|r| {
                r.ball
                    .iter()
                    .chain(&r.velocity)
                    .chain(&r.opponent)
                    .all(coord)
            })
            && self.me.iter().all(coord)
            && self.terrain.len() <= 32
            && self.enemies.len() <= 16
            && (1..=12).contains(&self.skills.len())
            && self.terrain.iter().all(|z| {
                z.bounds.iter().all(coord) && z.bounds[0] < z.bounds[2] && z.bounds[1] < z.bounds[3]
            })
            && self.enemies.iter().all(|e| {
                e.hp > 0
                    && e.at.iter().all(coord)
                    && e.windup.is_none_or(|t| (0.0..=1.).contains(&t))
            })
            && self.skills.iter().enumerate().all(|(i, s)| {
                (0.0..=1_000_000.).contains(&s.range)
                    && self.skills[..i].iter().all(|k| k.id != s.id)
            })
    }
    pub fn skill(&self, id: Ability) -> Option<&Skill> {
        self.skills.iter().find(|s| s.id == id)
    }
    pub fn distance(&self, at: [f32; 2]) -> f32 {
        (at[0] - self.me[0]).hypot(at[1] - self.me[1])
    }
    pub fn nearest(&self) -> Option<&Enemy> {
        self.enemies
            .iter()
            .min_by(|a, b| self.distance(a.at).total_cmp(&self.distance(b.at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn board_contracts() {
        let mut s:Scene=serde_json::from_str(r#"{"v":1,"game":"merge-v1","tick":1,"me":[3,3],"terrain":[],"enemies":[],"skills":[{"id":"slide","range":4,"ready":true}],"objective":{"kind":"merge","largest":16,"empty":7,"pairs":1}}"#).unwrap();
        assert!(s.valid("merge-v1"));
        s.skills[0].range = 6.;
        s.me = [5., 4.];
        s.objective = Some(Objective::Merge {
            largest: 4,
            empty: 34,
            pairs: 0,
        });
        assert!(s.valid("merge-v1"));
        s.skills[0].ready = false;
        assert!(!s.valid("merge-v1"));
        s.game = "crate-v1".into();
        assert!(!s.valid("crate-v1"));
        s.objective = None;
        assert!(!s.valid("crate-v1"));
    }
    #[test]
    fn enforce_objective_contract() {
        let mut s:Scene=serde_json::from_str(r#"{"v":1,"game":"pool3-v1","tick":1,"me":[3,4],"terrain":[],"enemies":[],"skills":[{"id":"shoot","range":0,"ready":true}],"objective":{"kind":"table","turn":2,"moving":false,"balls":[[1,2]]}}"#).unwrap();
        assert!(s.valid("pool3-v1"));
        if let Some(Objective::Table { balls, .. }) = &mut s.objective {
            balls.resize(11, [1., 2.]);
        }
        assert!(!s.valid("pool3-v1"));
        s.game = "ink-v1".into();
        assert!(!s.valid("ink-v1"));
        s.skills[0].id = Ability::Draw;
        s.objective = Some(Objective::Ink {
            size: 5,
            black: [3, 3],
            remaining: 14,
            delay: 280,
            waiting: false,
        });
        assert!(s.valid("ink-v1"));
        s.me = [3., 5.];
        assert!(!s.valid("ink-v1"));
    }
}
