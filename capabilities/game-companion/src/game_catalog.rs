use crate::wire::Entry;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
#[derive(Default, Clone)]
pub struct Catalog {
    pub games: Vec<Entry>,
    pub help: String,
}
impl Catalog {
    pub fn parse(v: Value) -> Result<Self> {
        let games: Vec<Entry> = serde_json::from_value(v["games"].clone())?;
        ensure!((1..=32).contains(&games.len()));
        let mut ids = std::collections::HashSet::new();
        let mut aliases = std::collections::HashMap::new();
        for g in &games {
            ensure!(
                ids.insert(&g.id)
                    && g.id.len() <= 64
                    && !g.id.is_empty()
                    && g.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            );
            ensure!(
                g.aliases.len() <= 32
                    && g.controls.len() <= 512
                    && !g.controls.chars().any(char::is_control)
            );
            for a in g.aliases.iter().chain([&g.name]) {
                ensure!(
                    !a.is_empty()
                        && a.len() <= 96
                        && !a.contains(['&', '/', '\\'])
                        && !a.chars().any(char::is_control)
                );
                ensure!(
                    aliases
                        .insert(a.to_lowercase(), &g.id)
                        .is_none_or(|id| id == &g.id),
                    "游戏别名冲突"
                );
            }
        }
        let help = v["help"].as_str().context("缺少帮助")?;
        ensure!(help.len() <= 20000);
        Ok(Self {
            games,
            help: help.into(),
        })
    }
    pub fn lookup(&self, name: &str) -> Option<&Entry> {
        self.games.iter().find(|g| {
            g.aliases
                .iter()
                .chain([&g.name])
                .any(|a| a.eq_ignore_ascii_case(name.trim()))
        })
    }
}
