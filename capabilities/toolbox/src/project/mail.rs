//! Message state changes share a transaction with the authorization check.
//! No receipt retains message text. Old queues do not prove non-delivery.
use super::*;
use rusqlite::TransactionBehavior;

pub(super) fn setup(db: &Connection) -> Result<()> {
    db.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS mail_delivery(
            message INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
            version INTEGER NOT NULL, taken INTEGER);
        CREATE TABLE IF NOT EXISTS work_ended(
            message INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
            client TEXT NOT NULL UNIQUE, ended INTEGER NOT NULL DEFAULT(unixepoch()), matched INTEGER);
        CREATE TABLE IF NOT EXISTS withdrawn(
            message INTEGER PRIMARY KEY REFERENCES receipts(id) ON DELETE CASCADE);
        CREATE TABLE IF NOT EXISTS mail_keys(
            owner INTEGER NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
            direction INTEGER NOT NULL, token TEXT NOT NULL, message INTEGER UNIQUE NOT NULL,
            PRIMARY KEY(owner,direction,token));
        CREATE TRIGGER IF NOT EXISTS prune_mail_keys AFTER DELETE ON receipts
        BEGIN DELETE FROM mail_keys WHERE message=old.id; END;",
    )?;
    Ok(())
}

// Serialize retrieval with withdrawal. One transaction also covers id allocation,
// DPAPI sealing and receipt/key changes. Tests may call methods directly.
pub(super) fn transaction(db: &Connection) -> Result<rusqlite::Transaction<'_>> {
    Ok(rusqlite::Transaction::new_unchecked(
        db,
        TransactionBehavior::Immediate,
    )?)
}

pub(super) fn validate(text: &str) -> Result<()> {
    ensure!(
        !text.trim().is_empty()
            && text.len() <= 4096
            && !text
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')),
        "消息长度或内容不合法"
    );
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entry {
    pub id: i64,
    pub inbound: bool,
    time: i64,
    pub state: String,
    taken: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<i64>,
    pub thread: i64,
}

impl Grant {
    pub(super) fn send(&self, db: &Connection, inbound: bool, text: &str) -> Result<i64> {
        self.enqueue(db, inbound, text, None, None).map(|r| r.0)
    }

    pub(super) fn enqueue(
        &self,
        db: &Connection,
        inbound: bool,
        text: &str,
        retry: Option<&str>,
        reply_to: Option<i64>,
    ) -> Result<(i64, bool)> {
        if db.is_autocommit() {
            let tx = transaction(db)?;
            let result = self.enqueue(&tx, inbound, text, retry, reply_to)?;
            tx.commit()?;
            return Ok(result);
        }
        self.check(inbound)?;
        validate(text)?;
        let token = retry
            .map(|s| -> Result<String> {
                ensure!(
                    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()),
                    "重试标识必须是 32 位十六进制字符串"
                );
                Ok(hash(&s.to_ascii_lowercase()))
            })
            .transpose()?;
        if let Some(key) = &token
            && let Some(id) = db
                .query_row(
                    "SELECT message FROM mail_keys WHERE owner=? AND direction=? AND token=?",
                    params![self.id, inbound, key],
                    |r| r.get::<_, i64>(0),
                )
                .optional()?
        {
            ensure!(
                self.parent(db, id)? == reply_to,
                "请为不同的回复对象生成新标识"
            );
            // A finished key returns the original receipt, never a fresh send.
            // While its body still exists, detect accidental reuse with other text.
            if self.status(db, inbound, id)? == "queued" {
                ensure!(
                    self.read(db, inbound, id, false)? == text,
                    "请为不同的内容生成新标识"
                );
            }
            return Ok((id, true));
        }
        let root = reply_to
            .map(|parent| self.reply_root(db, inbound, parent))
            .transpose()?;
        ensure!(
            db.execute(
                "INSERT INTO messages(owner,direction,body) SELECT ?1,?2,x''
            WHERE (SELECT count(*) FROM messages WHERE owner=?1)<100",
                params![self.id, inbound]
            )? == 1,
            "信箱已满"
        );
        let id = db.last_insert_rowid();
        let protected = vault::protect(&self.label(inbound, id), text)?;
        ensure!(
            db.execute(
                "UPDATE messages SET body=? WHERE id=?",
                params![protected, id]
            )? == 1
        );
        db.execute(
            "INSERT INTO mail_delivery(message,version) VALUES (?,2)",
            [id],
        )?;
        if let (Some(parent), Some(root)) = (reply_to, root) {
            db.execute(
                "INSERT INTO mail_links(child,owner,parent,root) VALUES(?,?,?,?)",
                params![id, self.id, parent, root],
            )?;
        }
        if let Some(key) = token {
            db.execute(
                "INSERT INTO mail_keys(owner,direction,token,message) VALUES(?,?,?,?)",
                params![self.id, inbound, key, id],
            )?;
        }
        Ok((id, false))
    }

    fn label(&self, inbound: bool, id: i64) -> String {
        format!("servant.message.v2/{}/{inbound}/{id}", self.id)
    }

    pub(super) fn read(
        &self,
        db: &Connection,
        inbound: bool,
        id: i64,
        take: bool,
    ) -> Result<String> {
        self.check(inbound)?;
        let (value,version):(rusqlite::types::Value,i64)=db.query_row(
            "SELECT m.body,coalesce(d.version,1) FROM messages m LEFT JOIN mail_delivery d ON d.message=m.id
            WHERE m.id=? AND m.owner=? AND m.direction=?",params![id,self.id,inbound],
            |r|Ok((r.get(0)?,r.get(1)?))).context("消息已确认、已撤回或不可用")?;
        let body = match (value, version) {
            (rusqlite::types::Value::Text(s), 1) => s,
            (rusqlite::types::Value::Blob(bytes), 1) => {
                vault::recover(&format!("servant.message.v1/{}/{inbound}", self.id), &bytes)?
            }
            (rusqlite::types::Value::Blob(bytes), 2) => {
                vault::recover(&self.label(inbound, id), &bytes)?
            }
            _ => bail!("无效消息格式"),
        };
        if take {
            db.execute(
                "INSERT INTO mail_delivery(message,version,taken) VALUES(?1,?2,unixepoch())
                ON CONFLICT(message) DO UPDATE SET taken=excluded.taken WHERE taken IS NULL",
                params![id, version],
            )?;
        }
        Ok(body)
    }
    pub(super) fn next(&self, db: &Connection, inbound: bool) -> Result<Option<(i64, String)>> {
        self.check(inbound)?;
        let id: Option<i64> = db.query_row(
            "SELECT min(id) FROM messages WHERE owner=? AND direction=?",
            params![self.id, inbound],
            |r| r.get(0),
        )?;
        id.map(|id| self.read(db, inbound, id, true).map(|text| (id, text)))
            .transpose()
    }
    pub(super) fn status(&self, db: &Connection, inbound: bool, id: i64) -> Result<&'static str> {
        self.check(inbound)?;
        let state: Option<i64> = db
            .query_row(
                "SELECT 0 FROM messages WHERE id=?1 AND owner=?2 AND direction=?3
             UNION ALL SELECT 1+EXISTS(SELECT 1 FROM withdrawn WHERE message=?1)
             FROM receipts WHERE id=?1 AND owner=?2 AND direction=?3
             UNION ALL SELECT 3 FROM work_ended WHERE message=?1 AND owner=?2 AND ?3=0 AND matched IS NULL",
                params![id, self.id, inbound],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match state.context("未找到消息或回执已过期")? {
            0 => "queued",
            1 => "confirmed",
            3 => "unknown",
            _ => "withdrawn",
        })
    }
    pub(super) fn state(&self, db: &Connection, inbound: bool, id: i64) -> Result<&'static str> {
        match self.status(db, inbound, id)? {
            "queued" => {
                let taken: Option<bool> = db
                    .query_row(
                        "SELECT taken IS NOT NULL FROM mail_delivery WHERE message=?",
                        [id],
                        |r| r.get(0),
                    )
                    .optional()?;
                Ok(match taken {
                    None => "legacy",
                    Some(false) => "waiting",
                    Some(true) => "taken",
                })
            }
            state => Ok(state),
        }
    }
    pub(super) fn ack(&self, db: &Connection, inbound: bool, id: i64) -> Result<()> {
        if db.is_autocommit() {
            let tx = transaction(db)?;
            self.ack(&tx, inbound, id)?;
            tx.commit()?;
            return Ok(());
        }
        match self.state(db, inbound, id)? {
            "confirmed" => return Ok(()),
            "taken" => {}
            _ => bail!("只能确认已取出的消息"),
        }
        ensure!(
            db.execute(
                "DELETE FROM messages WHERE id=?1 AND owner=?2 AND direction=?3
            AND id=(SELECT min(id) FROM messages WHERE owner=?2 AND direction=?3)",
                params![id, self.id, inbound]
            )? == 1,
            "请按顺序确认最早一条消息"
        );
        self.receipt(db, inbound, id, false)
    }
    pub(super) fn withdraw(&self, db: &Connection, id: i64) -> Result<()> {
        ensure!(!db.is_autocommit(), "撤回需要事务");
        if self.status(db, false, id)? == "withdrawn" {
            return Ok(());
        }
        ensure!(db.execute("DELETE FROM messages WHERE owner=?1 AND direction=0 AND id=?2
            AND EXISTS(SELECT 1 FROM mail_delivery WHERE message=?2 AND version=2 AND taken IS NULL)",
            params![self.id,id])?==1,"消息已交给对端或来自旧版本，无法撤回");
        self.receipt(db, false, id, true)
    }
    pub(super) fn end_wait(&self, db: &Connection, mid: i64, client: &str) -> Result<()> {
        ensure!(!db.is_autocommit() && self.state(db, false, mid)? == "taken");
        ensure!(
            db.execute(
                "INSERT INTO work_ended(message,owner,client)
            SELECT message,owner,client FROM work_claims WHERE owner=?1 AND message=?2 AND client=?3
            AND message=(SELECT min(id) FROM messages WHERE owner=?1 AND direction=0)",
                params![self.id, mid, client]
            )? == 1,
            "队首或取件记录已改变"
        );
        ensure!(
            db.execute(
                "DELETE FROM messages WHERE owner=? AND id=? AND direction=0",
                params![self.id, mid]
            )? == 1
        );
        Ok(())
    }
    pub(super) fn match_late(&self, db: &Connection, mid: i64) -> Result<()> {
        ensure!(!db.is_autocommit());
        if db.execute("UPDATE work_ended SET matched=unixepoch() WHERE message=? AND owner=? AND matched IS NULL",params![mid,self.id])?==1{
            self.receipt(db,false,mid,false)?;
            db.execute("INSERT INTO work_submissions(message,owner,client) SELECT message,owner,client FROM work_ended WHERE message=? AND owner=?",params![mid,self.id])?;
        }
        Ok(())
    }
    fn receipt(&self, db: &Connection, inbound: bool, id: i64, cancelled: bool) -> Result<()> {
        db.execute(
            "INSERT INTO receipts(id,owner,direction) VALUES(?,?,?)",
            params![id, self.id, inbound],
        )?;
        if cancelled {
            db.execute("INSERT INTO withdrawn(message) VALUES(?)", [id])?;
        }
        db.execute(
            "DELETE FROM receipts WHERE owner=?1 AND direction=?2 AND id NOT IN
            (SELECT id FROM receipts WHERE owner=?1 AND direction=?2 ORDER BY id=?3 DESC,id DESC LIMIT 100)",
            params![self.id, inbound,id],
        )?;
        Ok(())
    }

    pub(super) fn history(&self, db: &Connection) -> Result<Vec<Entry>> {
        let mut q=db.prepare(
            "WITH items(id,direction,time,state,taken,closed) AS (
                SELECT m.id,m.direction,m.created,
                    CASE WHEN d.taken IS NOT NULL THEN 'taken'
                         WHEN d.message IS NULL THEN 'legacy' ELSE 'waiting' END,
                    d.taken,0
                FROM messages m LEFT JOIN mail_delivery d ON d.message=m.id WHERE m.owner=?1
                UNION ALL
                SELECT id,direction,confirmed,
                    CASE WHEN w.message IS NULL THEN 'confirmed' ELSE 'withdrawn' END,NULL,1
                FROM receipts LEFT JOIN withdrawn w ON w.message=id WHERE owner=?1
                UNION ALL SELECT message,0,ended,'unknown',NULL,1 FROM work_ended WHERE owner=?1 AND matched IS NULL
            )
            SELECT a.id,a.direction,a.time,a.state,coalesce(a.taken,0),l.parent,coalesce(l.root,a.id)
            FROM items a LEFT JOIN mail_links l ON l.owner=?1 AND l.child=a.id
            ORDER BY a.closed,a.id LIMIT 300"
        )?;
        let rows = q.query_map([self.id], |r| {
            Ok(Entry {
                id: r.get(0)?,
                inbound: r.get(1)?,
                time: r.get(2)?,
                state: r.get(3)?,
                taken: r.get(4)?,
                reply_to: r.get(5)?,
                thread: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

pub(super) fn describe(state: &str) -> &'static str {
    match state {
        "confirmed" => "对端已确认取件",
        "unknown" => "已结束本地等待，送达未知",
        "withdrawn" => "已撤回",
        "waiting" => "等待对端读取，可撤回",
        "taken" => "已交给对端，等待对端确认取件",
        _ => "旧版消息，取件情况未知，不可撤回",
    }
}

// No project or grant is inferred from a selected row number. Re-check the
// complete identity and expiration on every GUI request.
pub(super) fn manage(db: &Connection, v: &Value) -> Result<Value> {
    let scope = v["scope"].as_str().context("缺少范围")?;
    let name = v["name"].as_str().context("缺少项目代号")?;
    let g = local(db, scope, name)?;
    ensure!(v["id"] == g.id, "原授权已更换，请刷新");
    let number = || {
        v["message"]
            .as_i64()
            .filter(|&i| i > 0)
            .context("消息编号无效")
    };
    match v["op"].as_str() {
        Some("history") => Ok(json!({"items":g.history(db)?})),
        Some("preview") => {
            let inbound = v["inbound"].as_bool().context("请指定收发方向")?;
            Ok(json!({"text":g.read(db,inbound,number()?,inbound)?}))
        }
        Some("withdraw") => {
            g.withdraw(db, number()?)?;
            Ok(json!({"removed":true}))
        }
        Some("receive") => {
            g.ack(db, true, number()?)?;
            Ok(json!({"confirmed":true}))
        }
        Some("post") => {
            let key = v["requestId"].as_str().context("缺少发件标识")?;
            let (id, replay) = g.enqueue(
                db,
                false,
                v["text"].as_str().context("缺少正文")?,
                Some(key),
                reply::target(v)?,
            )?;
            Ok(json!({"number":id,"replay":replay,"state":g.state(db,false,id)?}))
        }
        _ => bail!("未知信箱操作"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn new_grant() -> Result<(Connection, Grant)> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        grant(&db, "whale/test", "sample", "both")?;
        let g = local(&db, "whale/test", "sample")?;
        Ok((db, g))
    }
    #[test]
    fn pre_v2_does_not_promise_recall_or_blind_delivery() -> Result<()> {
        let (db, g) = new_grant()?;
        let body = vault::protect(&format!("servant.message.v1/{}/false", g.id), "old")?;
        db.execute(
            "INSERT INTO messages(owner,direction,body) VALUES (?,0,?)",
            params![g.id, body],
        )?;
        let id = db.last_insert_rowid();
        let tx = transaction(&db)?;
        assert_eq!(g.state(&tx, false, id)?, "legacy");
        assert!(g.withdraw(&tx, id).is_err());
        assert!(g.ack(&tx, false, id).is_err());
        assert_eq!(g.next(&tx, false)?, Some((id, "old".into())));
        g.ack(&tx, false, id)?;
        tx.commit()?;
        assert_eq!(g.state(&db, false, id)?, "confirmed");
        Ok(())
    }
    #[test]
    fn receipt_requires_handoff_and_cannot_skip_queue() -> Result<()> {
        let (db, g) = new_grant()?;
        let first = g.send(&db, true, "first")?;
        let second = g.send(&db, true, "second")?;
        assert!(g.ack(&db, true, first).is_err());
        let tx = transaction(&db)?;
        assert_eq!(g.read(&tx, true, second, true)?, "second");
        assert!(g.ack(&tx, true, second).is_err());
        assert_eq!(g.state(&tx, true, second)?, "taken");
        tx.rollback()?;
        assert_eq!(g.state(&db, true, second)?, "waiting");
        assert_eq!(g.next(&db, true)?.unwrap().0, first);
        g.ack(&db, true, first)?;
        assert_eq!(g.next(&db, true)?.unwrap().0, second);
        Ok(())
    }
    #[test]
    fn failed_delivery_and_replayed_payload_cannot_consume_or_spoof_a_row() -> Result<()> {
        let (db, g) = new_grant()?;
        let id = g.send(&db, false, "to read")?;
        let other = g.send(&db, false, "wrong")?;
        db.execute(
            "UPDATE messages SET body=(SELECT body FROM messages WHERE id=?) WHERE id=?",
            params![other, id],
        )?;
        assert!(g.next(&db, false).is_err());
        assert_eq!(g.state(&db, false, id)?, "waiting");
        let tx = transaction(&db)?;
        g.withdraw(&tx, id)?;
        g.withdraw(&tx, id)?;
        assert!(g.ack(&tx, false, id).is_err());
        assert_eq!(g.next(&tx, false)?.unwrap().0, other);
        assert!(g.withdraw(&tx, other).is_err());
        tx.commit()?;
        Ok(())
    }
    #[test]
    fn keys_are_scoped_and_pruned_with_receipts() -> Result<()> {
        let (db, g) = new_grant()?;
        let key = "a".repeat(32);
        let tx = transaction(&db)?;
        let (id, _) = g.enqueue(&tx, false, "draft", Some(&key), None)?;
        assert_eq!(
            g.enqueue(&tx, false, "draft", Some(&key), None)?,
            (id, true)
        );
        assert!(g.enqueue(&tx, false, "other", Some(&key), None).is_err());
        let (incoming, _) = g.enqueue(&tx, true, "from peer", Some(&key), None)?;
        assert_ne!(id, incoming);
        g.withdraw(&tx, id)?;
        assert_eq!(
            g.enqueue(&tx, false, "draft", Some(&key), None)?,
            (id, true)
        );
        assert_eq!(g.state(&tx, false, id)?, "withdrawn");
        for i in 0..100 {
            let (number, _) = g.enqueue(&tx, false, "more", Some(&format!("{i:032x}")), None)?;
            g.withdraw(&tx, number)?;
        }
        assert!(g.status(&tx, false, id).is_err());
        assert_eq!(
            tx.query_row("SELECT count(*) FROM mail_keys", [], |r| r.get::<_, i64>(0))?,
            101
        );
        tx.execute("DELETE FROM grants", [])?;
        for table in [
            "messages",
            "mail_delivery",
            "receipts",
            "withdrawn",
            "mail_keys",
        ] {
            assert_eq!(
                tx.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                    .get::<_, i64>(0))?,
                0
            );
        }
        tx.commit()?;
        Ok(())
    }
    #[test]
    fn concurrent_recall_and_pull_cannot_both_win() -> Result<()> {
        let path =
            std::env::temp_dir().join(format!("servant-mail-{}.sqlite3", vault::random::<12>()?));
        let db = Connection::open(&path)?;
        schema(&db)?;
        let key = grant(&db, "whale/test", "sample", "both")?;
        let owner = local(&db, "whale/test", "sample")?;
        let mut delivered = 0;
        for _ in 0..20 {
            let id = owner.send(&db, false, "private test")?;
            let barrier = std::sync::Barrier::new(2);
            let (recalled, pulled) = std::thread::scope(|s| -> Result<_> {
                let thread = s.spawn(|| -> Result<Option<(i64, String)>> {
                    let client = Connection::open(&path)?;
                    client.execute_batch("PRAGMA foreign_keys=ON;")?;
                    barrier.wait();
                    let tx = transaction(&client)?;
                    let result = remote(&tx, &hash(&key))?.next(&tx, false)?;
                    tx.commit()?;
                    Ok(result)
                });
                barrier.wait();
                let tx = transaction(&db)?;
                let recalled = owner.withdraw(&tx, id).is_ok();
                tx.commit()?;
                Ok((recalled, thread.join().unwrap()?))
            })?;
            assert_ne!(recalled, pulled.is_some());
            if let Some((message, body)) = pulled {
                assert_eq!((message, body), (id, "private test".into()));
                owner.ack(&db, false, id)?;
                delivered += 1;
            }
        }
        println!(
            "{delivered} pulls and {} recalls, all exclusive",
            20 - delivered
        );
        drop(db);
        std::fs::remove_file(path)?;
        Ok(())
    }
}
