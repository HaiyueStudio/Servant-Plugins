use super::*;
use std::{
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
#[path = "h16_qa.rs"]
mod h16;
#[path = "h17_qa.rs"]
mod h17;
#[path = "h18_qa.rs"]
mod h18;
#[path = "migration_qa.rs"]
mod migration;
const CLASSIC: &str = "dist/game-providers/orbital.relay-1.0.0";
const PLUS: &str = "dist/game-providers/orbital.relay-1.1.0";
fn install(s: &mut Store, dir: &str) -> Result<Route> {
    let p = Package::inspect(Path::new(dir))?;
    let approval = p.hash.clone();
    s.install(p, &approval)
}
fn child(exe: &Path, home: &Path, args: &[&str], ok: bool) -> Result<()> {
    let result = Command::new(exe)
        .current_dir(exe.parent().unwrap())
        .args(args)
        .env("LOCALAPPDATA", home)
        .output()?;
    println!(
        "mini {args:?} {} {}",
        String::from_utf8_lossy(&result.stdout).trim(),
        String::from_utf8_lossy(&result.stderr).trim()
    );
    ensure!(
        result.status.success() == ok,
        "unexpected mini exit {:?}",
        result.status
    );
    Ok(())
}
fn hash(p: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(p)?)))
}
fn play(
    s: &Store,
    r: &Route,
    actor: &str,
    pick: u8,
    preferred: Option<u8>,
    expected: u8,
) -> Result<()> {
    let mut client = Session::from_store(
        Store::at(s.base.clone())?,
        r.clone(),
        actor.into(),
        Arc::default(),
    )?;
    let game = &r.catalog.games[0].id;
    let session = token()?;
    let pid = client.pid();
    let mut command = 0;
    let mut send = |op: &str| -> Result<Snapshot> {
        command += 1;
        client.request(json!({"session":session,"command_id":command,"op":op,"game":game,"preferred":preferred}))
    };
    let first = send("start")?;
    let handle = first.target.context("no game window")?.0 as HWND;
    let key = |i: u8| -> Result<()> {
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(handle, &mut owner);
            ensure!(
                owner == pid && IsWindowVisible(handle) != 0,
                "not our active game"
            );
            ensure!(PostMessageW(handle, WM_KEYDOWN, 49 + usize::from(i), 0) != 0);
        }
        thread::sleep(Duration::from_millis(65));
        Ok(())
    };
    ensure!(first.playing);
    key(pick)?;
    let selected = send("scene")?;
    let lane = (selected.target.unwrap().1.x * 5.) as u8;
    println!(
        "{} game window selected lane={} expected={} actor-specific",
        r.version,
        lane + 1,
        expected + 1
    );
    ensure!(lane == expected);
    if preferred.is_some() {
        ensure!(send("correction")?.notice.unwrap().contains("已记录"));
    }
    ensure!(send("pause")?.phase == "paused" && send("resume")?.phase == "playing");
    ensure!(send("takeover")?.phase == "manual");
    key(0)?;
    key(4)?;
    ensure!((send("poll")?.target.unwrap().1.x * 5.) as u8 == 4);
    ensure!(send("lock")?.phase == "locked");
    key(2)?;
    ensure!(send("poll")?.phase == "locked" && send("lock")?.phase == "playing");
    for i in 0..7 {
        key((i * 3) % 5)?;
    }
    ensure!(send("poll")?.ended);
    ensure!(!send("stop")?.open);
    println!("PASS 10 native turns, auto / manual / locked, pause, resume, terminal, shutdown");
    Ok(())
}
#[test]
#[ignore = "requires isolated local profile fixture and real game providers"]
fn desktop_routes() -> Result<()> {
    let root = crate::pipe::home()?;
    ensure!(
        root.starts_with(std::env::temp_dir()) && fs::read(root.join("h4.fixture"))? == b"depot-qa"
    );
    let mut s = Store::open()?;
    ensure!(s.list()?.is_empty());
    let db = crate::memory::Memory::open(&root.join("memory.db"), "whale")?;
    for (package, chat) in [(CLASSIC, true), (PLUS, false)] {
        let r = install(&mut s, package)?;
        let mut tools = crate::game_session::Tools::default();
        tools.state = crate::capability::State::load()?;
        ensure!(tools.list().len() == 1 && tools.state.provider.as_ref().unwrap().hash == r.hash);
        if chat {
            let output = tools
                .route("陪我玩星桥接力", &db, |_| false)?
                .context("聊天路由未匹配")?;
            ensure!(output.1);
        } else {
            tools.menu(Some(&db), 300)?;
        }
        let mut playing = 0;
        let start = Instant::now();
        while tools.has_game() {
            tools.tick(Some(&db))?;
            if tools.display(false).playing {
                playing += 1;
                if playing == 10 {
                    tools.stop();
                }
            }
            ensure!(start.elapsed() < Duration::from_secs(15), "未到达活动状态");
            thread::sleep(Duration::from_millis(30));
        }
        ensure!(playing >= 10);
        println!(
            "PASS desktop {} {} playing={} stopped",
            r.version,
            if chat { "chat" } else { "menu" },
            playing
        );
    }
    s.select(Some("orbital.relay"), true)?;
    ensure!(crate::capability::State::load()?.provider.unwrap().version == "1.0.0");
    s.remove("orbital.relay")?;
    let mut t = crate::game_session::Tools::default();
    t.state = crate::capability::State::load()?;
    ensure!(t.list().is_empty() && t.route("陪我玩星桥接力", &db, |_| false).is_err());
    println!("PASS desktop provider rollback and uninstall closed dispatch");
    Ok(())
}

fn puzzle(
    s: &Store,
    r: &Route,
    actor: &str,
    expect: &str,
    train: bool,
    complete: bool,
) -> Result<(u32, u32)> {
    let mut client = Session::from_store(
        Store::at(s.base.clone())?,
        r.clone(),
        actor.into(),
        Arc::default(),
    )?;
    let pid = client.pid();
    let session = token()?;
    let mut id = 0;
    let mut send = |op: &str| -> Result<Snapshot> {
        id += 1;
        client.request(
            json!({"op":op,"session":session,"game":"triangle-calendar-puzzle","command_id":id}),
        )
    };
    let first = send("start")?;
    let handle = first.target.context("no puzzle")?.0 as HWND;
    let key = |k: u8| -> Result<()> {
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(handle, &mut owner);
            ensure!(owner == pid && IsWindowVisible(handle) != 0);
            ensure!(PostMessageW(handle, WM_KEYDOWN, k as usize, 0) != 0);
        }
        thread::sleep(Duration::from_millis(180));
        Ok(())
    };
    let start = Instant::now();
    loop {
        let v = send("scene")?;
        if v.phase == "playing" {
            println!("WebGPU ready pid={pid} {} {:?}", r.version, v.notice);
            ensure!(v.notice.unwrap().contains(expect));
            break;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(20),
            "WebGPU startup timeout {}",
            v.phase
        );
        thread::sleep(Duration::from_millis(80));
    }
    ensure!(send("pause")?.phase == "paused" && send("resume")?.phase == "playing");
    ensure!(
        send("takeover")?.phase == "manual"
            && send("lock")?.phase == "locked"
            && send("lock")?.phase == "playing"
    );
    key(b'D')?;
    key(b'H')?;
    let mut v = send("scene")?;
    for _ in 0..40 {
        if v.notice.as_deref().unwrap_or("").contains(" 1/11") {
            break;
        }
        thread::sleep(Duration::from_millis(100));
        v = send("scene")?;
    }
    println!("assistance {:?} {:?}", v.notice, v.target);
    ensure!(v.notice.context("scene")?.contains(" 1/11"));
    let target = v.target.unwrap().1;
    if train {
        let saved = send("learn")?;
        ensure!(saved.notice.unwrap().contains("已记录"));
    }
    if complete {
        key(b'J')?;
        thread::sleep(Duration::from_millis(1050));
        let v = send("scene")?;
        println!("player hint + pet response {:?}", v.notice);
        ensure!(v.notice.context("player handoff")?.contains(" 3/11"));
        key(b'N')?;
        loop {
            let v = send("scene")?;
            if v.ended {
                println!("PASS real board {:?}", v.notice);
                ensure!(v.notice.unwrap().contains(" 11/11"));
                break;
            }
            ensure!(
                start.elapsed() < Duration::from_secs(35),
                "board timed out {:?}",
                v.notice
            );
            thread::sleep(Duration::from_millis(120));
        }
    }
    ensure!(!send("stop")?.open);
    Ok((target.x.to_bits(), target.y.to_bits()))
}
#[test]
#[ignore = "Windows WebView2 and staged game kit"]
fn candidate_journey() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("pet-kit-{}", token()?));
    let root = dir.join("HaiyuePetMini/game-depot");
    let mut s = Store::at(root.clone())?;
    let kits = Path::new("dist/game-kits");
    let id = "local.calendar";
    let actor = "whale";
    let bad = s.submit(kits, id, actor)?;
    ensure!(s.selected()?.is_none() && s.approve_ticket(&bad, "maple").is_err());
    let folder = fs::read_dir(&root)?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("draft-")
        })
        .context("missing draft")?;
    let f = folder.join("plugin.json");
    let mut v: Value = serde_json::from_slice(&fs::read(&f)?)?;
    v["permissions"] = json!(["game.window", "presentation.suggest", "memory"]);
    fs::write(f, json!(v).to_string())?;
    ensure!(s.approve_ticket(&bad, actor).is_err() && s.selected()?.is_none());
    s.discard(id, actor)?;
    let first = s.submit(kits, id, actor)?;
    println!("pending only {}", first.summary());
    drop(s);
    let mut s = Store::at(root.clone())?;
    ensure!(s.approve_ticket(&bad, actor).is_err());
    let r = s.approve_ticket(&first, actor)?;
    ensure!(s.approve_ticket(&first, actor).is_err());
    ensure!(s.submit(kits, id, actor).is_err());
    let mini = std::env::var_os("PET_MINI_CHECK")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dist/HaiyuePetMini.exe"))
        .canonicalize()?;
    child(&mini, &dir, &["--play-check", "calendar"], true)?;
    let before = puzzle(&s, &r, actor, "[1, 0]", true, true)?;
    let next = s.submit(kits, id, actor)?;
    println!("improvement {}", next.summary());
    ensure!(s.selected()?.unwrap().hash == r.hash);
    let up = s.approve_ticket(&next, actor)?;
    let after = puzzle(&s, &up, actor, "[1, 1]", true, true)?;
    ensure!(before != after);
    println!("first choice changed={}", before != after);
    ensure!(s.submit(kits, id, actor).is_err());
    ensure!(puzzle(&s, &up, "maple", "[1, 0]", false, false)? == before);
    s.revert(actor, true)?;
    ensure!(candidates::settings(&s.db, &up.hash, actor)?.is_null());
    ensure!(s.submit(kits, id, actor).is_err());
    println!("PASS clear this role across versions");
    s.select(Some(id), true)?;
    ensure!(s.selected()?.unwrap().hash == r.hash);
    ensure!(puzzle(&s, &s.selected()?.unwrap(), actor, "[1, 0]", false, false)? == before);
    s.remove(id)?;
    child(&mini, &dir, &["--play-check", "calendar"], false)?;
    ensure!(s.selected()?.is_none() && s.pending(id, actor)?.is_none());
    println!(
        "PASS tamper, approval, install, training, no-gain rejection, actor isolation, rollback, uninstall"
    );
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
#[ignore = "uses a clean local desktop profile and a staged kit beside the test host"]
fn desktop_candidate_chat() -> Result<()> {
    let root = crate::pipe::home()?;
    if std::env::var_os("PET_CANDIDATE_CHAT_FIXTURE").is_none() {
        let fixture = std::env::temp_dir().join(format!("pet-chat-{}", token()?));
        let kit = fixture.join("game-kits/local.calendar");
        fs::create_dir_all(&kit)?;
        fs::write(fixture.join("chat.fixture"), b"pet-h6")?;
        for f in ["kit.json", "game-runtime.exe"] {
            fs::copy(
                Path::new("dist/game-kits/local.calendar").join(f),
                kit.join(f),
            )?;
        }
        let host = fixture.join("desktop-test.exe");
        fs::copy(std::env::current_exe()?, &host)?;
        let result = Command::new(host)
            .env("LOCALAPPDATA", &fixture)
            .env("PET_CANDIDATE_CHAT_FIXTURE", "1")
            .args(["--ignored", "--nocapture", "desktop_candidate_chat"])
            .status()?;
        ensure!(result.success() && fixture.parent() == Some(std::env::temp_dir().as_path()));
        fs::remove_dir_all(fixture)?;
        return Ok(());
    }
    ensure!(
        root.starts_with(std::env::temp_dir())
            && fs::read(root.parent().unwrap().join("chat.fixture"))? == b"pet-h6"
    );
    fs::create_dir_all(&root)?;
    let db = crate::memory::Memory::open(&root.join("memory.db"), "whale")?;
    let mut s = Store::open()?;
    ensure!(s.list()?.is_empty());
    let mut tools = crate::game_session::Tools::default();
    let (msg, play) = tools
        .route("自主开发陪玩插件 三角日历拼图", &db, |_| {
            false
        })?
        .context("chat")?;
    ensure!(!play && msg.contains("离线试玩"));
    let start = Instant::now();
    let t = loop {
        if let Some(t) = s.pending("local.calendar", "whale")? {
            break t;
        }
        ensure!(start.elapsed() < Duration::from_secs(28), "no candidate");
        thread::sleep(Duration::from_millis(100));
    };
    ensure!(s.selected()?.is_none() && s.pending("local.calendar", "maple")?.is_none());
    println!("PASS chat → background rehearsal → pending, no auto-activation");
    drop(tools);
    let r = s.approve_ticket(&t, "whale")?;
    let mut tools = crate::game_session::Tools::default();
    tools.state = crate::capability::State::load()?;
    ensure!(
        tools
            .route("陪我玩三角日历拼图", &db, |_| false)?
            .context("chat start")?
            .1
    );
    let mut frames = 0;
    while tools.has_game() {
        tools.tick(Some(&db))?;
        if tools.display(false).playing {
            frames += 1;
            if frames == 20 {
                tools.stop();
            }
        }
        ensure!(start.elapsed() < Duration::from_secs(55));
        thread::sleep(Duration::from_millis(25));
    }
    ensure!(frames >= 20);
    s.remove(&r.id)?;
    ensure!(!root.join("game-depot").join(&r.hash).exists());
    println!(
        "PASS desktop chat → approved candidate → WebGPU playing frames={frames} → closed, immediate uninstall left no package"
    );
    Ok(())
}

#[test]
#[ignore = "one-minute real shooter endurance trial with an independent third profile"]
fn strike_endurance() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("pet-strike-{}", token()?));
    let mut s = Store::at(dir.join("HaiyuePetMini/game-depot"))?;
    let first = s.submit(Path::new("dist/game-kits"), "local.strike", "rin")?;
    let route = s.approve_ticket(&first, "rin")?;
    let result = world_session(&s, &route, "rin", "[1, 0, 0]", false, 60.)?;
    ensure!(!result.contains("规避 0 帧"), "no close encounter {result}");
    s.revert("rin", true)?;
    ensure!(s.learned_skills("rin")?.is_empty());
    s.remove("local.strike")?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}

fn world_session(
    s: &Store,
    r: &Route,
    actor: &str,
    expect: &str,
    train: bool,
    duration: f64,
) -> Result<String> {
    let grid = r.id == "local.maze";
    let ink = r.id == "local.ink";
    let race = r.id == "local.race";
    let fruit = r.id == "local.fruit";
    let arena = r.id == "local.arena";
    let cube = r.id == "local.cube";
    let paper = r.id == "local.paper";
    let game = if paper {
        "pinball"
    } else if cube {
        "rubiks-cube"
    } else if arena {
        "ak47-range"
    } else if fruit {
        "fruit-ninja"
    } else if race {
        "neon-circuit"
    } else if ink {
        "ink-pinball"
    } else if grid {
        "gravity-maze"
    } else {
        "sky-strike"
    };
    let mut client = Session::from_store(
        Store::at(s.base.clone())?,
        r.clone(),
        actor.into(),
        Arc::default(),
    )?;
    let legacy14 = client._package.code.starts_with("f77e463e3e3f8b9f")
        || client._package.code.starts_with("feaae705217a9a1a");
    let pid = client.pid();
    let session = token()?;
    let mut id = 0;
    let mut send = |op: &str| -> Result<Snapshot> {
        id += 1;
        client.request(json!({"op":op,"session":session,"game":game,"command_id":id}))
    };
    let first = send("start")?;
    let handle = first.target.context("no game window")?.0 as HWND;
    let key = |k: u8| -> Result<()> {
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(handle, &mut owner);
            ensure!(owner == pid && IsWindowVisible(handle) != 0);
            ensure!(PostMessageW(handle, WM_KEYDOWN, k as usize, 0) != 0);
        }
        thread::sleep(Duration::from_millis(180));
        Ok(())
    };
    let start = Instant::now();
    loop {
        let v = send("scene")?;
        if v.phase == "paused" {
            send("resume")?;
        }
        if v.phase == "playing" {
            println!("WebGPU ready pid={pid} {} {:?}", r.version, v.notice);
            let notice = v.notice.unwrap();
            ensure!(notice.contains(expect));
            break;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(20),
            "WebGPU startup timeout {}",
            v.phase
        );
        thread::sleep(Duration::from_millis(80));
    }
    ensure!(send("pause")?.phase == "paused" && send("resume")?.phase == "playing");
    // Taking over during solve deliberately ends the cube series after one puzzle.
    // Use discrete manual turns instead. Holding takeover also increments the human frame counter without turning.
    if !cube {
        ensure!(
            send("takeover")?.phase == "manual"
                && send("lock")?.phase == "locked"
                && send("lock")?.phase == "playing"
        );
    }

    if !race && !fruit && !arena && !cube && !paper {
        key(b'J')?;
    }
    let mut rally = false;
    let mut handoff = false;
    let mut last = Instant::now();
    let full = grid && !train && actor == "whale";
    let end = loop {
        let v = send("scene")?;
        let msg = v.notice.context("scene")?;
        ensure!(
            start.elapsed() < Duration::from_secs(if full { 180 } else { duration as u64 + 40 }),
            "timeout {msg}"
        );
        if v.phase == "paused" {
            send("resume")?;
            continue;
        }
        let value = |label: &str| {
            msg.split_once(label)
                .and_then(|(_, t)| t.split_whitespace().next()?.parse::<f64>().ok())
                .unwrap_or_default()
        };
        if last.elapsed() > Duration::from_secs(10) {
            println!("{actor} {msg}");
            last = Instant::now();
        }
        let seconds = msg
            .split_once(" 帧 · ")
            .and_then(|(_, t)| t.split_whitespace().next()?.parse::<f64>().ok())
            .unwrap_or_default();
        if cube && value("玩家 ") == 0. && (0.4..9.).contains(&seconds) {
            key(b'J')?;
            thread::sleep(Duration::from_millis(350));
            handoff = true;
            continue;
        }
        if (race || fruit || arena || cube || paper) && !handoff && seconds >= 0.4 {
            key(b'J')?;
            if arena {
                key(b'N')?;
            }
            handoff = true;
            continue;
        }
        ensure!(
            value("玩家 ") > 0. || seconds < 2.,
            "player handoff failed {msg}"
        );
        if grid {
            ensure!(value("跌落 ") == 0., "fell {msg}");
            if v.ended || (!full && value("路径 ") >= 6.) {
                ensure!(value("制动 ") > 0.);
                break msg;
            }
        } else {
            if paper {
                ensure!(!v.ended && value("剩球 ") > 0., "{msg}");
                if seconds >= duration && value("挥板 ") >= 1. {
                    ensure!(
                        value("发球 ") >= 1. && value("得分 ") > 0. && value("自动 ") >= 240.,
                        "{msg}"
                    );
                    break msg;
                }
                thread::sleep(Duration::from_millis(70));
                continue;
            }
            if cube {
                if msg.contains("完成 true") {
                    ensure!(
                        value("还原 ") >= 1.
                            && value("校验 ")
                                == (if legacy14 { 14. } else { 37. })
                                    + 2. * value("玩家 ")
                                    + value("转动 ")
                            && value("自动 ") >= 60.,
                        "{msg}"
                    );
                    break msg;
                }
                thread::sleep(Duration::from_millis(50));
                continue;
            }
            if arena {
                ensure!(!v.ended && value("生命 ") > 0., "{msg}");
                if seconds > 2. && value("指令 ") == 1. {
                    key(b'N')?;
                    continue;
                }
                if duration > 20. && !rally && seconds >= 16. {
                    key(b'H')?;
                    rally = true;
                    continue;
                }
                if seconds >= duration {
                    ensure!(
                        value("命中 ") + value("队友命中 ") >= 3.
                            && value("击败 ") + value("队友击败 ") >= 1.,
                        "{msg}"
                    );
                    ensure!(
                        legacy14
                            || value("指令 ") == 2.
                                && value("队友命中 ") > 0.
                                && value("队友移动 ") > 1.
                                && value("渲染 ") > 0.,
                        "{msg}"
                    );
                    ensure!(
                        value("协同 ") > 0. && value("移动 ") > 1. && value("集合 ") >= 1.,
                        "协同走位未完成 {msg}"
                    );
                    if duration > 20. {
                        ensure!(
                            value("移动 ") > 12. && value("集合 ") >= 2.,
                            "集合点未抵达 {msg}"
                        );
                    }
                    break msg;
                }
                thread::sleep(Duration::from_millis(60));
                continue;
            }
            if fruit {
                ensure!(!v.ended && value("误碰 ") == 0., "{msg}");
                if seconds >= duration {
                    ensure!(value("得分 ") >= 50. && value("挥刀 ") >= 4.);
                    break msg;
                }
                thread::sleep(Duration::from_millis(65));
                continue;
            }
            if race {
                ensure!(
                    value("撞墙 ") == 0. && value("耐久 ") == 100.,
                    "unsafe {msg}"
                );
                if seconds >= duration || v.ended {
                    ensure!(value("赛程 ") > 6000. && value("加速带 ") >= 1.);
                    break msg;
                }
                thread::sleep(Duration::from_millis(60));
                continue;
            }
            if ink {
                ensure!(!v.ended, "drained {msg}");
                if seconds >= duration && value("挥板 ") > 0. && value("得分 / 剩球 ") > 0. {
                    break msg;
                }
                thread::sleep(Duration::from_millis(95));
                continue;
            }
            ensure!(!v.ended, "sortie lost {msg}");
            if seconds >= duration {
                ensure!(
                    value("得分 / 生命 ") > 0. && value("预瞄 ") > 0.,
                    "combat failed {msg}"
                );
                break msg;
            }
        }
        thread::sleep(Duration::from_millis(112));
    };
    println!("PASS {actor} {end}");
    if train {
        let msg = send("learn")?.notice.context("sample")?;
        ensure!(msg.contains("已记录"), "{msg}");
    }
    ensure!(!send("stop")?.open);
    Ok(end)
}

#[test]
#[ignore = "two independent original games in visible windows, optional real Codex field repair"]
fn world_journey() -> Result<()> {
    if std::env::var_os("PET_WORLD_QA_SEED").is_none() {
        ensure!(
            Command::new(std::env::current_exe()?)
                .env("PET_WORLD_QA_SEED", "1")
                .args(["--ignored", "--nocapture", "world_journey"])
                .status()?
                .success()
        );
        return Ok(());
    }
    let dir = std::env::temp_dir().join(format!("pet-world-{}", token()?));
    let root = dir.join("HaiyuePetMini/game-depot");
    let mut s = Store::at(root.clone())?;
    let kits = Path::new("dist/game-kits");
    let actor = "whale";
    let mut report = json!({});
    let mut releases = vec![];
    let ai = std::env::var_os("PET_WORLD_CODEX").is_some();
    for id in ["local.maze", "local.strike"] {
        let first = if ai {
            s.submit_with(kits, id, actor, Some(crate::game_session::codex_fields))?
        } else {
            s.submit(kits, id, actor)?
        };
        println!("pending {}", first.summary());
        let receipt = json!(first);
        let d = &receipt["development"];
        ensure!(
            d["world"] == 1 && d["assisted"] == ai && d["repairs"].as_array().unwrap().len() >= 3
        );
        if id == "local.strike" {
            ensure!(d["transfer"]["accepted"] == true, "transfer {d}");
        }
        ensure!(s.approve_ticket(&first, "maple").is_err());
        drop(s);
        s = Store::at(root.clone())?;
        let r = s.approve_ticket(&first, actor)?;
        let p = s.package(&r.hash)?;
        let a = &p.manifest["ranker"]["adapter"];
        fs::write(
            format!("evidence/h9-{id}.ts"),
            a["source"].as_str().context("source")?,
        )?;
        drop(p);
        let before = world_session(&s, &r, actor, "[1, 0, 0]", true, 12.)?;
        let next = s.submit(kits, id, actor)?;
        println!("improved {}", next.summary());
        let up = s.approve_ticket(&next, actor)?;
        let after = world_session(&s, &up, actor, "[1, 1, 0]", false, 12.)?;
        let other = world_session(&s, &up, "maple", "[1, 0, 0]", false, 12.)?;
        ensure!(s.pending(id, actor)?.is_none() && s.learned_skills("maple")?.is_empty());
        let skills = s.learned_skills(actor)?;
        ensure!(
            skills.len() == (releases.len() + 1) * 2,
            "skill book {skills:?}"
        );
        report[id] = json!({"development":d,"before":before,"after":after,"other":other,"initial":receipt["score"],"upgrade":json!(next)["score"],"rehearsal":json!(next)["development"]["validation"],"skills":skills});
        fs::write(
            "evidence/h9-report.json",
            serde_json::to_vec_pretty(&report)?,
        )?;
        releases.push((id, r.hash));
    }
    for (id, hash) in releases {
        s.select(Some(id), true)?;
        ensure!(s.selected()?.unwrap().hash == hash);
        ensure!(
            s.learned_skills(actor)?
                .iter()
                .filter(|x| x.starts_with(id))
                .count()
                == 1
        );
        s.remove(id)?;
        ensure!(s.selected()?.is_none());
    }
    ensure!(s.learned_skills(actor)?.is_empty());
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    println!(
        "PASS two games, two releases, personal isolation, approval, skill transfer, rollback, uninstall"
    );
    Ok(())
}

fn orbit_session(s: &Store, r: &Route, actor: &str, expect: &str, train: bool) -> Result<String> {
    let mut client = Session::from_store(
        Store::at(s.base.clone())?,
        r.clone(),
        actor.into(),
        Arc::default(),
    )?;
    let pid = client.pid();
    let session = token()?;
    let mut id = 0;
    let mut send = |op: &str| -> Result<Snapshot> {
        id += 1;
        client.request(json!({"op":op,"session":session,"game":"glass-rush","command_id":id}))
    };
    let first = send("start")?;
    let handle = first.target.context("no orbit window")?.0 as HWND;
    let key = |k: u8| -> Result<()> {
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(handle, &mut owner);
            ensure!(owner == pid && IsWindowVisible(handle) != 0);
            ensure!(PostMessageW(handle, WM_KEYDOWN, k as usize, 0) != 0);
        }
        thread::sleep(Duration::from_millis(180));
        Ok(())
    };
    let start = Instant::now();
    loop {
        let v = send("scene")?;
        if v.phase == "playing" {
            println!("WebGPU ready pid={pid} {} {:?}", r.version, v.notice);
            ensure!(v.notice.unwrap().contains(expect));
            break;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(20),
            "WebGPU startup timeout {}",
            v.phase
        );
        thread::sleep(Duration::from_millis(80));
    }
    ensure!(send("pause")?.phase == "paused" && send("resume")?.phase == "playing");
    ensure!(
        send("takeover")?.phase == "manual"
            && send("lock")?.phase == "locked"
            && send("lock")?.phase == "playing"
    );

    key(b'J')?;
    let mut input = false;
    let result = loop {
        let v = send("scene")?;
        let text = v.notice.context("pilot status")?;
        if v.phase == "paused" && start.elapsed() < Duration::from_secs(16) {
            println!("QA resume after focus pause {text}");
            send("resume")?;
            thread::sleep(Duration::from_millis(150));
            continue;
        }
        if !text.contains("玩家 0 帧") {
            input = true
        }
        ensure!(
            !v.ended && start.elapsed() < Duration::from_secs(18),
            "trial failed {text}"
        );
        if text.contains("过门 3 ") {
            ensure!(
                input && text.contains("碰撞 0 ") && !text.contains("转向 0 帧"),
                "input/assist {text}"
            );
            break text;
        }
        thread::sleep(Duration::from_millis(110));
    };
    println!("PASS {actor} {result}");
    if train {
        ensure!(send("learn")?.notice.context("sample")?.contains("已记录"));
    }
    ensure!(!send("stop")?.open);
    Ok(result)
}
#[test]
#[ignore = "original WebGPU game with keyboard handoff, private profile"]
fn orbit_journey() -> Result<()> {
    if std::env::var_os("PET_ORBIT_QA_SEED").is_none() {
        ensure!(
            Command::new(std::env::current_exe()?)
                .env("PET_ORBIT_QA_SEED", "1")
                .args(["--ignored", "--nocapture", "orbit_journey"])
                .status()?
                .success()
        );
        return Ok(());
    }
    let dir = std::env::temp_dir().join(format!("pet-orbit-{}", token()?));
    let root = dir.join("HaiyuePetMini/game-depot");
    let mut s = Store::at(root.clone())?;
    let kits = Path::new("dist/game-kits");
    let actor = "whale";
    let id = "local.glass";
    let first = s.submit(kits, id, actor)?;
    println!("pending {}", first.summary());
    let receipt = json!(first);
    let d = &receipt["development"];
    ensure!(d["calibration"]["repaired"] == true && d["repairs"][0]["code"] == "TS2339");
    ensure!(s.approve_ticket(&first, "maple").is_err() && s.selected()?.is_none());
    drop(s);
    let mut s = Store::at(root)?;
    let r = s.approve_ticket(&first, actor)?;
    let p = s.package(&r.hash)?;
    let a = &p.manifest["ranker"]["adapter"];
    fs::write(
        "evidence/h8-generated.ts",
        a["source"].as_str().context("source")?,
    )?;
    fs::write("evidence/h8-compiled.js", a["js"].as_str().context("js")?)?;
    drop(p);
    let before = orbit_session(&s, &r, actor, "[1, 0, 0]", true)?;
    let next = s.submit(kits, id, actor)?;
    println!("improved {}", next.summary());
    let up = s.approve_ticket(&next, actor)?;
    let after = orbit_session(&s, &up, actor, "[1, 1, 0]", false)?;
    let other = orbit_session(&s, &up, "maple", "[1, 0, 0]", false)?;
    ensure!(s.pending(id, actor)?.is_none());
    s.select(Some(id), true)?;
    ensure!(s.selected()?.unwrap().hash == r.hash);
    s.remove(id)?;
    ensure!(s.selected()?.is_none());
    fs::write(
        "evidence/h8-report.json",
        serde_json::to_vec_pretty(
            &json!({"development":d,"before":before,"after":after,"other":other,"initial":receipt["score"],"upgrade":json!(next)["score"]}),
        )?,
    )?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    println!("PASS two releases, personal isolation, approval, rollback, uninstall");
    Ok(())
}

fn star_board(
    s: &Store,
    r: &Route,
    actor: &str,
    expect: &str,
    train: bool,
    complete: bool,
) -> Result<String> {
    let mut client = Session::from_store(
        Store::at(s.base.clone())?,
        r.clone(),
        actor.into(),
        Arc::default(),
    )?;
    let pid = client.pid();
    let session = token()?;
    let mut id = 0;
    let mut send = |op: &str| -> Result<Snapshot> {
        id += 1;
        client.request(json!({"op":op,"session":session,"game":"jigsaw-puzzle","command_id":id}))
    };
    let first = send("start")?;
    let handle = first.target.context("no puzzle")?.0 as HWND;
    let key = |k: u8| -> Result<()> {
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(handle, &mut owner);
            ensure!(owner == pid && IsWindowVisible(handle) != 0);
            ensure!(PostMessageW(handle, WM_KEYDOWN, k as usize, 0) != 0);
        }
        thread::sleep(Duration::from_millis(180));
        Ok(())
    };
    let start = Instant::now();
    loop {
        let v = send("scene")?;
        if v.phase == "playing" {
            println!("WebGPU ready pid={pid} {} {:?}", r.version, v.notice);
            ensure!(v.notice.unwrap().contains(expect));
            break;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(20),
            "WebGPU startup timeout {}",
            v.phase
        );
        thread::sleep(Duration::from_millis(80));
    }
    ensure!(send("pause")?.phase == "paused" && send("resume")?.phase == "playing");
    ensure!(
        send("takeover")?.phase == "manual"
            && send("lock")?.phase == "locked"
            && send("lock")?.phase == "playing"
    );

    key(b'H')?;
    let mut v = send("scene")?;
    for _ in 0..40 {
        if v.notice.as_deref().unwrap_or("").contains(" 1/20") {
            break;
        }
        thread::sleep(Duration::from_millis(100));
        v = send("scene")?;
    }
    println!("assistance {:?} {:?}", v.notice, v.target);
    let text = v.notice.context("scene")?;
    ensure!(text.contains(" 1/20"));
    let choice = text
        .split("上次 ")
        .nth(1)
        .context("move")?
        .split(" ·")
        .next()
        .unwrap()
        .to_owned();
    if train {
        let saved = send("learn")?;
        ensure!(saved.notice.unwrap().contains("已记录"));
    }
    if complete {
        key(b'J')?;
        thread::sleep(Duration::from_millis(1050));
        let v = send("scene")?;
        println!("player hint + pet response {:?}", v.notice);
        ensure!(v.notice.context("player handoff")?.contains(" 3/20"));
        key(b'N')?;
        loop {
            let v = send("scene")?;
            if v.ended {
                println!("PASS real board {:?}", v.notice);
                ensure!(v.notice.unwrap().contains(" 20/20"));
                break;
            }
            ensure!(
                start.elapsed() < Duration::from_secs(35),
                "board timed out {:?}",
                v.notice
            );
            thread::sleep(Duration::from_millis(120));
        }
    }
    ensure!(!send("stop")?.open);
    Ok(choice)
}
#[test]
#[ignore = "real two-game installation; use PET_JIGSAW_QA_SEED=1 for a fixed opening"]
fn source_journey() -> Result<()> {
    if std::env::var_os("PET_JIGSAW_QA_SEED").is_none() {
        let status = Command::new(std::env::current_exe()?)
            .env("PET_JIGSAW_QA_SEED", "1")
            .args(["--ignored", "--nocapture", "source_journey"])
            .status()?;
        ensure!(status.success());
        return Ok(());
    }
    let dir = std::env::temp_dir().join(format!("pet-source-{}", token()?));
    let root = dir.join("HaiyuePetMini/game-depot");
    let mut s = Store::at(root.clone())?;
    let kits = Path::new("dist/game-kits");
    let actor = "whale";
    let id = "local.jigsaw";
    let prior = s.submit(kits, "local.calendar", actor)?;
    let source = s.approve_ticket(&prior, actor)?;
    let first = s.submit(kits, id, actor)?;
    println!("pending {}", first.summary());
    let receipt = json!(first);
    let draft = root.join(format!("draft-{}", receipt["key"].as_str().unwrap()));
    let path = draft.join("plugin.json");
    let original = fs::read(&path)?;
    let mut changed: Value = serde_json::from_slice(&original)?;
    changed["ranker"]["adapter"]["js"] = json!("throw Error('unexpected')");
    fs::write(&path, serde_json::to_vec(&changed)?)?;
    ensure!(s.approve_ticket(&first, actor).is_err());
    ensure!(Package::inspect(&draft)?.probe().is_err());
    fs::write(&path, original)?;
    println!("PASS modified adapter rejected by host and runtime");
    ensure!(receipt["development"]["transfer"]["accepted"] == true);
    ensure!(
        s.approve_ticket(&first, "maple").is_err() && s.selected()?.unwrap().hash == source.hash
    );
    drop(s);
    let mut s = Store::at(root)?;
    let r = s.approve_ticket(&first, actor)?;
    let p = s.package(&r.hash)?;
    let a = &p.manifest["ranker"]["adapter"];
    ensure!(a["diagnostics"] == 0);
    fs::write("evidence/h7-generated.ts", a["source"].as_str().unwrap())?;
    fs::write("evidence/h7-compiled.js", a["js"].as_str().unwrap())?;
    fs::write(
        "evidence/h7-development.json",
        serde_json::to_vec_pretty(&receipt["development"])?,
    )?;
    drop(p);
    let mini = std::env::var_os("PET_MINI_CHECK")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dist/HaiyuePetMini.exe"))
        .canonicalize()?;
    child(&mini, &dir, &["--play-check", "星拼图"], true)?;
    let before = star_board(&s, &r, actor, "[0, 1, 0]", true, true)?;
    let next = s.submit(kits, id, actor)?;
    println!("improvement {}", next.summary());
    ensure!(s.selected()?.unwrap().hash == r.hash);
    let up = s.approve_ticket(&next, actor)?;
    let after = star_board(&s, &up, actor, "[1, 1, 0]", true, true)?;
    println!("first choice {before} -> {after}");
    ensure!(before != after);
    ensure!(
        s.submit(kits, id, actor)
            .err()
            .context("should reject")?
            .to_string()
            .contains("无严格改善")
    );
    ensure!(star_board(&s, &up, "maple", "[0, 1, 0]", false, false)? == before);
    s.select(Some(id), true)?;
    ensure!(s.selected()?.unwrap().hash == r.hash);
    ensure!(
        star_board(
            &s,
            &s.selected()?.unwrap(),
            actor,
            "[0, 1, 0]",
            false,
            false
        )? == before
    );
    s.remove(id)?;
    child(&mini, &dir, &["--play-check", "星拼图"], false)?;
    s.remove("local.calendar")?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    println!("PASS public transfer, upgrade, no-gain, actor isolation, rollback, uninstall");
    Ok(())
}
#[test]
#[ignore = "offline source snapshot through desktop chat"]
fn desktop_source_chat() -> Result<()> {
    source_chat("local.jigsaw", "星拼图", "desktop_source_chat")
}
#[test]
#[ignore = "offline orbit snapshot through desktop chat"]
fn desktop_orbit_chat() -> Result<()> {
    source_chat("local.glass", "玻璃疾驰", "desktop_orbit_chat")
}
#[test]
#[ignore = "H9 real desktop chat routes and offline rehearsal"]
fn desktop_maze_chat() -> Result<()> {
    source_chat("local.maze", "重力迷宫", "desktop_maze_chat")
}
#[test]
#[ignore = "H9 real desktop chat routes and offline rehearsal"]
fn desktop_strike_chat() -> Result<()> {
    source_chat("local.strike", "Sky Strike", "desktop_strike_chat")
}
#[test]
#[ignore = "real ink chat and licensed game assets"]
fn desktop_ink_chat() -> Result<()> {
    source_chat("local.ink", "水墨弹球", "desktop_ink_chat")
}
#[test]
#[ignore = "real racing installation, chat and uninstall"]
fn desktop_race_chat() -> Result<()> {
    source_chat("local.race", "极速新星", "desktop_race_chat")
}
#[test]
#[ignore = "real fruit chat route and approval"]
fn desktop_fruit_chat() -> Result<()> {
    source_chat("local.fruit", "水果忍者", "desktop_fruit_chat")
}
fn source_chat(provider: &str, title: &str, name: &str) -> Result<()> {
    let root = crate::pipe::home()?;
    if std::env::var_os("PET_CANDIDATE_CHAT_FIXTURE").is_none() {
        let fixture = std::env::temp_dir().join(format!("pet-chat-{}", token()?));
        let kit = fixture.join("game-kits").join(provider);
        fs::create_dir_all(&kit)?;
        fs::write(fixture.join("chat.fixture"), b"pet-h7")?;
        for f in ["kit.json", "game-runtime.exe"] {
            fs::copy(
                Path::new("dist/game-kits").join(provider).join(f),
                kit.join(f),
            )?;
        }
        let host = fixture.join("desktop-test.exe");
        fs::copy(std::env::current_exe()?, &host)?;
        let result = Command::new(host)
            .env("LOCALAPPDATA", &fixture)
            .env("PET_CANDIDATE_CHAT_FIXTURE", "1")
            .args(["--ignored", "--nocapture", name])
            .status()?;
        ensure!(result.success() && fixture.parent() == Some(std::env::temp_dir().as_path()));
        fs::remove_dir_all(fixture)?;
        return Ok(());
    }
    ensure!(
        root.starts_with(std::env::temp_dir())
            && fs::read(root.parent().unwrap().join("chat.fixture"))? == b"pet-h7"
    );
    fs::create_dir_all(&root)?;
    let db = crate::memory::Memory::open(&root.join("memory.db"), "whale")?;
    let mut s = Store::open()?;
    ensure!(s.list()?.is_empty());
    let mut tools = crate::game_session::Tools::default();
    let world = matches!(
        provider,
        "local.paper"
            | "local.cube"
            | "local.arena"
            | "local.fruit"
            | "local.race"
            | "local.maze"
            | "local.strike"
            | "local.ink"
    );
    if world {
        let cancelled = tools
            .route(&format!("AI修复陪玩插件 {title}"), &db, |_| false)?
            .context("confirmation")?;
        ensure!(cancelled.0.contains("取消") && !cancelled.1);
    }
    let (msg, play) = tools
        .route(&format!("自主开发陪玩插件 {title}"), &db, |_| false)?
        .context("chat")?;
    ensure!(!play && msg.contains("离线试玩"));
    let start = Instant::now();
    let t = loop {
        if let Some(t) = s.pending(provider, "whale")? {
            break t;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(if world { 65 } else { 28 }),
            "no candidate"
        );
        thread::sleep(Duration::from_millis(100));
    };
    ensure!(s.selected()?.is_none() && s.pending(provider, "maple")?.is_none());
    println!("PASS chat → background rehearsal → pending, no auto-activation");
    println!("{}", t.summary());
    drop(tools);
    let r = s.approve_ticket(&t, "whale")?;
    let mut tools = crate::game_session::Tools::default();
    tools.state = crate::capability::State::load()?;
    if world {
        ensure!(
            tools
                .route("陪玩技能库", &db, |_| false)?
                .context("skill book")?
                .0
                .contains(provider)
        );
    }
    ensure!(
        tools
            .route(&format!("陪我玩{title}"), &db, |_| false)?
            .context("chat start")?
            .1
    );
    let mut frames = 0;
    while tools.has_game() {
        tools.tick(Some(&db))?;
        if tools.display(false).playing {
            frames += 1;
            if frames == 20 {
                tools.stop();
            }
        }
        ensure!(start.elapsed() < Duration::from_secs(if world { 90 } else { 55 }));
        thread::sleep(Duration::from_millis(25));
    }
    ensure!(frames >= 20);
    s.remove(&r.id)?;
    ensure!(!root.join("game-depot").join(&r.hash).exists());
    println!(
        "PASS desktop chat → approved candidate → WebGPU playing frames={frames} → closed, immediate uninstall left no package"
    );
    Ok(())
}

#[path = "practice_qa.rs"]
mod h10;

#[test]
#[ignore = "real race, control handoff, autonomous paired evaluation and rollback"]
fn h12_racing() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("race-{}", token()?));
    let path = dir.join("HaiyuePetMini/game-depot");
    let kits = Path::new("dist/game-kits");
    let mut s = Store::at(path.clone())?;
    let id = "local.race";
    let actor = "whale";
    let t = s.submit(kits, id, actor)?;
    println!("{}", t.summary());
    ensure!(s.selected()?.is_none());
    let r = s.approve_ticket(&t, actor)?;
    s.review_play(actor, Some(true))?;
    let a = world_session(&s, &r, actor, "[4, 0, 0]", false, 15.)?;
    ensure!(s.pending(id, actor)?.is_none());
    drop(s);
    let mut s = Store::at(path)?;
    let b = world_session(&s, &r, actor, "[4, 0, 0]", false, 15.)?;
    let lesson = practice::lesson(&s.db, &r.hash, actor)?;
    println!("lesson {}", lesson.proof);
    let start = Instant::now();
    let next = loop {
        if let Some(ticket) = s.pending(id, actor)? {
            break ticket;
        }
        ensure!(start.elapsed() < Duration::from_secs(60), "{}", s.last());
        thread::sleep(Duration::from_millis(200));
    };
    println!("{}", next.summary());
    ensure!(s.selected()?.unwrap().hash == r.hash && s.approve_ticket(&next, "maple").is_err());
    let up = s.approve_ticket(&next, actor)?;
    let w = json!(next)["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    let c = world_session(&s, &up, actor, &w, false, 15.)?;
    ensure!(
        s.review_play(actor, None)?.contains("近 3 局") && s.learned_skills("maple")?.is_empty()
    );
    growth::check_window(&s, actor)?;
    let mini = Path::new("dist/HaiyuePetMini.exe").canonicalize()?;
    if std::env::var_os("PET_RACE_MINI").is_some() {
        child(&mini, &dir, &["--play-check", "极速新星"], true)?;
    }
    let d = world_session(&s, &up, actor, &w, false, 10.)?;
    let brake = await_candidate(&s, id, actor)?;
    println!("{}", brake.summary());
    ensure!(s.selected()?.unwrap().hash == up.hash && s.approve_ticket(&brake, "maple").is_err());
    let course = s.approve_ticket(&brake, actor)?;
    ensure!(
        course.version == "1.2.0"
            && s.learned_skills(actor)?
                .iter()
                .any(|x| x.contains("急弯制动"))
    );
    if std::env::var_os("PET_H12_SHARE").is_some() {
        let file = dir.join("approved.db");
        s.db.execute("VACUUM INTO ?", [file.to_string_lossy().as_ref()])?;
        fs::copy(
            s.base.join(&course.hash).join("plugin.json"),
            dir.join("race.json"),
        )?;
        fs::write("evidence/h12-fixture.txt", dir.to_string_lossy().as_bytes())?;
    }
    let complete = world_session(&s, &course, actor, "反应堆回廊", false, 180.)?;
    ensure!(
        complete.contains("反应堆回廊")
            && !complete.contains("制动 0")
            && complete.contains("耐久 100")
    );
    let summary = s.review_play(actor, None)?;
    fs::write(
        "evidence/h12-racing.json",
        serde_json::to_vec_pretty(
            &json!({"initial":t,"upgrade":next,"brake":brake,"games":[a,b,c,d,complete],"summary":summary,"skills":s.learned_skills(actor)?}),
        )?,
    )?;
    s.select(Some(id), true)?;
    ensure!(
        s.selected()?.unwrap().version == "1.1.0"
            && !s
                .learned_skills(actor)?
                .iter()
                .any(|x| x.contains("急弯制动"))
    );
    s.revert(actor, true)?;
    ensure!(s.review_play(actor, None)?.contains("近 0 局") && s.learned_skills(actor)?.is_empty());
    s.remove(id)?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    if std::env::var_os("PET_H12_SHARE").is_none() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

fn await_candidate(s: &Store, id: &str, actor: &str) -> Result<Ticket> {
    let start = Instant::now();
    loop {
        if let Some(t) = s.pending(id, actor)? {
            return Ok(t);
        }
        ensure!(
            start.elapsed() < Duration::from_secs(90) && !s.last().contains("离线自学未提交"),
            "{} {}",
            s.last(),
            s.review_play(actor, None)?
        );
        thread::sleep(Duration::from_millis(150));
    }
}

#[test]
#[ignore = "uses the approved local H12 racer snapshot and visible fruit game"]
fn h12_blade() -> Result<()> {
    let (dir, root, mut s, donor) = race_fixture()?;
    let kits = Path::new("dist/game-kits");
    let actor = "whale";
    let id = "local.fruit";
    ensure!(academy::options(&s, None, "maple", id)?["donor"].is_null());
    let first = s.submit(kits, id, actor)?;
    println!("{}", first.summary());
    let active = s.approve_ticket(&first, actor)?;
    s.review_play(actor, Some(true))?;
    let a = world_session(&s, &active, actor, "[1, 0, 0]", false, 14.)?;
    ensure!(s.pending(id, actor)?.is_none());
    drop(s);
    let mut s = Store::at(root)?;
    let b = world_session(&s, &active, actor, "[1, 0, 0]", false, 14.)?;
    let next = await_candidate(&s, id, actor)?;
    let evidence = json!(next);
    println!("{}", next.summary());
    ensure!(
        evidence["development"]["context"]["donor"] == donor.hash
            && evidence["development"]["calibration"]["accepted"] == true
    );
    ensure!(
        s.selected()?.unwrap().hash == active.hash && s.approve_ticket(&next, "maple").is_err()
    );
    let up = s.approve_ticket(&next, actor)?;
    let w = evidence["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    let c = world_session(&s, &up, actor, &w, false, 14.)?;
    ensure!(!c.contains("连切 0") && s.learned_skills("maple")?.is_empty());
    let other = world_session(&s, &up, "maple", "[1, 0, 0]", false, 9.)?;
    ensure!(
        s.review_play("maple", None)?.contains("近 1 局")
            && s.review_play(actor, None)?.contains("近 3 局")
    );
    growth::capture_blade(&s, actor)?;
    fs::write(
        "evidence/h12-blade.json",
        serde_json::to_vec_pretty(
            &json!({"initial":first,"upgrade":next,"games":[a,b,c],"other":other,"skills":s.learned_skills(actor)?}),
        )?,
    )?;
    s.select(Some(id), true)?;
    ensure!(
        s.selected()?.unwrap().version == "1.0.0"
            && s.review_play(actor, None)?.contains("近 2 局")
    );
    s.remove(id)?;
    s.select(Some("local.race"), false)?;
    ensure!(
        s.learned_skills(actor)?
            .iter()
            .any(|x| x.contains("急弯制动"))
    );
    s.revert(actor, true)?;
    ensure!(academy::options(&s, None, actor, id)?["donor"].is_null());
    s.remove("local.race")?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}

fn race_fixture() -> Result<(PathBuf, PathBuf, Store, Route)> {
    let dir = std::env::temp_dir().join(format!("blade-{}", token()?));
    let root = dir.join("HaiyuePetMini/game-depot");
    fs::create_dir_all(&root)?;
    let fixture = PathBuf::from(fs::read_to_string("evidence/h12-fixture.txt")?.trim());
    ensure!(
        fixture.parent() == Some(std::env::temp_dir().as_path())
            && fixture
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("race-"))
    );
    regular(&fixture, true)?;
    fs::copy(fixture.join("approved.db"), root.join("providers.db"))?;
    let kits = Path::new("dist/game-kits");
    let s = Store::at(root.clone())?;
    let donor = s.selected()?.context("race snapshot")?;
    ensure!(donor.id == "local.race" && donor.version == "1.2.0");
    check_hash(&donor.hash)?;
    let path = root.join(&donor.hash);
    fs::create_dir(&path)?;
    fs::copy(fixture.join("race.json"), path.join("plugin.json"))?;
    fs::copy(
        kits.join(&donor.id).join("game-runtime.exe"),
        path.join("game-runtime.exe"),
    )?;
    s.package(&donor.hash)?;

    Ok((dir, root, s, donor))
}

#[test]
#[ignore = "approved H12 fixture, persona overrides and course selection in an installed session"]
fn h12_preferences() -> Result<()> {
    let (dir, _, mut s, r) = race_fixture()?;
    let actor = "whale";
    s.review_play(actor, Some(false))?;
    ensure!(s.course_setting("maple", 5).is_err());
    s.course_setting(actor, 2)?;
    ensure!(academy::training_style(&s.db, &r.hash, actor)? == 2);
    s.course_setting(actor, 3)?;
    ensure!(
        academy::training_style(&s.db, &r.hash, actor)? == 3
            && academy::training_style(&s.db, &r.hash, "maple")? == 2
    );
    s.course_setting(actor, 0)?;
    s.course_setting(actor, 4)?;
    let harbor = world_session(&s, &s.selected()?.unwrap(), actor, "云端港湾", false, 10.)?;
    s.course_setting(actor, 5)?;
    let track = world_session(&s, &s.selected()?.unwrap(), actor, "反应堆回廊", false, 17.)?;
    ensure!(!track.contains("制动 0"));
    growth::capture_course(&s, actor)?;
    fs::write(
        "evidence/h12-preferences.json",
        serde_json::to_vec_pretty(&json!([harbor, track]))?,
    )?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
#[ignore = "cross-check H12 receipts and negative inputs"]
fn h12_receipts() -> Result<()> {
    for (name, key) in [("racing", "brake"), ("blade", "upgrade")] {
        let report: Value =
            serde_json::from_slice(&fs::read(format!("evidence/h12-{name}.json"))?)?;
        let d = &report[key]["development"];
        let context = &d["context"];
        let old = serde_json::from_value(context["incumbent"].clone())?;
        let verify = |c: &Value| {
            if key == "brake" {
                academy::course(c, &old, "whale", context)
            } else {
                academy::waves(c, &old, "whale", context)
            }
        };
        let mut c = d["calibration"].clone();
        ensure!(json!(verify(&c)?) == report[key]["score"]);
        let field = if key == "brake" { "hits" } else { "bombs" };
        c["hold"][0]["after"][field] = json!(1);
        ensure!(verify(&c).is_err());
        c["hold"][0] = c["train"][0].clone();
        ensure!(verify(&c).is_err());
    }
    Ok(())
}

#[test]
#[ignore = "real chat, arena plugin and approval"]
fn desktop_arena_chat() -> Result<()> {
    source_chat("local.arena", "前线训练场", "desktop_arena_chat")
}
#[test]
#[ignore = "actual 3D arena, approval, retention and isolation"]
fn h13_arena() -> Result<()> {
    arena_journey(false)
}
#[test]
#[ignore = "real co-control, route and research"]
fn h15a_arena() -> Result<()> {
    arena_journey(true)
}
fn arena_journey(h14: bool) -> Result<()> {
    let (dir, root, mut s, donor) = race_fixture()?;
    let (actor, id) = ("whale", "local.arena");
    let kits = Path::new("dist/game-kits");
    ensure!(training::donors(&s.db, "maple")?.is_empty());
    let initial = s.submit(kits, id, actor)?;
    println!("{}", initial.summary());
    let route = s.approve_ticket(&initial, actor)?;
    s.review_play(actor, Some(true))?;
    let a = world_session(&s, &route, actor, "[1, 0, 0]", false, 16.)?;
    ensure!(s.pending(id, actor)?.is_none());
    drop(s);
    let mut s = Store::at(root.clone())?;
    let b = world_session(&s, &route, actor, "[1, 0, 0]", false, 16.)?;
    let candidate = await_candidate(&s, id, actor)?;
    println!("{}", candidate.summary());
    let d = json!(candidate);
    ensure!(d["development"]["context"]["donor"] == donor.hash);
    ensure!(
        s.selected()?.unwrap().version == "1.0.0" && s.approve_ticket(&candidate, "maple").is_err()
    );
    ensure!(s.next_cheer("maple")?.is_none());
    println!(
        "pending {:?}",
        s.next_cheer(actor)?.context("missing approval notice")?
    );
    let up = s.approve_ticket(&candidate, actor)?;
    println!(
        "approved {:?}",
        s.next_cheer(actor)?.context("missing skill celebration")?
    );
    ensure!(s.next_cheer(actor)?.is_none() && up.version == "1.1.0");
    let weights = d["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    let c = world_session(&s, &up, actor, &weights, false, 16.)?;
    let other = world_session(&s, &up, "maple", "[1, 0, 0]", false, 16.)?;
    let graph = s.skill_graph(actor)?;
    println!("graph {graph}");
    ensure!(graph.contains("→ 前线训练场") && !s.skill_graph("maple")?.contains("极速新星"));
    ensure!(
        s.review_play(actor, None)?.contains("近 3 局")
            && s.review_play("maple", None)?.contains("近 1 局")
    );
    if h14 {
        let paper = s.submit(kits, "local.paper", actor)?;
        s.approve_ticket(&paper, actor)?;
        let cube = s.submit(kits, "local.cube", actor)?;
        s.approve_ticket(&cube, actor)?;
        s.select(Some(id), false)?;
        growth::capture_stars(&s, actor)?;
    } else {
        growth::capture_arena(&s, actor)?;
    }
    fs::write(
        if h14 {
            "evidence/h15a/arena.json"
        } else {
            "evidence/h13-arena.json"
        },
        serde_json::to_vec_pretty(
            &json!({"initial":initial,"upgrade":candidate,"games":[a,b,c],"other":other,"graph":graph,"skills":s.learned_skills(actor)?}),
        )?,
    )?;
    let current = s.selected()?.unwrap();
    let extra = world_session(
        &s,
        &current,
        actor,
        &weights,
        false,
        if h14 { 23. } else { 16. },
    )?;
    let start = Instant::now();
    while !s.last().contains("离线自学未提交") {
        ensure!(
            start.elapsed() < Duration::from_secs(40) && s.pending(id, actor)?.is_none(),
            "expected protected hold"
        );
        thread::sleep(Duration::from_millis(120));
    }
    let first_stop = s.last();
    ensure!(
        first_stop.contains("提升") || first_stop.contains("退步"),
        "{first_stop}"
    );
    let pause: i64 = s.db.query_row(
        "SELECT due-unixepoch() FROM study WHERE hash=? AND actor=? AND lease=0 AND epoch=2",
        [&up.hash, actor],
        |q| q.get(0),
    )?;
    ensure!(pause > 0);
    drop(s);
    let mut s = Store::at(root)?;
    // Advance only the fixture deadline. Production uses 120 seconds.
    s.db.execute(
        "UPDATE study SET due=unixepoch() WHERE hash=? AND actor=?",
        [&up.hash, actor],
    )?;
    training::train(&mut s, actor, kits)?;
    ensure!(s.pending(id, actor)?.is_none() && s.selected()?.unwrap().hash == up.hash);
    let second_stop = s.last();
    ensure!(
        second_stop.contains("提升") || second_stop.contains("退步"),
        "{second_stop}"
    );
    let review = s.review_play(actor, None)?;
    ensure!(review.contains("3/3"), "{review}");
    if h14 {
        let totals: (i64, i64) = s.db.query_row(
            "SELECT count(*),sum(proposed) FROM research WHERE actor=?",
            [actor],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        ensure!(totals == (3, 1), "{totals:?}");
    }
    println!("PASS resumed, budget and retention {first_stop} | {second_stop} | {review}");
    fs::write(
        if h14 {
            "evidence/h15a/retention.json"
        } else {
            "evidence/h13-retention.json"
        },
        serde_json::to_vec_pretty(
            &json!({"extra":extra,"cooldown":pause,"refused":[first_stop,second_stop],"result":review,"active":up.hash}),
        )?,
    )?;
    s.select(Some(id), true)?;
    ensure!(
        s.selected()?.unwrap().version == "1.0.0"
            && s.review_play(actor, None)?.contains("近 2 局")
    );
    ensure!(!s.skill_graph(actor)?.contains("→ 前线训练场"));
    s.revert(actor, true)?;
    s.remove(id)?;
    s.select(Some("local.race"), false)?;
    ensure!(
        s.learned_skills(actor)?
            .iter()
            .any(|k| k.contains("急弯制动"))
    );
    s.remove("local.race")?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
#[ignore = "host rejects edits to real H13 evidence"]
fn h13_receipts() -> Result<()> {
    let report: Value = serde_json::from_slice(&fs::read("evidence/h13-arena.json")?)?;
    let d = &report["upgrade"]["development"];
    let old = serde_json::from_value(d["context"]["incumbent"].clone())?;
    let verify = |c: &Value| arena::verify(c, &old, &d["context"]);
    let c = &d["calibration"];
    ensure!(json!(verify(c)?) == report["upgrade"]["score"]);
    for path in [
        "/hold/0/after/health",
        "/guard/0/after/reward",
        "/guard/1/before/seed",
        "/train/0/after/kills",
        "/duel/1/before/shots",
        "/ast",
        "/score/held_before",
        "/accepted",
    ] {
        let mut altered = c.clone();
        *altered.pointer_mut(path).context("test field")? = json!(-100);
        ensure!(verify(&altered).is_err(), "unchecked {path}");
    }
    let mut regression = c.clone();
    let row = &mut regression["guard"][0]["after"];
    let hp = row["health"].as_i64().unwrap();
    row["health"] = json!(0);
    row["reward"] = json!(row["reward"].as_i64().unwrap() - hp);
    ensure!(verify(&regression).is_err());
    Ok(())
}

#[test]
#[ignore = "chat command with visible Game window"]
fn desktop_cube_chat() -> Result<()> {
    source_chat("local.cube", "魔方实验室", "desktop_cube_chat")
}

#[test]
#[ignore = "long scrambles in real game, two successive promotions"]
fn h15_cube() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("h15-cube-{}", token()?));
    let root = dir.join("HaiyuePetMini/game-depot");
    let mut s = Store::at(root.clone())?;
    let (actor, id) = ("whale", "local.cube");
    let kits = Path::new("dist/game-kits");
    let first = s.submit(kits, id, actor)?;
    println!("{}", first.summary());
    let mut route = s.approve_ticket(&first, actor)?;
    s.review_play(actor, Some(true))?;
    let mut versions = vec![json!(first)];
    let mut games = vec![];
    for i in 0..3 {
        let w = versions[i]["score"]["program"]["weights"]
            .to_string()
            .replace(",", ", ");
        for _ in 0..if i == 2 { 1 } else { 2 } {
            let end = world_session(&s, &route, actor, &w, false, 11.)?;
            ensure!(end.contains(&format!("还原 {} ", i + 1)), "{end}");
            games.push(end);
            println!("{}", s.review_play(actor, None)?);
        }
        if i < 2 {
            let candidate = await_candidate(&s, id, actor)?;
            println!("{}", candidate.summary());
            ensure!(
                s.selected()?.unwrap().hash == route.hash
                    && s.approve_ticket(&candidate, "maple").is_err()
            );
            route = s.approve_ticket(&candidate, actor)?;
            versions.push(json!(candidate));
            drop(s);
            s = Store::at(root.clone())?;
        }
    }
    let other = world_session(&s, &route, "maple", "[6, 1, 0]", false, 11.)?;
    ensure!(
        other.contains("还原 1 ")
            && s.review_play("maple", None)?.contains("近 1 局")
            && s.review_play(actor, None)?.contains("近 5 局")
    );
    let review = s.review_play(actor, None)?;
    let research: (i64, i64) = s.db.query_row(
        "SELECT sum(tried),sum(gain) FROM research WHERE actor=? AND proposed=1",
        [actor],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    ensure!(research.0 == 6 && research.1 > 0, "{research:?}");
    fs::write(
        "evidence/h15-cube.json",
        serde_json::to_vec_pretty(
            &json!({"research":research,"versions":versions,"games":games,"other":other,"review":review,"skills":s.learned_skills(actor)?}),
        )?,
    )?;
    s.select(Some(id), true)?;
    ensure!(s.selected()?.unwrap().version == "1.1.0");
    s.revert(actor, true)?;
    s.remove(id)?;
    ensure!(s.selected()?.is_none() && s.learned_skills(actor)?.is_empty());
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
#[ignore = "recompute real H14 evidence and reject modified programs"]
fn h14_receipts() -> Result<()> {
    let data: Value = serde_json::from_slice(&fs::read("evidence/h14-cube.json")?)?;
    for v in data["versions"].as_array().context("versions")? {
        let d = &v["development"];
        let ctx = &d["context"];
        let old = serde_json::from_value(ctx["incumbent"].clone())?;
        let verify = |c: &Value| cube::verify(c, &old, ctx);
        let c = &d["calibration"];
        ensure!(json!(verify(c)?) == v["score"]);
        for (path, replacement) in [
            ("/operators/0/0", json!(99)),
            ("/hold/0/after/path", json!([999])),
            ("/train/0/before/reward", json!(44)),
            ("/guard/1/after/seed", json!(99999)),
            ("/score/held_after", json!(9999)),
            ("/macros", json!(1)),
        ] {
            let mut edited = c.clone();
            *edited.pointer_mut(path).context("missing field")? = replacement;
            ensure!(verify(&edited).is_err(), "{path}");
        }
    }
    Ok(())
}

#[test]
#[ignore = "live desktop approval for discovered table"]
fn desktop_paper_chat() -> Result<()> {
    source_chat("local.paper", "纸上弹球", "desktop_paper_chat")
}
#[test]
#[ignore = "paired actuator inference, physical rehearsal, opt-in research and rollback"]
fn h15_paper() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("h15-paper-{}", token()?));
    let root = dir.join("HaiyuePetMini/game-depot");
    let (actor, id) = ("whale", "local.paper");
    let kits = Path::new("dist/game-kits");
    let mut s = Store::at(root.clone())?;
    let initial = s.submit(kits, id, actor)?;
    println!("{}", initial.summary());
    let base = s.approve_ticket(&initial, actor)?;
    s.review_play(actor, Some(true))?;
    let a = world_session(&s, &base, actor, "[1, 0, 12]", false, 14.)?;
    ensure!(s.pending(id, actor)?.is_none());
    drop(s);
    let mut s = Store::at(root)?;
    let b = world_session(&s, &base, actor, "[1, 0, 12]", false, 14.)?;
    let next = await_candidate(&s, id, actor)?;
    println!("{}", next.summary());
    ensure!(s.approve_ticket(&next, "maple").is_err());
    let up = s.approve_ticket(&next, actor)?;
    let w = json!(next)["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    let c = world_session(&s, &up, actor, &w, false, 14.)?;
    let other = world_session(&s, &up, "maple", "[1, 0, 12]", false, 14.)?;
    ensure!(
        s.review_play(actor, None)?.contains("近 3 局")
            && s.review_play("maple", None)?.contains("近 1 局")
    );
    fs::write(
        "evidence/h15-paper.json",
        serde_json::to_vec_pretty(
            &json!({"initial":initial,"upgrade":next,"games":[a,b,c],"other":other,"skills":s.learned_skills(actor)?}),
        )?,
    )?;
    s.select(Some(id), true)?;
    ensure!(s.selected()?.unwrap().hash == base.hash);
    s.revert(actor, true)?;
    s.remove(id)?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
#[ignore = "audit archived H15 candidate reports after the desktop run"]
fn h15_receipts() -> Result<()> {
    for name in ["arena", "cube", "paper"] {
        let file: Value = serde_json::from_slice(&fs::read(format!("evidence/h15-{name}.json"))?)?;
        let tickets = if name == "cube" {
            file["versions"]
                .as_array()
                .context("versions")?
                .iter()
                .collect::<Vec<_>>()
        } else {
            vec![&file["initial"], &file["upgrade"]]
        };
        ensure!(tickets.len() == if name == "cube" { 3 } else { 2 });
        for ticket in tickets {
            let d = &ticket["development"];
            let ctx = &d["context"];
            let old = serde_json::from_value(ctx["incumbent"].clone())?;
            let c = &d["calibration"];
            let verify = |v: &Value| {
                if name == "arena" {
                    arena::verify_team(v, &old, ctx)
                } else {
                    paper::verify(v, &old, ctx, name == "paper")
                }
            };
            ensure!(json!(verify(c)?) == ticket["score"]);
            let fields = match name {
                "arena" => [
                    "/team/0/after/ally",
                    "/team/0/after/shots",
                    "/team/2/after/reward",
                    "/team",
                ],
                "cube" => [
                    "/operators/0/0",
                    "/hold/1/after/path",
                    "/guard/1/before/seed",
                    "/patterns",
                ],
                _ => [
                    "/hold/1/after/peak",
                    "/hold/2/after/balls",
                    "/guard/3/before/id",
                    "/choices/0/objective",
                ],
            };
            for path in
                fields
                    .into_iter()
                    .chain(["/score/held_after", "/hold/0/before/reward", "/epoch"])
            {
                let mut copy = c.clone();
                *copy.pointer_mut(path).context("evidence field")? = json!(999999);
                ensure!(verify(&copy).is_err(), "{name} {path}");
            }
        }
    }
    Ok(())
}
