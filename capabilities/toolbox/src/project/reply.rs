//! Reply links contain only local identifiers. A link belongs to the child,
//! so pruning an older receipt cannot break an in-flight retry or expose text.
use super::*;
use std::fmt::Write as _;

pub(super) fn setup(db: &Connection) -> Result<()> {
    db.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS mail_links(
            child INTEGER PRIMARY KEY,
            owner INTEGER NOT NULL REFERENCES grants(id) ON DELETE CASCADE,
            parent INTEGER NOT NULL,
            root INTEGER NOT NULL,
            CHECK(root > 0 AND root <= parent AND parent < child)
        );
        CREATE TRIGGER IF NOT EXISTS prune_mail_links AFTER DELETE ON receipts
        BEGIN DELETE FROM mail_links WHERE child=old.id; END;",
    )?;
    Ok(())
}

pub(super) fn target(v: &Value) -> Result<Option<i64>> {
    v.get("replyTo")
        .map(|x| x.as_i64().filter(|&i| i > 0).context("无效的回复编号"))
        .transpose()
}
fn links(db: &Connection, owner: i64, id: i64) -> Result<Option<(i64, i64)>> {
    Ok(db
        .query_row(
            "SELECT parent,root FROM mail_links WHERE owner=? AND child=?",
            [owner, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

impl Grant {
    pub(super) fn parent(&self, db: &Connection, id: i64) -> Result<Option<i64>> {
        Ok(links(db, self.id, id)?.map(|(parent, _)| parent))
    }

    // Only after a successful, scoped hand-off. The opposite direction is
    // mandatory, even if the parent has already become a body-free receipt.
    pub(super) fn reply_root(&self, db: &Connection, inbound: bool, parent: i64) -> Result<i64> {
        ensure!(!db.is_autocommit());
        ensure!(
            matches!(self.state(db, !inbound, parent)?, "taken" | "confirmed"),
            "只能回复已取出或已确认的来信"
        );
        Ok(links(db, self.id, parent)?.map_or(parent, |(_, root)| root))
    }

    pub(super) fn incoming(
        &self,
        db: &Connection,
        name: &str,
        id: i64,
        text: &str,
    ) -> Result<String> {
        let reference = annotation(self.parent(db, id)?);
        Ok(format!("项目 {name} #{id}{reference}\n{text}"))
    }

    // Preserve the wire shape of old, unthreaded messages.
    pub(super) fn deliver(&self, db: &Connection) -> Result<Value> {
        let Some((id, body)) = self.next(db, false)? else {
            return Ok(Value::Null);
        };
        let mut msg = json!({"id":id,"body":body});
        if let Some(parent) = self.parent(db, id)? {
            msg["replyTo"] = json!(parent);
        }
        Ok(msg)
    }

    pub(super) fn summary(&self, db: &Connection, name: &str, inbound: bool) -> Result<String> {
        self.check(inbound)?;
        let mut items = self.history(db)?;
        items.retain(|item| item.inbound == inbound);
        let mut result = if inbound {
            // Keep FIFO for outstanding mail. Prefer recent acknowledgements after it.
            items.sort_by_key(|row| {
                let closed = row.state == "confirmed";
                let id = row.id;
                (closed, if closed { -id } else { id })
            });
            let open = items.iter().filter(|r| r.state != "confirmed").count();
            format!("项目 {name} · 待确认收件 {open} 条")
        } else {
            items.sort_unstable_by_key(|r| std::cmp::Reverse(r.id));
            format!("项目 {name} · 最近发件")
        };
        if items.is_empty() {
            result.push_str(if inbound {
                "\n暂无收件记录"
            } else {
                "\n暂无发件记录"
            });
        }
        for row in items.into_iter().take(12) {
            let state = row.state.as_str();
            let label = if inbound {
                match state {
                    "confirmed" => "已确认收件",
                    "taken" => "已取出，待确认",
                    "waiting" => "待取出",
                    _ => "旧版，取件情况未知",
                }
            } else {
                mail::describe(state)
            };
            write!(
                result,
                "\n#{}{} · {label}",
                row.id,
                annotation(row.reply_to)
            )?;
        }
        Ok(result)
    }

    pub(super) fn conversation(&self, db: &Connection, name: &str, id: i64) -> Result<String> {
        self.check(true)?;
        self.check(false)?;
        let items = self.history(db)?;
        let anchor = items
            .iter()
            .find(|r| r.id == id)
            .context("当前授权找不到这条记录")?;
        let mut related = items
            .iter()
            .filter(|r| r.thread == anchor.thread)
            .collect::<Vec<_>>();
        related.sort_by_key(|r| r.id);
        let mut result = format!(
            "项目 {name} · 围绕 #{id} 的往来 · 保留 {} 条",
            related.len()
        );
        if related.len() > 12 {
            result.push_str("（仅显示最近 12 条）");
        }
        for row in related.iter().skip(related.len().saturating_sub(12)) {
            let direction = if row.inbound { "收" } else { "发" };
            let state = match row.state.as_str() {
                "confirmed" => "已确认",
                "taken" => "已取出",
                "waiting" => "待取出",
                "unknown" => "已结束等待，送达未知",
                "withdrawn" => "已撤回",
                _ => "旧版",
            };
            write!(
                result,
                "\n{direction} #{}{} · {state}",
                row.id,
                annotation(row.reply_to)
            )?;
        }
        Ok(result)
    }
}

fn annotation(parent: Option<i64>) -> String {
    parent.map(|p| format!(" · 回复 #{p}")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup_grant() -> Result<(Connection, Grant)> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        grant(&db, "whale/demos", "t", "both")?;
        let g = local(&db, "whale/demos", "t")?;
        Ok((db, g))
    }
    #[test]
    fn no_reply_to_unseen_withdrawn_wrong_scope_or_wrong_direction() -> Result<()> {
        let (db, g) = setup_grant()?;
        let origin = g.send(&db, false, "start")?;
        let rejected =
            |g: &Grant, parent| g.enqueue(&db, true, "reply", None, Some(parent)).is_err();
        assert!(rejected(&g, origin));
        for (i, (scope, mode)) in [
            ("maple/demos", "both"),
            ("whale/other", "both"),
            ("maple/other", "in"),
        ]
        .iter()
        .enumerate()
        {
            grant(&db, scope, "t", mode)?;
            let other = local(&db, scope, "t")?;
            assert!(rejected(&other, origin), "{i}");
        }
        let tx = mail::transaction(&db)?;
        g.withdraw(&tx, origin)?;
        tx.commit()?;
        assert!(rejected(&g, origin));
        let active = g.send(&db, false, "active")?;
        assert_eq!(g.next(&db, false)?.unwrap().0, active);
        assert!(rejected(&local(&db, "maple/demos", "t")?, active));
        assert!(
            g.enqueue(&db, false, "same direction", None, Some(active))
                .is_err()
        );
        let key = "a".repeat(32);
        let (child, _) = g.enqueue(&db, true, "child", Some(&key), Some(active))?;
        let other = g.send(&db, false, "other")?;
        assert!(g.enqueue(&db, true, "child", Some(&key), None).is_err());
        assert!(
            g.enqueue(&db, true, "child", Some(&key), Some(other))
                .is_err()
        );
        assert_eq!(
            g.enqueue(&db, true, "child", Some(&key), Some(active))?,
            (child, true)
        );
        assert_eq!(g.state(&db, false, active)?, "taken");
        assert_eq!(g.state(&db, true, child)?, "waiting");
        assert_eq!(g.history(&db)?.len(), 4);
        assert_eq!(g.parent(&db, child)?, Some(active));
        Ok(())
    }
    #[test]
    fn pruning_is_bounded_and_child_keeps_reference_not_body() -> Result<()> {
        let (db, g) = setup_grant()?;
        let origin = g.send(&db, true, "no-copy")?;
        g.next(&db, true)?;
        g.ack(&db, true, origin)?;
        let key = "b".repeat(32);
        let send = || g.enqueue(&db, false, "followup", Some(&key), Some(origin));
        let (answer, _) = send()?;
        for _ in 0..100 {
            let id = g.send(&db, true, "more")?;
            g.next(&db, true)?;
            g.ack(&db, true, id)?;
        }
        assert!(g.state(&db, true, origin).is_err());
        assert!(g.enqueue(&db, false, "new", None, Some(origin)).is_err());
        assert_eq!(send()?, (answer, true));
        let tx = mail::transaction(&db)?;
        let delivery = g.deliver(&tx)?;
        assert_eq!(
            delivery,
            json!({"id":answer,"body":"followup","replyTo":origin})
        );
        g.ack(&tx, false, answer)?;
        tx.commit()?;
        let (child, _) = g.enqueue(&db, true, "next", None, Some(answer))?;
        assert_eq!(g.history(&db)?[0].thread, origin);
        let summary = g.conversation(&db, "t", child)?;
        assert!(summary.contains("保留 2 条") && !summary.contains("followup"));
        assert!(g.conversation(&db, "t", origin).is_err());
        for _ in 0..100 {
            let id = g.send(&db, false, "filler")?;
            g.next(&db, false)?;
            g.ack(&db, false, id)?;
        }
        assert_eq!(g.parent(&db, answer)?, None);
        assert_eq!(g.parent(&db, child)?, Some(answer));
        db.execute("DELETE FROM grants", [])?;
        assert_eq!(
            db.query_row("SELECT count(*) FROM mail_links", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
        Ok(())
    }
    #[test]
    fn metadata_is_bounded_non_consuming_and_orders_the_next_unread_first() -> Result<()> {
        let (db, g) = setup_grant()?;
        let root = g.send(&db, false, "standalone")?;
        g.next(&db, false)?;
        g.ack(&db, false, root)?;
        for notice in [g.summary(&db, "t", false)?, g.conversation(&db, "t", root)?] {
            assert!(!notice.contains("回复 #0"));
        }
        let mut ids = Vec::new();
        for _ in 0..15 {
            ids.push(g.enqueue(&db, true, "DO NOT SHOW", None, Some(root))?.0);
        }
        let inbox = g.summary(&db, "t", true)?;
        let thread = g.conversation(&db, "t", root)?;
        for text in [&inbox, &thread] {
            assert_eq!(text.lines().count(), 13);
            assert!(!text.contains("DO NOT SHOW"));
        }
        assert!(
            inbox
                .lines()
                .nth(1)
                .unwrap()
                .starts_with(&format!("#{} ", ids[0]))
        );
        assert!(
            thread
                .lines()
                .last()
                .unwrap()
                .contains(&format!("#{} ", ids[14]))
        );
        for id in ids {
            assert_eq!(g.state(&db, true, id)?, "waiting");
        }
        Ok(())
    }
}
