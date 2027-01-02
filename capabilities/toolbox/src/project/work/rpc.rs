//! One private stdio connection per approved Work window. No CLI lookup in
//! the current directory, no socket listener and no approval forwarding.
use super::*;
use std::{
    io::BufReader,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
};

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetFolderPathW(hwnd: isize, csidl: i32, token: isize, flags: u32, out: *mut u16) -> i32;
}

fn installed() -> Result<(PathBuf, PathBuf)> {
    // Preview profiles set LOCALAPPDATA to their private data directory.
    // Ask Windows for the actual per-user installation root.
    let mut buf = [0u16; 260];
    ensure!(
        unsafe { SHGetFolderPathW(0, 28, 0, 0, buf.as_mut_ptr()) } == 0,
        "无法定位客户端"
    );
    let local = PathBuf::from(String::from_utf16(
        &buf[..buf.iter().position(|x| *x == 0).context("客户端目录过长")?],
    )?);
    let root = local.join(r"OpenAI\Codex\bin");
    let mut candidates = vec![root.join("codex.exe")];
    for entry in std::fs::read_dir(&root)
        .context("请先安装并登录带 Codex 工作区的桌面客户端")?
        .flatten()
    {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            candidates.push(entry.path().join("codex.exe"));
        }
    }
    let exe = candidates
        .into_iter()
        .filter(|p| p.is_file() && !p.is_symlink())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
        .context("找不到 Codex 桌面服务")?;
    Ok((local, exe))
}

pub(super) struct Client {
    child: Child,
    input: ChildStdin,
    output: Receiver<Value>,
    seq: u64,
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Client {
    pub(super) fn start() -> Result<Self> {
        let (home, exe) = installed()?;
        let mut child = Command::new(exe)
            .args(["app-server", "--listen", "stdio://"])
            .env("LOCALAPPDATA", home)
            .current_dir(std::env::temp_dir())
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("无法启动本机工作会话服务")?;
        let input = child.stdin.take().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let (tx, output) = mpsc::sync_channel(32);
        let mut me = Self {
            child,
            input,
            output,
            seq: 0,
        };
        std::thread::Builder::new()
            .name("work-responses".into())
            .spawn(move || {
                loop {
                    let mut line = Vec::new();
                    if stdout
                        .by_ref()
                        .take(16 * 1024 * 1024)
                        .read_until(b'\n', &mut line)
                        .is_err()
                        || line.last() != Some(&b'\n')
                    {
                        break;
                    }
                    let Ok(msg) = serde_json::from_slice::<Value>(&line) else {
                        break;
                    };
                    // Streaming updates can be large. Only solicited results and
                    // server requests matter; inbox reads use committed turns.
                    if msg.get("id").is_some() && tx.send(msg).is_err() {
                        break;
                    }
                }
            })?;
        me.call("initialize",json!({"clientInfo":{"name":"servant_work","title":"Servant Work","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}}))?;
        me.send(json!({"method":"initialized"}))?;
        Ok(me)
    }
    fn send(&mut self, v: Value) -> Result<()> {
        writeln!(self.input, "{v}")?;
        self.input.flush()?;
        Ok(())
    }
}
impl Backend for Client {
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.seq += 1;
        self.send(json!({"id":self.seq,"method":method,"params":params}))?;
        let end = Instant::now() + Duration::from_secs(25);
        loop {
            let v = self
                .output
                .recv_timeout(end.saturating_duration_since(Instant::now()))
                .context("工作会话服务已退出或超时")?;
            if v.get("method").is_some() {
                self.send(json!({"id":v["id"],"error":{"code":-32601,"message":"Servant does not grant tool or access requests"}}))?;
                continue;
            }
            if v["id"] != self.seq {
                continue;
            }
            ensure!(
                v.get("error").is_none(),
                "客户端拒绝 {method}，请核对登录、会话状态和客户端版本"
            );
            return v.get("result").cloned().context("客户端未返回数据");
        }
    }
}
