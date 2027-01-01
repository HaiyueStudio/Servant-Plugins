//! Protocol 1. Exactly one request and one reply per line.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::io::{BufRead, Read};
pub const LIMIT: u64 = 256 * 1024;
pub fn read(r: &mut impl BufRead) -> Result<Value> {
    let mut bytes = Vec::new();
    r.take(LIMIT + 1).read_until(b'\n', &mut bytes)?;
    ensure!(
        bytes.last() == Some(&b'\n') && bytes.len() as u64 <= LIMIT,
        "服务帧过长或不完整"
    );
    let v: Value = serde_json::from_slice(&bytes)?;
    ensure!(v["jsonrpc"] == "2.0" && v["id"].is_string(), "无效 RPC 帧");
    Ok(v)
}
pub fn line(v: &Value) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(v)?;
    bytes.push(b'\n');
    ensure!(bytes.len() as u64 <= LIMIT, "服务消息过长");
    Ok(bytes)
}
pub fn manifest(game: bool) -> Value {
    let (id, bin, name, method, permissions) = if game {
        (
            "haiyue.partner",
            "game-partner.exe",
            "game.session",
            "game.request",
            json!([
                "game.window",
                "presentation.suggest",
                "game.profile",
                "game.training"
            ]),
        )
    } else {
        (
            "haiyue.resume",
            "work-resume.exe",
            "work.resume",
            "work.evaluate",
            json!(["work.replay"]),
        )
    };
    let mut provides = vec![json!({"name":name,"major":1,"method":method})];
    if game {
        provides.push(json!({"name":"game.profile","major":1,"method":"game.request"}));
    }
    json!({"manifest_version":1,"id":id,"version":"1.0.0","target":"x86_64-pc-windows-msvc","entry":bin,"args":["--stdio"],"protocol":{"min":1,"max":1},"provides":provides,"requires":[],"permissions":permissions,"activation":"on_demand","state_schema":1})
}
pub fn identity(m: &Value) -> Value {
    let services = m["provides"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| format!("{}/v{}", v["name"].as_str().unwrap(), v["major"]))
        .collect::<Vec<_>>();
    json!({"id":m["id"],"version":m["version"],"protocol":1,"services":services})
}
#[allow(dead_code)]
pub fn compiler_manifest() -> Value {
    json!({"id":"haiyue.gamebuilder","version":"1.0.0","protocol":{"min":1,"max":1},
        "provides":[{"name":"game.build","major":1,"method":"game.compile"}],"permissions":[]})
}
