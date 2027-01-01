//! Local JSONL service for an explicitly started, trusted controller.
//! One immutable scope and subset per pipe, one result-consuming job at a time.
use crate::{
    catalog::{self, Input, Tool},
    record::Stop,
    runner::{self, Reply, Stopped},
};
use anyhow::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    io::{BufRead, Read, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    List {
        v: u8,
    },
    Open {
        v: u8,
        scope: String,
        allow: Vec<String>,
    },
    Call {
        v: u8,
        tool: String,
        input: Input,
    },
    Poll {
        v: u8,
        job: u64,
    },
    Cancel {
        v: u8,
        job: u64,
    },
}
struct Job {
    id: u64,
    tool: &'static Tool,
    stop: Option<Stop>,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<Result<Reply>>>,
}
impl Job {
    fn signal(&self) {
        if let Some(stop) = &self.stop {
            stop.signal()
        } else if self.tool.cancel_mode() == "abort" {
            self.cancel.store(true, Ordering::Release);
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            self.signal();
            let _ = worker.join();
        }
    }
}
#[derive(Default)]
struct Connection {
    scope: String,
    allow: HashSet<String>,
    next: u64,
    active: Option<Job>,
}
fn error(code: &str, message: &str) -> Value {
    json!({"v":1,"ok":false,"error":{"code":code,"message":message}})
}
impl Connection {
    fn start(&mut self, name: String, input: Input) -> Value {
        if self.scope.is_empty() {
            return error("not_open", "请先绑定范围");
        }
        if !self.allow.contains(&name) {
            return error("forbidden", "本次连接未开放该工具");
        }
        if self.active.is_some() {
            return error("busy", "请先取回上一个任务的结果");
        }
        let Some(tool) = catalog::by_id(&name) else {
            return error("unknown", "未知工具");
        };
        let arg = match tool.argument(input) {
            Ok(arg) => arg,
            Err(e) => return error("invalid_input", &e.to_string()),
        };
        let stop = if tool.op == "record" {
            match Stop::new(&arg) {
                Ok(stop) => Some(stop),
                Err(_) => return error("unavailable", "无法建立录屏停止信号"),
            }
        } else {
            None
        };
        let cancel = Arc::<AtomicBool>::default();
        let flag = cancel.clone();
        let scope = self.scope.clone();
        let worker = std::thread::Builder::new()
            .name("tool.api".into())
            .spawn(move || runner::execute(tool, &scope, &arg, Some(&flag)));
        let Ok(worker) = worker else {
            return error("unavailable", "工具任务未启动");
        };
        self.next += 1;
        self.active = Some(Job {
            id: self.next,
            tool,
            stop,
            cancel,
            worker: Some(worker),
        });
        json!({"v":1,"ok":true,"job":self.next,"state":"started"})
    }
    fn check(&mut self, id: u64, cancel: bool) -> Value {
        let Some(job) = self.active.as_ref().filter(|j| j.id == id) else {
            return error("unknown_job", "任务不存在或已取回结果");
        };
        if !job.worker.as_ref().unwrap().is_finished() {
            if cancel {
                if job.tool.cancel_mode() == "none" {
                    return error("not_cancellable", "该操作可能已经生效，请取回实际结果");
                }
                job.signal();
            }
            return json!({"v":1,"ok":true,"job":id,"state":if cancel{"stopping"}else{"running"}});
        }
        let mut done = self.active.take().unwrap();
        let mut result = match done.worker.take().unwrap().join() {
            Ok(Ok(reply)) => json!({"v":1,"ok":true,"message":reply.message,"data":reply.data}),
            Ok(Err(e)) => match e.downcast_ref::<Stopped>() {
                Some(Stopped::Plan(_, progress)) => {
                    let code = if progress.attempted > 0 {
                        "unverified"
                    } else {
                        "tool_error"
                    };
                    let mut response = error(code, &e.to_string());
                    response["error"]["progress"] = json!(progress);
                    response
                }
                Some(Stopped::Unverified(_)) => error("unverified", &e.to_string()),
                Some(Stopped::Timeout) => error("timeout", "执行超时，请检查已执行的操作"),
                Some(Stopped::Cancelled) => error("cancelled", "工具任务已取消"),
                None => error("tool_error", &e.to_string()),
            },
            Err(_) => error("internal", "工具线程异常退出"),
        };
        result["state"] = json!("finished");
        result["job"] = json!(id);
        result["tool"] = json!(done.tool.id());
        result
    }
    fn request(&mut self, line: &[u8]) -> Value {
        let Ok(req) = serde_json::from_slice::<Request>(line) else {
            return error("invalid_request", "请求格式或字段错误");
        };
        match req {
            Request::List { v: 1 } => {
                let mut result = catalog::inventory();
                if !self.scope.is_empty() {
                    result["tools"]
                        .as_array_mut()
                        .unwrap()
                        .retain(|t| self.allow.contains(t["id"].as_str().unwrap()));
                }
                result["ok"] = json!(true);
                result
            }
            Request::Open { v: 1, scope, allow } => {
                if !self.scope.is_empty() {
                    return error("already_open", "本次连接不能重新绑定");
                }
                if !crate::valid_scope(&scope)
                    || allow.is_empty()
                    || allow.len() > catalog::TOOLS.len()
                    || allow.iter().any(|name| catalog::by_id(name).is_none())
                {
                    return error("invalid_grant", "请指定有效范围和工具清单");
                }
                let count = allow.len();
                let allowed = allow.into_iter().collect::<HashSet<_>>();
                if count != allowed.len() {
                    return error("invalid_grant", "重复的工具标识");
                }
                self.scope = scope;
                self.allow = allowed;
                json!({"v":1,"ok":true,"state":"ready","count":count})
            }
            Request::Call { v: 1, tool, input } => self.start(tool, input),
            Request::Poll { v: 1, job } => self.check(job, false),
            Request::Cancel { v: 1, job } => self.check(job, true),
            _ => error("unsupported_version", "仅支持版本 1"),
        }
    }
}
pub fn serve() -> Result<()> {
    let mut session = Connection::default();
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::stdout().lock();
    let mut line = vec![];
    loop {
        line.clear();
        let n = stdin.by_ref().take(65537).read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        if n > 65536 || !line.ends_with(b"\n") {
            writeln!(
                stdout,
                "{}",
                error("bad_frame", "单行最多 65536 字节，需以换行符结束")
            )?;
            break;
        }
        writeln!(stdout, "{}", session.request(&line))?;
        stdout.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_scope_and_allowlist_cannot_be_widened() {
        let mut connection = Connection::default();
        let mut call = |v: Value| connection.request(&serde_json::to_vec(&v).unwrap());
        let req = json!({"v":1,"op":"call","tool":"text.tidy","input":{"text":"abc"}});
        assert_eq!(call(req.clone())["error"]["code"], "not_open");
        for allow in [
            json!([]),
            json!(["text.tidy", "text.tidy"]),
            json!(["project.send"]),
            json!(["../bin"]),
        ] {
            assert_eq!(
                call(json!({"v":1,"op":"open","scope":"test","allow":allow}))["error"]["code"],
                "invalid_grant"
            )
        }
        let open = json!({"v":1,"op":"open","scope":"whale/studio","allow":["text.count"]});
        assert_eq!(call(open.clone())["ok"], true);
        assert_eq!(call(open)["error"]["code"], "already_open");
        assert_eq!(call(req)["error"]["code"], "forbidden");
        assert_eq!(
            call(json!({"op":"list","v":1}))["tools"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        for input in [
            json!({"text":"x","scope":"maple"}),
            json!({"text":"x","command":"x"}),
            json!({"text":2}),
        ] {
            assert_eq!(
                call(json!({"op":"call","v":1,"tool":"text.count","input":input}))["error"]["code"],
                "invalid_request"
            )
        }
    }
}
