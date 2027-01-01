use anyhow::{Result, ensure};
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    core::w,
};

pub fn valid_session(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

fn launch(uri: &str) -> Result<()> {
    let wide: Vec<u16> = uri.encode_utf16().chain([0]).collect();
    let code = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            wide.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    ensure!(code > 32, "系统未能打开 Codex 链接（{code}）");
    Ok(())
}
pub fn thread(id: &str) -> Result<()> {
    ensure!(valid_session(id), "无效的会话标识");
    launch(&format!("codex://threads/{id}"))
}
pub fn prefill_test() -> Result<()> {
    draft("Haiyue Pet M01 + QA (draft only)")
}
fn draft_url(text: &str) -> Result<String> {
    use std::fmt::Write;
    ensure!(
        !text.trim().is_empty() && !text.contains('\0'),
        "请输入内容"
    );
    let mut uri = "codex://new?prompt=".to_string();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            uri.push(b as char)
        } else {
            write!(uri, "%{b:02X}")?
        }
    }
    ensure!(
        uri.len() <= 2000,
        "草稿链接太长，请缩短内容或改用临时对话。"
    );
    Ok(uri)
}
pub fn draft(text: &str) -> Result<()> {
    launch(&draft_url(text)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_is_one_parameter() {
        assert_eq!(
            draft_url("鲸 +\r\n&x=#").unwrap(),
            "codex://new?prompt=%E9%B2%B8%20%2B%0D%0A%26x%3D%23"
        );
        assert!(draft_url(&"鲸".repeat(250)).is_err());
        assert!(draft_url("a\0b").is_err());
    }
    #[test]
    fn link_ids() {
        assert!(valid_session("019aaaaa-0000-0000-0000-123456789abc"));
        for x in [
            "new",
            "?prompt=foo",
            "../settings",
            "019aaaaa-0000-0000-0000-123456789ab#",
        ] {
            assert!(!valid_session(x));
        }
    }
}
