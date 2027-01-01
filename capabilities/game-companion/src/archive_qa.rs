//! Test-only reader of archived packages. Never synthesize or carry over missing play rows.
use super::*;
pub(in crate::depot) fn restore(
    s: &mut Store,
    label: &str,
    game: &str,
    first: bool,
) -> Result<Route> {
    let file: Value = serde_json::from_slice(&fs::read(format!(
        "evidence/{}-{game}.json",
        label.to_ascii_lowercase()
    ))?)?;
    let tickets: Vec<Ticket> = serde_json::from_value(if game == "cube" {
        file["versions"].clone()
    } else {
        json!([file["initial"], file["upgrade"]])
    })?;
    let base = &tickets[0].score.program;
    let features = match game {
        "arena" => ["tempo", "expression", "operand"],
        "cube" => ["front", "back", "order"],
        "paper" => ["actuator", "lead", "height"],
        _ => bail!("fixture"),
    };
    for t in &tickets {
        check_hash(&t.digest)?;
        let path = s.base.join(&t.digest);
        fs::create_dir(&path)?;
        let r = Ranker {
            program: t.score.program.clone(),
            base: base.clone(),
            features: features.map(str::to_owned).to_vec(),
            adapter: Some(serde_json::from_slice(&fs::read(format!(
                "assets/{game}/expected.json"
            ))?)?),
        };
        fs::copy(
            format!("target/h15a-history/{label}/{game}/game-runtime.exe"),
            path.join("game-runtime.exe"),
        )?;
        fs::write(
            path.join("plugin.json"),
            serde_json::to_vec(&manifest(&t.id, &t.version, &r))?,
        )?;
        let p = s.package(&t.digest)?;
        ensure!(p.hash == t.digest && t.score.passed);
        println!("MATCH {label} {} {} {}", t.id, t.version, t.digest);
        let catalog = p.probe()?;
        s.db.execute("INSERT INTO builds(hash,provider,version,schema_no,policy,catalog,entry) VALUES(?,?,?,?,?,?,?)",params![p.hash,p.id,p.version,p.schema,p.policy,catalog.to_string(),p.exe()])?;
        if t.prior.is_some() {
            s.db.execute(
                "INSERT INTO personal VALUES(?,?,?)",
                params![p.hash, t.actor, json!(t.score.program).to_string()],
            )?;
        }
    }
    let t = if first {
        &tickets[0]
    } else {
        tickets.last().unwrap()
    };
    s.db.execute(
        "INSERT INTO providers VALUES(?,?,?)",
        params![t.id, t.digest, t.prior],
    )?;
    s.select(Some(&t.id), false)?;
    s.selected()?.context("fixture")
}
