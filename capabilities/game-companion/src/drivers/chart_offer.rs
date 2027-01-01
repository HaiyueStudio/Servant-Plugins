//! A user-requested, short-lived chart draft. The toolbox may be absent.
//! Neither the adapter nor the chat model receives file access or chooses a path.
use anyhow::{Context, Result, ensure};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    ptr::null,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData},
    Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
};

fn protect(bytes: &mut [u8], entropy: &mut [u8]) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into()?,
        pbData: bytes.as_mut_ptr(),
    };
    let salt = CRYPT_INTEGER_BLOB {
        cbData: entropy.len().try_into()?,
        pbData: entropy.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // Input buffers outlive the synchronous call. DPAPI owns the result until LocalFree.
    let ok = unsafe {
        CryptProtectData(
            &input,
            null(),
            &salt,
            null(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    ensure!(ok != 0 && !output.pbData.is_null(), "无法保护图表草稿");
    let mut data = b"STG\x02".to_vec();
    unsafe {
        data.extend_from_slice(std::slice::from_raw_parts(
            output.pbData,
            output.cbData as usize,
        ));
        LocalFree(output.pbData.cast());
    }
    ensure!(data.len() <= 65536, "图表草稿过大");
    Ok(data)
}

fn directory(root: &Path, parts: &[&str], create: bool) -> Result<Option<std::path::PathBuf>> {
    let mut folder = root.to_owned();
    for part in std::iter::once("").chain(parts.iter().copied()) {
        if !part.is_empty() {
            folder.push(part)
        }
        if !folder.try_exists()? {
            if !create {
                return Ok(None);
            }
            fs::create_dir(&folder)?;
        }
        let meta = folder.symlink_metadata()?;
        ensure!(
            meta.is_dir() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "导出目录不可用"
        );
    }
    Ok(Some(folder))
}

fn save(folder: &Path, leaf: &str, data: &[u8]) -> Result<std::path::PathBuf> {
    let path = folder.join(leaf);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&path)?;
    if let Err(err) = file.write_all(data).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(err.into());
    }
    Ok(path)
}

fn drafts(scope: &str, create: bool) -> Result<Option<std::path::PathBuf>> {
    let key = format!("{:X}", Sha256::digest(scope.as_bytes()));
    directory(
        &crate::pipe::home()?,
        &["tools", "once", "charts", &key[..24]],
        create,
    )
}

// This mailbox holds only chart drafts for one scope. Never walk or remove a
// directory, other grant types, exported spreadsheets or user-named files.
fn sweep(folder: &Path, all: bool) -> Result<usize> {
    let mut removed = 0;
    let mut pending = 0;
    for item in fs::read_dir(folder)? {
        let item = item?;
        let name = item.file_name();
        let Some(code) = name.to_str().and_then(|s| s.strip_suffix(".once")) else {
            continue;
        };
        if code.len() != 32 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let meta = match item.metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            result => result?,
        };
        if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            continue;
        }
        if all
            || meta
                .modified()?
                .elapsed()
                .is_ok_and(|age| age.as_secs() > 180)
        {
            match fs::remove_file(item.path()) {
                Ok(()) => removed += 1,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        } else {
            pending += 1;
        }
    }
    // Finish sweeping expired files even if the folder is over quota.
    ensure!(pending < 32, "图表草稿过多，请先领取或撤销图表草稿");
    Ok(removed)
}

pub fn revoke(scope: &str) -> Result<usize> {
    match drafts(scope, false)? {
        Some(dir) => sweep(&dir, true),
        None => Ok(0),
    }
}
pub(super) fn offer(scope: &str, kind: &str, title: &str, body: &str) -> Result<String> {
    ensure!(
        !scope.trim().is_empty() && scope.len() <= 512 && !scope.chars().any(char::is_control),
        "缺少档案"
    );
    let code = crate::bridge::token()?.to_ascii_uppercase();
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut payload = serde_json::to_vec(&json!({
        "V":1,"Chart":kind,"Title":title,"Body":body,"Created":now,"Until":now+120
    }))?;
    let mut purpose =
        Sha256::digest(format!("Servant.once.2\0ChartOffer\0{code}\0{scope}").as_bytes());
    let bytes = protect(&mut payload, &mut purpose)?;
    let dir = drafts(scope, true)?.context("无法创建图表草稿目录")?;
    sweep(&dir, false)?;
    save(&dir, &format!("{code}.once"), &bytes).context("写入图表草稿失败")?;
    Ok(format!(
        "同档案、同项目，2 分钟内一次有效。请手动输入\n/tools 接收图表 {code}"
    ))
}

pub(super) fn csv(scope: &str, kind: &str, body: &str) -> Result<String> {
    let folder = format!("{:X}", Sha256::digest(scope.as_bytes()));
    let leaf = format!("{kind}-{}.csv", crate::bridge::token()?);
    let dir = directory(
        &crate::pipe::home()?,
        &["play", "exports", &folder[..24]],
        true,
    )?
    .context("无法创建导出目录")?;
    let path = save(
        &dir,
        &leaf,
        format!("\u{feff}{}", body.replace('\n', "\r\n")).as_bytes(),
    )?;
    let template = if kind == "linechart" {
        "折线图"
    } else {
        "柱状图"
    };
    Ok(format!(
        "已导出本地 CSV，可在 Office 的 Excel {template}中导入。忘记习惯不会删除副本。\n{}",
        path.display()
    ))
}
