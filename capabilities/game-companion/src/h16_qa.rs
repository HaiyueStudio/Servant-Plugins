use super::*;
const A: &str = "whale";
fn finish(dir: PathBuf, s: Store, name: &str, record: Value) -> Result<()> {
    ensure!(s.db.query_row("PRAGMA integrity_check", [], |q| q.get::<_, String>(0))? == "ok");
    ensure!(!s.db.prepare("PRAGMA foreign_key_check")?.exists([])?);
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    fs::write(
        format!("evidence/h16/{name}.json"),
        serde_json::to_vec_pretty(&record)?,
    )?;
    Ok(())
}

#[test]
#[ignore = "real H15 cube executables and policies"]
fn archive_cube() -> Result<()> {
    let (dir, root, mut s, _) = race_fixture()?;
    let r = candidates::archive::restore(&mut s, "H15", "cube", false)?;
    let list = s.editions(&r)?;
    ensure!(list.len() == 3 && list[1].version == "1.1.0");
    ensure!(s.rate_play(A, 1).is_err());
    let current = world_session(&s, &r, A, "[12, 3, 8]", false, 16.)?;
    s.rate_play(A, 1)?;
    s.switch_edition(&list[1], A, true)?;
    drop(s);
    let mut s = Store::at(root)?;
    ensure!(s.versions(&r, A)?.1 == "1.1.0" && s.versions(&r, "whale/A")?.1 == "1.0.0");
    ensure!(s.rate_play(A, 1).is_err());
    let borrowed = world_session(&s, &r, A, "[10, 1, 8]", false, 16.)?;
    ensure!(s.rate_play(A, 2)?.contains("近 1 局"));
    ensure!(s.rate_play("maple", 2).is_err());
    let other = world_session(&s, &r, "maple", "[6, 1, 0]", false, 16.)?;
    s.rate_play("maple", 1)?;
    s.switch_edition(&list[0], A, true)?;
    ensure!(s.versions(&r, A)?.1 == "1.2.0");
    s.switch_edition(&list[2], A, false)?;
    ensure!(s.switch_edition(&list[1], A, false).is_err());
    let base = s.selected()?.unwrap();
    ensure!(library::highest(&s.db, &base.id, [1, 0, 0], false)? == [1, 2, 0]);
    let restored = world_session(&s, &base, A, "[6, 1, 0]", false, 16.)?;
    let back = s.editions(&base)?;
    s.switch_edition(&back[0], A, false)?;
    growth::check_profile_page(&s, A, 3, false)?;
    let status = s.review_play(A, None)?;
    println!("{status}");
    ensure!(status.contains("跨版本累计 3 局") && status.contains("近 1 局"));
    s.revert(A, true)?;
    ensure!(
        s.review_play(A, None)?.contains("跨版本累计 0 局")
            && s.review_play("maple", None)?.contains("跨版本累计 1 局")
    );
    s.remove(&r.id)?;
    ensure!(
        s.db.query_row("SELECT count(*) FROM player_round", [], |q| q
            .get::<_, i64>(0))?
            == 0
    );
    finish(
        dir,
        s,
        "cube",
        json!({"current":current,"borrowed":borrowed,"maple":other,"restored":restored,"summary":status}),
    )
}
#[test]
#[ignore = "real WebGPU arena, scripted player ratings and offline learning"]
fn arena_feedback() -> Result<()> {
    let (dir, root, mut s, _) = race_fixture()?;
    let id = "local.arena";
    let kits = Path::new("dist/game-kits");
    let initial = s.submit(kits, id, A)?;
    let r = s.approve_ticket(&initial, A)?;
    let one = world_session(&s, &r, A, "[1, 0, 0]", false, 16.)?;
    s.rate_play(A, 1)?;
    let two = world_session(&s, &r, A, "[1, 0, 0]", false, 16.)?;
    s.rate_play(A, 1)?;
    let paused = s.review_play(A, Some(true))?;
    ensure!(paused.contains("连续两局好评"));
    training::train(&mut s, A, kits)?;
    ensure!(s.pending(id, A)?.is_none());
    s.rate_play(A, 3)?;
    let v = player::revision(&s.db, id, A)?;
    s.rate_play(A, 3)?;
    ensure!(player::revision(&s.db, id, A)? == v);
    drop(s);
    let mut s = Store::at(root)?;
    ensure!(academy::options(&s, Some(&r.hash), A, id)?["signal"]["weights"][2] == 2);
    training::train(&mut s, A, kits)?;
    println!("{} {}", s.last_for(A), s.review_play(A, None)?);
    let t = s.pending(id, A)?.context("expected candidate")?;
    ensure!(json!(t)["development"]["feedbackRevision"] == v);
    s.rate_play(A, 0)?;
    ensure!(s.approve_ticket(&t, A).is_err() && s.pending(id, A)?.is_none());
    s.rate_play(A, 3)?;
    training::train(&mut s, A, kits)?;
    let t = s.pending(id, A)?.context("expected replacement")?;
    let next = s.approve_ticket(&t, A)?;
    let w = json!(t)["score"]["program"]["weights"]
        .to_string()
        .replace(",", ", ");
    let play = world_session(&s, &next, A, &w, false, 16.)?;
    let status = s.review_play(A, None)?;
    println!("{status}");
    ensure!(status.contains("跨版本累计 3 局") && status.contains("今日研究 2/3"));
    finish(
        dir,
        s,
        "arena",
        json!({"first":one,"second":two,"paused":paused,"ticket":t,"learned":play,"summary":status}),
    )
}

#[test]
#[ignore = "real H15 paper pinball, strategy isolation and quarantine"]
fn paper_library() -> Result<()> {
    let (dir, root, mut s, _) = race_fixture()?;
    let r = candidates::archive::restore(&mut s, "H15", "paper", false)?;
    let list = s.editions(&r)?;
    ensure!(list.len() == 2);
    let first = world_session(&s, &r, A, "[2, 11, 0]", false, 16.)?;
    s.rate_play(A, 1)?;
    s.switch_edition(&list[1], A, true)?;
    let prior = world_session(&s, &r, A, "[1, 0, 12]", false, 16.)?;
    ensure!(s.rate_play(A, 3).is_err());
    s.rate_play(A, 2)?;
    ensure!(s.rate_play("whale/other", 2).is_err());
    drop(s);
    let mut s = Store::at(root)?;
    growth::check_profile_page(&s, A, 2, true)?;
    let history = s.strategy_history(A)?;
    println!("{history}");
    ensure!(
        history.contains("好评 1")
            && history.contains("需改进 1")
            && !s.strategy_history("whale/other")?.contains("好评 1")
    );
    s.switch_edition(&list[0], A, true)?;
    s.db.execute("UPDATE builds SET bad=1 WHERE hash=?", [&list[1].hash])?;
    ensure!(
        s.editions(&r)?.len() == 1
            && s.switch_edition(&list[1], A, true).is_err()
            && s.switch_edition(&list[1], A, false).is_err()
    );
    finish(
        dir,
        s,
        "paper",
        json!({"current":first,"borrowed":prior,"history":history}),
    )
}
