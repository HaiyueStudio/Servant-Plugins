include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "gravity-maze";
const PROFILE: &str = "Haiyuemaze/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = concat!(
    include_str!("../../../capabilities/game-companion/tools/skill-compiler.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/world-compiler.js")
)
.as_bytes();
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/maze/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../../../capabilities/game-companion/tools/game-skills.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/world-skills.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/world-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/maze/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/maze/kit.json");
fn title() -> *const u16 {
    w!("Gravity Maze · 海月陪玩    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/maze/resources.rs"))
}

const NAME: &str = "Gravity Maze";
const ALIASES: [&str; 2] = ["重力迷宫", "迷宫"];
include!("../../../capabilities/game-companion/src/world_runtime.rs");
