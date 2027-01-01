//! One disposable, capability-free Windows AppContainer per untrusted provider launch.
//! The temporary profile is removed on exit. Only the RX executable and read-only manifest are shared.
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File},
    io,
    mem::size_of,
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, Isolation::*, *},
    Storage::FileSystem::*,
    System::{Pipes::CreatePipe, Threading::*},
};
fn win(ok: i32) -> Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error().into())
    } else {
        Ok(())
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
struct Sid(PSID, Vec<u16>);
impl Drop for Sid {
    fn drop(&mut self) {
        unsafe {
            FreeSid(self.0);
            DeleteAppContainerProfile(self.1.as_ptr());
        }
    }
}
struct Attributes(LPPROC_THREAD_ATTRIBUTE_LIST);
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.0) }
    }
}
struct Image(PathBuf);
impl Drop for Image {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_file(self.0.with_file_name("plugin.json"));
        if let Some(dir) = self.0.parent() {
            let _ = fs::remove_dir(dir);
        }
    }
}
pub struct Child {
    process: OwnedHandle,
    pub pid: u32,
    _image: Image,
    _sid: Sid,
}
impl Child {
    pub fn exited(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.process.as_raw_handle(), ms) == WAIT_OBJECT_0 }
    }
}
impl Drop for Child {
    fn drop(&mut self) {
        if !self.exited(0) {
            unsafe {
                TerminateProcess(self.process.as_raw_handle(), 1);
            }
            self.exited(1500);
        }
    }
}
fn pipe(child_reads: bool) -> Result<(File, File)> {
    let (mut r, mut w) = (null_mut(), null_mut());
    unsafe {
        win(CreatePipe(&mut r, &mut w, null(), 0))?;
        let pair = (File::from_raw_handle(r), File::from_raw_handle(w));
        win(SetHandleInformation(
            if child_reads { r } else { w },
            HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
        ))?;
        Ok(pair)
    }
}
fn copy_image(exe: &Path, sid: PSID, key: &str, manifest: &serde_json::Value) -> Result<Image> {
    let parent = exe
        .parent()
        .context("安装路径")?
        .parent()
        .context("服务目录")?;
    let dir = parent.join(format!("isolated-{key}"));
    fs::create_dir(&dir)?;
    let image = Image(dir.join(exe.file_name().context("缺少入口")?));
    let raw = serde_json::to_vec(manifest)?;
    copy_shared(
        &image.0,
        File::open(exe)?,
        sid,
        FILE_GENERIC_READ | FILE_GENERIC_EXECUTE,
    )?;
    copy_shared(
        &dir.join("plugin.json"),
        raw.as_slice(),
        sid,
        FILE_GENERIC_READ,
    )?;
    Ok(image)
}
fn copy_shared(path: &Path, mut from: impl io::Read, sid: PSID, rights: u32) -> Result<()> {
    let mut file = File::options()
        .create_new(true)
        .write(true)
        .access_mode(GENERIC_WRITE | WRITE_DAC | READ_CONTROL)
        .open(path)?;
    io::copy(&mut from, &mut file)?;
    file.sync_all()?;
    let rule = EXPLICIT_ACCESS_W {
        grfAccessPermissions: rights,
        grfAccessMode: GRANT_ACCESS,
        Trustee: TRUSTEE_W {
            TrusteeForm: TRUSTEE_IS_SID,
            ptstrName: sid.cast(),
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let h = file.as_raw_handle();
        let (mut sd, mut old, mut acl) = (null_mut(), null_mut(), null_mut());
        ensure!(
            GetSecurityInfo(
                h,
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut old,
                null_mut(),
                &mut sd
            ) == 0
        );
        let code = SetEntriesInAclW(1, &rule, old, &mut acl);
        LocalFree(sd);
        ensure!(code == 0, "AppContainer ACL {code}");
        let code = SetSecurityInfo(
            h,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            acl,
            null(),
        );
        LocalFree(acl.cast());
        ensure!(code == 0, "AppContainer RX {code}");
    }
    drop(file);
    Ok(())
}
pub fn launch(
    exe: &Path,
    job: HANDLE,
    manifest: &serde_json::Value,
) -> Result<(Child, File, File)> {
    let key = super::token()?;
    unsafe {
        let mut ptr = null_mut();
        let name = wide(&format!("Haiyue.Pet.{key}"));
        let result = CreateAppContainerProfile(
            name.as_ptr(),
            name.as_ptr(),
            name.as_ptr(),
            null(),
            0,
            &mut ptr,
        );
        ensure!(result == 0, "创建 AppContainer 失败 {result:x}");
        let sid = Sid(ptr, name);
        let image = copy_image(exe, ptr, &key, manifest)?;
        let path = image.0.to_str().context("非 Unicode 文件名")?;
        let (input, to_child) = pipe(true)?;
        let (from_child, output) = pipe(false)?;
        let (_errors, err) = pipe(false)?;
        let handles = [
            input.as_raw_handle(),
            output.as_raw_handle(),
            err.as_raw_handle(),
        ];
        let mut len = 0;
        InitializeProcThreadAttributeList(null_mut(), 3, 0, &mut len);
        ensure!(len > 0);
        let mut buf = vec![0usize; len.div_ceil(size_of::<usize>())];
        let list = buf.as_mut_ptr().cast();
        win(InitializeProcThreadAttributeList(list, 3, 0, &mut len))?;
        let _attrs = Attributes(list);
        let caps = SECURITY_CAPABILITIES {
            AppContainerSid: sid.0,
            ..Default::default()
        };
        for (id, value, size) in [
            (
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
                (&raw const caps).cast(),
                size_of_val(&caps),
            ),
            (
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                handles.as_ptr().cast(),
                size_of_val(&handles),
            ),
            (
                PROC_THREAD_ATTRIBUTE_JOB_LIST,
                (&raw const job).cast(),
                size_of_val(&job),
            ),
        ] {
            win(UpdateProcThreadAttribute(
                list,
                0,
                id as usize,
                value,
                size,
                null_mut(),
                null(),
            ))?;
        }
        let startup = STARTUPINFOEXW {
            lpAttributeList: list,
            StartupInfo: STARTUPINFOW {
                cb: size_of::<STARTUPINFOEXW>() as u32,
                dwFlags: STARTF_USESTDHANDLES,
                hStdInput: handles[0],
                hStdOutput: handles[1],
                hStdError: handles[2],
                ..Default::default()
            },
        };
        let mut pi = PROCESS_INFORMATION::default();
        let sys = std::env::var("SystemRoot")?;
        let mut block = String::new();
        for k in [
            "APPDATA",
            "LOCALAPPDATA",
            "ProgramData",
            "SystemDrive",
            "SystemRoot",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "WINDIR",
        ] {
            if let Ok(v) = std::env::var(k) {
                block.push_str(&format!("{k}={v}\0"));
            }
        }
        let env = wide(&block);
        let app = wide(path);
        let mut args = wide(&format!("\"{path}\" --stdio"));
        let dir = wide(&sys);
        win(CreateProcessW(
            app.as_ptr(),
            args.as_mut_ptr(),
            null(),
            null(),
            1,
            CREATE_SUSPENDED
                | EXTENDED_STARTUPINFO_PRESENT
                | CREATE_UNICODE_ENVIRONMENT
                | CREATE_NO_WINDOW,
            env.as_ptr().cast(),
            dir.as_ptr(),
            &startup.StartupInfo,
            &mut pi,
        ))
        .context("启动 AppContainer 失败，未降级运行")?;
        let thread = OwnedHandle::from_raw_handle(pi.hThread);
        let child = Child {
            process: OwnedHandle::from_raw_handle(pi.hProcess),
            pid: pi.dwProcessId,
            _image: image,
            _sid: sid,
        };
        let mut token = null_mut();
        win(OpenProcessToken(pi.hProcess, TOKEN_QUERY, &mut token))?;
        let token = OwnedHandle::from_raw_handle(token);
        let (mut value, mut len) = (0u32, 0);
        win(GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&raw mut value).cast(),
            4,
            &mut len,
        ))?;
        ensure!(value == 1, "缺少 AppContainer 身份");
        ensure!(ResumeThread(thread.as_raw_handle()) == 1);
        Ok((child, to_child, from_child))
    }
}
