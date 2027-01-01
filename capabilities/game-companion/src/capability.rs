//! Use the selected provider, otherwise the verified built-in arcade package.
use crate::{
    bridge::Process,
    depot::{Package, Route, Store},
    game_catalog::Catalog,
};
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, atomic::AtomicBool};
#[derive(Default)]
pub struct Installed {
    pub enabled: bool,
}
#[derive(Default)]
pub struct State {
    pub provider: Option<Box<Route>>,
    pub game: Installed,
    pub catalog: Catalog,
    pub drivers: Vec<String>,
    pub revision: String,
}
fn arcade() -> Result<Package> {
    let path = std::env::current_exe()?
        .parent()
        .context("插件路径")?
        .join("capabilities/haiyue.partner");
    let pkg = Package::inspect(&path)?;
    ensure!(pkg.pinned, "内置服务校验失败");
    Ok(pkg)
}
pub fn connect(cancel: Arc<AtomicBool>) -> Result<Process> {
    arcade()?.start(cancel, false)
}
impl State {
    pub fn load() -> Result<Self> {
        let revision = crate::adapters::revision()?;
        let mut drivers = Vec::new();
        let provider = Store::open()?.selected()?.map(Box::new);
        let catalog = if let Some(r) = &provider {
            r.catalog.clone()
        } else {
            let mut catalog = Catalog::parse(arcade()?.probe()?)?;
            let ids = crate::adapters::installed()?;
            for (id, title) in crate::adapters::drivers()? {
                if catalog.lookup(&title).is_some()
                    || catalog.lookup(&id).is_some()
                    || catalog.games.iter().any(|g| g.id == id)
                    || title.len() > 96
                    || title.contains(['&', '/', '\\'])
                    || catalog.games.len() >= 90
                {
                    continue;
                }
                drivers.push(id.clone());
                catalog.games.push(crate::wire::Entry {
                    id: id.clone(),
                    name: title,
                    aliases: vec![id],
                    controls: "独立驱动 · /play 训练游戏 或 /play 学习报告 加游戏名".into(),
                    adaptive: false,
                    tactical: false,
                    modes: false,
                });
            }
            catalog
                .games
                .retain(|g| ids.contains(&g.id) || drivers.contains(&g.id));
            catalog
        };
        Ok(Self {
            provider,
            drivers,
            revision,
            game: Installed { enabled: true },
            catalog,
        })
    }
}
