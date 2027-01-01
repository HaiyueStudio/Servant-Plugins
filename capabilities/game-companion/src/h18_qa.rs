use super::*;
const A: &str = "whale";
fn play(s: &Store, r: &Route, w: &str) -> Result<String> {
    let duration = match r.id.as_str() {
        "local.arena" => 16.,
        "local.cube" => 11.,
        _ => 14.,
    };
    world_session(s, r, A, w, false, duration)
}

fn root(name: &str) -> Result<PathBuf> {
    let p = PathBuf::from(fs::read_to_string(format!("evidence/h18/{name}-fixture.txt"))?.trim());
    ensure!(
        p.ends_with("HaiyuePetMini/game-depot")
            && p.starts_with(std::env::temp_dir())
            && p.join("providers.db").is_file()
    );
    Ok(p)
}
fn run(name: &str) -> Result<()> {
    let (_, path, mut s, _) = race_fixture()?;
    fs::write(
        format!("evidence/h18/{name}-fixture.txt"),
        path.to_string_lossy().as_bytes(),
    )?;
    let id = format!("local.{name}");
    let kits = Path::new("dist/game-kits");
    let first = s.submit(kits, &id, A)?;
    let base = s.approve_ticket(&first, A)?;
    s.long_study(A)?;
    let old = json!(first)["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    let one = play(&s, &base, &old)?;
    let two = play(&s, &base, &old)?;
    let x = adaptive::axes(&s.db, &id, A)?;
    println!("axes {x:?}");
    ensure!(x.n == 2 && adaptive::axes(&s.db, &id, "whale/A")?.n == 0);
    let prompt = adaptive::ask(&mut s.db, A)?.context("应主动询问")?;
    ensure!(adaptive::ask(&mut s.db, A)?.is_none());
    let response = s.play_preference(A, if name == "paper" { 3 } else { 2 })?;
    s.review_play(A, Some(true))?;
    let mut attempts = vec![];
    for _ in 0..3 {
        let options = academy::options(&s, Some(&base.hash), A, &id)?;
        training::train(&mut s, A, kits)?;
        println!("{} {}", options, s.last());
        attempts.push(json!({"input":options,"message":s.last()}));
        fs::write(
            format!("evidence/h18/{name}-search.json"),
            serde_json::to_vec_pretty(&attempts)?,
        )?;
        if s.pending(&id, A)?.is_some() {
            break;
        }
        // Shorten only the wall-clock wait for eligible work, preserving attempts, quotas and seeds.
        ensure!(
            s.db.execute(
                "UPDATE study SET due=unixepoch() WHERE hash=? AND actor=? AND due>0 AND lease=0",
                [&base.hash, A]
            )? == 1,
            "没有下一轮研究"
        );
        s = Store::at(path.clone())?;
    }
    let next = s.pending(&id, A)?.context("未生成候选")?;
    let w = json!(next)["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    println!("{}", next.summary());
    ensure!(w != old && s.approve_ticket(&next, "maple").is_err());
    let up = s.approve_ticket(&next, A)?;
    ensure!(research::running(&s.db, &up.hash, A)?);
    let data = json!({"search":attempts,"initial":first,"upgrade":next,"before":[one,two],"old":old,"new":w,"prompt":prompt,"reply":response,"axes":x,"games":[],"blocks":[]});
    fs::write(
        format!("evidence/h18/{name}.json"),
        serde_json::to_vec_pretty(&data)?,
    )?;
    resume(name, 4)
}
fn resume(name: &str, to: usize) -> Result<()> {
    let file = format!("evidence/h18/{name}.json");
    let mut result: Value = serde_json::from_slice(&fs::read(&file)?)?;
    let path = root(name)?;
    for i in result["games"].as_array().unwrap().len()..to {
        let s = Store::at(path.clone())?;
        let r = s.selected()?.unwrap();
        let t = research::trial(&s.db, &r.hash, A)?;
        ensure!(t.rows.len() == i % 4 && t.state == 0);
        let w = result[if matches!(i % 4, 0 | 3) { "new" } else { "old" }]
            .as_str()
            .unwrap();
        let msg = play(&s, &r, w)?;
        println!("{name} {i} {msg}");
        let next = research::trial(&s.db, &r.hash, A)?;
        let stat = confidence::stats(&s.db, next.id)?.context("长期记录")?;
        ensure!(adaptive::axes(&s.db, &r.id, A)?.n == i as i64 + 3);
        result["games"].as_array_mut().unwrap().push(json!(msg));
        result["status"] = json!(s.research_status(A)?);
        if i % 4 == 3 {
            println!("{}", stat.label());
            result["blocks"]
                .as_array_mut()
                .unwrap()
                .push(json!({"metrics":stat,"state":next.state,"safety":next.safety}));
            ensure!((i == 11) == (next.state != 0));
            if i == 11 {
                let mut reopened = Store::at(path.clone())?;
                let (_, reply) = reopened.next_cheer(A)?.context("缺少结论通知")?;
                ensure!(reopened.next_cheer(A)?.is_none());
                result["conclusion"] = json!(reply);
            }
        }
        let mut q=s.db.prepare("SELECT n,score,clean,auto,human,shared,commands,actions,source FROM player_round JOIN participation USING(n) WHERE provider=? AND actor=? ORDER BY n")?;
        let rows=q.query_map([&r.id,A],|q|Ok(json!({"n":q.get::<_,i64>(0)?,"score":q.get::<_,i64>(1)?,"clean":q.get::<_,bool>(2)?,"frames":q.get::<_,i64>(3)?,"human":q.get::<_,i64>(4)?,"shared":q.get::<_,i64>(5)?,"commands":q.get::<_,i64>(6)?,"actions":q.get::<_,i64>(7)?,"source":q.get::<_,String>(8)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        ensure!(rows.len() == i + 3);
        result["rows"] = json!(rows);
        result["after"] = json!(adaptive::axes(&s.db, &r.id, A)?);
        fs::write(&file, serde_json::to_vec_pretty(&result)?)?;
        ensure!(!s.db.prepare("PRAGMA foreign_key_check")?.exists([])?);
    }
    Ok(())
}
#[test]
#[ignore]
fn games_cube() -> Result<()> {
    run("cube")
}
#[test]
#[ignore]
fn games_arena() -> Result<()> {
    run("arena")
}
#[test]
#[ignore]
fn games_paper() -> Result<()> {
    run("paper")
}
#[test]
#[ignore]
fn extend_cube() -> Result<()> {
    resume("cube", 12)
}
#[test]
#[ignore]
fn extend_arena() -> Result<()> {
    resume("arena", 12)
}
#[test]
#[ignore]
fn extend_paper() -> Result<()> {
    resume("paper", 12)
}
#[test]
#[ignore]
fn dashboard() -> Result<()> {
    for n in ["cube", "paper", "arena"] {
        let s = Store::at(root(n)?)?;
        growth::capture_research(
            &s,
            A,
            &format!("local.{n}"),
            &format!("evidence/h18/{n}.png"),
        )?;
        if n == "arena" {
            growth::capture_research(&s, A, "local.arena", "evidence/h18/profile.png")?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs the original H17 desktop snapshot"]
fn migration() -> Result<()> {
    let source = PathBuf::from(fs::read_to_string("evidence/h17/fixture.txt")?.trim());
    ensure!(
        source.ends_with("HaiyuePetMini/game-depot") && source.starts_with(std::env::temp_dir())
    );
    let dir = std::env::temp_dir().join(format!("pet-legacy-{}", token()?));
    fs::create_dir(&dir)?;
    regular(&source.join("providers.db"), false)?;
    fs::copy(source.join("providers.db"), dir.join("providers.db"))?;
    let mut s = Store::at(dir.clone())?;
    let hashes =
        s.db.prepare("SELECT hash FROM builds WHERE provider IN ('local.cube','local.arena','local.paper') OR hash IN (SELECT current FROM providers)")?
            .query_map([], |q| q.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
    for hash in hashes {
        check_hash(&hash)?;
        regular(&source.join(&hash), true)?;
        fs::create_dir(dir.join(&hash))?;
        for name in ["plugin.json", "game-runtime.exe"] {
            let src = source.join(&hash).join(name);
            regular(&src, false)?;
            fs::copy(&src, dir.join(&hash).join(name))?;
        }
        s.package(&hash)?;
    }
    let mut evidence = vec![];
    for id in ["local.cube", "local.paper", "local.arena"] {
        s.select(Some(id), false)?;
        let r = s.selected()?.unwrap();
        let before = s.versions(&r, A)?;
        let source = library::source(&s.db, &r.hash, A)?;
        let pinned = source != r.hash;
        let program = candidates::settings(&s.db, &source, A)?;
        let profile = research::profile(&s.db, A)?;
        ensure!(adaptive::axes(&s.db, id, A)?.n == 0);
        let t = s.submit(Path::new("dist/game-kits"), id, A)?;
        ensure!(json!(t)["development"]["kind"] == "runtime");
        let new = s.approve_ticket(&t, A)?;
        let after = s.versions(&new, A)?;
        ensure!(before.0 != after.0 && before.1 == after.1);
        let effective = library::source(&s.db, &new.hash, A)?;
        ensure!((!pinned && effective == new.hash) || (pinned && effective == source));
        ensure!(program == candidates::settings(&s.db, &effective, A)?);
        ensure!(profile.lifetime == research::profile(&s.db, A)?.lifetime);
        let mut live = Value::Null;
        if pinned {
            ensure!(s.long_study(A).is_err() && player::paused(&s.db, &new.hash, A)?);
            let w = if program.is_null() {
                s.package(&new.hash)?.manifest["ranker"]["base"]["weights"].clone()
            } else {
                program["weights"].clone()
            };
            live = json!(play(&s, &new, &w.to_string().replace(",", ", "))?);
            ensure!(library::source(&s.db, &new.hash, "maple")? == new.hash);
        } else {
            s.long_study(A)?;
        }
        ensure!(!research::running(&s.db, &new.hash, A)?);
        s.compare(A, false)?;
        s.select(Some(id), true)?;
        let back = s.selected()?.unwrap();
        ensure!(s.versions(&back, A)? == before && back.hash == r.hash);
        evidence.push(json!({"id":id,"before":before,"after":after,"rolled_back":r.hash,"policy":program,"pinned":pinned,"live":live,"lifetime":profile.lifetime,"replay":json!(t)["development"]["validation"]}));
        fs::write(
            "evidence/h18/migration.json",
            serde_json::to_vec_pretty(&evidence)?,
        )?;
    }
    ensure!(!s.db.prepare("PRAGMA foreign_key_check")?.exists([])?);
    drop(s);
    fs::remove_dir_all(dir)?;
    Ok(())
}
