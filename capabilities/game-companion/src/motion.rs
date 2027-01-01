#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Run,
    Think,
    Ponder,
    Lift,
    Carry,
    Toss,
    Clap,
    Win,
    Sad,
    Tap,
    Blast,
    Rest,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    pub(crate) kind: Kind,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) left: bool,
}
impl Motion {
    pub fn valid(self) -> bool {
        (0.0..=1.).contains(&self.x) && (0.0..=1.).contains(&self.y)
    }
}
