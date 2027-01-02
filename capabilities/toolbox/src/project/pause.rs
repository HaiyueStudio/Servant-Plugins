//! Only the local approval center can suspend or resume a paired mailbox.
//! Its owner, queue, direction, expiry and workspace never change.
use super::*;

pub(super) fn revision(db: &Connection, id: i64) -> Result<i64> {
    Ok(db.query_row(
        "SELECT coalesce((SELECT revision FROM grant_revisions WHERE owner=?),0)",
        [id],
        |r| r.get(0),
    )?)
}

pub(super) fn check_snapshot(db: &Connection, request: &Value) -> Result<()> {
    let id = request["id"].as_i64().context("缺少授权编号")?;
    // Legacy configuration requests supplied just the numeric ID. When
    // a UI supplies a selection, reject mismatches before returning a selector.
    if request["op"] == "config"
        && (request.get("scope").is_some() || request.get("name").is_some())
    {
        let owner = local(
            db,
            request["scope"].as_str().context("缺少范围")?,
            request["name"].as_str().context("缺少项目")?,
        )?;
        ensure!(owner.id == id, "原授权已更换");
    }
    let expected = revision(db, id)?;
    // Older desktop requests can still use grants that were never paused.
    ensure!(
        request["revision"] == expected || (expected == 0 && request.get("revision").is_none()),
        "授权状态已变化，请刷新后重新核对"
    );
    Ok(())
}

// Rechecking only the current screen would allow a silently changed expiry,
// direction or root to become the new grant. Bind the exact original values.
fn paused_stamp(db: &Connection, id: i64, mode: &str, previous: &str) -> Result<String> {
    let state: String = db.query_row(
        "SELECT json_array('Servant.pause.v1',g.id,g.scope,g.project,
        g.expires,p.selector,b.fingerprint,?2,?3) FROM grants g JOIN profiles p ON g.id=p.owner
        LEFT JOIN root_bindings b ON b.owner=g.id WHERE g.id=?1",
        params![id, mode, previous],
        |r| r.get(0),
    )?;
    Ok(format!("paused:{}", hash(&state)))
}

pub(super) fn change(db: &Connection, request: &Value, paused: bool) -> Result<Value> {
    ensure!(!db.is_autocommit(), "暂停和恢复需要同一事务");
    let id = request["id"].as_i64().context("缺少授权编号")?;
    let current = revision(db, id)?;
    ensure!(request["revision"] == current, "授权已变化，请刷新");
    let (mode,expires,bound,selector,stamp):(String,i64,bool,String,String)=db.query_row(
        "SELECT mode,expires,EXISTS(SELECT 1 FROM root_bindings WHERE owner=g.id),p.selector,g.digest
         FROM grants g JOIN profiles p ON p.owner=g.id
         WHERE g.id=? AND scope=? AND project=? AND expires>unixepoch()",
        params![id,request["scope"].as_str().context("缺少范围")?,request["name"].as_str().context("缺少项目")?],
        |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))
    ).context("仅能暂停或恢复当前有效的本机配对，请刷新")?;
    let direction = mode.strip_prefix("paused:").unwrap_or(&mode);
    ensure!(
        matches!(direction, "in" | "out" | "both")
            && request["mode"] == direction
            && request["bound"] == bound
            && request["expires"] == expires
            && mode.starts_with("paused:") != paused,
        "授权状态、方向、期限或目录限制已变化，请刷新"
    );
    let (new_mode, new_digest) = if paused {
        // Also fail closed for old processes that know nothing about revision:
        // no valid direction, no live digest, no matching profile secret.
        (
            format!("paused:{mode}"),
            paused_stamp(db, id, direction, &stamp)?,
        )
    } else {
        let sealed: Vec<u8> =
            db.query_row("SELECT sealed FROM profiles WHERE owner=?", [id], |r| {
                r.get(0)
            })?;
        let label = if work::is_work(db, id)? {
            format!("servant.work.v1/{selector}")
        } else {
            format!("servant.profile.v1/{selector}")
        };
        let previous = vault::recover(&label, &sealed).context("本机配置损坏，不能恢复")?;
        ensure!(
            stamp == paused_stamp(db, id, direction, &hash(&previous))?,
            "原配对信息已变更，不能恢复"
        );
        // A connection, pending roots reply or review from before the pause
        // must not regain access. A new session uses the same local selector.
        let fresh = vault::random::<32>()?;
        let replacement = vault::protect(&label, &fresh)?;
        ensure!(
            db.execute(
                "UPDATE profiles SET sealed=?,contacted=NULL WHERE owner=?",
                params![replacement, id]
            )? == 1,
            "本机配置已变更"
        );
        (direction.to_owned(), hash(&fresh))
    };
    let next = current.checked_add(1).context("状态版本无效")?;
    ensure!(
        db.execute(
            "UPDATE grants SET mode=?,digest=? WHERE id=? AND expires>unixepoch()",
            params![new_mode, new_digest, id]
        )? == 1,
        "授权已过期"
    );
    db.execute(
        "INSERT INTO grant_revisions(owner,revision) VALUES(?,?)
        ON CONFLICT(owner) DO UPDATE SET revision=excluded.revision",
        params![id, next],
    )?;
    db.execute("DELETE FROM project_probes WHERE owner=?", [id])?;
    Ok(json!({"paused":paused,"revision":next}))
}
