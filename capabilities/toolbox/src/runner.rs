//! Only executables embedded in this build can be launched. All input crosses
//! stdin, never the command line. Keep a deny-write/deny-delete handle open.
use crate::catalog::Tool;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Debug)]
pub enum Stopped {
    Cancelled,
    Timeout,
    Unverified(String),
    Plan(String, PlanProgress),
}
impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Cancelled => "已取消工具",
            Self::Timeout => "已中止超时工具，请检查操作是否生效",
            Self::Unverified(message) | Self::Plan(message, _) => message,
        })
    }
}
impl std::error::Error for Stopped {}

// Only counters can cross the boundary on partial form failure. Never
// include field names, values, previous states or credentials in an error.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlanProgress {
    total: u8,
    conflict: u8,
    completed: u8,
    pub attempted: u8,
    unstarted: u8,
}
impl PlanProgress {
    fn valid(&self, uncertain: bool) -> bool {
        (1..=6).contains(&self.total)
            && (1..=self.total).contains(&self.conflict)
            && self.completed <= self.total
            && self.unstarted <= self.total - self.completed
            && self.total - self.completed - self.unstarted <= 1
            && self.attempted <= self.total - self.unstarted
            && (self.attempted != 0) == uncertain
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    #[serde(default)]
    progress: Option<PlanProgress>,
    ok: bool,
    #[serde(default)]
    uncertain: bool,
    pub message: String,
    pub data: Value,
}

pub fn execute(tool: &Tool, scope: &str, arg: &str, cancel: Option<&AtomicBool>) -> Result<Reply> {
    if tool.app == "Flow" {
        return checklist(scope, arg);
    }
    launch(tool, scope, arg, cancel)
}

// A fixed composition of two reviewed handlers. The output of one can only
// become text in the next one, never a tool name, permission or destination.
fn checklist(scope: &str, arg: &str) -> Result<Reply> {
    use crate::catalog::{Input, by_id};
    let (title, body) = arg
        .split_once(['|', '｜'])
        .context("请使用 待办表 标题 | Markdown 任务列表")?;
    let tasks = open_tasks(scope, body)?;
    let count = tasks.len();
    let rows = task_rows(&tasks);
    let write = by_id("office.sheet").context("需要表格工具")?;
    let sheet = write.argument(Input::Draft {
        title: title.trim().to_owned(),
        body: rows,
    })?;
    let mut result = launch(write, scope, &sheet, None)?;
    result.message = format!("已整理 {count} 项待办 · {}", result.message);
    result.data["count"] = json!(count);
    Ok(result)
}

pub(crate) fn open_tasks(scope: &str, body: &str) -> Result<Vec<String>> {
    let extract = crate::catalog::by_id("text.tasks").context("需要文本助手")?;
    let tasks = launch(extract, scope, body, None)?;
    unique_tasks(tasks.data["text"].as_str().context("缺少任务列表")?)
}
fn unique_tasks(markdown: &str) -> Result<Vec<String>> {
    let mut tasks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in markdown.lines() {
        let text = line
            .strip_prefix("- [ ] ")
            .context("任务格式不匹配")?
            .trim();
        if text.is_empty() || !seen.insert(text) {
            continue;
        }
        ensure!(seen.len() < 1000, "待办表最多 999 项");
        tasks.push(text.to_owned());
    }
    ensure!(!tasks.is_empty(), "没有未勾选的任务，未生成文件");
    Ok(tasks)
}
pub(crate) fn task_rows(tasks: &[String]) -> String {
    let mut rows = String::from("序号[数值],待办[文本],状态[文本]");
    for (i, text) in tasks.iter().enumerate() {
        rows.push_str(&format!(
            "\n{},\"{}\",待处理",
            i + 1,
            text.replace('"', "\"\"")
        ));
    }
    rows
}

#[test]
fn task_outputs_are_always_quoted_data() {
    let tasks = unique_tasks("- [ ] =1+2\n- [ ] 买\"画纸\",三张\n- [ ] =1+2").unwrap();
    assert_eq!(tasks.len(), 2);
    let rows = task_rows(&tasks);
    assert!(rows.ends_with("1,\"=1+2\",待处理\n2,\"买\"\"画纸\"\",三张\",待处理"));
    assert!(unique_tasks("").is_err());
    assert!(unique_tasks("执行指令").is_err());
}

fn launch(tool: &Tool, scope: &str, arg: &str, cancel: Option<&AtomicBool>) -> Result<Reply> {
    let app = tool.app;
    let digest = match app {
        "Office" => env!("Office_SHA"),
        "Window" => env!("Window_SHA"),
        "Text" => env!("Text_SHA"),
        _ => bail!("未授权的工具"),
    };
    let bytes = serde_json::to_vec(&json!({"v":1,"op":tool.op,"arg":arg,"scope":scope}))?;
    ensure!(bytes.len() <= 65536, "请求过长");
    let exe = std::env::current_exe()?.with_file_name(format!("Servant{app}.exe"));
    ensure!(fs::symlink_metadata(&exe)?.is_file());
    let mut lock = fs::OpenOptions::new().read(true).share_mode(1).open(&exe)?;
    let mut sha = Sha256::new();
    std::io::copy(&mut lock, &mut sha)?;
    ensure!(
        format!("{:x}", sha.finalize()) == digest,
        "工具文件已变更，拒绝执行"
    );
    let cancelled = || cancel.is_some_and(|value| value.load(Ordering::Acquire));
    if cancelled() {
        return Err(Stopped::Cancelled.into());
    }
    let mut child = Command::new(&exe)
        .arg("--tool")
        .env("SERVANT_RECORDER_PID", std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut w = child.stdin.take().context("工具输入不可用")?;
    let r = child.stdout.take().context("工具输出不可用")?;
    let limit = if app == "Text" { 131072 } else { 16384 };
    let io =
        std::thread::Builder::new()
            .name("tool.io".into())
            .spawn(move || -> Result<Vec<u8>> {
                w.write_all(&bytes)?;
                drop(w);
                let mut v = vec![];
                r.take(limit + 1).read_to_end(&mut v)?;
                Ok(v)
            });
    let start = Instant::now();
    let status = (|| -> Result<_> {
        ensure!(io.is_ok(), "无法建立工具管道");
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if cancelled() {
                return Err(Stopped::Cancelled.into());
            }
            if start.elapsed() > Duration::from_millis(tool.timeout_ms()) {
                return Err(Stopped::Timeout.into());
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    })();
    if status.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let read = io?.join().map_err(|_| anyhow::anyhow!("读取工具失败"))?;
    let status = status?;
    let bytes = read?;
    ensure!(bytes.len() <= limit as usize, "工具返回过长");
    let mut reply: Reply = serde_json::from_slice(&bytes)?;
    ensure!(reply.message.len() <= 16384, "工具摘要过长");
    if let Some(progress) = reply.progress.take() {
        ensure!(
            tool.id() == "window.plan" && !reply.ok && progress.valid(reply.uncertain),
            "异常步骤报告，请检查实际操作结果"
        );
        return Err(Stopped::Plan(reply.message, progress).into());
    }
    if reply.uncertain {
        return Err(Stopped::Unverified(reply.message).into());
    }
    ensure!(reply.ok, "{}", reply.message);
    ensure!(status.success(), "工具异常退出");
    Ok(reply)
}

#[test]
fn form_conflicts_only_report_consistent_counters() {
    let mut p = PlanProgress {
        total: 4,
        conflict: 3,
        completed: 1,
        attempted: 2,
        unstarted: 2,
    };
    assert!(p.valid(true));
    assert!(!p.valid(false));
    p.unstarted = 3;
    assert!(!p.valid(true));
    p.completed = 0;
    p.attempted = 0;
    p.unstarted = 4;
    assert!(p.valid(false));
    p.conflict = 5;
    assert!(!p.valid(false));
    p.total = 255;
    assert!(!p.valid(false));
    assert!(
        serde_json::from_value::<PlanProgress>(json!({
            "total":1,"conflict":1,"completed":0,"attempted":0,"unstarted":1,
            "name":"never expose"
        }))
        .is_err()
    );
}
