use anyhow::{Context, Result, ensure};
use std::{
    io::Write,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub const HELP: &str = "输入 /play 可用游戏 查看目录，或 /play 安装游戏 pong。另有 已安装游戏、升级游戏、回退游戏、卸载游戏。";

fn parse(text: &str) -> Result<Option<(&'static str, &str)>> {
    let mut parts = text.split_whitespace();
    let action = match parts.next() {
        Some("可用游戏") => "Available",
        Some("已安装游戏") => "List",
        Some("安装游戏") => "Install",
        Some("升级游戏") => "Upgrade",
        Some("回退游戏") => "Rollback",
        Some("卸载游戏") => "Uninstall",
        _ => return Ok(None),
    };
    let slug = parts.next().unwrap_or("");
    ensure!(
        slug.is_empty() == matches!(action, "Available" | "List")
            && slug.len() <= 59
            && slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && parts.next().is_none(),
        "{HELP}"
    );
    Ok(Some((action, slug)))
}

pub fn handle(text: &str, busy: bool) -> Result<Option<String>> {
    let Some((action, slug)) = parse(text)? else {
        return Ok(None);
    };
    ensure!(!busy || slug.is_empty(), "请先结束对局或等待训练完成");
    // Run only the embedded manager. No download URLs or script fragments enter chat.
    let path = std::env::var_os("PATH").context("PATH")?;
    let exe = std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("pwsh.exe"))
        .find(|p| p.is_file())
        .context("需要 PowerShell 7.4 或更新版本")?;
    let mut child=Command::new(exe).creation_flags(0x08000000)
        .args(["-NoProfile","-NonInteractive","-Command",r#"$ErrorActionPreference='Stop'; [Console]::InputEncoding=[Text.Encoding]::UTF8; $body=[scriptblock]::Create([Console]::In.ReadToEnd()); try { if ($env:ADAPTER_GAME) { & $body $env:ADAPTER_ACTION $env:ADAPTER_GAME } else { & $body $env:ADAPTER_ACTION } } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }"#])
        .env("ADAPTER_KIT_PINS",include_str!(concat!(env!("OUT_DIR"),"/kit-pins.txt")))
        .env("ADAPTER_GAME",slug).env("ADAPTER_ACTION",action)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(include_bytes!("../tools/adapters.ps1"))?;
    let timer = Instant::now();
    let mut out = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || std::io::read_to_string(&mut out));
    while child.try_wait()?.is_none() {
        if timer.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("游戏包操作超时")
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let result = child.wait_with_output()?;
    let msg = reader
        .join()
        .map_err(|_| anyhow::anyhow!("读取游戏列表失败"))??;
    ensure!(
        result.status.success(),
        "游戏包操作失败 · {}",
        String::from_utf8_lossy(&result.stderr).trim()
    );
    Ok(Some(msg.trim().to_string()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn management_grammar() {
        assert_eq!(parse("安装游戏 pong").unwrap(), Some(("Install", "pong")));
        assert!(parse("陪我玩游戏").unwrap().is_none());
        for invalid in [
            "安装游戏 ../pong",
            "卸载游戏",
            "安装游戏 https://example.org",
            "可用游戏 x",
            "安装游戏 pong;dir",
        ] {
            assert!(parse(invalid).is_err())
        }
    }
}
