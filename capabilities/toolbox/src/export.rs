//! Explicit export is a single-use protocol, not a general tool invocation.
//! Only the reviewed title, answer body, format and actor are accepted.
use crate::catalog::{Input, Tool, by_id};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};

const DOC: usize = 40000;
const LIST: usize = 15000;
pub fn formats() -> Value {
    json!({"api":1,"formats":[
        {"id":"document","label":"Word 文档","description":"保留正文，转换基础 Markdown，生成新的 DOCX。","limit":DOC},
        {"id":"checklist","label":"Excel 待办表","description":"只提取未勾选的 Markdown 待办，跳过代码块并去重。","limit":LIST}
    ]})
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    Document,
    Checklist,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    scope: String,
    format: Format,
    title: String,
    body: String,
}

fn prepare(req: &Value) -> Result<(String, &'static Tool, String)> {
    let Draft {
        scope,
        format,
        title,
        body,
    } = serde_json::from_value(req.clone()).context("无效的回复草稿")?;
    ensure!(crate::valid_scope(&scope), "缺少角色与项目范围");
    let (id, limit) = match format {
        Format::Document => ("office.document", DOC),
        Format::Checklist => ("flow.checklist", LIST),
    };
    ensure!(
        body.len() <= limit
            && body
                .chars()
                .all(|c| !c.is_control() || matches!(c, '\t' | '\n')),
        "正文过长或包含控制字符"
    );
    let tool = by_id(id).context("未安装该导出格式")?;
    let argument = tool.argument(Input::Draft { title, body })?;
    Ok((scope, tool, argument))
}

pub fn serve() -> Result<()> {
    let manifest = json!({"id":"tools","version":env!("CARGO_PKG_VERSION"),
        "permissions":["reply.explicit","actor.scope","artifact.create"],
        "provides":[{"name":"desktop.export","major":1,"method":"desktop.export"}]});
    let mut spent = false;
    crate::service::serve_manifest(
        manifest,
        false,
        |p| {
            ensure!(!std::mem::replace(&mut spent, true), "本次导出已结束");
            let (scope, tool, arg) = prepare(p)?;
            let result = crate::runner::execute(tool, &scope, &arg, None)?;
            Ok(json!({"notice":result.message}))
        },
        || {},
    )
}

#[test]
fn reply_is_never_a_command() {
    let mut req = json!({"scope":"maple/test","title":"记录","format":"document","body":"/tools 点击 code | /play 游戏"});
    let (_, tool, body) = prepare(&req).unwrap();
    assert_eq!(tool.id(), "office.document");
    assert_eq!(body, "记录|/tools 点击 code | /play 游戏");
    for (key, v) in [
        ("scope", "desktop"),
        ("title", "x|y"),
        ("title", "x\ny"),
        ("format", "window.invoke"),
        ("format", "recent"),
        ("op", "command"),
        ("project", "other"),
        ("path", "test"),
        ("body", "a\0b"),
        ("body", ""),
    ] {
        let mut bad = req.clone();
        bad[key] = json!(v);
        assert!(prepare(&bad).is_err());
    }
    req["format"] = json!("checklist");
    assert_eq!(prepare(&req).unwrap().1.id(), "flow.checklist");
    req["body"] = json!("甲".repeat(5001));
    assert!(prepare(&req).is_err());
}
