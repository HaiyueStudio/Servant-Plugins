include!("../../../capabilities/game-companion/src/compiled_runtime.rs");
const GAME: &str = "neon-circuit";
const PROFILE: &str = "Haiyuerace/WebView";
const SEED_VAR: &str = "PET_WORLD_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../../../capabilities/game-companion/tools/race-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../../../capabilities/game-companion/assets/race/bundle.js");
const BRIDGE: &str = concat!(
    include_str!("race-lab.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/course-lab.js"),
    "\n",
    include_str!("../../../capabilities/game-companion/tools/race-bridge.js")
);
const EXPECTED: &str = include_str!("../../../capabilities/game-companion/assets/race/expected.json");
const KIT: &str = include_str!("../../../capabilities/game-companion/assets/race/kit.json");
fn title() -> *const u16 {
    w!("极速新星 · 海月陪玩    F2 接管    F3 初始策略    空格 暂停")
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../../../capabilities/game-companion/assets/race/resources.rs"))
}

const NAME: &str = "极速新星";
const ALIASES: [&str; 2] = ["霓虹赛车", "Neon Circuit"];

fn catalog() -> Value {
    json!({"games":[{"id":GAME,"name":NAME,"aliases":ALIASES,"controls":"WASD 或方向键 / 空格暂停 / F2 接管 / F3 初始策略","modes":true,"adaptive":false,"tactical":false}],"help":"自动驾驶，按键临时接管。R 重开。"})
}
fn notice(b: &Board) -> String {
    let s = &b.state;
    format!(
        "极速新星 · 赛程 {} · 玩家 {} 帧 · {} 秒 · 策略 {:?} · 撞墙 {} · 耐久 {} · 加速带 {} · {} · 制动 {}",
        s["count"],
        s["human"],
        s["elapsed"],
        b.weights,
        s["hits"],
        s["total"],
        s["boosts"],
        if s["reactor"] == true {
            "反应堆回廊"
        } else {
            "云端港湾"
        },
        s["brakes"]
    )
}
fn replay(a: &Value, p: &Program, base: &Program) -> Result<Value> {
    let course = p.weights[0] > 4;
    let mut b = Board::game("replay", a, p, base)?;
    let full = std::env::args().nth(2).as_deref() == Some("--endurance");
    b.wait_for(if full { 200 } else { 50 }, |v| {
        v["complete"] == true
            || (!full
                && v["elapsed"].as_f64().unwrap_or_default() >= if course { 24. } else { 12. })
    })?;
    let s = &b.state;
    ensure!(
        s["schema"] == "pet.world/v1"
            && s["auto"].as_u64().unwrap_or(0) > 600
            && s["total"] == 100
            && s["hits"] == 0
            && (!course
                || (s["reactor"] == true
                    && s["brakes"].as_u64().unwrap_or(0) > 0
                    && s["count"].as_u64().unwrap_or(0) > 12000))
            && s["count"].as_u64().unwrap_or(0) > 6000,
        "试驾未通过 {s}"
    );
    Ok(
        json!({"completed":true,"moves":s["count"],"frames":s["frames"],"validation":{"seconds":s["elapsed"],"total":s["total"],"hits":s["hits"],"boosts":s["boosts"],"finished":s["complete"],"reactor":s["reactor"],"brakes":s["brakes"]}}),
    )
}
