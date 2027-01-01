use super::*;

#[test]
#[ignore = "Ink Pinball source generation, visible control, upgrade and rollback"]
fn h10_ink() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("pet-ink-{}", token()?));
    let mut s = Store::at(dir.join("HaiyuePetMini/game-depot"))?;
    let kits = Path::new("dist/game-kits");
    let id = "local.ink";
    let actor = "whale";
    let ai = std::env::var("PET_INK_CODEX").as_deref() == Ok("1");
    let first = if ai {
        s.submit_with(kits, id, actor, Some(crate::game_session::codex_fields))?
    } else {
        s.submit(kits, id, actor)?
    };
    let receipt = json!(first);
    let d = &receipt["development"];
    println!("{}\nformula {}", first.summary(), d["formula"]);
    ensure!(d["assisted"] == ai && d["programs"].as_array().unwrap().len() == 4);
    ensure!(s.approve_ticket(&first, "maple").is_err());
    let r = s.approve_ticket(&first, actor)?;
    let p = s.package(&r.hash)?;
    fs::write(
        "evidence/h10-generated.ts",
        p.manifest["ranker"]["adapter"]["source"]
            .as_str()
            .context("source")?,
    )?;
    drop(p);
    let before = world_session(&s, &r, actor, "[1, 0, 0]", true, 12.)?;
    let next = s.submit(kits, id, actor)?;
    println!("{}", next.summary());
    let up = s.approve_ticket(&next, actor)?;
    let after = world_session(&s, &up, actor, "[1, 1, 0]", false, 12.)?;
    let other = world_session(&s, &up, "maple", "[1, 0, 0]", false, 12.)?;
    let skills = s.learned_skills(actor)?;
    ensure!(skills.len() == 2 && s.learned_skills("maple")?.is_empty());
    let review = s.review_play(actor, None)?;
    println!("{review}");
    ensure!(review.contains("近 2 局"));
    s.select(Some(id), true)?;
    ensure!(
        s.selected()?.unwrap().hash == r.hash && s.review_play(actor, None)?.contains("近 1 局")
    );
    s.remove(id)?;
    ensure!(s.learned_skills(actor)?.is_empty());
    fs::write(
        "evidence/h10-ink.json",
        serde_json::to_vec_pretty(
            &json!({"development":d,"initial":receipt["score"],"upgrade":json!(next)["score"],"before":before,"after":after,"other":other,"review":review,"skills":skills}),
        )?,
    )?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
#[ignore = "real repeated battles, automatic proposal without human correction"]
fn h10_study() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("pet-practice-{}", token()?));
    let root = dir.join("HaiyuePetMini/game-depot");
    let mut s = Store::at(root.clone())?;
    let kits = Path::new("dist/game-kits");
    let actor = "whale";
    let id = "local.strike";
    let first = s.submit(kits, id, actor)?;
    let r = s.approve_ticket(&first, actor)?;
    s.review_play(actor, Some(true))?;
    let a = world_session(&s, &r, actor, "[1, 0, 0]", false, 30.)?;
    println!("{}", s.review_play(actor, None)?);
    ensure!(s.pending(id, actor)?.is_none() && practice::lesson(&s.db, &r.hash, actor).is_err());
    drop(s);
    let mut s = Store::at(root)?;
    let b = world_session(&s, &r, actor, "[1, 0, 0]", false, 30.)?;
    println!("{}", s.review_play(actor, None)?);
    let lesson = practice::lesson(&s.db, &r.hash, actor)?;
    println!("lesson {}", lesson.proof);
    ensure!(lesson.rows.len() == 2 && s.review_play("maple", None)?.contains("近 0 局"));
    let now = Instant::now();
    let t = loop {
        if let Some(t) = s.pending(id, actor)? {
            break t;
        }
        ensure!(
            now.elapsed() < Duration::from_secs(42),
            "no auto proposal, {}",
            s.last()
        );
        thread::sleep(Duration::from_millis(180));
    };
    println!("auto {}", t.summary());
    ensure!(s.selected()?.unwrap().hash == r.hash && s.approve_ticket(&t, "maple").is_err());
    let up = s.approve_ticket(&t, actor)?;
    let upgraded = world_session(&s, &up, actor, "[1, 1, 0]", false, 90.)?;
    let review = s.review_play(actor, None)?;
    println!("{review}");
    ensure!(review.contains("近 3 局") && s.pending(id, actor)?.is_none());
    let skills = s.learned_skills(actor)?;
    ensure!(skills.len() == 2);
    let transfer = s.submit(kits, "local.ink", actor)?;
    println!("transfer {}", transfer.summary());
    let detail = json!(transfer)["development"]["transfer"].clone();
    ensure!(detail["accepted"] == true);
    s.discard("local.ink", actor)?;
    s.revert(actor, true)?;
    ensure!(s.review_play(actor, None)?.contains("近 0 局") && s.learned_skills(actor)?.is_empty());
    s.select(Some(id), true)?;
    ensure!(s.review_play(actor, None)?.contains("近 0 局"));
    s.remove(id)?;
    ensure!(s.db.query_row("SELECT count(*) FROM practice", [], |r| r.get::<_, i32>(0))? == 0);
    fs::write(
        "evidence/h10-study.json",
        serde_json::to_vec_pretty(
            &json!({"sessions":[a,b],"upgraded":upgraded,"review":review,"evidence":lesson.proof,"upgrade":json!(t)["score"],"skills":skills,"transfer":detail}),
        )?,
    )?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
#[ignore = "real approved donor and combined warm-start comparison in Ink Pinball"]
fn combined_transfer() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("pet-combo-{}", token()?));
    let mut s = Store::at(dir.join("HaiyuePetMini/game-depot"))?;
    let kits = Path::new("dist/game-kits");
    let actor = "whale";
    let first = s.submit(kits, "local.strike", actor)?;
    let r = s.approve_ticket(&first, actor)?;
    world_session(&s, &r, actor, "[1, 0, 0]", true, 12.)?;
    let next = s.submit(kits, "local.strike", actor)?;
    s.approve_ticket(&next, actor)?;
    let candidate = s.submit(kits, "local.ink", actor)?;
    let detail = json!(candidate)["development"]["transfer"].clone();
    println!("comparison {detail}");
    ensure!(
        detail["accepted"] == true
            && detail["attempts"].as_array().is_some_and(|a| a.len() == 2)
            && detail["attempts"][1]["timing_source"] == "lead"
    );
    let ink = s.approve_ticket(&candidate, actor)?;
    let mini = Path::new("dist/HaiyuePetMini.exe").canonicalize()?;
    child(&mini, &dir, &["--play-check", "水墨弹球"], true)?;
    let result = world_session(&s, &ink, actor, "[1, 0, 0]", false, 12.)?;
    ensure!(s.learned_skills("maple")?.is_empty());
    s.remove("local.ink")?;
    s.remove("local.strike")?;
    fs::write(
        "evidence/h10-combo.json",
        serde_json::to_vec_pretty(&json!({"comparison":detail,"play":result}))?,
    )?;
    drop(s);
    ensure!(dir.parent() == Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(dir)?;
    Ok(())
}
