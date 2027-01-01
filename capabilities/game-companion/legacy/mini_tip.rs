//! Non-activating, mouse-transparent companion note for the chat-free Mini host.
use super::*;
use windows_sys::Win32::Graphics::Gdi::*;
#[derive(Default)]
pub(super) struct Tip {
    pub(super) handle: HWND,
    start: Option<Instant>,
    last: (i32, i32),
}
unsafe extern "system" fn paint(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_NCHITTEST => HTTRANSPARENT as isize,
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                let brush = CreateSolidBrush(0x452d19);
                FillRect(dc, &r, brush);
                DeleteObject(brush);
                let px = r.bottom / 6;
                let font = CreateFontW(
                    -px,
                    0,
                    0,
                    0,
                    500,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    w!("Microsoft YaHei UI"),
                );
                let old = SelectObject(dc, font);
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, 0xd2ead1);
                let mut text = [0u16; 256];
                let n = GetWindowTextW(h, text.as_mut_ptr(), 256);
                r.top = px * 2 / 3;
                r.left = px;
                r.right -= px;
                DrawTextW(dc, text.as_mut_ptr(), n, &mut r, DT_WORDBREAK | DT_NOPREFIX);
                SelectObject(dc, old);
                DeleteObject(font);
                EndPaint(h, &ps);
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}
impl Tip {
    pub fn hide(&mut self) {
        if self.start.take().is_some() {
            unsafe {
                ShowWindow(self.handle, SW_HIDE);
            }
        }
    }
    pub fn show(&mut self, owner: HWND, message: &str) {
        unsafe {
            if self.handle.is_null() {
                let class = WNDCLASSW {
                    hInstance: GetModuleHandleW(null()),
                    lpszClassName: w!("HaiyueMentorTip"),
                    lpfnWndProc: Some(paint),
                    ..Default::default()
                };
                RegisterClassW(&class);
                self.handle = CreateWindowExW(
                    WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOPMOST
                        | WS_EX_LAYERED
                        | WS_EX_TRANSPARENT,
                    class.lpszClassName,
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    owner,
                    null_mut(),
                    class.hInstance,
                    null(),
                );
                if self.handle.is_null() {
                    return;
                }
                SetLayeredWindowAttributes(self.handle, 0, 249, LWA_ALPHA);
            }
            let msg = if message.contains("陪玩偏好") {
                format!(
                    "{}\n右键服务管理 → 陪玩偏好与询问",
                    message.split("回复").next().unwrap_or(message)
                )
            } else {
                message.to_owned()
            };
            let text = msg.encode_utf16().chain([0]).collect::<Vec<_>>();
            SetWindowTextW(self.handle, text.as_ptr());
            self.start = Some(Instant::now());
            self.last = (i32::MIN, i32::MIN);
            self.follow(owner);
            InvalidateRect(self.handle, null(), 0);
        }
    }
    pub fn follow(&mut self, h: HWND) {
        let Some(start) = self.start else { return };
        if start.elapsed().as_secs() >= 9 {
            self.hide();
            return;
        }
        unsafe {
            let mut a = RECT::default();
            if GetWindowRect(h, &mut a) == 0 || self.last == (a.left, a.top) {
                return;
            }
            self.last = (a.left, a.top);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
                return;
            }
            let b = info.rcWork;
            let px = (GetDpiForWindow(h) as i32 / 6).clamp(16, 32);
            let width = (px * 22).min(b.right - b.left);
            let height = px * 6;
            let x = ((a.left + a.right - width) / 2).clamp(b.left, b.right - width);
            let y = if a.top - height - 4 >= b.top {
                a.top - height - 4
            } else {
                a.bottom + 4
            };
            SetWindowPos(
                self.handle,
                HWND_TOPMOST,
                x,
                y.min(b.bottom - height).max(b.top),
                width,
                height,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
    }
}
