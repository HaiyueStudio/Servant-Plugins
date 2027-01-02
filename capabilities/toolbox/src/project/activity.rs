//! Per-grant diagnostics. No request values, URIs, keys, error text or individual
//! history. One counter per known outcome, deleted with its grant.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Event {
    Connected,
    Probe,
    Sent,
    Retry,
    Status,
    Read,
    Empty,
    Ack,
    NoRoots,
    WrongRoot,
    RootCount,
    Timeout,
    Switched,
    Busy,
    Cancelled,
    Denied,
    Failed,
}
use Event::*;
const EVENTS: &[(Event, &str, &str)] = &[
    (Connected, "完成连接", ""),
    (Probe, "自检通过", ""),
    (Sent, "对端投递", ""),
    (Retry, "重复投递 · 已去重", ""),
    (Status, "查询回执", ""),
    (Read, "对端取件", ""),
    (Empty, "取件 · 队列空", ""),
    (Ack, "确认投递", ""),
    (
        NoRoots,
        "不支持目录核对",
        "请在支持 roots/list 的客户端中连接。",
    ),
    (
        WrongRoot,
        "目录不匹配",
        "请核对客户端工作目录，不能使用子目录或其他目录代替。",
    ),
    (
        RootCount,
        "无唯一目录",
        "请只打开获准的一个本机目录，并允许客户端报告该目录。",
    ),
    (
        Timeout,
        "目录核对超时",
        "客户端须在 10 秒内回答 roots/list。",
    ),
    (
        Switched,
        "核对期间切换目录",
        "请切回获准的工作目录，再进行自检。",
    ),
    (Busy, "上次核对尚未完成", "请等上次调用结束后再试。"),
    (
        Cancelled,
        "对端取消操作",
        "对端取消了本次目录核对，没有执行该项操作。",
    ),
    (
        Denied,
        "未授权该方向",
        "请核对桌宠收发方向。只有用户才能撤销并重新配对。",
    ),
    (
        Failed,
        "请求未完成",
        "请核对工具名称和参数、信箱容量与消息状态。",
    ),
];

pub(super) fn setup(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS project_activity(
    owner INTEGER NOT NULL REFERENCES grants ON DELETE CASCADE,
    kind TEXT NOT NULL, total INTEGER NOT NULL, last INTEGER NOT NULL, seq INTEGER NOT NULL,
    PRIMARY KEY(owner,kind)) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS project_probes(
    owner INTEGER PRIMARY KEY REFERENCES grants ON DELETE CASCADE,
    tag TEXT NOT NULL, expires INTEGER NOT NULL);",
    )?;
    Ok(())
}

impl Event {
    // A single statement also covers failures after the mail transaction rolls back.
    // Re-resolve the digest inside the write so a replacement grant never inherits it.
    pub(super) fn record(self, db: &Connection, digest: &str) {
        let _=db.execute("INSERT INTO project_activity(owner,kind,total,last,seq)
            SELECT g.id,?1,1,unixepoch(),1+coalesce((SELECT max(seq) FROM project_activity WHERE owner=g.id),0)
            FROM grants g WHERE g.digest=?2 AND g.expires>unixepoch()
            ON CONFLICT(owner,kind) DO UPDATE SET total=total+1,last=excluded.last,seq=excluded.seq",
            params![format!("{self:?}"),digest]);
    }
}

// Display-only correlation, not a credential. Two same-named projects can
// be distinguished without revealing either actor or grant ID to the peer.
pub(super) fn probe(tx: &Connection, g: &Grant, bound: bool) -> Result<Value> {
    let tag = format!("P-{}", vault::random::<5>()?.to_ascii_uppercase());
    let expires: i64 = tx.query_row(
        "INSERT INTO project_probes(owner,tag,expires)
        SELECT id,?1,min(expires,unixepoch()+120) FROM grants WHERE id=?2 AND expires>unixepoch()
        ON CONFLICT(owner) DO UPDATE SET tag=excluded.tag,expires=excluded.expires
        RETURNING expires",
        params![tag, g.id],
        |r| r.get(0),
    )?;
    Ok(
        json!({"ok":true,"rootChecked":bound,"check":tag,"checkUntil":expires,
        "canSend":g.check(true).is_ok(),"canFetch":g.check(false).is_ok()}),
    )
}

fn report(db: &Connection, g: &Grant) -> Result<Value> {
    let (expires,selector,contacted,bound):(i64,Option<String>,i64,bool)=db.query_row(
        "SELECT expires,selector,coalesce(contacted,0),EXISTS(SELECT 1 FROM root_bindings WHERE owner=g.id)
        FROM grants g LEFT JOIN profiles p ON p.owner=g.id WHERE g.id=? AND expires>unixepoch()",
        [g.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    let config = match selector {
        _ if work::is_work(db, g.id)? => "本机工作会话 · 请在 Projects 中核对连接状态",
        None => "手动密钥 · 不保存连接配置",
        Some(s) if approval::digest(db, &s).is_ok() => "本机配置可用",
        _ => "本机配置失效，请撤销并重新配对",
    };
    let (tag,expires_at)=db.query_row("SELECT tag,expires FROM project_probes WHERE owner=? AND expires>unixepoch()
        AND expires<=unixepoch()+120 AND length(tag)=12 AND substr(tag,1,2)='P-' AND substr(tag,3) NOT GLOB '*[^0-9A-F]*'",
        [g.id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?))).optional()?.unwrap_or_default();
    let mut query = db.prepare(
        "SELECT kind,total,last,unixepoch()-last FROM project_activity
        WHERE owner=? ORDER BY seq DESC LIMIT 32",
    )?;
    let mut rows = query.query([g.id])?;
    let mut events = Vec::new();
    while let Some(row) = rows.next()? {
        let code: String = row.get(0)?;
        if let Some((_, label, hint)) = EVENTS
            .iter()
            .find(|(event, _, _)| format!("{event:?}") == code)
        {
            events.push(
                json!({"code":code,"label":label,"hint":hint,"total":row.get::<_,i64>(1)?,
                "last":row.get::<_,i64>(2)?,"age":row.get::<_,i64>(3)?.max(0)}),
            );
        }
    }
    Ok(
        json!({"id":g.id,"mode":g.mode,"expires":expires,"configState":config,"contacted":contacted,
        "bound":bound,"events":events,"check":tag,"checkUntil":expires_at}),
    )
}

pub(super) fn manage(db: &Connection, v: &Value) -> Result<Value> {
    let g = local(
        db,
        v["scope"].as_str().context("缺少范围")?,
        v["name"].as_str().context("缺少项目代号")?,
    )?;
    ensure!(Some(g.id) == v["id"].as_i64(), "授权已变化，请刷新");
    if v["op"] == "clearActivity" {
        db.execute("DELETE FROM project_probes WHERE owner=?", [g.id])?;
        db.execute("DELETE FROM project_activity WHERE owner=?", [g.id])?;
        db.execute("UPDATE profiles SET contacted=NULL WHERE owner=?", [g.id])?;
    }
    report(db, &g)
}

pub(super) fn summary(db: &Connection, g: &Grant, name: &str) -> Result<String> {
    let d = report(db, g)?;
    let direction = match g.mode.as_str() {
        "in" => "只收",
        "out" => "只发",
        _ => "双向",
    };
    let guard = if d["bound"] == true {
        "每次核对目录"
    } else {
        "未限定目录"
    };
    let mut lines = vec![format!(
        "{name} · {direction} · {guard}\n{}",
        d["configState"].as_str().unwrap_or_default()
    )];
    if let Some(tag) = d["check"].as_str().filter(|s| !s.is_empty()) {
        lines.push(format!(
            "最近自检号 {tag} · 请与客户端对照，仅供核对，不能授权。"
        ));
    }
    let events = d["events"].as_array().context("无诊断记录")?;
    for item in events.iter().take(6) {
        lines.push(format!(
            "{}  {} 次 · 最近 {} 秒前",
            item["label"].as_str().unwrap_or_default(),
            item["total"],
            item["age"]
        ));
    }
    if let Some(hint) = events
        .first()
        .and_then(|e| e["hint"].as_str())
        .filter(|s| !s.is_empty())
    {
        lines.push(hint.to_string());
    }
    if events.is_empty() {
        lines.push("暂无本版调用统计。".into());
    }
    lines.push("可在受信任的 MCP 客户端调用 servant_probe 自检。历史记录不能证明当前在线。".into());
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counters_are_bounded_and_never_reused_after_repairing() -> Result<()> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        let digest = hash(&grant(&db, "whale/studio", "notes", "both")?);
        let g = remote(&db, &digest)?;
        for &(event, _, _) in EVENTS {
            for _ in 0..5 {
                event.record(&db, &digest);
            }
        }
        let data = report(&db, &g)?;
        let events = data["events"].as_array().unwrap();
        assert_eq!(events.len(), EVENTS.len());
        assert!(events.iter().all(|e| e["total"] == 5));
        assert_eq!(events[0]["code"], "Failed");
        let cmd = json!({"op":"clearActivity","scope":"whale/studio","name":"notes","id":g.id});
        db.execute("DELETE FROM grants", [])?;
        grant(&db, "whale/studio", "notes", "both")?;
        Failed.record(&db, &digest);
        assert!(manage(&db, &cmd).is_err());
        assert_eq!(
            db.query_row("SELECT count(*) FROM project_activity", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
        Ok(())
    }
    #[test]
    fn checks_replace_expire_and_never_move_mail() -> Result<()> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        let digest = hash(&grant(&db, "maple/test", "demo", "out")?);
        let g = remote(&db, &digest)?;
        let id = g.send(&db, false, "must remain retractable")?;
        let call = json!({"method":"tools/call","params":{"name":"servant_probe","arguments":{}}});
        let mut last = String::new();
        for _ in 0..3 {
            let out = request(&db, &digest, None, &call)?;
            let value: Value = serde_json::from_str(out["content"][0]["text"].as_str().unwrap())?;
            assert_eq!(value["canSend"], false);
            assert_eq!(value["canFetch"], true);
            assert_ne!(value["check"], last);
            last = value["check"].as_str().unwrap().into();
            assert_eq!(report(&db, &g)?["check"], last);
        }
        assert_eq!(g.state(&db, false, id)?, "waiting");
        db.execute("UPDATE project_probes SET expires=unixepoch()", [])?;
        let d = report(&db, &g)?;
        assert_eq!(d["check"], "");
        assert_eq!(d["events"][0]["total"], 3);
        let tx = mail::transaction(&db)?;
        g.withdraw(&tx, id)?;
        tx.commit()?;
        Ok(())
    }
    #[test]
    fn a_live_session_cannot_skip_a_replaced_root_guard() -> Result<()> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        let digest = hash(&grant(&db, "whale/temp", "work", "both")?);
        let g = remote(&db, &digest)?;
        let mut session = workspace::Session::new(None);
        session.respond(&db, &digest, json!({"method":"initialize","id":1}))?;
        db.execute(
            "INSERT INTO root_bindings(owner,fingerprint) VALUES(?,?)",
            params![g.id, workspace::fingerprint("file:///D:/Studio")?],
        )?;
        let result=session.respond(&db,&digest,json!({"id":2,"method":"tools/call","params":{"name":"servant_send","arguments":{"text":"must not arrive"}}}))?.unwrap();
        assert!(result["error"].is_object());
        assert!(g.next(&db, true)?.is_none());
        Ok(())
    }
}
