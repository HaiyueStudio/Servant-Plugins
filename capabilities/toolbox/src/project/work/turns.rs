use super::*;

fn page(api: &mut impl Backend, t: &Target, n: usize, view: &str) -> Result<Vec<Value>> {
    let mut result = api.call(
        "thread/turns/list",
        json!({"threadId":t.thread,"sortDirection":"desc","limit":n,"itemsView":view}),
    )?;
    let rows = result["data"]
        .as_array_mut()
        .context("无法读取工作会话进度")?;
    ensure!(
        rows.len() <= n && rows.iter().all(|r| r["id"].as_str().is_some_and(uuid)),
        "会话轮次格式不受支持"
    );
    Ok(std::mem::take(rows))
}
pub(super) fn latest(
    api: &mut impl Backend,
    t: &Target,
    include_latest: bool,
    current: bool,
) -> Result<Option<String>> {
    let rows = page(
        api,
        t,
        if include_latest || current { 2 } else { 1 },
        "notLoaded",
    )?;
    let skip = usize::from(
        include_latest || (current && rows.first().is_some_and(|r| r["status"] == "inProgress")),
    );
    Ok(rows
        .get(skip)
        .and_then(|r| r["id"].as_str())
        .map(str::to_owned))
}

fn answer(turn: &Value) -> Option<String> {
    if turn["status"] != "completed" {
        return None;
    }
    let text = turn["items"]
        .as_array()?
        .iter()
        .rev()
        .find(|i| i["type"] == "agentMessage" && i["phase"] == "final_answer")?["text"]
        .as_str()?;
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
        .take(4097)
        .collect();
    if cleaned.trim().is_empty() {
        return None;
    }
    if cleaned.len() <= 4096 {
        return Some(cleaned);
    }
    let mut cut = 4000;
    while !cleaned.is_char_boundary(cut) {
        cut -= 1;
    }
    Some(format!(
        "{}\n…（长回复已截取，请在桌面会话查看全文）",
        &cleaned[..cut]
    ))
}
impl Link {
    pub(super) fn poll(&mut self, db: &Connection, api: &mut impl Backend) -> Result<Value> {
        self.check(db)?;
        self.target.verify(api)?;
        let rows = page(api, &self.target, 17, "notLoaded")?;
        let count = match &self.cursor {
            Some(id) => rows
                .iter()
                .position(|t| t["id"] == *id)
                .context("会话已回退或积压超过 16 轮，请在客户端查看并重连")?,
            None => rows.len(),
        };
        ensure!(count <= 16, "会话积压过多，请在客户端查看并重连");
        let running = rows.iter().any(|r| r["status"] == "inProgress");
        let mut added = 0;
        let mut state = "";
        let mut next = self.cursor.clone();
        let mut incoming = Vec::new();
        if count > 0 {
            let inbound = self.mode != "out";
            let body = if inbound && rows[..count].iter().any(|r| r["status"] == "completed") {
                self.check(db)?;
                let full = page(api, &self.target, count, "full")?;
                if full.len() != count
                    || full
                        .iter()
                        .zip(&rows)
                        .any(|(a, b)| a["id"] != b["id"] || a["status"] != b["status"])
                {
                    return Ok(json!({"received":0,"state":"waiting","running":true}));
                }
                self.target.verify(api)?;
                full
            } else {
                rows[..count].to_vec()
            };
            for turn in body.iter().rev() {
                if turn["status"] == "inProgress" {
                    break;
                }
                let id = field(turn, "id")?;
                // A second App Server can label the current desktop writer's
                // unfinished turn as interrupted. Never consume that frontier
                // before a final answer or a successor confirms its state.
                if inbound && rows[0]["id"] == turn["id"] && answer(turn).is_none() {
                    state = "waiting";
                    break;
                }
                let client = turn["items"]
                    .as_array()
                    .and_then(|items| items.iter().find(|i| i["type"] == "userMessage"))
                    .and_then(|user| user["clientId"].as_str());
                let parent = if let Some(key) = client {
                    db.query_row(
                        "SELECT message FROM work_submissions WHERE owner=?1 AND client=?2 UNION ALL SELECT message FROM work_claims WHERE owner=?1 AND client=?2
                         UNION ALL SELECT message FROM work_ended WHERE owner=?1 AND client=?2 AND matched IS NULL",
                        params![self.id, key],
                        |r| r.get::<_, i64>(0),
                    )
                    .optional()?
                } else {
                    None
                };
                state = if turn["status"] == "completed" {
                    "completed"
                } else {
                    "failed"
                };
                if inbound && let Some(text) = answer(turn) {
                    incoming.push((
                        hash(&format!("work-reply/{}/{id}", self.target.thread)),
                        text,
                        parent,
                    ));
                }
                next = Some(id.into());
            }
        }
        let tx = mail::transaction(db)?;
        let g = self.check(&tx)?;
        for (key, text, parent) in incoming {
            if let Some(mid) = parent {
                if let Some(client) = self.claim(&tx, mid)? {
                    self.confirm(&tx, mid, &client)?;
                } else {
                    g.match_late(&tx, mid)?;
                }
            }
            let (_, replayed) = g.enqueue(&tx, true, &text, Some(&key[..32]), parent)?;
            if !replayed {
                added += 1;
            }
        }
        tx.commit()?;
        self.cursor = next;
        Ok(json!({"received":added,"running":running,"state":state}))
    }

    fn claim(&self, db: &Connection, mid: i64) -> Result<Option<String>> {
        Ok(db
            .query_row(
                "SELECT client FROM work_claims WHERE owner=? AND message=?",
                params![self.id, mid],
                |r| r.get(0),
            )
            .optional()?)
    }
    fn confirm(&self, tx: &Connection, mid: i64, client: &str) -> Result<()> {
        ensure!(
            !tx.is_autocommit() && self.claim(tx, mid)?.as_deref() == Some(client),
            "取件记录已变化"
        );
        self.check(tx)?.ack(tx, false, mid)?;
        tx.execute(
            "INSERT INTO work_submissions(message,owner,client) VALUES(?,?,?)",
            params![mid, self.id, client],
        )?;
        Ok(())
    }
    pub(super) fn resolve(
        &mut self,
        db: &Connection,
        api: &mut impl Backend,
        v: &Value,
    ) -> Result<Value> {
        let end = v["op"] == "end_wait";
        let (mid, digest, token, created) = self.review.take().context("请先核对结果未知的发件")?;
        ensure!(
            v["number"] == mid
                && v["token"] == token
                && v["thread"] == self.target.thread
                && if end {
                    v["confirm"] == true && v["received"].is_null()
                } else {
                    v["received"] == true
                },
            "请核对本次操作与消息编号"
        );
        self.check(db)?.check(false)?;
        self.target.verify(api)?;
        let tx = mail::transaction(db)?;
        let g = self.check(&tx)?;
        ensure!(
            created.elapsed() < Duration::from_secs(120)
                && g.state(&tx, false, mid)? == "taken"
                && hash(&g.read(&tx, false, mid, false)?) == digest,
            "预览失效"
        );
        let client = self.claim(&tx, mid)?.context("未找到取件记录")?;
        if end {
            g.end_wait(&tx, mid, &client)?;
        } else {
            self.confirm(&tx, mid, &client)?;
        }
        tx.commit()?;
        Ok(json!({"number":mid,"state":if end {"unknown"}else{"resolved"}}))
    }
    pub(super) fn preview(&mut self, db: &Connection, inspect: bool) -> Result<Value> {
        self.review = None;
        let tx = mail::transaction(db)?;
        let g = self.check(&tx)?;
        g.check(false)?;
        let mid: Option<i64> = tx.query_row(
            "SELECT min(id) FROM messages WHERE owner=? AND direction=0",
            [g.id],
            |r| r.get(0),
        )?;
        let mid = mid.context("没有待发送消息，请先在桌宠中拟发并确认入队")?;
        let state = g.state(&tx, false, mid)?;
        let unknown = inspect && state == "taken" && self.claim(&tx, mid)?.is_some();
        ensure!(
            state == "waiting" || unknown,
            "上次发送结果不明，请先在客户端核对。不会自动重发"
        );
        let body = g.read(&tx, false, mid, false)?;
        ensure!(
            !body
                .chars()
                .any(|c| matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
            "请移除双向控制字符"
        );
        tx.commit()?;
        let token = vault::random::<16>()?;
        self.review = Some((mid, hash(&body), token.clone(), Instant::now()));
        Ok(json!({"number":mid,"text":body,"token":token,"unknown":unknown}))
    }

    pub(super) fn submit(
        &mut self,
        db: &Connection,
        api: &mut impl Backend,
        v: &Value,
    ) -> Result<Value> {
        let (mid, digest, token, created) = self.review.take().context("请先核对待发内容")?;
        ensure!(
            v["token"] == token
                && v["confirm"] == true
                && v["number"] == mid
                && v["thread"] == self.target.thread,
            "本次确认无效"
        );
        self.check(db)?.check(false)?;
        self.target.verify(api)?;
        let existing = page(api, &self.target, 1, "notLoaded")?;
        ensure!(
            existing.first().is_none_or(|r| r["status"] != "inProgress"),
            "会话忙，请稍后重新预览"
        );
        ensure!(
            existing.first().is_some_and(|r| r["status"] != "completed")
                || existing.first().and_then(|r| r["id"].as_str()) == self.cursor.as_deref(),
            "请先同步会话"
        );
        // A desktop-owned thread has another active writer. Use its queue;
        // never take over the writer or modify its environment or permissions.
        let client = vault::random::<16>()?;
        let client = format!(
            "{}-{}-4{}-8{}-{}",
            &client[..8],
            &client[8..12],
            &client[13..16],
            &client[17..20],
            &client[20..]
        );
        // Claim the exact displayed FIFO item once before any remote side effect.
        // On a disconnect, leave it taken rather than blindly resending.
        let tx = mail::transaction(db)?;
        let g = self.check(&tx)?;
        ensure!(created.elapsed() < Duration::from_secs(120), "预览已过期");
        ensure!(g.state(&tx, false, mid)? == "waiting", "消息状态已变更");
        let (number, body) = g.next(&tx, false)?.context("消息已被撤回")?;
        ensure!(number == mid && hash(&body) == digest, "发件已改变");
        tx.execute(
            "INSERT INTO work_claims(message,owner,client) VALUES(?,?,?)",
            params![mid, self.id, client],
        )?;
        tx.commit()?;
        let accepted = api
            .call(
                "thread/queue/add",
                json!({"threadId":self.target.thread,"clientUserMessageId":client,
            "input":[{"type":"text","text":body,"text_elements":[]}]}),
            )
            .context("客户端接收状态不明，请在工作会话核对，不会自动重试")?;
        let queued = &accepted["queuedSubmission"];
        ensure!(
            queued["clientUserMessageId"] == client
                && queued["input"][0]["text"] == body
                && queued["id"].as_str().is_some_and(|s| !s.is_empty()),
            "客户端回执异常，请核对工作会话，勿重发"
        );
        let tx = mail::transaction(db)?;
        self.confirm(&tx, mid, &client)?;
        tx.commit()?;
        Ok(json!({"number":mid,"state":"queued"}))
    }
}
