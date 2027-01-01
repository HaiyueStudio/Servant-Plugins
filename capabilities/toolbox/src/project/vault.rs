//! Current-user Windows DPAPI. No UI, machine-wide envelope or key export.
use anyhow::{Result, ensure};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, CRYPT_INTEGER_BLOB,
        CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};

pub(super) fn random<const N: usize>() -> Result<String> {
    let mut bytes = [0u8; N];
    // SAFETY: the system RNG writes exactly N bytes into this array.
    let result = unsafe {
        BCryptGenRandom(
            null_mut(),
            bytes.as_mut_ptr(),
            N.try_into()?,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    ensure!(result == 0, "无法创建随机标识");
    Ok(bytes.iter().map(|v| format!("{v:02x}")).collect())
}

fn blob(data: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
    Ok(CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into()?,
        pbData: data.as_ptr().cast_mut(),
    })
}

pub(super) fn protect(label: &str, value: &str) -> Result<Vec<u8>> {
    transform(label, value.as_bytes(), true)
}
pub(super) fn recover(label: &str, value: &[u8]) -> Result<String> {
    Ok(String::from_utf8(transform(label, value, false)?)?)
}
fn transform(label: &str, value: &[u8], seal: bool) -> Result<Vec<u8>> {
    ensure!(
        !value.is_empty() && value.len() <= 32768,
        "本地授权数据大小无效"
    );
    let input = blob(value)?;
    let entropy = blob(label.as_bytes())?;
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: input and optional entropy remain alive and are read-only. DPAPI owns
    // the fresh output until copied; LocalFree is required for both operations.
    let ok = unsafe {
        if seal {
            CryptProtectData(
                &input,
                null(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        }
    };
    ensure!(
        ok != 0 && !out.pbData.is_null(),
        "无法使用当前 Windows 账户读取或保护数据"
    );
    let bytes = unsafe {
        let data = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let owned = data.to_vec();
        data.fill(0);
        LocalFree(out.pbData.cast());
        owned
    };
    Ok(bytes)
}

#[test]
fn envelopes_do_not_cross_scopes() -> Result<()> {
    let raw = protect("mailbox/a", "isolated test")?;
    assert_eq!(recover("mailbox/a", &raw)?, "isolated test");
    assert!(recover("mailbox/b", &raw).is_err());
    Ok(())
}
