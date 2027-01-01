use windows_sys::{
    Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*},
    core::w,
};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn put(h: HWND, s: &str) {
    unsafe {
        SetWindowTextW(h, wide(s).as_ptr());
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    unsafe {
        if m == WM_CLOSE {
            ShowWindow(h, SW_HIDE);
            0
        } else {
            DefWindowProcW(h, m, w, l)
        }
    }
}
pub struct Panel;
impl Panel {
    pub fn new() -> anyhow::Result<Self> {
        unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: GetModuleHandleW(std::ptr::null()),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                lpszClassName: w!("Haiyue.Pet.Memory"),
                ..Default::default()
            };
            anyhow::ensure!(RegisterClassW(&class) != 0, "game window class");
        }
        Ok(Self)
    }
}
