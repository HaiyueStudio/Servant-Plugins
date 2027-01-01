include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "ak47-range";
const PROFILE: &str = "HaiyueArena/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../../../capabilities/game-companion/tools/arena-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/arena/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("../../../capabilities/game-companion/tools/world-graph.js"),
    "\n",
    include_str!("arena-lab.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/horizon.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/squad.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/arena-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/arena/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/arena/kit.json");
fn title() -> *const u16 {
    w!(
        "前线训练场 · 海月陪玩    WASD 走位    G 集合 · T 驻守/跟随    F2 接管    F3 初始策略    空格 暂停"
    )
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/arena/resources.rs"))
}
fn catalog() -> Value {
    json!({"games":[{"id":GAME,"name":"前线训练场","aliases":["训练场","Arena"],"controls":"WASD 移动与协同瞄准 / G 集合 · T 驻守/跟随 / 双摇杆射击 / 空格暂停 / F2 接管 / F3 初始策略","modes":true,"adaptive":false,"tactical":false}],"help":"触摸摇杆时优先由你操作，F2 手动接管，F3 初始策略。"})
}
fn notice(b: &Board) -> String {
    let s = &b.state;
    format!(
        "前线训练场 · 得分 {} · 玩家 {} 帧 · {} 秒 · 策略 {:?} · 命中 {} · 发射 {} · 击败 {} · 生命 {} · 协同 {} · 移动 {} · 集合 {} · 队友命中 {} · 队友击败 {} · 队友生命 {} · 队友移动 {} · 渲染 {} · 指令 {}",
        s["count"],
        s["human"],
        s["elapsed"],
        b.weights,
        s["hits"],
        s["shots"],
        s["kills"],
        s["total"],
        s["shared"],
        s["travel"],
        s["arrived"],
        s["allyHits"],
        s["allyKills"],
        s["allyHealth"],
        s["allyTravel"],
        s["rendered"],
        s["orders"]
    )
}
fn replay(a: &Value, p: &Program, base: &Program) -> Result<Value> {
    let mut b = Board::game("replay", a, p, base)?;
    b.wait_for(38, |s| {
        s["complete"] == true || s["elapsed"].as_f64().unwrap_or_default() >= 16.
    })?;
    let s = &b.state;
    ensure!(
        s["schema"] == "pet.world/v1"
            && s["auto"].as_u64().unwrap_or_default() > 80
            && s["total"].as_u64().unwrap_or_default() > 0
            && s["rendered"].as_u64().unwrap_or_default() > 0
            && s["allyTravel"].as_f64().unwrap_or_default() > 1.
            && s["allyHits"].as_u64().unwrap_or_default() > 0
            && s["hits"].as_u64().unwrap_or_default() + s["allyHits"].as_u64().unwrap_or_default()
                >= 3
            && s["kills"].as_u64().unwrap_or_default()
                + s["allyKills"].as_u64().unwrap_or_default()
                > 0,
        "训练场实机回放失败 {s}"
    );
    Ok(
        json!({"completed":true,"moves":s["count"],"frames":s["frames"],"validation":{"seconds":s["elapsed"],"total":s["total"],"hits":s["hits"],"kills":s["kills"],"shots":s["shots"],"allyHits":s["allyHits"],"allyKills":s["allyKills"],"allyTravel":s["allyTravel"],"allyHealth":s["allyHealth"],"rendered":s["rendered"]}}),
    )
}
