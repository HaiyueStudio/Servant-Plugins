//! Broker for reviewed desktop executables. No shell, no commands inferred from ordinary chat.
mod api;
mod catalog;
mod export;
mod project;
#[allow(dead_code)]
#[path = "../../../packages/plugin-sdk/rust/protocol.rs"]
mod protocol;
mod record;
mod runner;
#[path = "../../../packages/plugin-sdk/rust/service.rs"]
mod service;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::fs;
const HELP: &str = "输入 工具目录 可查看各项作用。新版对话窗口点「另存回复」可先核对，再生成文档或待办表。\n打包成果 编号,编号 可将 2 至 8 份原件合成未加密 ZIP。\n最近成果 可选文档、表格、截图、录屏或资料包，分类后可加页码。核对成果 编号 查看路径，交给桌面 编号 生成一次性交接码，撤销交接 编号 可停止。\n字数统计、逐行去重、提取待办、整理空格 后接文本。\n待办表 标题 | Markdown 任务列表（仅导出未完成项）\n文档 标题 | 正文（可换行）\n周报 标题 | 进展 | 计划 | 风险\n会议纪要 标题 | 决议 | 行动项 | 待确认\n表格 标题 | 品名,数量; 茶,2\n柱状图 标题 | 区域,计划,实际; 东区,20,23; 西区,12,9\n折线图 标题 | 月份,进度[百分比]; 一月,35%; 二月,72%\n预算 标题 | 项目,数量,单价; 纸,2,12.5\n图文说明 码（在文档与表格中核对截图并授权）\n接收图表 码（同档案同项目，一次有效）\n编辑副本、读取摘要、导出筛选 码（从文档与表格授权）\n窗口助手生成一次性授权码后使用 截图 码、录屏 码、查看控件 码、点击 码、填写 码、填表 码、设置勾选 码、下拉选择 码、组合填表 码。\n截图和录屏可在窗口助手的“选区与遮挡”中添加固定黑块。录屏状态、停止录屏。录屏取帧 码（窗口助手的录屏选帧授权）。\n当前范围、配对项目 代号、项目授权、项目诊断 代号、监听项目 代号1,代号2、项目收件箱 名称、项目消息 名称、确认项目 名称 | 序号、发送项目 名称 | 内容（直接投递）、项目往来 名称 | #编号、发送状态 名称 | 序号、项目发件箱 代号、撤回项目 代号 | 序号、停止监听。\n来信文档 或 来信待办 名称 | #收件编号，预览后用 保存来信 或 取消另存。\n拟发项目 名称 | 内容、回复项目 名称 | #收件编号 | 内容 先预览，再用 确认发件 名称 | 核对码 或 放弃草稿。\n新版宿主支持 /tools 后台监听 代号1,代号2、/tools 后台状态、/tools 停止后台监听。后台只统计新信件，不取正文。";
#[derive(Default)]
struct Session {
    watch: project::Watch,
    jobs: record::Tasks,
}
fn valid_scope(scope: &str) -> bool {
    scope != "desktop"
        && scope.len() <= 512
        && !scope.trim().is_empty()
        && !scope.chars().any(char::is_control)
}
fn handle(p: &Value, state: &mut Session) -> Result<Value> {
    let scope = p["scope"].as_str().context("scope")?;
    ensure!(valid_scope(scope));
    state.watch.bind(scope);
    let raw = p["text"].as_str().unwrap_or("");
    let text = raw.trim();
    let op = p["op"].as_str().context("需要操作")?;
    ensure!(matches!(op, "poll" | "menu" | "command"), "未知操作");
    if let Some(v) = state.jobs.handle(scope, op, text)? {
        return Ok(v);
    }
    if op == "poll" {
        return state.watch.poll(scope);
    }
    if p["op"] == "menu" || matches!(text, "" | "帮助" | "列表") {
        return Ok(json!({"notice":HELP}));
    }
    ensure!(p["op"] == "command", "只响应明确命令");
    if let Some(
        "发送状态" | "配对项目" | "项目授权" | "项目诊断" | "监听项目" | "停止监听" | "当前范围"
        | "发送项目" | "确认项目" | "项目消息" | "撤回项目" | "项目发件箱" | "项目收件箱"
        | "回复项目" | "拟发项目" | "确认发件" | "放弃草稿" | "项目往来" | "来信文档" | "来信待办"
        | "保存来信" | "取消另存",
    ) = text.split_whitespace().next()
    {
        return state.watch.command(scope, text);
    }
    if text == "工具目录" {
        let lines = catalog::TOOLS
            .iter()
            .map(|t| {
                let entry = t.describe();
                let lock = if entry["oneUseTicket"] == true {
                    "（需授权码）"
                } else {
                    ""
                };
                format!(
                    "{}{} · {}",
                    entry["command"].as_str().unwrap(),
                    lock,
                    entry["description"].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>();
        return Ok(json!({"notice":lines.join("\n")}));
    }
    let (tool, args) = catalog::parse(raw)?;
    if tool.op == "record" {
        return state.jobs.start(tool, scope, args);
    }
    let msg = runner::execute(tool, scope, args, None)?.message;
    Ok(json!({"notice":msg,"reaction":["praise","已完成"]}))
}
fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args == ["--export-formats"] {
        println!("{}", export::formats());
        return Ok(());
    }
    if args == ["--stdio", "--export-reply"] {
        return export::serve();
    }
    if args == ["--stdio", "--inbox"] {
        return project::inbox::serve();
    }
    match args.first().map(String::as_str) {
        Some("--tool-api") if args.len() == 1 => return api::serve(),
        Some("--tool-catalog") if args.len() == 1 => {
            println!("{}", catalog::inventory());
            return Ok(());
        }
        Some("--project-mcp") if args.len() == 1 => return project::mcp(None),
        Some("--project-profile") if args.len() == 2 => return project::mcp(Some(&args[1])),
        Some("--project-copy") if args.len() == 1 => return project::copy::desktop(),
        Some("--work-link") if args.len() == 1 => return project::work::serve(),
        Some("--project-manage") if args.len() == 1 => return project::approval::manage(),
        Some("--project-mcp" | "--project-profile" | "--project-manage" | "--project-copy") => {
            bail!("项目命令参数无效")
        }
        Some("--grant-project" | "--revoke-project") => return project::admin(&args),
        _ => {}
    }
    let mut watch = Session::default();
    if std::env::args().nth(1).as_deref() == Some("--export-apps") {
        let dir = std::env::current_exe()?.parent().unwrap().to_path_buf();
        fs::write(
            dir.join("ServantText.exe"),
            include_bytes!(concat!(env!("OUT_DIR"), "/ServantText.exe")),
        )?;
        fs::write(
            dir.join("ServantOffice.exe"),
            include_bytes!(concat!(env!("OUT_DIR"), "/ServantOffice.exe")),
        )?;
        fs::write(
            dir.join("ServantWindow.exe"),
            include_bytes!(concat!(env!("OUT_DIR"), "/ServantWindow.exe")),
        )?;
        fs::write(
            dir.join("ServantProjects.exe"),
            include_bytes!(concat!(env!("OUT_DIR"), "/ServantProjects.exe")),
        )?;
        return Ok(());
    }
    let manifest = json!({"id":"tools","version":env!("CARGO_PKG_VERSION"),"permissions":["presentation.suggest","command.explicit","actor.scope"],"provides":[{"name":"desktop.extension","major":1,"method":"desktop.request"}]});
    service::serve_manifest(
        manifest,
        false,
        |p| {
            Ok(handle(p, &mut watch).unwrap_or_else(|e| {
                if matches!(
                    e.downcast_ref::<runner::Stopped>(),
                    Some(
                        runner::Stopped::Unverified(_)
                            | runner::Stopped::Plan(_, _)
                            | runner::Stopped::Timeout
                    )
                ) {
                    json!({"notice":e.to_string()})
                } else {
                    json!({"notice":format!("工具未执行 · {e}")})
                }
            }))
        },
        || {},
    )
}
#[test]
fn explicit_only() {
    let action = |s: &'static str| catalog::parse(s).map(|(tool, args)| (tool.app, tool.op, args));
    assert!(action("执行 calc.exe").is_err());
    assert_eq!(
        action("表格 统计 | a,b").unwrap(),
        ("Office", "sheet", "统计 | a,b")
    );
    assert!(action("截屏").is_err());
    assert_eq!(
        action("表格 示例|甲\t乙\n一\t").unwrap().2,
        "示例|甲\t乙\n一\t"
    );
    for (command, operation) in [
        ("周报 内容", "weekly"),
        ("会议纪要 内容", "minutes"),
        ("预算表 内容", "budget"),
    ] {
        assert_eq!(action(command).unwrap(), ("Office", operation, "内容"));
    }
    assert!(
        handle(
            &json!({"op":"other","scope":"test","text":"点击 abc"}),
            &mut Session::default()
        )
        .is_err()
    );
    assert!(
        handle(
            &json!({"op":"command","scope":"../\n","text":"截图 test"}),
            &mut Session::default()
        )
        .is_err()
    );
}
