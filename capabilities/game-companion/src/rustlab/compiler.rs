//! Compile a single safe module, never a model-provided workspace or build script.
use anyhow::{Context, Result, bail, ensure};
use proc_macro2::{TokenStream, TokenTree};
use std::{
    fs,
    io::Write,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::*,
};

const GLUE: &str = r#"
static mut BUF:[i32;16384]=[0;16384];
#[no_mangle] pub extern "C" fn input()->*mut i32 {std::ptr::addr_of_mut!(BUF).cast()}
#[no_mangle] pub extern "C" fn run(n:usize)->usize {
    if n>16384 {return 0}
    let result:Vec<i32>=player::play(unsafe{std::slice::from_raw_parts(input(),n)});
    if result.len()>512 {return 0}
    unsafe{std::ptr::copy_nonoverlapping(result.as_ptr(),input(),result.len())}
    result.len()
}
"#;
fn inspect(tokens: TokenStream, depth: u32) -> Result<()> {
    ensure!(depth < 64, "嵌套过深");
    for t in tokens {
        match t {
            TokenTree::Group(g) => inspect(g.stream(), depth + 1)?,
            TokenTree::Punct(p) if matches!(p.as_char(), '#' | '$') => bail!("禁止属性和宏定义"),
            TokenTree::Ident(i) => {
                let name = i.to_string();
                let name = name.strip_prefix("r#").unwrap_or(&name);
                ensure!(
                    !matches!(
                        name,
                        "include"
                            | "include_bytes"
                            | "include_str"
                            | "env"
                            | "option_env"
                            | "macro_rules"
                            | "macro"
                            | "mod"
                            | "unsafe"
                            | "extern"
                            | "asm"
                            | "global_asm"
                            | "compile_error"
                            | "file"
                            | "rustc_builtin_macro"
                    ),
                    "禁用标识符 {name}"
                );
            }
            _ => {}
        }
    }
    Ok(())
}
pub fn check(source: &str) -> Result<()> {
    ensure!(
        !source.is_empty() && source.len() <= 24000,
        "请输出 24000 字节以内的完整 Rust 源码"
    );
    let tokens = source
        .parse::<TokenStream>()
        .map_err(|_| anyhow::anyhow!("Rust 词法错误或括号不匹配"))?;
    inspect(tokens.clone(), 0)?;
    syn::parse2::<syn::File>(tokens).map_err(|e| anyhow::anyhow!("Rust 语法错误 {e}"))?;
    Ok(())
}
pub fn compiler() -> Result<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = std::env::current_exe()?.parent() {
        roots.extend(dir.ancestors().take(3).map(|p| p.join(".tools/rustup")));
    }
    if let Some(home) = std::env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        roots.push(home)
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        roots.push(PathBuf::from(home).join(".rustup"))
    }
    for root in roots {
        let tc = root.join("toolchains/stable-x86_64-pc-windows-msvc");
        let bin = tc.join("bin/rustc.exe");
        if bin.is_file() && tc.join("lib/rustlib/wasm32-unknown-unknown/lib").is_dir() {
            return Ok(bin);
        }
    }
    bail!("需安装 Rust stable MSVC 和 wasm32-unknown-unknown 目标。")
}

struct Job(HANDLE);
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
impl Job {
    fn new() -> Result<Self> {
        unsafe {
            let job = Self(CreateJobObjectW(std::ptr::null(), std::ptr::null()));
            ensure!(!job.0.is_null(), "无法建立编译任务");
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                | JOB_OBJECT_LIMIT_JOB_MEMORY
                | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
            limits.JobMemoryLimit = 1024 << 20;
            limits.BasicLimitInformation.ActiveProcessLimit = 4;
            ensure!(
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    std::mem::size_of_val(&limits) as u32
                ) != 0,
                "编译资源限制失败"
            );
            Ok(job)
        }
    }
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub fn build(rustc: &Path, source: &str, cancel: &AtomicBool) -> Result<Vec<u8>> {
    check(source)?;
    let path = std::env::temp_dir().join(format!(
        "HaiyueRust-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&path)?;
    let dir = Scratch(path);
    let tmp = &dir.0;
    let job = Job::new()?;
    let sys = std::env::var_os("SystemRoot").context("缺少系统目录")?;
    let mut child = Command::new(rustc)
        .current_dir(tmp)
        .env_clear()
        .env("SystemRoot", &sys)
        .env("PATH", PathBuf::from(&sys).join("System32"))
        .env("TEMP", tmp)
        .env("TMP", tmp)
        .args([
            "--edition=2021",
            "--crate-name=pilot",
            "--crate-type=cdylib",
            "--target=wasm32-unknown-unknown",
            "-Copt-level=2",
            "-Cpanic=abort",
            "-Cstrip=symbols",
            "-Clink-arg=--max-memory=16777216",
            "--error-format=short",
            "-Awarnings",
            "-o",
            "pilot.wasm",
            "-",
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::from(fs::File::create(tmp.join("error"))?))
        .spawn()?;
    // No source is supplied until the whole process tree is resource limited.
    if unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) } == 0 {
        let _ = child.kill();
        let _ = child.wait();
        bail!("无法限制编译进程")
    }
    let mut pipe = child.stdin.take().context("compiler stdin")?;
    let code = format!("#[forbid(unsafe_code)] mod player {{\n{source}\n}}\n{GLUE}");
    std::thread::spawn(move || {
        let _ = pipe.write_all(code.as_bytes());
    });
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if cancel.load(Ordering::Acquire)
            || start.elapsed() > Duration::from_secs(25)
            || fs::metadata(tmp.join("error"))?.len() > 262144
        {
            drop(job);
            let _ = child.wait();
            bail!("编译已取消或超出资源限制")
        }
        std::thread::sleep(Duration::from_millis(35));
    };
    if !status.success() {
        let errors = std::io::Read::take(fs::File::open(tmp.join("error"))?, 4096);
        let msg = std::io::read_to_string(errors).unwrap_or_default();
        let filtered = msg
            .lines()
            .filter(|s| s.starts_with("<anon>:") && !s.contains('\\') && !s.contains('/'))
            .take(5)
            .collect::<Vec<_>>()
            .join("\n");
        bail!("rustc 编译失败（源码行号加一），检查 play 签名、类型和借用。{filtered}")
    }
    let out = tmp.join("pilot.wasm");
    ensure!(fs::metadata(&out)?.len() <= 1_048_576, "插件超过 1 MiB");
    Ok(fs::read(out)?)
}
