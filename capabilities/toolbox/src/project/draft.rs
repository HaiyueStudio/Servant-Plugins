//! Foreground Pet only. There is no draft endpoint in MCP or the JSONL tool API.
//! A confirmation spends one in-memory review. Delivery is still a separate action.
use super::*;

pub(super) struct Draft {
    scope: String,
    project: String,
    owner: i64,
    grant_digest: String,
    expires: Instant,
    code: String,
    parent: Option<i64>,
    text: String,
}

impl Draft {
    fn review(
        db: &Connection,
        scope: &str,
        project: &str,
        reply: bool,
        content: &str,
    ) -> Result<(Self, String)> {
        let g = local(db, scope, project)?;
        g.check(false)?;
        let (parent, body) = if reply {
            let (number, body) = content
                .split_once('|')
                .context("用法：回复项目 代号 | #收件编号 | 正文")?;
            let id = number.trim().trim_start_matches('#').parse::<i64>()?;
            g.reply_root(db, false, id)?;
            (Some(id), body)
        } else {
            (None, content)
        };
        // Normalize the visible message once, never reparse it on confirmation.
        let text = body.trim().replace("\r\n", "\n").replace('\r', "\n");
        mail::validate(&text)?;
        ensure!(!text.chars().any(|ch| matches!(ch, '\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),
            "草稿包含不可见的换行或方向控制符，请移除后重试");
        let grant_digest =
            db.query_row("SELECT digest FROM grants WHERE id=?", [g.id], |r| r.get(0))?;
        let code = vault::random::<6>()?.to_ascii_uppercase();
        let label = parent
            .map(|id| format!("回复收件 #{id}，不附带原文"))
            .unwrap_or_else(|| "新发件".into());
        // Prefix every line, including any command-like content. The worst-case
        // expansion of the 4096-byte message stays below the host's 16 KiB limit.
        let body = text.replace('\n', "\n| ");
        let notice = format!(
            "发件预览 · 尚未投递 · {label}\n| {body}\n\n目标 {scope} / {project} · {} 字节\n核对后两分钟内输入 /tools 确认发件 {project} | {code}\n取消用 /tools 放弃草稿",
            text.len()
        );
        Ok((
            Self {
                scope: scope.into(),
                project: project.into(),
                owner: g.id,
                grant_digest,
                expires: Instant::now() + Duration::from_secs(120),
                code,
                parent,
                text,
            },
            notice,
        ))
    }

    fn confirm(self, db: &Connection, scope: &str, project: &str, code: &str) -> Result<String> {
        ensure!(
            self.expires > Instant::now()
                && self.scope == scope
                && self.project == project
                && self.code.eq_ignore_ascii_case(code.trim()),
            "项目或核对码不匹配，或已超时。请重新拟稿"
        );
        let g = local(db, scope, project)?;
        ensure!(
            g.id == self.owner
                && db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM grants WHERE id=? AND digest=?)",
                    params![g.id, self.grant_digest],
                    |r| r.get::<_, bool>(0)
                )?,
            "原授权已更换，请重新拟稿"
        );
        let (id, _) = g.enqueue(db, false, &self.text, None, self.parent)?;
        let suffix = self
            .parent
            .map(|p| format!(" · 回复 #{p}"))
            .unwrap_or_default();
        Ok(format!(
            "已加入 {project} 的发件箱 #{id}{suffix}，等待对端读取"
        ))
    }
}

impl Watch {
    pub(super) fn expire_review(&mut self, scope: &str) {
        if self
            .draft
            .as_ref()
            .is_some_and(|d| d.scope != scope || d.expires <= Instant::now())
        {
            self.draft = None;
        }
    }
    pub(super) fn compose(&mut self, scope: &str, op: &str, args: &str) -> Result<Value> {
        // Any new attempt, including malformed input, supersedes the old review.
        let previous = self.draft.take();
        if op == "放弃草稿" {
            return Ok(json!({"notice":"已清空当前工具会话的待发草稿，历史预览不再可用。"}));
        }
        let (project, content) = args.split_once('|').context("需要项目代号和分隔符 |")?;
        let project = project.trim();
        ensure!(valid(project), "需要项目代号");
        let db = open()?;
        let tx = mail::transaction(&db)?;
        if op == "确认发件" {
            let draft = previous.context("没有有效草稿，请在当前工具会话重新拟稿")?;
            let notice = draft.confirm(&tx, scope, project, content)?;
            tx.commit()?;
            return Ok(json!({"notice":notice}));
        }
        ensure!(matches!(op, "拟发项目" | "回复项目"));
        let (draft, notice) = Draft::review(&tx, scope, project, op == "回复项目", content)?;
        tx.commit()?;
        self.draft = Some(draft);
        Ok(json!({"notice":notice}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previews_do_not_stage_writes_or_cross_sessions() -> Result<()> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        let scope = "maple/f";
        grant(&db, scope, "t", "both")?;
        let g = local(&db, scope, "t")?;
        let tx = mail::transaction(&db)?;
        let make = |body: &str| Draft::review(&tx, scope, "t", false, body);
        let (a, preview) = make(" ok\r\n/tools thing\rfirst|last ")?;
        assert_eq!(a.text, "ok\n/tools thing\nfirst|last");
        assert!(preview.contains("\n| /tools thing\n| first|last"));
        assert!(make("\u{202e}abc").is_err());
        assert!(make(&"字".repeat(1366)).is_err());
        assert!(make(&format!("a{}b", "\n".repeat(4094)))?.1.len() < 16384);
        let mut state = Watch {
            draft: Some(a),
            ..Default::default()
        };
        state.bind("whale/f");
        assert!(state.draft.is_none());
        let (mut b, _) = make("expired")?;
        b.expires = Instant::now();
        let token = b.code.clone();
        assert!(b.confirm(&tx, scope, "t", &token).is_err());
        let (c, _) = make("old")?;
        let token = c.code.clone();
        tx.execute("UPDATE grants SET digest='changed'", [])?;
        assert!(c.confirm(&tx, scope, "t", &token).is_err());
        assert!(g.next(&tx, false)?.is_none());
        Ok(())
    }
}
