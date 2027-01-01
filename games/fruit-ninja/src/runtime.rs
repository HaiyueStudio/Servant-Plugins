include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "fruit-ninja";
const PROFILE: &str = "HaiyueFruit/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../../../capabilities/game-companion/tools/blade-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/fruit/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("blade-lab.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/blade-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/fruit/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/fruit/kit.json");
fn title() -> *const u16 {
    w!("水果忍者 · 海月陪玩    鼠标滑动    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/fruit/resources.rs"))
}
fn catalog() -> Value {
    json!({"games":[{"id":GAME,"name":"水果忍者","aliases":["切水果","Fruit Ninja"],"controls":"拖动切水果 / 空格暂停 / F2 接管 / F3 初始策略","modes":true,"adaptive":false,"tactical":false}],"help":"按住鼠标拖动时优先由你操作，F2 手动接管，F3 初始策略。"})
}
fn notice(b: &Board) -> String {
    let s = &b.state;
    format!(
        "水果忍者 · 得分 {} · 玩家 {} 帧 · {} 秒 · 策略 {:?} · 挥刀 {} · 连切 {} · 误碰 {}",
        s["count"], s["human"], s["elapsed"], b.weights, s["cuts"], s["chains"], s["bombs"]
    )
}
fn replay(a: &Value, p: &Program, base: &Program) -> Result<Value> {
    let mut b = Board::game("replay", a, p, base)?;
    b.wait_for(42, |s| {
        s["complete"] == true || s["elapsed"].as_f64().unwrap_or(0.) >= 12.
    })?;
    let s = &b.state;
    ensure!(
        s["schema"] == "pet.world/v1"
            && s["auto"].as_u64().unwrap_or(0) > 40
            && s["bombs"] == 0
            && s["cuts"].as_u64().unwrap_or(0) >= 5
            && s["count"].as_u64().unwrap_or(0) >= 50
            && (p.weights[0] == 1 || s["chains"].as_u64().unwrap_or(0) > 0),
        "挥刀验收失败 {s}"
    );
    Ok(
        json!({"completed":true,"moves":s["count"],"frames":s["frames"],"validation":{"seconds":s["elapsed"],"total":s["total"],"bombs":s["bombs"],"cuts":s["cuts"],"chains":s["chains"]}}),
    )
}
