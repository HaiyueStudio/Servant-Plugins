//! Offline source compiler and runtime. Only release-verified bindings reach the WebView.
#![allow(dead_code)]

mod package_files;
mod policy_lab;
mod protocol;
mod service;
include!("compiled_runtime.rs");
const GAME: &str = "sky-strike";
const PROFILE: &str = "Haiyuestrike/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = concat!(
    include_str!("../tools/skill-compiler.js"),
    "\n",
    include_str!("../tools/world-compiler.js")
)
.as_bytes();
const BUNDLE: &[u8] = include_bytes!("../assets/strike/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../tools/game-skills.js"),
    "\n",
    include_str!("../tools/world-skills.js"),
    "\n",
    include_str!("../tools/world-bridge.js")
);
const EXPECTED: &str = include_str!("../assets/strike/expected.json");
const KIT: &str = include_str!("../assets/strike/kit.json");
fn title() -> *const u16 {
    w!("Sky Strike · 海月陪玩    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../assets/strike/resources.rs"))
}

const NAME: &str = "Sky Strike";
const ALIASES: [&str; 2] = ["空袭", "太空战场"];
include!("world_runtime.rs");
