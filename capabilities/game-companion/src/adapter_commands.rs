use anyhow::{Context, Result, ensure};
use std::{
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub const HELP: &str = "输入 /play 插件中心 或 /play 更新目录 后查看可用游戏，或 /play 安装游戏 pong。另有 已安装游戏、升级游戏、回退游戏、卸载游戏。";

fn parse(text: &str) -> Result<Option<(&'static str, &str)>> {
    let mut parts = text.split_whitespace();
    let action = match parts.next() {
        Some("更新目录") => "Online",
        Some("开启自动更新") => "EnableAuto",
        Some("关闭自动更新") => "DisableAuto",
        Some("检查更新") => "Auto",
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
        slug.is_empty()
            == matches!(
                action,
                "Available" | "List" | "Online" | "EnableAuto" | "DisableAuto" | "Auto"
            )
            && slug.len() <= 59
            && slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && parts.next().is_none(),
        "{HELP}"
    );
    Ok(Some((action, slug)))
}

fn launch(center: bool) -> Result<std::process::Command> {
    let dir = std::env::current_exe()?
        .parent()
        .and_then(|d| d.parent())
        .context("安装路径")?
        .join("tools");
    for (name, expected) in [
        (
            "adapters.ps1",
            include_bytes!("../tools/adapters.ps1").as_slice(),
        ),
        (
            "online.ps1",
            include_bytes!("../tools/online.ps1").as_slice(),
        ),
        (
            "center.ps1",
            include_bytes!("../tools/center.ps1").as_slice(),
        ),
        ("setup.ps1", include_bytes!("../tools/setup.ps1").as_slice()),
    ] {
        ensure!(
            crate::package_files::read(&dir.join(name), 256 * 1024)? == expected,
            "管理脚本已更改，请重新安装可信发行包"
        );
    }
    let path = std::env::var_os("PATH").context("PATH")?;
    let exe = std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("pwsh.exe"))
        .find(|p| p.is_file())
        .context("需要 PowerShell 7.4 或更新版本")?;
    let mut cmd = Command::new(exe);
    let script: PathBuf = dir.join(if center { "center.ps1" } else { "adapters.ps1" });
    cmd.creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-STA", "-File"])
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}
pub fn center() -> Result<String> {
    let mut child = launch(true)?.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok("已打开插件中心".into())
}
pub fn background() -> Result<Option<std::process::Child>> {
    let settings = crate::pipe::home()?.join("adapters/automatic.json");
    if !settings.try_exists()? {
        return Ok(None);
    }
    let v: serde_json::Value =
        serde_json::from_slice(&crate::package_files::read(&settings, 4096)?)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    if v["enabled"] != true || v["next"].as_u64().unwrap_or(0) > now {
        return Ok(None);
    }
    Ok(Some(launch(false)?.args(["Auto", "-Scheduled"]).spawn()?))
}
pub fn handle(text: &str, busy: bool) -> Result<Option<String>> {
    if text == "插件中心" {
        return Ok(Some(center()?));
    }
    let Some((action, slug)) = parse(text)? else {
        return Ok(None);
    };
    ensure!(
        !busy || matches!(action, "Available" | "List"),
        "请先结束对局或等待训练完成"
    );
    let mut cmd = launch(false)?;
    cmd.arg(action);
    if !slug.is_empty() {
        cmd.arg(slug);
    }
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let timer = Instant::now();
    let mut out = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || std::io::read_to_string(&mut out));
    while child.try_wait()?.is_none() {
        if timer.elapsed() > Duration::from_secs(960) {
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

/// Only a developer-started instance may launch the workspace compiler.
/// Never accept paths, flags, source text or package scripts from chat.
pub fn forge(slug: &str) -> Result<std::process::Child> {
    let path = PathBuf::from(
        std::env::var_os("SERVANT_PLUGIN_WORKSPACE")
            .context("开发模式未开启，需指定可信 Servant-Plugins 工作区")?,
    );
    ensure!(
        path.is_absolute() && path.join("tools/forge.mjs").is_file(),
        "开发工作区不可用"
    );
    ensure!(
        (1..=48).contains(&slug.len())
            && !slug.starts_with('-')
            && slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
        "游戏标识无效"
    );
    let mut cmd = Command::new("node");
    cmd.current_dir(&path)
        .arg(path.join("tools/forge.mjs"))
        .args(["--game", slug])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("启动插件编译器失败")
}
