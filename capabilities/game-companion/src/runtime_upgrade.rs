//! A patch release may replace a pinned executable, never the policy it hosts.
use super::*;

pub(super) fn needs_upgrade(p: &Package) -> Result<bool> {
    Ok(p.code != pin(&p.id)?.0)
}

fn revision(db: &Connection, h: &str, actor: &str) -> Result<String> {
    Ok(db.query_row(
        "SELECT coalesce((SELECT version FROM release_policy WHERE hash=?1 AND actor=?2),
        (SELECT version FROM builds JOIN personal USING(hash) WHERE hash=?1 AND actor=?2),'1.0.0')",
        [h, actor],
        |q| q.get(0),
    )?)
}
impl Store {
    pub(in crate::depot) fn versions(&self, r: &Route, actor: &str) -> Result<(String, String)> {
        Ok((
            self.package(&r.hash)?.code,
            revision(&self.db, &library::source(&self.db, &r.hash, actor)?, actor)?,
        ))
    }
}

pub(super) fn prepare(
    s: &mut Store,
    root: &Path,
    kit: &mut Kit,
    old: Package,
    actor: &str,
    key: &str,
    generation: i64,
) -> Result<Ticket> {
    // Rebuild the adapter for ABI validation only. No policy from this compile is published.
    let context = academy::options(s, None, actor, &kit.id)?;
    let (adapter, _) = compile(root, kit, None, context)?;
    let id = &kit.id;
    let r: Ranker = serde_json::from_value(old.manifest["ranker"].clone())?;
    ensure!(
        old.id == *id && r.features == kit.data.features && r.adapter.as_ref() == Some(&adapter),
        "策略接口不兼容"
    );
    let v = library::highest(&s.db, id, version(&old.version)?, true)?;
    let ver = format!(
        "{}.{}.{}",
        v[0],
        v[1],
        v[2].checked_add(1).context("版本溢出")?
    );
    let dir = s.base.join(format!("draft-{key}"));
    fs::create_dir(&dir)?;
    let src = crate::adapters::kit_dir(root, id)?.join("game-runtime.exe");
    regular(&src, false)?;
    ensure!(fs::metadata(&src)?.len() < 240 << 20);
    fs::copy(src, dir.join("game-runtime.exe"))?;
    fs::write(
        dir.join("plugin.json"),
        serde_json::to_vec(&manifest(id, &ver, &r))?,
    )?;
    let p = Package::inspect(&dir)?;
    ensure!(!needs_upgrade(&p)?, "请更新本机工具包");
    let catalog = Catalog::parse(p.probe()?)?;
    ensure!(
        catalog.games.len() == 1
            && catalog.games[0].id == kit.game
            && catalog.games[0].name == kit.name
    );
    let mut rpc = p.start(Arc::default(), true)?;
    for batch in kit
        .data
        .train
        .iter()
        .chain(&kit.data.hold)
        .collect::<Vec<_>>()
        .chunks(16)
    {
        check(
            &mut rpc,
            &r,
            batch.iter().map(|c| c.actions.clone()).collect(),
        )?;
    }
    let proof = rpc.call(json!({"op":"rehearse","world":true}))?;
    ensure!(
        proof["completed"] == true
            && proof["moves"].as_u64().unwrap_or_default() > 0
            && proof["validation"]["total"].as_u64().unwrap_or_default() > 0,
        "旧策略未通过新运行时回放 {proof}"
    );
    let t = Ticket {
        development: Some(
            json!({"kind":"runtime","from":old.code,"to":p.code,"policy":revision(&s.db,&library::source(&s.db,&old.hash,actor)?,actor)?,"validation":proof["validation"],"moves":proof["moves"]}),
        ),
        key: key.into(),
        id: id.clone(),
        actor: actor.into(),
        prior: Some(old.hash),
        generation,
        revision: None,
        digest: p.hash,
        version: ver,
        score: Score {
            tried: 0,
            train: 0,
            hold: 0,
            before: 0,
            after: 0,
            held_before: 0,
            held_after: 0,
            regressions: 0,
            passed: true,
            program: r.program,
        },
        name: kit.name.clone(),
    };
    s.queue_ticket(t, false, None)
}

pub(super) fn policy_revision(tx: &Connection, t: &Ticket) -> Result<()> {
    tx.execute("DELETE FROM release_policy WHERE hash=?", [&t.digest])?;
    if let Some(old) = &t.prior {
        tx.execute("INSERT INTO release_policy SELECT ?1,actor,coalesce((SELECT version FROM release_policy v WHERE v.hash=?2 AND v.actor=p.actor),b.version)
            FROM personal p JOIN builds b USING(hash) WHERE p.hash=?2",params![t.digest,old])?;
        if !t.runtime_only() {
            tx.execute(
                "INSERT OR REPLACE INTO release_policy VALUES(?,?,?)",
                params![t.digest, t.actor, t.version],
            )?;
        }
    }
    Ok(())
}

pub(super) fn carry_pins(tx: &Connection, old: &str, new: &str) -> Result<()> {
    tx.execute("DELETE FROM pinned_strategy WHERE hash=?", [new])?;
    tx.execute(
        "INSERT INTO pinned_strategy(hash,actor,source)
        SELECT ?1,p.actor,p.source FROM pinned_strategy p
        JOIN builds b ON b.hash=p.source JOIN builds c ON c.hash=?1
        WHERE p.hash=?2 AND b.provider=c.provider AND NOT b.bad AND p.source<>?1",
        [new, old],
    )?;
    Ok(())
}
pub(super) fn migrate(tx: &Connection, t: &Ticket) -> Result<()> {
    let old = t.prior.as_deref().context("旧版本缺失")?;
    policy_revision(tx, t)?;
    // A runtime-only patch keeps the entire ranker, including its base and adapter.
    // Carry over the existing per-actor numeric source, never launch the old binary.
    carry_pins(tx, old, &t.digest)?;
    for (table, fields) in [
        ("personal", "actor,program"),
        ("observations", "actor,sample,revision"),
        ("learned_skills", "actor,skill,weight,proof"),
        ("skill_link", "actor,source,skill,used,losses"),
        ("study", "actor,epoch"),
    ] {
        tx.execute(&format!("DELETE FROM {table} WHERE hash=?"), [&t.digest])?;
        tx.execute(
            &format!(
                "INSERT INTO {table}(hash,{fields}) SELECT ?,{fields} FROM {table} WHERE hash=?"
            ),
            params![t.digest, old],
        )?;
    }
    tx.execute("UPDATE study SET lease=0 WHERE hash=?", [old])?;
    tx.execute(
        "DELETE FROM cheers WHERE hash IN (?,?)",
        params![old, t.digest],
    )?;
    // Retain provenance. New runtime experiments use fresh sessions only.
    Ok(())
}
