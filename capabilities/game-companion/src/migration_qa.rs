use super::*;
const KITS: &str = "dist/game-kits";

fn weights(s: &Store, r: &Route, actor: &str) -> Result<String> {
    let v = candidates::settings(&s.db, &r.hash, actor)?;
    let w = if v.is_null() {
        s.package(&r.hash)?.manifest["ranker"]["base"]["weights"].clone()
    } else {
        v["weights"].clone()
    };
    Ok(w.to_string().replace(",", ", "))
}
fn history(label: &str, name: &str, learn: bool) -> Result<()> {
    let (dir, root, mut s, _) = race_fixture()?;
    let actor = "whale";
    let old = candidates::archive::restore(&mut s, label, name, learn)?;
    let before = s.versions(&old, actor)?;
    let expect = weights(&s, &old, actor)?;
    let id = &old.id;
    let a = world_session(&s, &old, actor, &expect, false, 16.)?;
    let mut record = json!({"archive":label,"id":id,"before":before,"digest":old.hash,"play":a});
    if label == "H15" && name != "arena" {
        // These two binaries have not changed. Roll back the historical policy only.
        s.select(Some(id), true)?;
        let back = s.selected()?.unwrap();
        ensure!(s.versions(&back, actor)?.0 == before.0 && s.versions(&back, actor)?.1 != before.1);
        record["rollback"] = json!(world_session(
            &s,
            &back,
            actor,
            &weights(&s, &back, actor)?,
            false,
            16.
        )?);
    } else {
        let candidate = s.submit(Path::new(KITS), id, actor)?;
        println!("{}", candidate.summary());
        ensure!(json!(candidate)["development"]["kind"] == "runtime");
        ensure!(
            s.pending(id, "whale/B")?.is_none() && s.approve_ticket(&candidate, "maple").is_err()
        );
        let next = s.approve_ticket(&candidate, actor)?;
        drop(s);
        s = Store::at(root)?;
        let after = s.versions(&next, actor)?;
        ensure!(before.0 != after.0 && before.1 == after.1 && weights(&s, &next, actor)? == expect);
        ensure!(
            s.versions(&next, "maple")?.1 == "1.0.0" && s.versions(&next, "whale/A")?.1 == "1.0.0"
        );
        ensure!(s.review_play(actor, None)?.contains("近 1 局"));
        record["ticket"] = json!(candidate);
        record["after"] = json!(after);
        if learn {
            s.review_play(actor, Some(true))?;
        }
        record["upgraded"] = json!(world_session(&s, &next, actor, &expect, false, 16.)?);
        if learn {
            ensure!(s.pending(id, actor)?.is_none());
            record["second"] = json!(world_session(&s, &next, actor, &expect, false, 16.)?);
            let t = await_candidate(&s, id, actor)?;
            let learned = s.approve_ticket(&t, actor)?;
            let version = s.versions(&learned, actor)?;
            ensure!(version.0 == after.0 && version.1 != after.1);
            record["learned"] = json!(version);
            record["evidence"] = json!(t);
            record["newPlay"] = json!(world_session(
                &s,
                &learned,
                actor,
                &weights(&s, &learned, actor)?,
                false,
                16.
            )?);
            s.select(Some(id), true)?;
            let back = s.selected()?.unwrap();
            ensure!(back.hash == next.hash && s.versions(&back, actor)? == after);
            record["rollback"] = json!(back.hash);
        } else {
            s.select(Some(id), true)?;
            let back = s.selected()?.unwrap();
            ensure!(back.hash == old.hash && s.versions(&back, actor)? == before);
            record["rollback"] = json!(world_session(&s, &back, actor, &expect, false, 16.)?);
        }
    }
    fs::write(
        format!("evidence/h15a/{label}-{name}.json"),
        serde_json::to_vec_pretty(&record)?,
    )?;
    println!("PASS {label} {name} original digest, playback and rollback");
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
#[ignore = "old Windows runtime and approved weights"]
fn h14_arena() -> Result<()> {
    history("H14", "arena", false)
}
#[test]
#[ignore = "old cube controller"]
fn h14_cube() -> Result<()> {
    history("H14", "cube", false)
}
#[test]
#[ignore = "H15 runtime patch then autonomous policy training"]
fn h15_arena() -> Result<()> {
    history("H15", "arena", true)
}
#[test]
#[ignore = "historical policy rollback"]
fn h15_cube() -> Result<()> {
    history("H15", "cube", false)
}
#[test]
#[ignore = "historical policy rollback"]
fn h15_paper() -> Result<()> {
    history("H15", "paper", false)
}

#[test]
#[ignore = "archived kit and SQLite write lock"]
fn scope_and_retry() -> Result<()> {
    let (dir, root, mut s, _) = race_fixture()?;
    let route = candidates::archive::restore(&mut s, "H15", "paper", false)?;
    let id = route.id.as_str();
    let (a, b) = ("whale/A", "whale/B");
    s.review_play(a, Some(true))?;
    ensure!(
        s.review_play(b, None)?.contains("关闭")
            && s.review_play("maple/A", None)?.contains("关闭")
    );
    s.record(Some(a), id, &route.hash, "私有", "a-only")?;
    ensure!(s.last_for(a).contains("a-only") && !s.last_for(b).contains("a-only"));
    let mut play = Session::from_store(
        Store::at(root.clone())?,
        route.clone(),
        a.into(),
        Arc::default(),
    )?;
    let sample = || {
        practice::Round::parse(
            &json!({"score":140,"auto":360,"details":{"wins":2,"losses":0},
            "feedback":{"key":"frame","actions":[[0,0,2],[32,2,1],[32,8,0]],"reward":[0,32,32]}}),
        )
    };
    play.practice = sample();
    let lock =
        s.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    ensure!(play.finish_play().is_err() && play.practice.is_some());
    lock.rollback()?;
    play.finish_play()?;
    play.practice = sample();
    play.finish_play()?;
    drop(play);
    ensure!(
        s.review_play(a, None)?.contains("近 1 局") && s.review_play(b, None)?.contains("近 0 局")
    );
    let file: Value = serde_json::from_slice(&fs::read("evidence/h15-paper.json")?)?;
    let mut t = file["upgrade"].clone();
    t["actor"] = json!(a);
    t["generation"] = json!(route.generation);
    t["prior"] = json!(route.hash);
    let revision = practice::current_revision(&s.db, &route.hash, a)?.unwrap();
    t["revision"] = json!(revision);
    s.db.execute(
        "INSERT INTO pending VALUES(?,?,?,?)",
        params![t["key"].as_str(), id, a, t.to_string()],
    )?;
    ensure!(s.pending(id, a)?.is_some() && s.pending(id, b)?.is_none());
    s.db.execute(
        "INSERT INTO study(hash,actor,revision) VALUES(?,?,?)",
        params![route.hash, a, revision],
    )?;
    s.db.execute("INSERT INTO practice(hash,actor,origin,data) SELECT hash,actor,origin,data FROM practice WHERE hash=? AND actor=?",[&route.hash,a])?;
    ensure!(s.pending(id, a)?.is_none());
    ensure!(s.db.query_row(
        "SELECT due>0 AND lease=0 AND revision<>? FROM study WHERE hash=? AND actor=?",
        params![revision, route.hash, a],
        |r| r.get::<_, bool>(0)
    )?);
    s.record(Some(b), id, &route.hash, "私有", "b-only")?;
    s.revert(a, true)?;
    ensure!(s.last_for(b).contains("b-only") && !s.last_for(a).contains("a-only"));
    ensure!(s.db.query_row("SELECT NOT EXISTS(SELECT 1 FROM journal WHERE actor=?1) AND NOT EXISTS(SELECT 1 FROM practice WHERE actor=?1)",[a],|r|r.get::<_,bool>(0))?);
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    println!(
        "PASS SQLite busy retry, session deduplication, scoped preferences, logs, evidence expiry and erasure"
    );
    Ok(())
}
#[test]
#[ignore = "run after real arena journey"]
fn protected_team() -> Result<()> {
    let file: Value = serde_json::from_slice(&fs::read("evidence/h15a/arena.json")?)?;
    let d = &file["upgrade"]["development"];
    let c = &d["calibration"];
    let ctx = &d["context"];
    let old = serde_json::from_value(ctx["incumbent"].clone())?;
    let run = |x: &Value| arena::verify_team(x, &old, ctx);
    ensure!(c["teamVersion"] == 2 && run(c).is_ok());
    let mut drop_guard = c.clone();
    drop_guard["team"].as_array_mut().unwrap().pop();
    ensure!(run(&drop_guard).is_err());
    for case in ["dead", "health", "tail"] {
        let mut bad = c.clone();
        let row = bad["team"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|v| v["before"]["health"] == 100 && v["before"]["reward"].as_i64().unwrap() > 500)
            .unwrap();
        let v = &mut row["after"];
        match case {
            "dead" => v["health"] = json!(0),
            "health" => v["health"] = json!(76),
            _ => {
                v["hits"] = json!(0);
                v["kills"] = json!(0);
            }
        }
        let n = |k: &str| v[k].as_i64().unwrap();
        v["reward"] =
            json!(40 * n("hits") + 160 * n("kills") + 2 * n("health") + n("ally") - n("shots"));
        let err = run(&bad).err().context("regression passed")?;
        ensure!(err.to_string().contains("独立队友场景"), "{err}");
    }
    Ok(())
}
