use crate::protocol::*;
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{io::Write, sync::mpsc, time::Duration};
#[allow(dead_code)]
pub fn serve(
    game: bool,
    handle: impl FnMut(&Value) -> Result<Value>,
    pump: impl FnMut(),
) -> Result<()> {
    serve_manifest(manifest(game), game, handle, pump)
}
pub fn serve_manifest(
    m: Value,
    game: bool,
    mut handle: impl FnMut(&Value) -> Result<Value>,
    mut pump: impl FnMut(),
) -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--describe") => return Ok(writeln!(std::io::stdout(), "{m}")?),
        Some("--version") => {
            return Ok(writeln!(
                std::io::stdout(),
                "{}",
                m["version"].as_str().unwrap_or("unknown")
            )?);
        }
        Some("--standalone") => {
            ensure!(std::env::args().nth(2).as_deref() == Some("--input"));
            let path = std::env::args()
                .nth(3)
                .ok_or_else(|| anyhow::anyhow!("missing input"))?;
            ensure!(std::fs::metadata(&path)?.len() <= LIMIT);
            let data: Value = serde_json::from_slice(&std::fs::read(path)?)?;
            let results = data
                .as_array()
                .map_or_else(|| vec![&data], |a| a.iter().collect())
                .into_iter()
                .map(&mut handle)
                .collect::<Result<Vec<_>>>()?;
            return Ok(writeln!(std::io::stdout(), "{}", json!(results))?);
        }
        Some("--stdio") => {}
        _ => anyhow::bail!("use --describe, --version, --standalone --input or --stdio"),
    }
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        while let Ok(v) = read(&mut input) {
            if tx.send(v).is_err() {
                break;
            }
        }
    });
    let mut ready = false;
    loop {
        pump();
        let v = match rx.recv_timeout(Duration::from_millis(if game { 6 } else { 200 })) {
            Ok(x) => x,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        let p = &v["params"];
        let method = &v["method"];
        let mut out = json!({"jsonrpc":"2.0","id":v["id"]});
        let result = if method == "initialize" && !ready {
            if p["protocol"] == 1
                && p["instance"].as_str().is_some_and(|s| !s.is_empty())
                && p["grants"] == m["permissions"]
                && matches!(p["mode"].as_str(), Some("live" | "replay"))
            {
                ready = true;
                Ok(identity(&m))
            } else {
                Err((-32001, "授权或版本不匹配".into()))
            }
        } else if !ready {
            Err((-32001, "未初始化".into()))
        } else if method == "shutdown" {
            Ok(json!({}))
        } else if method == &m["provides"][0]["method"] {
            handle(p).map_err(|e| (-32602, e.to_string().chars().take(320).collect::<String>()))
        } else {
            Err((-32601, "不支持的方法".into()))
        };
        match result {
            Ok(x) => out["result"] = x,
            Err((code, msg)) => out["error"] = json!({"code":code,"message":msg}),
        }
        let mut w = std::io::stdout().lock();
        w.write_all(&line(&out)?)?;
        w.flush()?;
        if method == "shutdown" || !ready {
            break;
        }
    }
    Ok(())
}
