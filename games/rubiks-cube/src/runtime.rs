include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "rubiks-cube";
const PROFILE: &str = "HaiyueCube/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../../../capabilities/game-companion/tools/cube-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/cube/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../../../capabilities/game-companion/tools/world-graph.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/horizon.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/expedition.js"),
    "\n",
    include_str!("cube-lab.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/cube-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/cube/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/cube/kit.json");
fn title() -> *const u16 {
    w!("魔方实验室 · 海月陪玩    F2 接管或求解    F3 初始策略    N 再来    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/cube/resources.rs"))
}
fn catalog() -> Value {
    json!({"games":[{"id":GAME,"name":"魔方实验室","aliases":["魔方","Cube"],"controls":"拖动接管 / F2 交给桌宠 / F3 初始策略 / N 再来 / 空格暂停","modes":true,"adaptive":false,"tactical":false}],"help":"按 F2 让我从当前盘面求解。二阶支持长打乱，超过搜索预算请手动接管。"})
}
fn notice(b: &Board) -> String {
    let s = &b.state;
    format!(
        "魔方实验室 · 还原 {} · 玩家 {} 帧 · {} 秒 · 策略 {:?} · 转动 {} · 校验 {} · 超限 {} · 完成 {} · 自动 {}",
        s["count"],
        s["human"],
        s["elapsed"],
        b.weights,
        s["moves"],
        s["checks"],
        s["losses"],
        s["finished"],
        s["auto"]
    )
}
fn replay(a: &Value, p: &Program, base: &Program) -> Result<Value> {
    let mut b = Board::game("replay", a, p, base)?;
    b.wait_for(40, |s| s["finished"] == true)?;
    let s = &b.state;
    ensure!(
        s["schema"] == "pet.world/v1"
            && s["total"].as_u64().unwrap_or_default() > 0
            && s["checks"].as_u64().unwrap_or_default()
                == 37 + s["moves"].as_u64().context("turns")?,
        "盘面校验失败 {s}"
    );
    Ok(
        json!({"completed":true,"moves":s["moves"],"frames":s["frames"],"validation":{"seconds":s["elapsed"],"total":s["total"],"checks":s["checks"],"losses":s["losses"]}}),
    )
}
