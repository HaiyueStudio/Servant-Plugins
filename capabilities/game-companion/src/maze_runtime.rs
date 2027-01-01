//! Offline source compiler and runtime. Only release-verified bindings reach the WebView.
#![allow(dead_code)]

mod package_files;
mod policy_lab;
mod protocol;
mod service;
include!("compiled_runtime.rs");
const GAME: &str = "gravity-maze";
const PROFILE: &str = "Haiyuemaze/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = concat!(
    include_str!("../tools/skill-compiler.js"),
    "\n",
    include_str!("../tools/world-compiler.js")
)
.as_bytes();
const BUNDLE: &[u8] = include_bytes!("../assets/maze/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../tools/game-skills.js"),
    "\n",
    include_str!("../tools/world-skills.js"),
    "\n",
    include_str!("../tools/world-bridge.js")
);
const EXPECTED: &str = include_str!("../assets/maze/expected.json");
const KIT: &str = include_str!("../assets/maze/kit.json");
fn title() -> *const u16 {
    w!("Gravity Maze · 海月陪玩    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../assets/maze/resources.rs"))
}

const NAME: &str = "Gravity Maze";
const ALIASES: [&str; 2] = ["重力迷宫", "迷宫"];
include!("world_runtime.rs");
