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
fn block(s: &mut Store, r: &Route, new: &str, old: &str) -> Result<Value> {
    let prior_revision = practice::current_revision(&s.db, &r.hash, A)?;
    let mut games = vec![];
    ensure!(research::running(&s.db, &r.hash, A)?);
    ensure!(!research::running(&s.db, &r.hash, "whale/A")?);
    for (i, w) in [new, old, old, new].into_iter().enumerate() {
        *s = Store::at(s.base.clone())?;
        ensure!(s.pending(&r.id, A)?.is_none());
        ensure!(research::trial(&s.db, &r.hash, A)?.rows.len() == i);
        games.push(play(s, r, w)?);
        let status = s.research_status(A)?;
        println!("{status}");
        ensure!(research::trial(&s.db, &r.hash, A)?.rows.len() == i + 1);
    }
    let t = research::trial(&s.db, &r.hash, A)?;
    ensure!(t.state != 0 && !research::running(&s.db, &r.hash, A)?);
    ensure!(practice::current_revision(&s.db, &r.hash, A)? == prior_revision);
    Ok(
        json!({"games":games,"state":t.state,"result":t.label(),"rows":t.rows,"safety":t.safety,"baseline":t.version,"delta":[t.delta(0),t.delta(1)]}),
    )
}
fn run(s: &mut Store, name: &str) -> Result<()> {
    let id = format!("local.{name}");
    let kits = Path::new("dist/game-kits");
    let first = s.submit(kits, &id, A)?;
    let base = s.approve_ticket(&first, A)?;
    s.compare(A, true)?;
    let old = json!(first)["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    let one = play(s, &base, &old)?;
    if name != "arena" {
        s.rate_play(A, 2)?;
    }
    s.review_play(A, Some(true))?;
    let two = play(s, &base, &old)?;
    let next = await_candidate(s, &id, A)?;
    println!("{}", next.summary());
    let w = json!(next)["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    ensure!(w != old && s.approve_ticket(&next, "maple").is_err());
    let up = s.approve_ticket(&next, A)?;
    let test = block(s, &up, &w, &old)?;
    let mut result = json!({"initial":first,"upgrade":next,"before":[one,two],"trial":test,"status":s.research_status(A)?});
    let path = format!("evidence/h17/{name}.json");
    fs::write(&path, serde_json::to_vec_pretty(&result)?)?;
    if name == "cube" {
        ensure!(test["state"] == 1);
        // Make the genuinely weaker approved program current. Do not inject outcomes.
        let e = s
            .editions(&up)?
            .into_iter()
            .find(|e| e.hash == base.hash)
            .unwrap();
        s.switch_edition(&e, A, false)?;
        let back = s.selected()?.unwrap();
        result["nomination"] = json!(s.nominate(A)?);
        let reverse = block(s, &back, &old, &w)?;
        ensure!(reverse["state"] == 2 && library::source(&s.db, &back.hash, A)? == up.hash);
        ensure!(library::source(&s.db, &back.hash, "maple")? == back.hash);
        ensure!(s.selected()?.unwrap().hash == base.hash);
        result["reverse"] = reverse;
        result["protected"] = json!(play(s, &back, &w)?);
        let e = s
            .editions(&back)?
            .into_iter()
            .find(|e| e.hash == back.hash)
            .unwrap();
        s.switch_edition(&e, A, true)?;
        ensure!(library::source(&s.db, &back.hash, A)? == base.hash);
        fs::write(&path, serde_json::to_vec_pretty(&result)?)?;
    }
    Ok(())
}
#[test]
#[ignore = "H17 Windows crossover and automatic personal rollback"]
fn games() -> Result<()> {
    let (dir, root, mut s, _) = race_fixture()?;
    println!("Isolated fixture {}", dir.display());
    fs::write("evidence/h17/active.txt", root.to_string_lossy().as_bytes())?;
    for name in ["cube", "paper", "arena"] {
        run(&mut s, name)?;
        s = Store::at(root.clone())?;
        ensure!(!s.db.prepare("PRAGMA foreign_key_check")?.exists([])?);
    }
    let p = research::profile(&s.db, A)?;
    ensure!(p.games == 3 && p.rounds == 23 && research::profile(&s.db, "whale/A")?.rounds == 0);
    println!("PASS {}", p.label());
    ensure!(s.db.query_row("PRAGMA integrity_check", [], |q| q.get::<_, String>(0))? == "ok");
    // Retain the isolated desktop fixture for the dashboard capture.
    fs::write(
        "evidence/h17/fixture.txt",
        root.to_string_lossy().as_bytes(),
    )?;
    Ok(())
}

#[test]
#[ignore = "capture native study dashboard after h17::games"]
fn dashboard() -> Result<()> {
    let root = PathBuf::from(fs::read_to_string("evidence/h17/fixture.txt")?.trim());
    ensure!(
        root.ends_with("HaiyuePetMini/game-depot")
            && root.starts_with(std::env::temp_dir())
            && root.join("providers.db").is_file()
    );
    let s = Store::at(root)?;
    growth::capture_research(&s, A, "local.paper", "evidence/h17/profile.png")?;
    for id in ["arena", "cube", "paper"] {
        growth::capture_research(
            &s,
            A,
            &format!("local.{id}"),
            &format!("evidence/h17/{id}.png"),
        )?;
    }
    Ok(())
}
