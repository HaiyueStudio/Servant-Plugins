//! Zero-permission work.feed/v1 relay. Only receives sanitized, validated pages.
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, Read, Write},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = env::current_exe()?.with_file_name("plugin.json");
    let m: Value = serde_json::from_slice(&fs::read(manifest)?)?;
    if env::args().nth(1).as_deref() == Some("--describe") {
        println!("{m}");
        return Ok(());
    }
    if env::args().nth(1).as_deref() != Some("--stdio") {
        return Err("expected --stdio".into());
    }
    let mut input = std::io::stdin().lock();
    let mut ready = false;
    loop {
        let mut bytes = Vec::new();
        input.by_ref().take(262145).read_until(b'\n', &mut bytes)?;
        if bytes.last() != Some(&b'\n') || bytes.len() > 262144 {
            break;
        }
        let req: Value = serde_json::from_slice(&bytes)?;
        if req["jsonrpc"] != "2.0" || !req["id"].is_string() {
            break;
        }
        let p = &req["params"];
        let mut reply = json!({"jsonrpc":"2.0","id":req["id"]});
        match req["method"].as_str() {
            Some("initialize")
                if !ready
                    && p["protocol"] == 1
                    && p["grants"] == json!([])
                    && m["collector_input"] == true =>
            {
                ready = true;
                reply["result"] = json!({"id":m["id"],"version":m["version"],"protocol":1,"services":["work.feed/v1"]});
            }
            Some("feed.poll")
                if ready
                    && p["batch"].is_object()
                    && p["batch"]["baseline"] == p["cursor"].is_null() =>
            {
                reply["result"] = p["batch"].clone();
            }
            Some("shutdown") => reply["result"] = json!({}),
            _ => reply["error"] = json!({"code":-32602,"message":"invalid request"}),
        }
        let mut output = serde_json::to_vec(&reply)?;
        output.push(b'\n');
        if output.len() > 262144 {
            break;
        }
        std::io::stdout().write_all(&output)?;
        std::io::stdout().flush()?;
        if req["method"] == "shutdown" {
            break;
        }
    }
    Ok(())
}
