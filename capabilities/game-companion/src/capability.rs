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
        let provider = Store::open()?.selected()?.map(Box::new);
        let catalog = if let Some(r) = &provider {
            r.catalog.clone()
        } else {
            let mut catalog = Catalog::parse(arcade()?.probe()?)?;
            let ids = crate::adapters::installed()?;
            catalog.games.retain(|g| ids.contains(&g.id));
            catalog
        };
        Ok(Self {
            provider,
            game: Installed { enabled: true },
            catalog,
        })
    }
}
