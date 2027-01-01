//! Immutable game releases. Only the active game's verified files enter its WebView.
use crate::package_files::{read, regular};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct State {
    schema: u32,
    games: BTreeMap<String, Slot>,
}
#[derive(Deserialize)]
struct Slot {
    active: Release,
}
#[derive(Deserialize)]
struct Release {
    version: String,
    sha256: String,
    manifest: String,
    runtime: String,
    driver: String,
}
#[derive(Deserialize)]
struct Manifest {
    api: u32,
    title: String,
    id: String,
    kind: String,
    version: String,
    runtime: String,
    driver: String,
    entry: String,
    files: Vec<Resource>,
}
#[derive(Deserialize)]
struct Resource {
    path: String,
    bytes: u64,
    sha256: String,
}
pub type Files = BTreeMap<String, Vec<u8>>;
fn root() -> Result<PathBuf> {
    Ok(crate::pipe::home()?.join("adapters"))
}
fn state() -> Result<BTreeMap<String, Slot>> {
    let base = root()?;
    let p = base.join("state.json");
    if !p.try_exists()? {
        return Ok(BTreeMap::new());
    }
    regular(&base, true)?;
    let s: State = serde_json::from_slice(&read(&p, 1 << 20)?)?;
    ensure!(s.schema == 1 && s.games.len() <= 256, "游戏索引格式错误");
    Ok(s.games)
}
fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn component(s: &str) -> bool {
    !s.is_empty()
        && !s.ends_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn open(slug: &str, r: &Release) -> Result<(PathBuf, Manifest)> {
    ensure!(
        component(slug) && r.sha256.len() == 64 && r.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    );
    let releases = root()?.join("releases");
    regular(&releases, true)?;
    let dir = releases.join(&r.sha256);
    regular(&dir, true)?;
    let bytes = read(&dir.join("manifest.json"), 1 << 20)?;
    ensure!(hash(&bytes) == r.manifest, "游戏清单已损坏");
    let m: Manifest = serde_json::from_slice(&bytes)?;
    ensure!(
        m.api == 1
            && m.kind == "game"
            && m.id == format!("game.{slug}")
            && m.version == r.version
            && m.driver == r.driver
            && m.runtime == r.runtime
            && (1..=512).contains(&m.files.len()),
        "不兼容的游戏包"
    );
    Ok((dir, m))
}
pub fn revision() -> Result<String> {
    let file = root()?.join("state.json");
    if file.try_exists()? {
        Ok(hash(&read(&file, 1 << 20)?))
    } else {
        Ok(String::new())
    }
}
pub fn drivers() -> Result<Vec<(String, String)>> {
    let mut list = Vec::new();
    for (slug, slot) in state()? {
        let r = slot.active;
        if r.runtime == "driver"
            && r.driver == format!("adapter.{slug}")
            && let Ok((_, m)) = open(&slug, &r)
        {
            list.push((slug, m.title));
        }
    }
    Ok(list)
}
pub fn installed() -> Result<Vec<String>> {
    Ok(state()?
        .into_iter()
        .filter_map(|(name, s)| {
            let r = s.active;
            (r.runtime == "arcade" && open(&name, &r).is_ok()).then_some(r.driver)
        })
        .collect())
}
pub fn assets(id: &str, entry: &str) -> Result<Files> {
    let (slug, slot) = state()?
        .into_iter()
        .find(|(_, s)| s.active.driver == id && s.active.runtime == "arcade")
        .context("未安装游戏适配器，输入 /play 可用游戏")?;
    let (dir, m) = open(&slug, &slot.active)?;
    ensure!(m.entry == entry, "游戏入口不匹配");
    let prefix = entry.strip_suffix("index.html").context("错误入口")?;
    let mut total = 0u64;
    let mut files = Files::new();
    for f in m.files {
        ensure!(f.bytes > 0 && f.bytes <= (128 << 20) - total && f.path.len() <= 180);
        total += f.bytes;
        let mut path = dir.clone();
        let mut parts = f.path.split('/').peekable();
        while let Some(part) = parts.next() {
            ensure!(component(part), "非法资源路径");
            path.push(part);
            if parts.peek().is_some() {
                regular(&path, true)?
            }
        }
        let data = read(&path, f.bytes)?;
        ensure!(
            data.len() as u64 == f.bytes && hash(&data) == f.sha256,
            "游戏资源已损坏 {}",
            f.path
        );
        ensure!(files.insert(format!("/{prefix}{}", f.path), data).is_none());
    }
    ensure!(files.contains_key(&format!("/{entry}")));
    Ok(files)
}
pub fn native(driver: &str, runtime: &str) -> Result<Option<PathBuf>> {
    for (slug, slot) in state()? {
        let r = slot.active;
        if r.driver == driver && r.runtime == runtime {
            let (dir, m) = open(&slug, &r)?;
            // Kit metadata and executables are pinned at their points of use in candidates.rs.
            // Avoid rehashing hundreds of MiB of binaries merely to open the menu.
            if runtime == "kit" {
                return Ok(Some(dir));
            }
            let dir = dir.join("provider");
            regular(&dir, true)?;
            for f in m.files {
                let filename = f.path.strip_prefix("provider/").context("提供方路径错误")?;
                ensure!(component(filename) && f.bytes <= 240 << 20);
                let p = dir.join(filename);
                regular(&p, false)?;
                let mut file = std::fs::File::open(p)?;
                ensure!(file.metadata()?.len() == f.bytes);
                let mut digest = Sha256::new();
                std::io::copy(&mut file, &mut digest)?;
                ensure!(
                    format!("{:x}", digest.finalize()) == f.sha256,
                    "本地游戏包已损坏"
                );
            }
            return Ok(Some(dir));
        }
    }
    Ok(None)
}
pub fn kit_dir(legacy: &Path, id: &str) -> Result<PathBuf> {
    // Explicit test roots retain the legacy layout. Normal installs only use approved kits.
    if !cfg!(test) && legacy == std::env::current_exe()?.with_file_name("game-kits") {
        return native(id, "kit")?.context("尚未安装此开发套件");
    }
    Ok(legacy.join(id))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_boundaries() {
        for bad in ["", ".", "..", "C:", "a/b", "a\\b", "x."] {
            assert!(!component(bad))
        }
        assert!(component("atlas-1.png"));
    }
}
