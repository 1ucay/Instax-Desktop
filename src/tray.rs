//! Notification icon on the root HWND. Callbacks run on the GUI thread;
//! no worker thread can destroy windows or interrupt a firmware operation.
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::{
            DefSubclassProc, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
            NOTIFYICONDATAW, RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW,
        },
        WindowsAndMessaging::{
            DestroyIcon, FindWindowW, GetCursorPos, GetSystemMetrics, HICON, IMAGE_ICON,
            LoadImageW, RegisterWindowMessageW, WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK,
            WM_LBUTTONUP, WM_RBUTTONUP,
        },
    },
};
const CALLBACK: u32 = WM_APP + 71;
const SUBCLASS: usize = 0x42494f53;
#[derive(Clone, Copy)]
pub(crate) enum Action {
    Open,
    Popup(i32, i32),
    ExplorerRestarted,
    Control(Control),
}
#[derive(Clone, Copy, Debug)]
#[repr(usize)]
pub(crate) enum Control {
    Show = 1,
    Hide = 2,
    Quit = 3,
    Refresh = 4,
    Check = 5,
}
impl Control {
    fn decode(value: usize) -> Option<Self> {
        match value {
            1 => Some(Self::Show),
            2 => Some(Self::Hide),
            3 => Some(Self::Quit),
            4 => Some(Self::Refresh),
            5 => Some(Self::Check),
            _ => None,
        }
    }
}
const CONTROL_MESSAGE: &str = "RustInstaxDesktop.Desktop.Control.v1";
fn control_message() -> u32 {
    let name: Vec<u16> = CONTROL_MESSAGE.encode_utf16().chain(Some(0)).collect();
    // SAFETY: name is a valid, terminated UTF-16 string.
    unsafe { RegisterWindowMessageW(name.as_ptr()) }
}
thread_local! {
    static CONTROL_ID: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static CONTROL_MASK: std::cell::Cell<usize> = const { std::cell::Cell::new(1 << 1) };
}
pub(crate) fn set_control_availability(hide: bool, idle: bool, refresh: bool) {
    let mut mask = 1 << (Control::Show as usize);
    if hide {
        mask |= 1 << (Control::Hide as usize);
    }
    if idle {
        mask |= (1 << (Control::Quit as usize)) | (1 << (Control::Check as usize));
    }
    if refresh {
        mask |= 1 << (Control::Refresh as usize);
    }
    CONTROL_MASK.with(|value| value.set(mask));
}
// Retained IPC sender for tray/control integration.
#[allow(dead_code)]
pub(crate) fn send_control(action: Control) -> anyhow::Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW,
    };
    let title: Vec<u16> = "Instax Desktop".encode_utf16().chain(Some(0)).collect();
    let message = control_message();
    anyhow::ensure!(message != 0, "Could not register desktop control message");
    // SAFETY: FindWindowW reads a terminated string. No pointer crosses process boundaries.
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    anyhow::ensure!(
        !hwnd.is_null(),
        "Instax Desktop is not running in this session"
    );
    let mut reply = 0_usize;
    // SAFETY: scalar command only; reply points to writable stack storage for this call.
    let sent = unsafe {
        SendMessageTimeoutW(
            hwnd,
            message,
            action as usize,
            0,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            2000,
            &mut reply,
        )
    };
    anyhow::ensure!(
        reply != 2,
        "Command unavailable while an operation is running or tray is unavailable"
    );
    anyhow::ensure!(
        sent != 0 && reply == 1,
        "Desktop instance did not acknowledge the command (busy, different privilege or incompatible version)"
    );
    Ok(())
}
thread_local! { static EVENTS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) }; }
fn push(action: Action) {
    EVENTS.with(|q| q.borrow_mut().push(action));
}
pub(crate) fn pending() -> bool {
    EVENTS.with(|q| !q.borrow().is_empty())
}
pub(crate) fn drain() -> Vec<Action> {
    EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}
unsafe extern "system" fn callback(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    restart: usize,
) -> LRESULT {
    if restart != 0 && message == restart as u32 {
        push(Action::ExplorerRestarted);
    }
    if CONTROL_ID.with(|id| id.get() != 0 && id.get() == message) {
        if let Some(action) = Control::decode(wparam) {
            if !CONTROL_MASK.with(|mask| mask.get() & (1 << wparam) != 0) {
                return 2;
            }
            // Reserve operation/exit commands until the host has processed the queue.
            if matches!(action, Control::Quit | Control::Refresh | Control::Check) {
                CONTROL_MASK.with(|mask| mask.set(mask.get() & !((1 << 3) | (1 << 4) | (1 << 5))));
            }
            push(Action::Control(action));
            return 1;
        }
        return 0;
    }
    if message == CALLBACK {
        match lparam as u32 {
            WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU => {
                let mut p = POINT { x: 0, y: 0 };
                if unsafe { GetCursorPos(&mut p) } != 0 {
                    push(Action::Popup(p.x, p.y));
                }
            }
            WM_LBUTTONDBLCLK => push(Action::Open),
            _ => {}
        }
        return 0;
    }
    // SAFETY: forward the untouched subclass message to the next window procedure.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}
fn query_dark_taskbar() -> bool {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    key.ok()
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme").ok())
        .unwrap_or(0)
        == 0
}
fn taskbar_theme_cache() -> &'static std::sync::atomic::AtomicBool {
    static CACHE: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::atomic::AtomicBool::new(query_dark_taskbar()))
}
pub(crate) fn taskbar_dark() -> bool {
    taskbar_theme_cache().load(std::sync::atomic::Ordering::Relaxed)
}
#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetDpiForWindow(hwnd: HWND) -> u32;
    fn GetSystemMetricsForDpi(index: i32, dpi: u32) -> i32;
}
fn tray_icon_size() -> i32 {
    let name: Vec<u16> = "Shell_TrayWnd".encode_utf16().chain(Some(0)).collect();
    // SAFETY: name is NUL-terminated; queries do not modify the shell HWND.
    let size = unsafe {
        let shell = FindWindowW(name.as_ptr(), std::ptr::null());
        let dpi = if shell.is_null() {
            0
        } else {
            GetDpiForWindow(shell)
        };
        if dpi != 0 {
            GetSystemMetricsForDpi(49, dpi).max(GetSystemMetricsForDpi(50, dpi))
        } else {
            GetSystemMetrics(49).max(GetSystemMetrics(50))
        }
    };
    size.clamp(16, 128)
}
fn resource(id: usize, size: i32) -> HICON {
    // SAFETY: GetModuleHandleW(NULL) returns the process module. The low-word resource
    // identifier is MAKEINTRESOURCEW, and LoadImageW returns an owned icon.
    unsafe {
        LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            std::ptr::without_provenance(id),
            IMAGE_ICON,
            size,
            size,
            0,
        )
    }
}
pub(crate) struct Tray {
    hwnd: HWND,
    white: HICON,
    color: HICON,
    dark: bool,
    size: i32,
    registered: bool,
    last: Instant,
}
impl Tray {
    pub(crate) fn new(hwnd: isize) -> Option<Self> {
        let hwnd = hwnd as HWND;
        CONTROL_ID.with(|id| id.set(control_message()));
        let name: Vec<u16> = "TaskbarCreated".encode_utf16().chain(Some(0)).collect();
        // SAFETY: valid root HWND on this thread; the callback uses no borrowed pointers.
        let installed = unsafe {
            SetWindowSubclass(
                hwnd,
                Some(callback),
                SUBCLASS,
                RegisterWindowMessageW(name.as_ptr()) as usize,
            )
        } != 0;
        if !installed {
            return None;
        }
        let size = tray_icon_size();
        let mut tray = Self {
            hwnd,
            white: resource(101, size),
            color: resource(102, size),
            dark: taskbar_dark(),
            size,
            registered: false,
            last: Instant::now(),
        };
        tray.add();
        Some(tray)
    }
    fn data(&self) -> NOTIFYICONDATAW {
        // SAFETY: NOTIFYICONDATAW is a C structure containing only zero-valid fields.
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.hwnd;
        data.uID = 1;
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = CALLBACK;
        data.hIcon = if self.dark || self.color.is_null() {
            self.white
        } else {
            self.color
        };
        if data.hIcon.is_null() {
            data.hIcon = self.color;
        }
        for (dst, ch) in data.szTip.iter_mut().zip("Instax Desktop".encode_utf16()) {
            *dst = ch;
        }
        data
    }
    fn add(&mut self) {
        let data = self.data();
        // SAFETY: data is initialized and its HWND and icon belong to this process.
        self.registered =
            !data.hIcon.is_null() && unsafe { Shell_NotifyIconW(NIM_ADD, &data) } != 0;
    }
    pub(crate) fn available(&self) -> bool {
        self.registered
    }
    pub(crate) fn refresh(&mut self, restart: bool) {
        if restart {
            self.registered = false;
        }
        if !restart && self.last.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last = Instant::now();
        let dark = query_dark_taskbar();
        taskbar_theme_cache().store(dark, std::sync::atomic::Ordering::Relaxed);
        let size = tray_icon_size();
        let old_icons = if size != self.size {
            let white = resource(101, size);
            let color = resource(102, size);
            if !white.is_null() && !color.is_null() {
                let old = [self.white, self.color];
                self.white = white;
                self.color = color;
                self.size = size;
                Some(old)
            } else {
                // SAFETY: only newly loaded owned HICONs are destroyed here.
                unsafe {
                    for icon in [white, color] {
                        if !icon.is_null() {
                            DestroyIcon(icon);
                        }
                    }
                }
                None
            }
        } else {
            None
        };
        self.dark = dark;
        if !self.registered {
            self.add();
        }
        // SAFETY: data points to a valid registered notification icon. A failed
        // MODIFY also detects a missed TaskbarCreated broadcast.
        else if unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data()) } == 0 {
            self.registered = false;
            self.add();
        }
        // SAFETY: Shell_NotifyIcon has copied the current icon; these are the previous owned resources.
        if let Some(old) = old_icons {
            unsafe {
                for icon in old {
                    if !icon.is_null() {
                        DestroyIcon(icon);
                    }
                }
            }
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: remove the shell entry and subclass before destroying owned icons.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data());
            RemoveWindowSubclass(self.hwnd, Some(callback), SUBCLASS);
            for icon in [self.white, self.color] {
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
            }
        }
    }
}
