use super::*;
const THREAD: &str = "00000000-0000-7000-8000-000000000001";
const FIRST: &str = "00000000-0000-7000-8000-000000000002";
const SECOND: &str = "00000000-0000-7000-8000-000000000003";
const CWD: &str = r"D:\Work #1\项目";
const SCOPE: &str = "whale/fixture";

struct Fake {
    thread: Value,
    email: String,
    turns: Vec<Value>,
    submissions: Vec<Value>,
    full_reads: usize,
    no_ack: bool,
}
fn turn(id: &str, status: &str, text: &str) -> Value {
    json!({"id":id,"status":status,"items":[
        {"type":"agentMessage","phase":"commentary","text":"private commentary"},
        {"type":"functionCallOutput","text":"private tools"},
        {"type":"agentMessage","phase":"final_answer","text":text}]})
}
impl Backend for Fake {
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        Ok(match method {
            "account/read" => json!({"account":{"email":self.email,"type":"chatgpt"}}),
            "thread/list" => {
                assert_eq!(params["cwd"], CWD);
                assert_eq!(params["currentAccountOnly"], true);
                assert_eq!(params["archived"], false);
                assert_eq!(params["includedThreadIds"][0], THREAD);
                json!({"data":[self.thread]})
            }
            "thread/turns/list" => {
                assert_eq!(params["threadId"], THREAD);
                let mut rows = self.turns.clone();
                rows.truncate(params["limit"].as_u64().unwrap() as usize);
                if params["itemsView"] == "full" {
                    self.full_reads += 1;
                } else {
                    for r in &mut rows {
                        r["items"] = json!([]);
                    }
                }
                json!({"data":rows})
            }
            "thread/queue/add" => {
                if std::env::var_os("SERVANT_TEST_EXIT_BEFORE_QUEUE").is_some() {
                    std::process::exit(82);
                }
                assert_eq!(params["threadId"], THREAD);
                assert!(uuid(field(&params, "clientUserMessageId")?));
                self.submissions.push(params.clone());
                if self.no_ack {
                    bail!("unreachable")
                }
                let mut sub = params;
                sub["id"] = json!("queue-1");
                json!({"queuedSubmission":sub})
            }
            _ => panic!("unexpected method {method}"),
        })
    }
}
fn setup_fixture(mode: &str) -> Result<(Connection, Session, Fake, Grant)> {
    let db = Connection::open_in_memory()?;
    schema(&db)?;
    let mut api = Fake {
        thread: json!({"id":THREAD,"cwd":CWD,"ephemeral":false,"projectId":"project-A","preview":"do not display"}),
        email: "test@example.invalid".into(),
        turns: vec![turn(FIRST, "completed", "old")],
        submissions: vec![],
        full_reads: 0,
        no_ack: false,
    };
    let code = approval::pending(&db, SCOPE, "work")?;
    let mut session = Session::default();
    let mut req = json!({"op":"list","code":code,"scope":SCOPE,"name":"work","cwd":CWD,"thread":THREAD,"mode":mode,"seconds":900});
    let choices = session.handle(&db, &mut api, &req)?;
    assert!(
        !choices.to_string().contains("do not display")
            && !choices.to_string().contains("test@example")
    );
    req["op"] = json!("pair");
    assert!(session.handle(&db, &mut api, &req).is_err());
    req["confirm"] = json!(true);
    let res = session.handle(&db, &mut api, &req)?;
    let g = local(&db, SCOPE, "work")?;
    assert_eq!(res["id"], g.id);
    let selector: String =
        db.query_row("SELECT selector FROM profiles WHERE owner=?", [g.id], |r| {
            r.get(0)
        })?;
    assert!(approval::digest(&db, &selector).is_err());
    assert_eq!(
        session.handle(&db, &mut api, &json!({"op":"poll"}))?["received"],
        0
    );
    assert_eq!(api.full_reads, 0);
    Ok((db, session, api, g))
}
fn ticket(s: &mut Session, db: &Connection, api: &mut Fake) -> Result<Value> {
    let mut v = s.handle(db, api, &json!({"op":"preview"}))?;
    v["op"] = json!("send");
    v["thread"] = json!(THREAD);
    v["confirm"] = json!(true);
    Ok(v)
}

#[test]
fn desktop_writer_incomplete_then_final_is_delivered_once() -> Result<()> {
    let (db, mut s, mut api, g) = setup_fixture("both")?;
    let mid = g.send(&db, false, "outbound")?;
    let msg = ticket(&mut s, &db, &mut api)?;
    assert_eq!(s.handle(&db, &mut api, &msg)?["state"], "queued");
    assert!(s.handle(&db, &mut api, &msg).is_err());
    assert_eq!(api.submissions.len(), 1);
    assert_eq!(api.submissions[0]["input"][0]["text"], "outbound");
    assert_eq!(g.state(&db, false, mid)?, "confirmed");
    api.turns.insert(0, turn(SECOND, "interrupted", "partial"));
    let poll = json!({"op":"poll"});
    assert_eq!(s.handle(&db, &mut api, &poll)?["state"], "waiting");
    api.turns[0] = turn(SECOND, "inProgress", "partial");
    assert_eq!(s.handle(&db, &mut api, &poll)?["received"], 0);
    assert_eq!(api.full_reads, 0);
    api.turns[0] = turn(SECOND, "completed", "/tools inert");
    api.turns[0]["items"][0] =
        json!({"type":"userMessage","clientId":api.submissions[0]["clientUserMessageId"]});
    assert_eq!(s.handle(&db, &mut api, &poll)?["received"], 1);
    assert_eq!(s.handle(&db, &mut api, &poll)?["received"], 0);
    let (number, text) = g.next(&db, true)?.unwrap();
    assert_eq!(text, "/tools inert");
    assert_eq!(g.parent(&db, number)?, Some(mid));
    Ok(())
}

#[test]
fn reject_changed_identity_and_revoked_reviews() -> Result<()> {
    let (db, mut s, mut api, g) = setup_fixture("both")?;
    g.send(&db, false, "private")?;
    for (k, v) in [
        ("projectId", json!("project-B")),
        ("cwd", json!("D:\\Other")),
        ("archived", json!(true)),
        ("id", json!(FIRST)),
        ("ephemeral", json!(true)),
    ] {
        let msg = ticket(&mut s, &db, &mut api)?;
        let prev = api.thread[k].clone();
        api.thread[k] = v;
        assert!(s.handle(&db, &mut api, &msg).is_err());
        assert!(s.handle(&db, &mut api, &json!({"op":"poll"})).is_err());
        api.thread[k] = prev;
    }
    let msg = ticket(&mut s, &db, &mut api)?;
    api.email = "other@example.invalid".into();
    assert!(s.handle(&db, &mut api, &msg).is_err());
    api.email = "test@example.invalid".into();
    let msg = ticket(&mut s, &db, &mut api)?;
    db.execute("DELETE FROM grants", [])?;
    assert!(s.handle(&db, &mut api, &msg).is_err());
    assert!(api.submissions.is_empty() && !is_work(&db, g.id)?);
    Ok(())
}

#[test]
fn one_way_permissions_timeout_and_replay() -> Result<()> {
    let (db, mut s, mut api, g) = setup_fixture("out")?;
    api.turns
        .insert(0, turn(SECOND, "completed", "do not retrieve"));
    let poll = json!({"op":"poll"});
    assert_eq!(s.handle(&db, &mut api, &poll)?["received"], 0);
    assert_eq!(api.full_reads, 0);
    let mid = g.send(&db, false, "once")?;
    let msg = ticket(&mut s, &db, &mut api)?;
    api.no_ack = true;
    assert!(s.handle(&db, &mut api, &msg).is_err());
    assert_eq!(g.state(&db, false, mid)?, "taken");
    assert!(ticket(&mut s, &db, &mut api).is_err());
    assert_eq!(api.submissions.len(), 1);
    let (db, mut s, mut api, _) = setup_fixture("in")?;
    assert!(ticket(&mut s, &db, &mut api).is_err());
    api.turns
        .insert(0, turn(SECOND, "completed", &"鲸".repeat(4096)));
    assert_eq!(s.handle(&db, &mut api, &poll)?["received"], 1);
    let (_, text) = local(&db, SCOPE, "work")?.next(&db, true)?.unwrap();
    assert!(text.len() <= 4096 && text.contains("已截取"));
    Ok(())
}

#[test]
fn expired_preview_changed_owner_and_missing_cursor_fail_closed() -> Result<()> {
    let (db, mut s, mut api, g) = setup_fixture("both")?;
    g.send(&db, false, "hello")?;
    let msg = ticket(&mut s, &db, &mut api)?;
    s.active.as_mut().unwrap().review.as_mut().unwrap().3 -= Duration::from_secs(130);
    assert!(s.handle(&db, &mut api, &msg).is_err());
    let msg = ticket(&mut s, &db, &mut api)?;
    let mut other = Session::default();
    other.handle(
        &db,
        &mut api,
        &json!({"op":"open","id":g.id,"scope":SCOPE,"name":"work","confirm":true,"revision":0}),
    )?;
    assert!(s.handle(&db, &mut api, &msg).is_err());
    api.turns.clear();
    assert!(other.handle(&db, &mut api, &json!({"op":"poll"})).is_err());
    db.execute("UPDATE grants SET expires=0", [])?;
    assert!(ticket(&mut other, &db, &mut api).is_err());
    assert!(api.submissions.is_empty());
    Ok(())
}

#[test]
fn lost_ack_final_matches_original_claim() -> Result<()> {
    for manual in [true, false] {
        let (db, mut s, mut api, g) = setup_fixture("both")?;
        let mid = g.send(&db, false, "first")?;
        let next = g.send(&db, false, "next")?;
        let msg = ticket(&mut s, &db, &mut api)?;
        api.no_ack = true;
        assert!(s.handle(&db, &mut api, &msg).is_err());
        assert!(ticket(&mut s, &db, &mut api).is_err());
        let inspect = json!({"op":"preview","inspect":true});
        let mut v = s.handle(&db, &mut api, &inspect)?;
        assert_eq!(v["unknown"], true);
        if manual {
            v["op"] = json!("resolve");
            v["thread"] = json!(THREAD);
            v["received"] = json!(true);
            s.handle(&db, &mut api, &v)?;
            assert!(s.handle(&db, &mut api, &v).is_err());
        }
        let mut t = turn(SECOND, "completed", "reply");
        t["items"][0] =
            json!({"type":"userMessage","clientId":api.submissions[0]["clientUserMessageId"]});
        api.turns.insert(0, t);
        assert_eq!(
            s.handle(&db, &mut api, &json!({"op":"poll"}))?["received"],
            1
        );
        assert_eq!(g.state(&db, false, mid)?, "confirmed");
        assert_eq!(ticket(&mut s, &db, &mut api)?["number"], next);
        let (number, _) = g.next(&db, true)?.unwrap();
        assert_eq!(g.parent(&db, number)?, Some(mid));
        assert_eq!(api.submissions.len(), 1);
    }
    Ok(())
}
#[test]
fn opt_in_current_does_not_import_completed_history() -> Result<()> {
    for active in [false, true] {
        let (db, mut s, mut api, g) = setup_fixture("in")?;
        api.turns.insert(
            0,
            turn(
                SECOND,
                if active { "inProgress" } else { "completed" },
                "prior",
            ),
        );
        s.active = None;
        s.handle(&db,&mut api,&json!({"op":"open","id":g.id,"scope":SCOPE,"name":"work","confirm":true,"revision":0,"current":true}))?;
        api.turns[0] = turn(SECOND, "completed", "final");
        assert_eq!(
            s.handle(&db, &mut api, &json!({"op":"poll"}))?["received"],
            u32::from(active)
        );
    }
    Ok(())
}

#[test]
fn end_wait_after_claim_crash_then_late_reply() -> Result<()> {
    if let Ok(file) = std::env::var("SERVANT_TEST_EXIT_BEFORE_QUEUE") {
        let (memory, mut s, mut api, g) = setup_fixture("both")?;
        g.send(&memory, false, "one")?;
        g.send(&memory, false, "two")?;
        memory.execute("VACUUM INTO ?", [&file])?;
        let db = Connection::open(file)?;
        schema(&db)?;
        let msg = ticket(&mut s, &db, &mut api)?;
        s.handle(&db, &mut api, &msg)?;
        panic!("the simulated client must exit before accepting this message");
    }
    let file = std::env::temp_dir().join(format!("servant-{}.sqlite", vault::random::<16>()?));
    let out = std::process::Command::new(std::env::current_exe()?)
        .arg("end_wait_after_claim_crash_then_late_reply")
        .env("SERVANT_TEST_EXIT_BEFORE_QUEUE", &file)
        .status()?;
    assert_eq!(out.code(), Some(82));
    let db = Connection::open(&file)?;
    schema(&db)?;
    let g = local(&db, SCOPE, "work")?;
    let (_, _, mut api, _) = setup_fixture("both")?;
    let mut s = Session::default();
    s.handle(
        &db,
        &mut api,
        &json!({"op":"open","id":g.id,"scope":SCOPE,"name":"work","confirm":true,"revision":0}),
    )?;
    let inspect = json!({"op":"preview","inspect":true});
    let mut end = s.handle(&db, &mut api, &inspect)?;
    let mid = end["number"].as_i64().unwrap();
    assert_eq!(end["unknown"], true);
    let client: String = db.query_row(
        "SELECT client FROM work_claims WHERE message=?",
        [mid],
        |r| r.get(0),
    )?;
    end["op"] = json!("end_wait");
    end["confirm"] = json!(true);
    end["thread"] = json!(THREAD);
    assert_eq!(s.handle(&db, &mut api, &end)?["state"], "unknown");
    assert!(s.handle(&db, &mut api, &end).is_err());
    assert_eq!(g.state(&db, false, mid)?, "unknown");
    assert!(
        g.history(&db)?
            .iter()
            .any(|r| r.id == mid && r.state == "unknown")
    );
    assert!(api.submissions.is_empty());
    let msg = ticket(&mut s, &db, &mut api)?;
    assert_eq!(msg["text"], "two");
    s.handle(&db, &mut api, &msg)?;
    let second = msg["number"].as_i64().unwrap();
    let mut t = turn(SECOND, "completed", "late");
    t["items"][0] = json!({"type":"userMessage","clientId":client});
    api.turns.insert(0, t);
    assert_eq!(
        s.handle(&db, &mut api, &json!({"op":"poll"}))?["received"],
        1
    );
    assert_eq!(g.state(&db, false, mid)?, "confirmed");
    assert_eq!(g.state(&db, false, second)?, "confirmed");
    assert_eq!(api.submissions.len(), 1);
    let (id, _) = g.next(&db, true)?.unwrap();
    assert_eq!(g.parent(&db, id)?, Some(mid));
    assert!(db.query_row(
        "SELECT matched>=ended FROM work_ended WHERE message=?",
        [mid],
        |r| r.get::<_, bool>(0)
    )?);
    drop(db);
    std::fs::remove_file(file)?;
    Ok(())
}
