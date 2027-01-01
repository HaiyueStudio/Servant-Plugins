//! Optional MCP project root guard. Bind one file URI without opening, resolving
//! or enumerating that directory. A root is an assertion by a trusted MCP client.
use super::*;

pub(super) fn fingerprint(uri: &str) -> Result<String> {
    let raw = uri
        .strip_prefix("file:///")
        .context("仅接受本地 Windows 目录 URI")?;
    ensure!(
        raw.len() <= 2048 && !raw.contains(['?', '#', '\\']),
        "项目目录 URI 无效"
    );
    let decoded = percent_encoding::percent_decode_str(raw).decode_utf8()?;
    let path = decoded.strip_suffix('/').unwrap_or(&decoded);
    let bytes = path.as_bytes();
    ensure!(
        bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":/",
        "请选择盘符下的单个项目目录"
    );
    ensure!(
        !path[3..].contains(['\\', ':', '?', '*', '"', '<', '>', '|'])
            && !path.chars().any(char::is_control)
            && path[3..]
                .split('/')
                .all(|part| !part.is_empty() && !part.ends_with([' ', '.'])),
        "项目目录路径无效"
    );
    Ok(hash(&format!(
        "servant.root.v1/{}{}",
        (bytes[0] as char).to_ascii_uppercase(),
        &path[1..]
    )))
}

pub(super) fn binding(db: &Connection, id: i64) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT fingerprint FROM root_bindings WHERE owner=?",
            [id],
            |r| r.get(0),
        )
        .optional()?)
}
struct Check {
    nonce: String,
    request: Value,
    started: Instant,
}
pub(super) struct Session {
    root: Option<String>,
    ready: bool,
    pending: Option<Check>,
}
impl Session {
    pub(super) fn new(root: Option<String>) -> Self {
        Self {
            root,
            ready: false,
            pending: None,
        }
    }
    fn reply(id: &Value, result: Result<Value>) -> Value {
        match result {
            Ok(out) => json!({"jsonrpc":"2.0","id":id,"result":out}),
            Err(e) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":e.to_string()}})
            }
        }
    }
    fn finish(
        &self,
        db: &Connection,
        digest: &str,
        check: &Check,
        response: &Value,
    ) -> Result<Value> {
        ensure!(
            check.started.elapsed() < Duration::from_secs(10),
            "项目目录核对超时"
        );
        let roots = response["result"]["roots"]
            .as_array()
            .context("未收到项目目录")?;
        ensure!(roots.len() == 1, "授权仅允许一个项目目录");
        let actual = fingerprint(roots[0]["uri"].as_str().context("缺少项目目录 URI")?)?;
        ensure!(self.root.as_ref() == Some(&actual), "非授权项目目录");
        // Recheck grant and direction in a fresh transaction after the round trip.
        request(db, digest, &check.request)
    }
    pub(super) fn wait_time(&self) -> Option<Duration> {
        self.pending
            .as_ref()
            .map(|p| Duration::from_secs(10).saturating_sub(p.started.elapsed()))
    }
    pub(super) fn timeout(&mut self) -> Option<Value> {
        if self.wait_time().is_some_and(|delay| delay.is_zero()) {
            let check = self.pending.take()?;
            return Some(Self::reply(
                &check.request["id"],
                Err(anyhow::anyhow!("项目目录核对超时")),
            ));
        }
        None
    }
    pub(super) fn respond(
        &mut self,
        db: &Connection,
        digest: &str,
        v: Value,
    ) -> Result<Option<Value>> {
        let method = v["method"].as_str();
        if method.is_none() {
            if self.pending.as_ref().is_some_and(|p| v["id"] == p.nonce)
                && let Some(check) = self.pending.take()
            {
                return Ok(Some(Self::reply(
                    &check.request["id"],
                    self.finish(db, digest, &check, &v),
                )));
            }
            return Ok(None);
        }
        if v.get("id").is_none() {
            if method == Some("notifications/roots/list_changed")
                && let Some(check) = self.pending.take()
            {
                return Ok(Some(Self::reply(
                    &check.request["id"],
                    Err(anyhow::anyhow!("项目目录已切换，请重试")),
                )));
            }
            if method == Some("notifications/cancelled")
                && self
                    .pending
                    .as_ref()
                    .is_some_and(|p| v["params"]["requestId"] == p.request["id"])
            {
                self.pending = None;
            }
            return Ok(None);
        }
        let id = &v["id"];
        let result = match method {
            Some("initialize") if !self.ready => {
                if self.root.is_some() && !v["params"]["capabilities"]["roots"].is_object() {
                    Err(anyhow::anyhow!("此连接需要支持 roots/list 的项目客户端"))
                } else {
                    let out = request(db, digest, &v);
                    self.ready = out.is_ok();
                    out
                }
            }
            Some("initialize") => Err(anyhow::anyhow!("已初始化")),
            _ if !self.ready => Err(anyhow::anyhow!("需要初始化")),
            Some("tools/call") if self.root.is_some() => {
                if self
                    .pending
                    .as_ref()
                    .is_some_and(|p| p.started.elapsed() < Duration::from_secs(10))
                {
                    Err(anyhow::anyhow!("另一项操作正在核对项目目录"))
                } else if remote(db, digest).is_err() {
                    Err(anyhow::anyhow!("授权已失效"))
                } else {
                    let nonce = vault::random::<12>()?;
                    let query =
                        json!({"jsonrpc":"2.0","id":nonce,"method":"roots/list","params":{}});
                    self.pending = Some(Check {
                        nonce,
                        request: v,
                        started: Instant::now(),
                    });
                    return Ok(Some(query));
                }
            }
            _ => request(db, digest, &v),
        };
        Ok(Some(Self::reply(id, result)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_check_cannot_survive_cancel_timeout_switch_or_revoke() -> Result<()> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        let key = grant(&db, "maple/studio", "work", "both")?;
        let digest = hash(&key);
        let mut session = Session::new(Some(fingerprint("file:///D:/Synthetic")?));
        session.respond(
            &db,
            &digest,
            json!({"method":"initialize","id":0,"params":{"capabilities":{"roots":{}}}}),
        )?;
        let message = json!({"method":"tools/call","id":1,"params":{"name":"servant_send","arguments":{"text":"deny"}}});
        for op in ["cancel", "timeout", "switch", "revoke"] {
            let sent = session.respond(&db, &digest, message.clone())?.unwrap();
            assert_eq!(sent["method"], "roots/list");
            let response =
                json!({"id":sent["id"],"result":{"roots":[{"uri":"file:///D:/Synthetic"}]}});
            match op {
                "cancel" => {
                    session.respond(
                        &db,
                        &digest,
                        json!({"method":"notifications/cancelled","params":{"requestId":1}}),
                    )?;
                }
                "timeout" => {
                    session.pending.as_mut().unwrap().started -= Duration::from_secs(11);
                    assert_eq!(session.timeout().unwrap()["id"], 1);
                }
                "switch" => {
                    session.respond(
                        &db,
                        &digest,
                        json!({"method":"notifications/roots/list_changed"}),
                    )?;
                }
                _ => {
                    db.execute("DELETE FROM grants", [])?;
                }
            }
            let result = session.respond(&db, &digest, response)?;
            if op == "revoke" {
                assert!(result.unwrap()["error"].is_object());
            } else {
                assert!(result.is_none());
            }
            assert_eq!(
                db.query_row("SELECT COUNT(*) FROM messages", [], |r| r.get::<_, i64>(0))?,
                0
            );
        }
        Ok(())
    }
    #[test]
    fn exact_root_comparison_never_uses_the_filesystem() -> Result<()> {
        let root = fingerprint("file:///d:/Dev%20Work/地图/")?;
        assert_eq!(
            root,
            fingerprint("file:///D:/Dev%20Work/%E5%9C%B0%E5%9B%BE")?
        );
        assert_ne!(root, fingerprint("file:///d:/Dev%20Work/地图/archive")?);
        for bad in [
            "file://host/share",
            "file:///C:/",
            "file:///D:/a/%2E%2E/b",
            "file:///D:/a%5Cb",
            "file:///D:/a?query",
            "https://example.invalid",
        ] {
            assert!(fingerprint(bad).is_err());
        }
        Ok(())
    }
}
