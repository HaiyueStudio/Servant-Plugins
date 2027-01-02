//! The pet can request pairing. Only the local approval program can accept it.
//! Neither the pet protocol nor the MCP tool list exposes management operations.
use super::*;

pub(super) fn setup(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS pairing(code TEXT PRIMARY KEY, scope TEXT NOT NULL,
        project TEXT NOT NULL, expires INTEGER NOT NULL, UNIQUE(scope,project));
        CREATE TABLE IF NOT EXISTS profiles(owner INTEGER PRIMARY KEY REFERENCES grants ON DELETE CASCADE,
        selector TEXT UNIQUE NOT NULL, sealed BLOB NOT NULL, contacted INTEGER);
        CREATE TABLE IF NOT EXISTS root_bindings(owner INTEGER PRIMARY KEY REFERENCES grants ON DELETE CASCADE,
        fingerprint TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS grant_revisions(owner INTEGER PRIMARY KEY REFERENCES grants ON DELETE CASCADE,
        revision INTEGER NOT NULL CHECK (revision>0));")?;
    work::setup(db)
}
pub(super) fn expire(db: &Connection) -> Result<()> {
    db.execute("DELETE FROM project_probes WHERE expires<=unixepoch()", [])?;
    db.execute("DELETE FROM pairing WHERE expires<=unixepoch()", [])?;
    db.execute("DELETE FROM grants WHERE expires<=unixepoch()", [])?;
    Ok(())
}
pub(super) fn pending(db: &Connection, scope: &str, name: &str) -> Result<String> {
    ensure!(
        valid(name)
            && scope.len() <= 512
            && !scope.is_empty()
            && scope
                .chars()
                .all(|c| c.is_alphanumeric() || ".:_-/".contains(c)),
        "需要有效的角色范围和项目代号"
    );
    expire(db)?;
    ensure!(
        !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM grants WHERE scope=? AND project=?)",
            params![scope, name],
            |r| r.get::<_, bool>(0)
        )?,
        "当前范围内已有同名授权，请先撤销"
    );
    let existing = db
        .query_row(
            "SELECT code FROM pairing WHERE scope=? AND project=?",
            params![scope, name],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    if let Some(existing) = existing {
        return Ok(existing);
    }
    let code = vault::random::<6>()?;
    ensure!(
        db.execute(
            "INSERT INTO pairing(code,scope,project,expires)
        SELECT ?,?,?,unixepoch()+300 WHERE (SELECT COUNT(*) FROM pairing)<32",
            params![code, scope, name]
        )? == 1,
        "待处理请求已满"
    );
    Ok(code)
}
fn grant_info(db: &Connection, scope: Option<&str>) -> Result<Vec<Value>> {
    let mut q = db.prepare(
        "SELECT g.id,g.scope,g.project,g.mode,g.expires,p.selector IS NOT NULL,
        coalesce(p.contacted,0),
        (SELECT count(*) FROM messages WHERE owner=g.id AND direction=1),
        (SELECT count(*) FROM messages WHERE owner=g.id AND direction=0),EXISTS(SELECT 1 FROM root_bindings WHERE owner=g.id),
        coalesce((SELECT revision FROM grant_revisions WHERE owner=g.id),0),EXISTS(SELECT 1 FROM work_links WHERE owner=g.id)
        FROM grants g LEFT JOIN profiles p ON p.owner=g.id
        WHERE (?1 IS NULL OR g.scope=?1) AND g.expires>unixepoch()
        ORDER BY g.id DESC LIMIT 256",
    )?;
    let entries=q.query_map([scope],|r|{
        let mode:String=r.get(3)?;
        Ok(json!({
        "id":r.get::<_,i64>(0)?,"scope":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,
        "mode":mode.strip_prefix("paused:").unwrap_or(&mode),
        "work":r.get::<_,bool>(11)?,"paused":mode.starts_with("paused:"),"revision":r.get::<_,i64>(10)?,"expires":r.get::<_,i64>(4)?,"paired":r.get::<_,bool>(5)?,
        "contacted":r.get::<_,i64>(6)?,"inbox":r.get::<_,i64>(7)?,"outbox":r.get::<_,i64>(8)?,"bound":r.get::<_,bool>(9)?
    }))})?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(entries)
}
pub(super) fn overview(db: &Connection, scope: &str) -> Result<String> {
    let entries = grant_info(db, Some(scope))?;
    if entries.is_empty() {
        return Ok("当前范围还没有项目授权。用 /tools 配对项目 代号 发起请求。".into());
    }
    Ok(entries
        .iter()
        .take(12)
        .map(|r| {
            let direction = match r["mode"].as_str() {
                Some("in") => "只收",
                Some("out") => "只发",
                _ => "双向",
            };
            if r["paused"] == true {
                return format!(
                    "{} · 已暂停 · {direction} · 请在项目授权中心恢复",
                    r["name"].as_str().unwrap_or_default()
                );
            }
            format!(
                "{} · {direction} · 待收 {} · 待送 {}",
                r["name"].as_str().unwrap_or_default(),
                r["inbox"],
                r["outbox"]
            )
        })
        .collect::<Vec<_>>()
        .join("\n"))
}
pub(super) fn create(db: &Connection, v: &Value) -> Result<Value> {
    let code = v["code"].as_str().context("缺少核对码")?;
    let ttl = v["seconds"].as_i64().context("缺少时效")?;
    ensure!(matches!(ttl, 900 | 3600 | 28800 | 86400), "时效无效");
    let mode = v["mode"].as_str().context("缺少方向")?;
    let (scope, name): (String, String) = db
        .query_row(
            "SELECT scope,project FROM pairing WHERE code=? AND expires>unixepoch()",
            [code],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .context("请求已失效，请重新配对")?;
    ensure!(
        v["scope"] == scope && v["name"] == name,
        "授权范围与原请求不符"
    );
    ensure!(
        db.query_row("SELECT count(*) FROM grants", [], |r| r.get::<_, i64>(0))? < 256,
        "授权数量已达上限"
    );
    let key = grant_for(db, &scope, &name, mode, ttl)?;
    let id = db.last_insert_rowid();
    let selector = vault::random::<16>()?;
    let sealed = vault::protect(&format!("servant.profile.v1/{selector}"), &key)?;
    db.execute(
        "INSERT INTO profiles(owner,selector,sealed) VALUES(?,?,?)",
        params![id, selector, sealed],
    )?;
    if let Some(root) = v.get("root").filter(|v| !v.is_null()) {
        let fingerprint = workspace::fingerprint(root.as_str().context("需要目录 URI")?)?;
        db.execute(
            "INSERT INTO root_bindings(owner,fingerprint) VALUES(?,?)",
            params![id, fingerprint],
        )?;
    }
    db.execute("DELETE FROM pairing WHERE code=?", [code])?;
    Ok(json!({"id":id}))
}

fn configuration(db: &Connection, id: i64) -> Result<Value> {
    ensure!(!work::is_work(db, id)?, "工作会话不提供 MCP 配置");
    let selector=db.query_row("SELECT selector FROM profiles JOIN grants ON owner=id WHERE id=? AND expires>unixepoch()",
        [id],|r|r.get::<_,String>(0)).context("没有可用的本机连接配置")?;
    digest(db, &selector).context("本机配置无法读取，请撤销并重新配对")?;
    let exe = std::env::current_exe()?;
    let home = std::env::var("LOCALAPPDATA")?;
    Ok(
        json!({"config":{"mcpServers":{format!("servant-project-{id}"): {
            "command":exe,"args":["--project-profile",selector],"env":{"LOCALAPPDATA":home}
        }}}}),
    )
}

pub(super) fn digest(db: &Connection, selector: &str) -> Result<String> {
    ensure!(
        selector.len() == 32 && selector.bytes().all(|b| b.is_ascii_hexdigit()),
        "连接配置无效"
    );
    let (digest,cipher):(String,Vec<u8>)=db.query_row("SELECT digest,sealed FROM profiles JOIN grants ON owner=id WHERE selector=? AND expires>unixepoch()",
        [selector],|r|Ok((r.get(0)?,r.get(1)?))).context("连接已撤销或过期")?;
    let key = vault::recover(&format!("servant.profile.v1/{selector}"), &cipher)?;
    ensure!(hash(&key) == digest, "本地配对信息失效");
    Ok(digest)
}
fn handle(db: &Connection, v: &Value) -> Result<Value> {
    let tx = mail::transaction(db)?;
    expire(&tx)?;
    if matches!(
        v["op"].as_str(),
        Some(
            "config"
                | "revoke"
                | "diagnostics"
                | "clearActivity"
                | "history"
                | "preview"
                | "withdraw"
                | "receive"
                | "post"
        )
    ) {
        pause::check_snapshot(&tx, v)?;
    }
    let response = match v["op"].as_str() {
        Some("pause") => pause::change(&tx, v, true)?,
        Some("resume") => pause::change(&tx, v, false)?,
        Some("list") => {
            let mut q = tx.prepare(
                "SELECT code,scope,project,expires FROM pairing ORDER BY expires DESC LIMIT 32",
            )?;
            let pending = q
                .query_map([], |r| {
                    Ok(json!({
                        "code":r.get::<_,String>(0)?,"scope":r.get::<_,String>(1)?,
                        "name":r.get::<_,String>(2)?,"expires":r.get::<_,i64>(3)?
                    }))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            json!({"pending":pending,"grants":grant_info(&tx,None)?})
        }
        Some("diagnostics" | "clearActivity") => activity::manage(&tx, v)?,
        Some("history" | "preview" | "withdraw" | "receive" | "post") => mail::manage(&tx, v)?,
        Some("approve") => create(&tx, v)?,
        Some("dismiss") => {
            ensure!(
                tx.execute(
                    "DELETE FROM pairing WHERE code=?",
                    [v["code"].as_str().context("缺少核对码")?]
                )? == 1,
                "请求已失效"
            );
            json!({"removed":true})
        }
        Some("revoke") => {
            ensure!(
                tx.execute(
                    "DELETE FROM grants WHERE id=? AND scope=? AND project=?",
                    params![
                        v["id"].as_i64().context("无效的授权")?,
                        v["scope"].as_str().context("缺少范围")?,
                        v["name"].as_str().context("缺少项目代号")?
                    ]
                )? == 1,
                "授权已变化，请刷新"
            );
            json!({"removed":true})
        }
        Some("config") => configuration(&tx, v["id"].as_i64().context("无效的授权")?)?,
        _ => bail!("不支持的管理操作"),
    };
    tx.commit()?;
    Ok(response)
}
pub(crate) fn manage() -> Result<()> {
    let mut buf = Vec::new();
    std::io::stdin().take(32769).read_to_end(&mut buf)?;
    ensure!(buf.len() <= 32768, "请求过大");
    let v: Value = serde_json::from_slice(&buf)?;
    let response = match handle(&open()?, &v) {
        Ok(out) => json!({"ok":true,"data":out}),
        Err(e) => json!({"ok":false,"message":e.to_string()}),
    };
    println!("{response}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_is_scoped_and_single_use() -> Result<()> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        let code = pending(&db, "maple/r", "studio")?;
        assert_eq!(code, pending(&db, "maple/r", "studio")?);
        assert!(local(&db, "maple/r", "studio").is_err());
        let mut v = json!({"op":"approve","code":code,"scope":"whale/r","name":"studio","seconds":900,"mode":"in"});
        assert!(handle(&db, &v).is_err());
        v["scope"] = json!("maple/r");
        let id = handle(&db, &v)?["id"].clone();
        assert!(handle(&db, &v).is_err());
        assert!(local(&db, "whale/r", "studio").is_err());
        let g = local(&db, "maple/r", "studio")?;
        assert!(g.send(&db, false, "denied").is_err());
        g.send(&db, true, "synthetic value")?;
        let list = handle(&db, &json!({"op":"list"}))?;
        assert_eq!(list["grants"][0]["inbox"], 1);
        assert!(!list.to_string().contains("synthetic"));
        assert_eq!(
            db.query_row("SELECT typeof(body) FROM messages", [], |r| r
                .get::<_, String>(0))?,
            "blob"
        );
        let selector: String = db.query_row("SELECT selector FROM profiles", [], |r| r.get(0))?;
        digest(&db, &selector)?;
        db.execute("UPDATE grants SET expires=0", [])?;
        assert!(handle(&db, &json!({"op":"config","id":id})).is_err());
        handle(&db, &json!({"op":"list"}))?;
        assert!(digest(&db, &selector).is_err());
        assert_eq!(
            db.query_row("SELECT count(*) FROM profiles", [], |r| r.get::<_, i64>(0))?,
            0
        );
        Ok(())
    }
}

#[cfg(test)]
mod pause_tests {
    use super::*;

    fn approved(mode: &str) -> Result<(Connection, Value)> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        let code = pending(&db, "whale/test", "studio")?;
        handle(
            &db,
            &json!({"op":"approve","scope":"whale/test","name":"studio","mode":mode,
            "seconds":900,"code":code,"root":"file:///D:/Fixtures/Studio"}),
        )?;
        let mut row = grant_info(&db, None)?.remove(0);
        row["op"] = json!("pause");
        Ok((db, row))
    }

    #[test]
    fn pause_preserves_queue_and_rejects_old_sessions() -> Result<()> {
        for direction in ["in", "out", "both"] {
            let (db, pause) = approved(direction)?;
            let selector: String =
                db.query_row("SELECT selector FROM profiles", [], |r| r.get(0))?;
            let key = digest(&db, &selector)?;
            let inbound = direction != "out";
            let g = remote(&db, &key)?;
            let mid = g.send(&db, inbound, "keep")?;
            let paused = handle(&db, &pause)?;
            assert_eq!(paused, json!({"paused":true,"revision":1}));
            assert!(handle(&db, &pause).is_err());
            assert!(remote(&db, &key).is_err() && digest(&db, &selector).is_err());
            assert!(local(&db, "whale/test", "studio").is_err());
            assert!(overview(&db, "whale/test")?.contains("已暂停"));
            let mut resume = grant_info(&db, None)?.remove(0);
            assert_eq!(resume["mode"], direction);
            assert_eq!(resume["expires"], pause["expires"]);
            resume["op"] = json!("resume");
            assert_eq!(handle(&db, &resume)?["revision"], 2);
            assert!(handle(&db, &resume).is_err() && handle(&db, &pause).is_err());
            let fresh = digest(&db, &selector)?;
            assert_ne!(fresh, key);
            assert!(remote(&db, &key).is_err());
            let active = remote(&db, &fresh)?;
            assert_eq!(active.mode, direction);
            assert_eq!(
                active.next(&db, inbound)?.unwrap(),
                (mid, "keep".to_string())
            );
            assert_eq!(active.check(!inbound).is_ok(), direction == "both");
            assert_eq!(grant_info(&db, None)?[0]["expires"], pause["expires"]);
        }
        Ok(())
    }

    #[test]
    fn pause_is_scoped_atomic_and_cannot_change_approved_limits() -> Result<()> {
        let (db, pause) = approved("in")?;
        for (field, value) in [
            ("name", json!("other")),
            ("scope", json!("maple/test")),
            ("id", json!(2)),
            ("revision", Value::Null),
            ("mode", json!("both")),
            ("expires", json!(1)),
            ("bound", json!(false)),
        ] {
            let mut stale = pause.clone();
            stale[field] = value;
            assert!(handle(&db, &stale).is_err());
            assert_eq!(grant_info(&db, None)?[0]["revision"], 0);
        }
        handle(&db, &pause)?;
        for update in [
            "UPDATE grants SET mode='paused:both'",
            "UPDATE grants SET expires=expires+600",
            "UPDATE root_bindings SET fingerprint='other'",
            "DELETE FROM root_bindings",
            "UPDATE profiles SET sealed=x'42'",
        ] {
            db.execute_batch("SAVEPOINT changed")?;
            db.execute_batch(update)?;
            let mut row = grant_info(&db, None)?.remove(0);
            row["op"] = json!("resume");
            assert!(pause::change(&db, &row, false).is_err());
            db.execute_batch("ROLLBACK TO changed; RELEASE changed;")?;
        }
        let mut row = grant_info(&db, None)?.remove(0);
        row["op"] = json!("resume");
        db.execute_batch("CREATE TRIGGER block_resume BEFORE UPDATE ON grants BEGIN SELECT RAISE(ABORT,'stop'); END;")?;
        assert!(handle(&db, &row).is_err());
        db.execute_batch("DROP TRIGGER block_resume;")?;
        assert_eq!(handle(&db, &row)?["revision"], 2);
        db.execute("UPDATE grants SET expires=0", [])?;
        assert!(
            handle(&db, &json!({"op":"list"}))?["grants"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM grant_revisions", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
        Ok(())
    }
}
