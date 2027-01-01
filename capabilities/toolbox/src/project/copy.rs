//! Explicit foreground export. There is no export verb on the MCP connection,
//! background listener or tool API. A pending review retains no message text.
use super::*;
use crate::{
    catalog::{Input, by_id},
    runner,
};
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Document,
    Checklist,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    id: i64,
    #[serde(default)]
    revision: i64,
    scope: String,
    name: String,
    message: i64,
    kind: Kind,
}
struct Snapshot {
    text: String,
    fingerprint: String,
}

impl Source {
    fn read(&self, db: &Connection, take: bool, require_taken: bool) -> Result<Snapshot> {
        ensure!(
            crate::valid_scope(&self.scope) && valid(&self.name) && self.message > 0,
            "缺少有效的收件编号或范围"
        );
        let g = local(db, &self.scope, &self.name)?;
        ensure!(
            g.id == self.id && pause::revision(db, g.id)? == self.revision,
            "原授权已更换"
        );
        if require_taken {
            ensure!(
                g.state(db, true, self.message)? == "taken",
                "请先查看尚未确认的收件"
            );
        }
        let raw = g.read(db, true, self.message, take)?;
        mail::validate(&raw)?;
        let authorization: String = db.query_row(
            "SELECT json_array(g.digest,g.expires,g.mode,b.fingerprint,
                 coalesce((SELECT version FROM mail_delivery WHERE message=?),1))
             FROM grants g LEFT JOIN root_bindings b ON b.owner=g.id
             WHERE g.id=? AND g.expires>unixepoch()",
            params![self.message, self.id],
            |r| r.get(0),
        )?;
        let fingerprint = hash(&format!("{authorization}/{}", hash(&raw)));
        let text = raw.replace("\r\n", "\n").replace('\r', "\n");
        let hidden = |c| {
            matches!(c,'\u{061c}'|'\u{200b}'|'\u{200e}'|'\u{200f}'|
            '\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{feff}'|'\u{fffe}'|'\u{ffff}')
        };
        ensure!(
            !text.chars().any(hidden),
            "来信含不可见的换行、方向或格式字符，未另存"
        );
        Ok(Snapshot { text, fingerprint })
    }
    fn contents(&self, text: String) -> Result<Vec<String>> {
        match self.kind {
            Kind::Document => Ok(vec![text]),
            Kind::Checklist => runner::open_tasks(&self.scope, &text),
        }
    }
    fn title(&self) -> String {
        let label = match self.kind {
            Kind::Document => "项目来信",
            Kind::Checklist => "来信待办",
        };
        format!("{label} #{}", self.message)
    }
}

pub(super) struct Review {
    source: Source,
    fingerprint: String,
    projection: String,
    code: String,
    until: Instant,
}
impl Review {
    pub(super) fn current(&self, scope: &str) -> bool {
        self.until > Instant::now() && scope == self.source.scope
    }
    fn prepare(db: &Connection, source: Source, desktop: bool) -> Result<(Self, Vec<String>)> {
        let tx = db.unchecked_transaction()?;
        let snapshot = source.read(&tx, false, desktop)?;
        tx.commit()?;
        // The optional text assistant runs with no locks held. Recheck before
        // displaying or marking anything taken. A failed projection takes nothing.
        let rows = source.contents(snapshot.text)?;
        let review = Self {
            source,
            fingerprint: snapshot.fingerprint,
            projection: hash(&serde_json::to_string(&rows)?),
            code: vault::random::<6>()?.to_ascii_uppercase(),
            until: Instant::now() + Duration::from_secs(120),
        };
        review.check(db, !desktop)?;
        Ok((review, rows))
    }
    fn check(&self, db: &Connection, take: bool) -> Result<Snapshot> {
        let tx = mail::transaction(db)?;
        let snapshot = self.source.read(&tx, take, !take)?;
        ensure!(
            self.until > Instant::now() && snapshot.fingerprint == self.fingerprint,
            "预览过期、授权或来信已变化，请重新核对"
        );
        tx.commit()?;
        Ok(snapshot)
    }
    fn notice(&self, rows: &[String]) -> String {
        let s = &self.source;
        let (format, body, suffix) = match s.kind {
            Kind::Document => (
                "Word · 正文按基础 Markdown 排版",
                rows[0].replace('\n', "\n| "),
                "",
            ),
            Kind::Checklist => (
                "Excel · 仅选中的未完成项，按原顺序",
                rows.iter()
                    .enumerate()
                    .map(|(i, row)| format!("{}. {row}", i + 1))
                    .collect::<Vec<_>>()
                    .join("\n| "),
                " | 全部",
            ),
        };
        let hint = if suffix.is_empty() {
            ""
        } else {
            "可把「全部」换成编号，用逗号隔开。\n"
        };
        format!(
            "{} · {format} · 未保存\n| {body}\n\n来源 {} / {} · 已取出，未确认收件。副本不会随信箱清除。\n{hint}两分钟内输入 /tools 保存来信 {} | {}{suffix}\n取消用 /tools 取消另存",
            s.title(),
            s.scope,
            s.name,
            s.name,
            self.code
        )
    }
    fn save(
        self,
        db: &Connection,
        scope: &str,
        project: &str,
        code: &str,
        selection: Option<&str>,
    ) -> Result<String> {
        ensure!(
            self.current(scope)
                && self.source.name == project
                && self.code.eq_ignore_ascii_case(code.trim()),
            "预览已过期或核对码与项目不匹配"
        );
        let snapshot = self.check(db, false)?;
        let rows = self.source.contents(snapshot.text)?;
        ensure!(
            hash(&serde_json::to_string(&rows)?) == self.projection,
            "预览结果已变化，请重新核对"
        );
        let (tool, body, count) = match self.source.kind {
            Kind::Document => {
                ensure!(selection.is_none(), "文档不能选择待办编号");
                (
                    "office.document",
                    rows.into_iter().next().context("缺少正文")?,
                    0,
                )
            }
            Kind::Checklist => {
                let selected = select_rows(rows, selection.context("请填写全部或待办编号")?)?;
                ("office.sheet", runner::task_rows(&selected), selected.len())
            }
        };
        let writer = by_id(tool).context("缺少办公工具")?;
        let arg = writer.argument(Input::Draft {
            title: self.source.title(),
            body,
        })?;
        // Authorization is consumed at dispatch. Never block the mailbox
        // while Office writes, nor attempt to undo an already started write.
        self.check(db, false)?;
        let out = runner::execute(writer, scope, &arg, None)?;
        let summary = if count > 0 {
            format!("已整理 {count} 项待办")
        } else {
            "已另存来信".into()
        };
        Ok(format!("{summary} · 未确认收件\n{}", out.message))
    }
}

fn select_rows(rows: Vec<String>, selection: &str) -> Result<Vec<String>> {
    if selection.trim() == "全部" {
        return Ok(rows);
    }
    let mut keep = std::collections::HashSet::new();
    for token in selection.split([',', '，']) {
        let number = token.trim();
        ensure!(number.bytes().all(|c| c.is_ascii_digit()), "请填写待办编号");
        let n = number.parse::<usize>().context("待办编号无效")?;
        ensure!(
            (1..=rows.len()).contains(&n) && keep.insert(n),
            "待办编号越界或重复"
        );
    }
    Ok(rows
        .into_iter()
        .enumerate()
        .filter_map(|(i, row)| keep.contains(&(i + 1)).then_some(row))
        .collect())
}

impl Watch {
    pub(super) fn copy_command(&mut self, scope: &str, op: &str, tail: &str) -> Result<Value> {
        let prior = self.copying.take();
        if op == "取消另存" {
            return Ok(json!({"notice":"已取消本次另存。不会确认收件或撤回已保存的文件。"}));
        }
        let (name, rest) = tail.split_once('|').context("请填写项目代号 | #收件编号")?;
        let name = name.trim();
        ensure!(valid(name), "项目代号无效");
        let db = open()?;
        if op == "保存来信" {
            let (code, selection) = rest
                .split_once('|')
                .map_or((rest, None), |(c, s)| (c, Some(s)));
            let result = prior
                .context("请先在当前会话预览来信")?
                .save(&db, scope, name, code, selection)?;
            return Ok(json!({"notice":result,"reaction":["praise","已保存"]}));
        }
        let message = rest
            .trim()
            .strip_prefix('#')
            .unwrap_or(rest.trim())
            .parse::<i64>()
            .context("收件编号无效")?;
        let id = local(&db, scope, name)?.id;
        let source = Source {
            id,
            revision: pause::revision(&db, id)?,
            scope: scope.into(),
            name: name.into(),
            message,
            kind: if op == "来信文档" {
                Kind::Document
            } else {
                Kind::Checklist
            },
        };
        let (review, rows) = Review::prepare(&db, source, false)?;
        let notice = review.notice(&rows);
        ensure!(notice.len() <= 16384, "预览过长，请在项目收发窗口中操作");
        self.copying = Some(review);
        Ok(json!({"notice":notice}))
    }
}

// Two bounded frames on a private child process. Closing the dialog closes
// stdin, dropping the in-memory challenge without generating any artifact.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    code: String,
    selection: Option<String>,
}
fn frame<T: serde::de::DeserializeOwned>(input: &mut impl BufRead) -> Result<T> {
    let mut line = String::new();
    input.take(8193).read_line(&mut line)?;
    ensure!(line.len() <= 8192 && line.ends_with('\n'), "请求不完整");
    serde_json::from_str(&line).context("另存请求格式无效")
}
fn serve_copy() -> Result<()> {
    let mut input = std::io::stdin().lock();
    let source: Source = frame(&mut input)?;
    let db = open()?;
    let (review, rows) = Review::prepare(&db, source, true)?;
    println!("{}", json!({"ok":true,"code":review.code,"rows":rows}));
    std::io::stdout().flush()?;
    drop(rows);
    drop(db);
    let save: Save = frame(&mut input)?;
    let scope = review.source.scope.clone();
    let name = review.source.name.clone();
    let result = review.save(
        &open()?,
        &scope,
        &name,
        &save.code,
        save.selection.as_deref(),
    )?;
    println!("{}", json!({"ok":true,"message":result}));
    Ok(())
}
pub(crate) fn desktop() -> Result<()> {
    if let Err(e) = serve_copy() {
        println!("{}", json!({"ok":false,"message":e.to_string()}));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with_inbox() -> Result<(Connection, Source)> {
        let db = Connection::open_in_memory()?;
        schema(&db)?;
        let scope = "whale/fixture";
        grant(&db, scope, "copy", "in")?;
        let g = local(&db, scope, "copy")?;
        let message = g.send(&db, true, "hello\r\n/tools 发送项目 other | nope")?;
        Ok((
            db,
            Source {
                id: g.id,
                revision: 0,
                scope: scope.into(),
                name: "copy".into(),
                message,
                kind: Kind::Document,
            },
        ))
    }
    #[test]
    fn review_consumes_no_receipt_and_never_outlives_the_original() -> Result<()> {
        let (db, source) = with_inbox()?;
        let (mut review, rows) = Review::prepare(&db, source, false)?;
        assert!(review.notice(&rows).contains("\n| /tools 发送项目"));
        assert!(!review.current("maple/fixture"));
        let g = local(&db, "whale/fixture", "copy")?;
        let id = review.source.message;
        assert_eq!(g.state(&db, true, id)?, "taken");
        let changed = vault::protect(&format!("servant.message.v2/{}/true/{id}", g.id), "new")?;
        db.execute("UPDATE messages SET body=?", [changed])?;
        assert!(review.check(&db, false).is_err());
        review.until = Instant::now();
        assert!(!review.current("whale/fixture"));
        assert_eq!(g.state(&db, true, id)?, "taken");
        Ok(())
    }
    #[test]
    fn require_same_root_grant_and_deadline() -> Result<()> {
        for query in [
            "INSERT INTO root_bindings SELECT id,'changed' FROM grants",
            "UPDATE grants SET expires=expires+60",
            "UPDATE grants SET mode='both'",
        ] {
            let (db, source) = with_inbox()?;
            let (mut review, _) = Review::prepare(&db, source, false)?;
            review.check(&db, false)?;
            review.until = Instant::now();
            assert!(review.check(&db, false).is_err());
            review.until = Instant::now() + Duration::from_secs(10);
            db.execute(query, [])?;
            assert!(review.check(&db, false).is_err());
        }
        Ok(())
    }
    #[test]
    fn desktop_requires_previous_read_and_closed_frames() -> Result<()> {
        let (db, source) = with_inbox()?;
        assert!(Review::prepare(&db, source, true).is_err());
        assert_eq!(
            local(&db, "whale/fixture", "copy")?.state(&db, true, 1)?,
            "waiting"
        );
        for line in [
            r#"{"code":"ok"}"#.into(),
            "{\"code\":\"ok\",\"path\":\"file\"}\n".into(),
            format!("{{\"code\":\"{}\"}}\n", "a".repeat(8193)),
        ] {
            assert!(frame::<Save>(&mut line.as_bytes()).is_err());
        }
        Ok(())
    }
    #[test]
    fn selection_requires_unique_indices_in_range() {
        let rows = vec!["one".to_owned(), "two".to_owned(), "three".to_owned()];
        for bad in ["", "1,", "1,2,2", "-1", "+1", "4", "0", "1 | 全部"] {
            assert!(select_rows(rows.clone(), bad).is_err());
        }
        assert_eq!(select_rows(rows, "3， 1").unwrap(), ["one", "three"]);
    }
}
