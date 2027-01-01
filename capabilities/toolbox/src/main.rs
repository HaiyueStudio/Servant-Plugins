//! Broker for reviewed desktop executables. No shell, no commands inferred from ordinary chat.
mod project;
#[allow(dead_code)]
#[path = "../../../packages/plugin-sdk/rust/protocol.rs"]
mod protocol;
mod record;
#[path = "../../../packages/plugin-sdk/rust/service.rs"]
mod service;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const HELP: &str = "文档 标题 | 正文（可换行）\n周报 标题 | 进展 | 计划 | 风险\n会议纪要 标题 | 决议 | 行动项 | 待确认\n表格 标题 | 品名,数量; 茶,2\n预算 标题 | 项目,数量,单价; 纸,2,12.5\n编辑副本 码（从文档与表格授权）\n窗口助手生成一次性授权码后使用 截图 码、录屏 码、查看控件 码、点击 码、填写 码、填表 码。\n录屏状态、停止录屏。\n当前范围、配对项目 代号、项目授权、监听项目 名称、项目消息 名称、确认项目 名称 | 序号、发送项目 名称 | 内容、发送状态 名称 | 序号、停止监听。";
fn action(text: &str) -> Result<(&'static str, &'static str, &str)> {
    let (op, args) = text
        .trim_start()
        .split_once(char::is_whitespace)
        .context("需要操作和参数")?;
    let (app, method) = match op {
        "文档" | "写文档" => ("Office", "document"),
        "表格" | "做表格" => ("Office", "sheet"),
        "周报" => ("Office", "weekly"),
        "会议纪要" => ("Office", "minutes"),
        "预算" | "预算表" => ("Office", "budget"),
        "编辑副本" => ("Office", "revise"),
        "截图" => ("Window", "capture"),
        "录屏" => ("Window", "record"),
        "查看控件" => ("Window", "inspect"),
        "点击" => ("Window", "invoke"),
        "填写" => ("Window", "fill"),
        "填表" => ("Window", "form"),
        _ => bail!("未注册的工具"),
    };
    ensure!(
        !args.trim().is_empty() && args.len() <= 48000,
        "参数为空或超过限制"
    );
    let args = if matches!(method, "sheet" | "budget") {
        args.trim_matches([' ', '\r', '\n'])
    } else {
        args.trim()
    };
    Ok((app, method, args))
}
fn invoke(app: &str, input: &Value) -> Result<String> {
    let digest = match app {
        "Office" => env!("Office_SHA"),
        "Window" => env!("Window_SHA"),
        _ => bail!("未授权的工具"),
    };
    let exe = std::env::current_exe()?.with_file_name(format!("Servant{app}.exe"));
    ensure!(fs::symlink_metadata(&exe)?.is_file());
    let mut lock = fs::OpenOptions::new().read(true).share_mode(1).open(&exe)?;
    let mut sha = Sha256::new();
    std::io::copy(&mut lock, &mut sha)?;
    ensure!(
        format!("{:x}", sha.finalize()) == digest,
        "工具文件已变更，拒绝执行"
    );
    let mut child = Command::new(&exe)
        .arg("--tool")
        .env("SERVANT_RECORDER_PID", std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let bytes = serde_json::to_vec(input)?;
    let mut w = child.stdin.take().unwrap();
    let r = child.stdout.take().unwrap();
    let io = std::thread::spawn(move || -> Result<Vec<u8>> {
        w.write_all(&bytes)?;
        drop(w);
        let mut v = vec![];
        r.take(16385).read_to_end(&mut v)?;
        Ok(v)
    });
    let start = Instant::now();
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if start.elapsed() > Duration::from_secs(if input["op"] == "record" { 35 } else { 7 }) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("已中止超时工具");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let bytes = io.join().map_err(|_| anyhow::anyhow!("读取失败"))??;
    ensure!(bytes.len() <= 16384, "工具返回过长");
    let v: Value = serde_json::from_slice(&bytes)?;
    let message = v["message"].as_str().context("工具未返回摘要")?;
    ensure!(v["ok"] == true, "{message}");
    Ok(message.into())
}
#[derive(Default)]
struct Session {
    watch: project::Watch,
    jobs: record::Tasks,
}
fn handle(p: &Value, state: &mut Session) -> Result<Value> {
    let scope = p["scope"].as_str().context("scope")?;
    ensure!(scope.len() <= 512 && !scope.is_empty() && !scope.chars().any(char::is_control));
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
        "发送状态" | "配对项目" | "项目授权" | "监听项目" | "停止监听" | "当前范围" | "发送项目"
        | "确认项目" | "项目消息",
    ) = text.split_whitespace().next()
    {
        return state.watch.command(scope, text);
    }
    let (app, op, args) = action(raw)?;
    if op == "record" {
        return state.jobs.start(scope, args);
    }
    let msg = invoke(app, &json!({"v":1,"op":op,"arg":args,"scope":scope}))?;
    Ok(json!({"notice":msg,"reaction":["praise","已完成"]}))
}
fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.first().map(String::as_str) {
        Some("--project-mcp") if args.len() == 1 => return project::mcp(None),
        Some("--project-profile") if args.len() == 2 => return project::mcp(Some(&args[1])),
        Some("--project-manage") if args.len() == 1 => return project::approval::manage(),
        Some("--project-mcp" | "--project-profile" | "--project-manage") => {
            bail!("项目命令参数无效")
        }
        Some("--grant-project" | "--revoke-project") => return project::admin(&args),
        _ => {}
    }
    let mut watch = Session::default();
    if std::env::args().nth(1).as_deref() == Some("--export-apps") {
        let dir = std::env::current_exe()?.parent().unwrap().to_path_buf();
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
            Ok(handle(p, &mut watch)
                .unwrap_or_else(|e| json!({"notice":format!("工具未执行 · {e}")})))
        },
        || {},
    )
}
#[test]
fn explicit_only() {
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
