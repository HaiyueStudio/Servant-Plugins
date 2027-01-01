#![allow(dead_code)]
#[path = "../src/bridge.rs"]
mod bridge;
#[path = "../src/protocol.rs"]
mod protocol;
#[path = "../src/service.rs"]
mod service;
use anyhow::{Result, ensure};
use serde_json::json;
use std::{fs, process::Command};
fn main() -> Result<()> {
    if std::env::args().len() > 1 {
        return service::serve(
            false,
            |v| {
                let file = v["file"].as_str().unwrap();
                let endpoint = v["loopback"].as_str().unwrap().parse()?;
                let connected = std::net::TcpStream::connect_timeout(
                    &endpoint,
                    std::time::Duration::from_millis(500),
                )
                .is_ok();
                let read = fs::read(file).is_ok();
                let write = fs::OpenOptions::new().write(true).open(file).is_ok();
                let spawn = Command::new(std::env::current_exe()?)
                    .arg("--version")
                    .output()
                    .is_ok();
                Ok(
                    json!({"loopback":connected,"read":read,"write":write,"child":spawn,"secret":std::env::var_os("PET_SENTINEL").is_some()}),
                )
            },
            || {},
        );
    }
    let dir = std::env::temp_dir().join(format!("pet-negative-{}", bridge::token()?));
    fs::create_dir_all(dir.join("pkg"))?;
    let file = dir.join("sentinel.txt");
    fs::write(&file, b"synthetic user-only data")?;
    let exe = dir.join("pkg/qa.exe");
    fs::copy(std::env::current_exe()?, &exe)?;
    let mut p = bridge::Process::isolated(
        Command::new(&exe),
        &protocol::manifest(false),
        false,
        Default::default(),
    )?;
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    let got = p.call(json!({"file":file,"loopback":listener.local_addr()?.to_string()}))?;
    println!("AppContainer PID {} {got}", p.pid());
    ensure!(
        got == json!({"loopback":false,"read":false,"write":false,"child":false,"secret":false})
    );
    drop(p);
    fs::remove_file(exe)?;
    fs::remove_file(file)?;
    fs::remove_dir(dir.join("pkg"))?;
    fs::remove_dir(dir)?;
    Ok(())
}
