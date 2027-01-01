//! Offline source compiler and runtime. Only release-verified bindings reach the WebView.
#![allow(dead_code)]

mod package_files;
mod policy_lab;
mod protocol;
mod service;
include!("compiled_runtime.rs");
const GAME: &str = "jigsaw-puzzle";
const PROFILE: &str = "HaiyuePuzzle/WebView";
const SEED_VAR: &str = "PET_JIGSAW_QA_SEED";
const COMPILER: &[u8] = include_bytes!("../tools/source-compiler.js");
const BUNDLE: &[u8] = include_bytes!("../assets/source/bundle.js");
const BRIDGE: &str = include_str!("../tools/group-bridge.js");
const EXPECTED: &str = include_str!("../assets/source/expected.json");
const KIT: &str = include_str!("../assets/source/kit.json");
fn title() -> *const u16 {
    w!(
        "星拼图 · 海月陪玩     H 帮放    N 连续协作    J 提示落子    F2 接管    F3 初始策略    空格 暂停"
    )
}
fn resource(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(include!("../assets/source/resources.rs"))
}
fn catalog() -> Value {
    json!({"games":[{"id":"jigsaw-puzzle","name":"星拼图","aliases":["星空拼图","jigsaw"],"controls":"拖动 / H 帮放 / J 提示落子 / N 连续 / F2 接管","modes":true,"adaptive":false,"tactical":false}],"help":"拖动拼块，搭档接力。H 协助，N 连续协作，F2 接管。"})
}
fn notice(b: &Board) -> String {
    format!(
        "海月 · 已吸附 {}/{} · 自动 {} · 玩家 {} · 上次 {} · 策略 {:?}",
        b.state["count"],
        b.state["total"],
        b.state["auto"],
        b.state["human"],
        if b.state["last"].is_null() {
            "尚未落子".into()
        } else {
            format!(
                "#{} 旋转 {} 次",
                b.state["last"]["id"], b.state["last"]["turn"]
            )
        },
        b.weights
    )
}
fn replay(a: &Value, p: &Program, base: &Program) -> Result<Value> {
    let mut b = Board::game("replay", a, p, base)?;
    b.wait(|v| v["complete"] == true)?;
    ensure!(
        b.state["groups"] == 1
            && b.state["count"] == b.state["total"]
            && b.state["rotation"] == true,
        "游戏未完成"
    );
    Ok(json!({"completed":true,"moves":b.state["moves"],"auto":b.state["auto"]}))
}
