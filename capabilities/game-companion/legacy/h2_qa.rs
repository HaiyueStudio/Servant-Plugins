use anyhow::{Result, ensure};
pub fn guard() -> Result<()> {
    let h = crate::pipe::home()?;
    ensure!(
        h.starts_with(std::env::temp_dir())
            && std::fs::read(h.join("h2.fixture"))? == b"h2-offline-only",
        "isolated test home required"
    );
    Ok(())
}

use crate::{
    capability::{self, Change, Op, State},
    cast,
    game_session::Tools,
    memory::Memory,
};
use anyhow::Context;
fn catalog() -> Result<cast::Catalog> {
    let home = crate::pipe::home()?;
    cast::Catalog::new(
        rusqlite::Connection::open(home.join("avatars.sqlite3"))?,
        std::env::current_exe()?.parent().unwrap().join("avatars"),
        "whale",
    )
}
fn denied() -> Result<()> {
    let mut t = Tools::default();
    t.state = State::load()?;
    let m = Memory::local("whale")?;
    ensure!(
        t.list().is_empty()
            && t.menu(Some(&m), 302).is_err()
            && t.start_cli(Some(&m)).is_err()
            && t.route("陪我玩Pong", &m, |_| true).is_err()
            && capability::connect(true, Default::default()).is_err()
    );
    println!("PASS disabled/absent menu, CLI, chat and direct session denied");
    Ok(())
}
fn manage(game: bool, op: Op) -> Result<()> {
    let state = Change { game, op }.run()?;
    println!(
        "{op:?} {} games={}",
        state.message,
        state.catalog.games.len()
    );
    if game && matches!(op, Op::Install | Op::Enable) {
        ensure!(state.catalog.games.len() == 16)
    }
    Ok(())
}
pub fn run() -> Result<()> {
    guard()?;
    let action = std::env::args().nth(2).context("phase")?;
    match action.as_str() {
        "work-on" => manage(false, Op::Install)?,
        "work-off" => manage(false, Op::Uninstall)?,
        "faults" => faults()?,
        "controls" => controls()?,
        "install" => {
            denied()?;
            manage(false, Op::Install)?;
            manage(false, Op::Demo)?;
            manage(false, Op::Disable)?;
            ensure!(
                Change {
                    game: false,
                    op: Op::Demo
                }
                .run()
                .is_err()
            );
            manage(false, Op::Uninstall)?;
            manage(true, Op::Install)?;
            let mut c = catalog()?;
            c.change(cast::Op::Preview("haiyue.swordsman".into()))?;
            let s = c.change(cast::Op::Adopt)?;
            ensure!(s.menu.profiles.len() == 3);
            println!("PASS adopted third actor {}", s.pack.character.id);
        }
        "switch" => {
            let mut c = catalog()?;
            let a = c.change(cast::Op::Open)?;
            let idx = std::env::args().nth(3).context("index")?.parse::<usize>()?;
            let id = a.menu.profiles[idx].0.clone();
            let next = c.change(cast::Op::Switch(id.clone()))?;
            ensure!(next.pack.character.id == id);
            let m = Memory::local(&id)?;
            let mode = std::env::args().nth(4).unwrap_or_default();
            if mode == "learn" {
                ensure!(m.play_summary()?.is_none());
                m.play_command("开启陪玩学习")?;
            }
            if mode == "forget" {
                m.play_command("忘记陪玩习惯")?;
            }
            println!(
                "PASS switch {idx} {id} {} learning={} habits={:?}",
                next.menu.skin,
                m.learns_play()?,
                m.play_summary()?
            );
        }
        "check" => {
            let mut c = catalog()?;
            let a = c.change(cast::Op::Open)?;
            let mask = std::env::args().nth(3).context("mask")?;
            for (i, (id, _)) in a.menu.profiles.iter().enumerate() {
                let db = Memory::local(id)?;
                let habits = db.play_summary()?;
                let count: i64 =
                    db.db
                        .query_row("select count(*) from play_bias where scope=?", [id], |r| {
                            r.get(0)
                        })?;
                println!("actor {i} {id} rows={count} {habits:?}");
                ensure!(
                    count.to_string() == mask[i..=i] && habits.is_some() == (count != 0),
                    "unexpected scope"
                );
                ensure!(
                    Memory::local(&format!("{id}/other"))?
                        .play_summary()?
                        .is_none()
                );
            }
            println!("PASS actor/project/game isolation {mask}");
        }
        "disable" => {
            manage(true, Op::Disable)?;
            denied()?
        }
        "remove" => {
            manage(true, Op::Uninstall)?;
            denied()?
        }
        "enable" => manage(true, Op::Enable)?,
        "reinstall" => manage(true, Op::Install)?,
        "denied" => denied()?,
        _ => anyhow::bail!("phase"),
    };
    Ok(())
}

fn faults() -> Result<()> {
    use crate::{bridge::Process, protocol::manifest};
    use std::{
        process::Command,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };
    let task = std::thread::spawn(|| -> Result<()> {
        for kind in [
            "identity", "wrong-id", "partial", "bad-json", "overlong", "exit", "timeout", "cancel",
        ] {
            let cancel = Arc::new(AtomicBool::new(false));
            let mut cmd = Command::new(std::env::current_exe()?);
            cmd.arg("--h2-fault").arg(kind);
            let res = Process::connect(cmd, &manifest(false), false, cancel.clone());
            if kind == "identity" {
                ensure!(res.is_err());
                println!("PASS refused wrong identity");
                continue;
            }
            let mut p = res?;
            if kind == "cancel" {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(80));
                    cancel.store(true, Ordering::Release)
                });
            }
            let now = Instant::now();
            let err = p.call(serde_json::json!({})).unwrap_err().to_string();
            drop(p);
            ensure!(now.elapsed() < Duration::from_secs(4));
            if kind == "timeout" {
                ensure!(err.contains("超时"))
            } else if kind == "cancel" {
                ensure!(err.contains("撤销"))
            }
            println!(
                "PASS {kind} rejected and reclaimed in {}ms",
                now.elapsed().as_millis()
            );
        }
        Ok(())
    });
    let mut steps = 0;
    while !task.is_finished() {
        std::thread::sleep(std::time::Duration::from_millis(16));
        steps += 1
    }
    task.join().unwrap()?;
    ensure!(steps > 110);
    println!("PASS {steps} nonblocking host heartbeat samples");
    Ok(())
}
pub fn fake() -> Result<()> {
    use crate::protocol::{identity, line, manifest, read};
    use serde_json::json;
    use std::io::Write;
    guard()?;
    let mut reader = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let req = read(&mut reader)?;
    let arg = std::env::args().nth(2).unwrap_or_default();
    let wrong = arg == "identity";
    output.write_all(&line(
        &json!({"jsonrpc":"2.0","id":req["id"],"result":identity(&manifest(wrong))}),
    )?)?;
    output.flush()?;
    if wrong {
        return Ok(());
    }
    let _ = read(&mut reader)?;
    match arg.as_str() {
        "wrong-id" => output.write_all(&line(&json!({"jsonrpc":"2.0","id":"old","result":{}}))?)?,
        "bad-json" => output.write_all(b"bad\n")?,
        "partial" => output.write_all(b"{\"jsonrpc\":")?,
        "overlong" => output.write_all(&vec![b'z'; 262145])?,
        "timeout" | "cancel" => std::thread::sleep(std::time::Duration::from_secs(8)),
        _ => {}
    };
    output.flush()?;
    Ok(())
}

fn controls() -> Result<()> {
    use serde_json::json;
    use std::time::{Duration, Instant};
    let mut p = capability::connect(true, Default::default())?;
    let games = p.call(json!({"op":"catalog"}))?;
    let g = games["games"]
        .as_array()
        .context("games")?
        .iter()
        .find(|v| v["name"] == "Pong")
        .context("Pong")?;
    let session = crate::bridge::token()?;
    let start =
        json!({"op":"start","session":session,"game":g["id"],"spec":"guard","command_id":1});
    let first = p.call(start.clone())?;
    ensure!(first["open"] == true && p.call(start)? == first);
    let mut seq = 1;
    let mut wait = |p: &mut crate::bridge::Process, phase: &str, op: &str| -> Result<()> {
        let mut prev = String::new();
        let mut resumed = false;
        if op != "start" {
            seq += 1;
            let cmd = json!({"op":op,"session":session,"command_id":seq});
            let r = p.call(cmd.clone())?;
            ensure!(r == p.call(cmd)?);
        }

        let at = Instant::now();
        loop {
            let reply = p.call(json!({"op":"poll","session":session,"ack":0}))?;
            ensure!(reply["open"] == true && reply["stats"].is_null() && reply["lease"].is_null());
            if reply["phase"] != prev {
                prev = reply["phase"].as_str().unwrap_or_default().into();
                println!("control {op} phase={prev}");
            }
            if op == "start" && prev == "paused" && !resumed {
                resumed = true;
                seq += 1;
                p.call(json!({"op":"resume","session":session,"command_id":seq}))?;
            }
            if reply["phase"] == phase {
                return Ok(());
            }
            ensure!(
                at.elapsed() < Duration::from_secs(10),
                "after {op} expected {phase}, got {prev}"
            );
            std::thread::sleep(Duration::from_millis(45));
        }
    };
    wait(&mut p, "playing", "start")?;
    wait(&mut p, "paused", "pause")?;
    wait(&mut p, "playing", "resume")?;
    wait(&mut p, "manual", "takeover")?;
    wait(&mut p, "playing", "resume")?;
    ensure!(
        p.call(json!({"op":"stop","session":session,"command_id":seq}))
            .is_err()
    );
    ensure!(p.call(json!({"op":"poll","session":"old"})).is_err());
    ensure!(p.call(json!({"op":"stop","session":session,"command_id":seq+1}))?["open"] == false);
    println!(
        "PASS game.request duplicate, conflict, stale session, pause, resume, takeover, stop, no lease"
    );
    Ok(())
}
