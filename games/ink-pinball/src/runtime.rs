include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "ink-pinball";
const PROFILE: &str = "Haiyueink/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../../../capabilities/game-companion/tools/ink-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/ink/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../../../capabilities/game-companion/tools/game-skills.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/world-skills.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/ink-skills.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/world-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/ink/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/ink/kit.json");
fn title() -> *const u16 {
    w!("墨游·龙鲤 · 海月陪玩    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/ink/resources.rs"))
}

const NAME: &str = "墨游·龙鲤";
const ALIASES: [&str; 2] = ["水墨弹球", "Ink Pinball"];
include!("../../../capabilities/game-companion/src/world_runtime.rs");
