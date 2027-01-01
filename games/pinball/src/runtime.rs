include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "pinball";
const PROFILE: &str = "HaiyuePaper/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../../../capabilities/game-companion/tools/table-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/paper/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../../../capabilities/game-companion/tools/horizon.js"),
    "\n",
    include_str!("table-lab.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/table-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/paper/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/paper/kit.json");
fn title() -> *const u16 {
    w!("纸上弹球 · 海月陪玩    左右挡板   上键发球   P 暂停   F2 接管   F3 初始策略")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/paper/resources.rs"))
}
fn catalog() -> Value {
    json!({"games":[{"id":GAME,"name":"纸上弹球 · Notebook Pinball","aliases":["纸上弹球","Notebook Pinball"],"controls":"左右挡板 / 上键发球 / P 暂停 / F2 接管 / F3 初始策略","modes":true,"adaptive":false,"tactical":false}],"help":"左右方向键操纵挡板，F2 切换手动，P 暂停。"})
}
fn notice(b: &Board) -> String {
    let s = &b.state;
    format!(
        "纸上弹球 · 得分 {} · 玩家 {} 帧 · {} 秒 · 策略 {:?} · 挥板 {} · 发球 {} · 剩球 {} · 自动 {}",
        s["count"],
        s["human"],
        s["elapsed"],
        b.weights,
        s["flips"],
        s["launches"],
        s["total"],
        s["auto"]
    )
}
fn replay(a: &Value, p: &Program, base: &Program) -> Result<Value> {
    let mut b = Board::game("replay", a, p, base)?;
    b.wait_for(45, |s| {
        s["complete"] == true
            || s["elapsed"].as_f64().unwrap_or_default() >= 20.
            || s["elapsed"].as_f64().unwrap_or_default() >= 8.
                && s["flips"].as_u64().unwrap_or_default() > 0
    })?;
    let s = &b.state;
    ensure!(
        s["schema"] == "pet.world/v1"
            && s["total"].as_u64().unwrap_or_default() > 0
            && s["count"].as_u64().unwrap_or_default() > 0
            && s["flips"].as_u64().unwrap_or_default() > 0,
        "弹球回放失败 {s}"
    );
    Ok(
        json!({"completed":true,"moves":s["count"],"frames":s["frames"],"validation":{"seconds":s["elapsed"],"total":s["total"],"flips":s["flips"],"launches":s["launches"]}}),
    )
}
