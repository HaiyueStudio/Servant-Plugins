include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "sky-strike";
const PROFILE: &str = "Haiyuestrike/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = concat!(
    include_str!("../../../capabilities/game-companion/tools/skill-compiler.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/world-compiler.js")
)
.as_bytes();
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/strike/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../../../capabilities/game-companion/tools/game-skills.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/world-skills.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/world-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/strike/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/strike/kit.json");
fn title() -> *const u16 {
    w!("Sky Strike · 海月陪玩    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/strike/resources.rs"))
}

const NAME: &str = "Sky Strike";
const ALIASES: [&str; 2] = ["空袭", "太空战场"];
include!("../../../capabilities/game-companion/src/world_runtime.rs");
