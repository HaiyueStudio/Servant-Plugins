use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Winner {
    Pet,
    Player,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub tactical: bool,
    pub adaptive: bool,
    pub modes: bool,
    pub controls: String,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub session: String,
    pub seq: u64,
    pub round: u64,
    pub open: bool,
    pub phase: String,
    pub playing: bool,
    pub training: bool,
    pub ended: bool,
    pub outcome: Option<(u64, Winner)>,
    pub target: Option<(usize, crate::motion::Motion)>,
    pub callout: Option<String>,
    pub lesson: Option<String>,
    pub notice: Option<String>,
    pub stats: Option<crate::rhythm::Rhythm>,
    pub lease: Option<String>,
    pub done: bool,
    pub seeded: bool,
}
