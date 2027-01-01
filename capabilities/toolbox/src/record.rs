//! One capture per extension. Only the owner scope may poll or stop it.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{thread::JoinHandle, time::Instant};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, TRUE},
    System::Threading::{CreateEventW, SetEvent},
};

pub(crate) struct Stop(HANDLE);
impl Stop {
    pub(crate) fn new(code: &str) -> Result<Self> {
        ensure!(
            code.len() == 32 && code.bytes().all(|c| c.is_ascii_hexdigit()),
            "请使用窗口助手签发的录屏指令"
        );
        // Never expose the bearer ticket in the Windows object namespace.
        let id = format!("{:X}", Sha256::digest(code.to_ascii_uppercase().as_bytes()));
        let name: Vec<u16> = format!("Local\\ServantRecord_{}\0", &id[..24])
            .encode_utf16()
            .collect();
        let handle = unsafe { CreateEventW(std::ptr::null(), TRUE, 0, name.as_ptr()) };
        ensure!(!handle.is_null(), "无法建立停止信号");
        Ok(Self(handle))
    }
    pub(crate) fn signal(&self) {
        unsafe {
            SetEvent(self.0);
        }
    }
}
impl Drop for Stop {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

struct Recording {
    scope: String,
    start: Instant,
    stopping: bool,
    stop: Stop,
    worker: Option<JoinHandle<Result<String>>>,
}
impl Drop for Recording {
    fn drop(&mut self) {
        self.stop.signal();
        // Keep the signal alive even when the child has not opened it yet.
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[derive(Default)]
pub struct Tasks(Option<Recording>);
impl Tasks {
    pub fn start(
        &mut self,
        tool: &'static crate::catalog::Tool,
        scope: &str,
        code: &str,
    ) -> Result<Value> {
        ensure!(self.0.is_none(), "已有录像，请先停止");
        let stop = Stop::new(code)?;
        let (actor, ticket) = (scope.to_owned(), code.to_owned());
        let worker = std::thread::Builder::new()
            .name("record".into())
            .spawn(move || {
                crate::runner::execute(tool, &actor, &ticket, None).map(|v| v.message)
            })?;
        self.0 = Some(Recording {
            scope: scope.into(),
            start: Instant::now(),
            stopping: false,
            stop,
            worker: Some(worker),
        });
        Ok(
            json!({"active":true,"animation":"think","notice":"正在启动窗口录像，可用 /tools 停止录屏"}),
        )
    }
    pub fn handle(&mut self, scope: &str, op: &str, cmd: &str) -> Result<Option<Value>> {
        let control = op == "command" && matches!(cmd, "停止录屏" | "录屏状态");
        let Some(r) = self.0.as_mut() else {
            return Ok(control.then(|| json!({"notice":"当前没有正在进行的录像。"})));
        };
        if r.scope != scope {
            self.0 = None;
            return Ok(Some(json!({})));
        }
        if r.worker.as_ref().is_some_and(|h| h.is_finished()) {
            let handle = r.worker.take().context("录像任务不存在")?;
            self.0 = None;
            let result = handle
                .join()
                .map_err(|_| anyhow::anyhow!("录像工作进程异常停止"))??;
            let suffix = if op == "command" && !control {
                "\n录像刚结束，请重新发送新指令。"
            } else {
                ""
            };
            return Ok(Some(
                json!({"notice":result+suffix,"reaction":["praise","录像已保存"]}),
            ));
        }
        let mut out = json!({"active":true,"animation":"think"});
        if control && cmd == "停止录屏" {
            r.stop.signal();
            r.stopping = true;
            out["notice"] = json!("正在停止并保存已录画面。");
        } else if control {
            out["notice"] = json!(format!(
                "{} · {:.1} 秒",
                if r.stopping {
                    "正在结束"
                } else {
                    "录像任务"
                },
                r.start.elapsed().as_secs_f32()
            ));
        } else if op != "poll" {
            out["notice"] = json!("录像中，其他工具暂不可用。发送 /tools 停止录屏 可提前保存。");
        }
        Ok(Some(out))
    }
}

#[test]
fn rejects_invalid_stop_handles() {
    assert!(Stop::new("..").is_err());
    assert!(Stop::new(&"g".repeat(32)).is_err());
}
