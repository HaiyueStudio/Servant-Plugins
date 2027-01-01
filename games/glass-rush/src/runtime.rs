include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "glass-rush";
const PROFILE: &str = "HaiyueOrbit/WebView";
const SEED_VAR: &str = "PET_ORBIT_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../../../capabilities/game-companion/tools/skill-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/orbit/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../../../capabilities/game-companion/tools/game-skills.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/orbit-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/orbit/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/orbit/kit.json");
fn title() -> *const u16 {
    w!("玻璃疾驰 · 海月陪玩    ← → 驾驶    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/orbit/resources.rs"))
}

fn catalog() -> Value {
    json!({"games":[{"id":GAME,"name":"玻璃疾驰","aliases":["玻璃隧道","glass"],"controls":"方向键驾驶 / 空格暂停 / F2 接管 / F3 初始策略","modes":true,"adaptive":false,"tactical":false}],"help":"方向键或按住左右半屏驾驶，松开后搭档继续避障。F2 切换手动。"})
}
fn notice(b: &Board) -> String {
    let s = &b.state;
    format!(
        "海月 · 过门 {} · 碰撞 {} · 转向 {} 帧 · 玩家 {} 帧 · {} 秒 · 策略 {:?}",
        s["passed"], s["hits"], s["auto"], s["human"], s["elapsed"], b.weights
    )
}
fn replay(a: &Value, p: &Program, base: &Program) -> Result<Value> {
    let mut b = Board::game("replay", a, p, base)?;
    b.wait(|s| s["complete"] == true || s["over"] == true)?;
    ensure!(
        b.state["passed"].as_u64().unwrap_or(0) >= 3
            && b.state["hits"] == 0
            && b.state["validation"]["seeds"] == 8
            && b.state["validation"]["hits"] == 0
            && b.state["frames"].as_u64().unwrap_or(0) > 20,
        "原版引擎未达成无碰撞通过三道门"
    );
    Ok(
        json!({"completed":true,"validation":b.state["validation"],"moves":b.state["passed"],"frames":b.state["frames"],"hits":b.state["hits"],"elapsed":b.state["elapsed"]}),
    )
}
