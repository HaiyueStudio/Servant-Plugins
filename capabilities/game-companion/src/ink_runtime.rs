//! Offline source compiler and runtime. Only release-verified bindings reach the WebView.
#![allow(dead_code)]

mod package_files;
mod policy_lab;
mod protocol;
mod service;
include!("compiled_runtime.rs");
const GAME: &str = "ink-pinball";
const PROFILE: &str = "Haiyueink/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../tools/ink-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../assets/ink/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../tools/game-skills.js"),
    "\n",
    include_str!("../tools/world-skills.js"),
    "\n",
    include_str!("../tools/ink-skills.js"),
    "\n",
    include_str!("../tools/world-bridge.js")
);
const EXPECTED: &str = include_str!("../assets/ink/expected.json");
const KIT: &str = include_str!("../assets/ink/kit.json");
fn title() -> *const u16 {
    w!("墨游·龙鲤 · 海月陪玩    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../assets/ink/resources.rs"))
}

const NAME: &str = "墨游·龙鲤";
const ALIASES: [&str; 2] = ["水墨弹球", "Ink Pinball"];
include!("world_runtime.rs");
