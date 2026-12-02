//! DWM backdrops for regular windows and individual, tightly sized popup HWNDs.
//! No desktop capture, injected blur shaders, or additional runtime.
use egui::Color32;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
static RENDERER_INFO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
pub fn set_renderer_info(info: String) {
    let _ = RENDERER_INFO.set(info);
}
fn renderer_info() -> &'static str {
    RENDERER_INFO
        .get()
        .map(String::as_str)
        .unwrap_or("Direct3D 11 renderer initializing")
}

// Internal surface roles, not user-selectable materials. Widget, settings
// and native menus use Desktop Acrylic. Solid is a safe
// fallback for accessibility, gaming, fullscreen and failed DWM calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Solid,
    Acrylic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub rounded: bool,
    pub accent: bool,
    pub disable_in_gaming: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            rounded: true,
            accent: true,
            disable_in_gaming: true,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct System {
    transparency: bool,
    high_contrast: bool,
    accent: Option<[u8; 3]>,
    composition_reported: bool,
    composition_hr: i32,
}
impl Default for System {
    fn default() -> Self {
        Self {
            transparency: true,
            high_contrast: false,
            accent: None,
            composition_reported: true,
            composition_hr: 0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    hwnd: isize,
    material: Material,
    dark: bool,
    rounded: bool,
    system: System,
    popup: bool,
    submenu: bool,
    widget: bool,
    visible: bool,
    foreground: isize,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct NativeReport {
    frame: Option<i32>,
    backdrop: Option<i32>,
    readback: Option<i32>,
    read_type: Option<i32>,
    legacy_blur_disabled: Option<i32>,
    caption: Option<i32>,
    nc_policy: Option<i32>,
    force_active: Option<bool>,
    submenu_accent: Option<bool>,
    ex_style: isize,
    style: u32,
    visible: bool,
    foreground: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    pub material: Material,
    pub fallback: bool,
    pub accent: Option<[u8; 3]>,
    backend: &'static str,
    reason: &'static str,
    report: NativeReport,
    system: System,
}
impl Default for Active {
    fn default() -> Self {
        Self {
            material: Material::Solid,
            fallback: false,
            accent: None,
            backend: "none",
            reason: "čeká na HWND",
            report: NativeReport::default(),
            system: System::default(),
        }
    }
}
impl Active {
    pub fn diagnostic(self) -> String {
        format!(
            "material={:?} fallback={} backend={} reason={} frame={} backdrop={} readback={} read_type={:?} legacy_blur_disabled={} caption={} nc_policy={} force_active={:?} submenu_accent={:?} style=0x{:08X} ex_style=0x{:X} visible={} foreground={} windows_transparency={} high_contrast={} dwm_reported={} dwm_query=0x{:08X} {}",
            self.material,
            self.fallback,
            self.backend,
            self.reason,
            hr(self.report.frame),
            hr(self.report.backdrop),
            hr(self.report.readback),
            self.report.read_type,
            hr(self.report.legacy_blur_disabled),
            hr(self.report.caption),
            hr(self.report.nc_policy),
            self.report.force_active,
            self.report.submenu_accent,
            self.report.style,
            self.report.ex_style,
            self.report.visible,
            self.report.foreground,
            self.system.transparency,
            self.system.high_contrast,
            self.system.composition_reported,
            self.system.composition_hr as u32,
            renderer_info()
        )
    }
}
fn hr(v: Option<i32>) -> String {
    v.map(|n| format!("0x{:08X}", n as u32))
        .unwrap_or_else(|| "n/a".into())
}
#[derive(Default)]
pub struct WindowEffect {
    key: Option<Key>,
    last_poll: Option<Instant>,
    settle_at: Option<Instant>,
    system: System,
    active: Active,
}
impl WindowEffect {
    pub fn invalidate(&mut self) {
        self.key = None;
        self.settle_at = None;
    }
    pub fn update(
        &mut self,
        hwnd: isize,
        requested: Material,
        settings: Settings,
        dark: bool,
        gaming: bool,
        fullscreen: bool,
    ) -> Active {
        self.update_inner(
            hwnd, requested, settings, dark, gaming, fullscreen, false, false, false,
        )
    }
    pub fn update_popup(
        &mut self,
        hwnd: isize,
        requested: Material,
        settings: Settings,
        dark: bool,
        gaming: bool,
        submenu: bool,
    ) -> Active {
        self.update_inner(
            hwnd, requested, settings, dark, gaming, false, true, submenu, false,
        )
    }
    pub fn update_widget(
        &mut self,
        hwnd: isize,
        settings: Settings,
        dark: bool,
        gaming: bool,
        fullscreen: bool,
    ) -> Active {
        self.update_inner(
            hwnd,
            Material::Acrylic,
            settings,
            dark,
            gaming,
            fullscreen,
            false,
            false,
            true,
        )
    }
    fn update_inner(
        &mut self,
        hwnd: isize,
        requested: Material,
        settings: Settings,
        dark: bool,
        gaming: bool,
        fullscreen: bool,
        popup: bool,
        submenu: bool,
        widget: bool,
    ) -> Active {
        let now = Instant::now();
        if self
            .last_poll
            .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_secs(2))
        {
            self.system = query_system();
            self.last_poll = Some(now);
        }
        let allowed = effective(requested, settings, self.system, gaming, fullscreen);
        let material = allowed;
        // A successful backdrop request can still render solid when inactive.
        // Reapply after native show/focus transitions, not every video frame.
        let visible = hwnd != 0 && unsafe { IsWindowVisible(hwnd) != 0 };
        let fg = if material == Material::Acrylic && hwnd != 0 {
            unsafe { GetForegroundWindow() }
        } else {
            0
        };
        let foreground = if submenu {
            0
        } else if popup {
            fg
        } else if fg == hwnd {
            hwnd
        } else {
            0
        };
        let key = Key {
            hwnd,
            material,
            dark,
            rounded: settings.rounded && !fullscreen,
            system: self.system,
            popup,
            submenu,
            widget,
            visible,
            foreground,
        };
        let changed = self.key != Some(key);
        if changed {
            // One bounded retry after the first visible DXGI Present. Some DWM
            // state is initialized asynchronously when a hidden HWND is revealed.
            let newly_visible = visible
                && material == Material::Acrylic
                && self
                    .key
                    .is_none_or(|old| !old.visible || old.hwnd != hwnd || old.material != material);
            self.settle_at = if newly_visible {
                Some(now + Duration::from_millis(100))
            } else if !visible || material != Material::Acrylic {
                None
            } else {
                self.settle_at
            };
        }
        let settled = self.settle_at.is_some_and(|at| now >= at);
        if changed || settled {
            if settled {
                self.settle_at = None;
            }
            self.active = apply(key);
            self.key = if hwnd == 0 { None } else { Some(key) };
            if hwnd != 0 {
                crate::desktop::trace(&format!(
                    "Glass {} hwnd=0x{hwnd:X} requested={requested:?} system={:?} {}",
                    if popup { "popup" } else { "window" },
                    self.system,
                    self.active.diagnostic()
                ));
            }
        }
        let mut active = self.active;
        active.fallback |= material != requested;
        if allowed != requested {
            active.reason = if fullscreen {
                "fullscreen"
            } else if self.system.high_contrast {
                "high contrast"
            } else if !self.system.transparency {
                "Windows transparency disabled"
            } else {
                "gaming mode"
            };
        }
        active.accent = if !self.system.high_contrast {
            self.system.accent
        } else {
            None
        };
        active
    }
}
fn effective(
    requested: Material,
    settings: Settings,
    system: System,
    gaming: bool,
    fullscreen: bool,
) -> Material {
    if fullscreen
        || system.high_contrast
        || !system.transparency
        || (gaming && settings.disable_in_gaming)
    {
        Material::Solid
    } else {
        requested
    }
}
#[repr(C)]
struct Margins {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}
#[repr(C)]
struct BlurBehind {
    flags: u32,
    enabled: i32,
    region: isize,
    transition: i32,
}
#[repr(C)]
struct HighContrast {
    size: u32,
    flags: u32,
    scheme: *mut u16,
}
// Generate the import library with rustc/dlltool instead of requiring libdwmapi.a.
#[link(name = "dwmapi", kind = "raw-dylib")]
unsafe extern "system" {
    fn DwmFlush() -> i32;
    fn DwmSetWindowAttribute(
        hwnd: isize,
        attribute: u32,
        value: *const std::ffi::c_void,
        size: u32,
    ) -> i32;
    fn DwmGetWindowAttribute(
        hwnd: isize,
        attribute: u32,
        value: *mut std::ffi::c_void,
        size: u32,
    ) -> i32;
    fn DwmEnableBlurBehindWindow(hwnd: isize, blur: *const BlurBehind) -> i32;
    fn DwmExtendFrameIntoClientArea(hwnd: isize, margins: *const Margins) -> i32;
    fn DwmIsCompositionEnabled(enabled: *mut i32) -> i32;
    fn DwmGetColorizationColor(color: *mut u32, opaque: *mut i32) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn SystemParametersInfoW(
        action: u32,
        param: u32,
        value: *mut std::ffi::c_void,
        flags: u32,
    ) -> i32;
    fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn GetForegroundWindow() -> isize;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(
        key: isize,
        subkey: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut std::ffi::c_void,
        size: *mut u32,
    ) -> i32;
}
pub fn system_accent() -> Option<[u8; 3]> {
    static CACHE: std::sync::Mutex<Option<(Instant, Option<[u8; 3]>)>> =
        std::sync::Mutex::new(None);
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, value)) = *cache {
        if at.elapsed() < Duration::from_secs(2) {
            return value;
        }
    }
    let system = query_system();
    let value = if system.high_contrast {
        None
    } else {
        system.accent
    };
    *cache = Some((Instant::now(), value));
    value
}
fn query_system() -> System {
    unsafe {
        let mut hc = HighContrast {
            size: std::mem::size_of::<HighContrast>() as u32,
            flags: 0,
            scheme: std::ptr::null_mut(),
        };
        let high_contrast =
            SystemParametersInfoW(0x0042, hc.size, (&mut hc as *mut HighContrast).cast(), 0) != 0
                && hc.flags & 1 != 0;
        let path: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let name: Vec<u16> = "EnableTransparency".encode_utf16().chain(Some(0)).collect();
        let mut value = 1u32;
        let mut size = 4u32;
        // HKEY_CURRENT_USER, RRF_RT_REG_DWORD. A missing value leaves the Windows default.
        let status = RegGetValueW(
            0x80000001u32 as i32 as isize,
            path.as_ptr(),
            name.as_ptr(),
            0x10,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        );
        // On Windows 8 and newer DWM composition is always on. The legacy query
        // can report FALSE to apps without a matching compatibility manifest.
        // Reolink Desktop targets modern Windows; do not use this as a veto.
        let mut composition = 0;
        let composition_hr = DwmIsCompositionEnabled(&mut composition);
        let mut color = 0u32;
        let mut opaque = 0;
        // DWM AccentColor is stored as ABGR; ColorizationColor may be a tinted glass variant.
        let accent_path: Vec<u16> = r"Software\Microsoft\Windows\DWM"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let accent_name: Vec<u16> = "AccentColor".encode_utf16().chain(Some(0)).collect();
        let mut accent_value = 0u32;
        let mut accent_size = 4u32;
        let accent_status = RegGetValueW(
            0x80000001u32 as i32 as isize,
            accent_path.as_ptr(),
            accent_name.as_ptr(),
            0x10,
            std::ptr::null_mut(),
            (&mut accent_value as *mut u32).cast(),
            &mut accent_size,
        );
        let accent = if accent_status == 0 {
            Some([
                accent_value as u8,
                (accent_value >> 8) as u8,
                (accent_value >> 16) as u8,
            ])
        } else if DwmGetColorizationColor(&mut color, &mut opaque) >= 0 {
            Some([(color >> 16) as u8, (color >> 8) as u8, color as u8])
        } else {
            None
        };
        System {
            transparency: status != 0 || value != 0,
            high_contrast,
            accent,
            composition_reported: composition != 0,
            composition_hr,
        }
    }
}
fn attr(hwnd: isize, id: u32, value: i32) -> i32 {
    unsafe { DwmSetWindowAttribute(hwnd, id, (&value as *const i32).cast(), 4) }
}
// Each native popup has an independent layer, but a common tint policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PopupMaterial {
    pub acrylic: bool,
    pub rounded: bool,
}
thread_local! {static COMPOSED:std::cell::RefCell<std::collections::HashMap<isize,PopupMaterial>>=Default::default();}
pub(crate) fn composed_material(hwnd: isize) -> Option<PopupMaterial> {
    COMPOSED.with(|m| m.borrow().get(&hwnd).copied())
}
pub(crate) fn enable_composed_backdrop(hwnd: isize) -> anyhow::Result<()> {
    let _ = submenu_accent(hwnd, false, true);
    let no_backdrop = attr(hwnd, 38, 1);
    let host = attr(hwnd, 17, 1);
    if no_backdrop < 0 || host < 0 {
        let _ = attr(hwnd, 17, 0);
        anyhow::bail!(
            "Host backdrop unavailable: none={} host={}",
            hr(Some(no_backdrop)),
            hr(Some(host))
        );
    }
    COMPOSED.with(|m| {
        m.borrow_mut().insert(
            hwnd,
            PopupMaterial {
                acrylic: true,
                rounded: true,
            },
        )
    });
    let _ = margins(hwnd, 0);
    ensure_popup_borderless(hwnd);
    Ok(())
}
pub(crate) fn disable_composed_backdrop(hwnd: isize) {
    if COMPOSED.with(|m| m.borrow_mut().remove(&hwnd)).is_some() {
        let _ = attr(hwnd, 17, 0);
    }
}
pub(crate) fn cloak_popup(hwnd: isize, cloak: bool) -> bool {
    attr(hwnd, 13, i32::from(cloak)) >= 0
}
pub(crate) fn flush_popup_composition() {
    unsafe {
        let _ = DwmFlush();
    }
}
pub(crate) fn animations_enabled() -> bool {
    let mut enabled = 1i32;
    let ok = unsafe { SystemParametersInfoW(0x1042, 0, (&mut enabled as *mut i32).cast(), 0) };
    ok == 0 || enabled != 0
}
fn margins(hwnd: isize, all: i32) -> i32 {
    let m = Margins {
        left: all,
        right: all,
        top: all,
        bottom: all,
    };
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &m) }
}

// WCA_FORCE_ACTIVEWINDOW_APPEARANCE is a compatibility hint, not a public
// DWM guarantee. Resolve the optional system export at runtime; no DLL is
// distributed and no actual keyboard focus is stolen from sibling menus.
#[repr(C)]
struct CompositionAttribute {
    attribute: u32,
    data: *const std::ffi::c_void,
    size: usize,
}
type SetCompositionAttribute = unsafe extern "system" fn(isize, *const CompositionAttribute) -> i32;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> *const std::ffi::c_void;
}
fn composition_proc() -> Option<SetCompositionAttribute> {
    static PROC: std::sync::OnceLock<Option<SetCompositionAttribute>> = std::sync::OnceLock::new();
    let proc = PROC.get_or_init(|| unsafe {
        let name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
        let module = GetModuleHandleW(name.as_ptr());
        if module == 0 {
            return None;
        }
        let ptr = GetProcAddress(module, b"SetWindowCompositionAttribute\0".as_ptr());
        if ptr.is_null() {
            None
        } else {
            Some(std::mem::transmute::<
                *const std::ffi::c_void,
                SetCompositionAttribute,
            >(ptr))
        }
    });
    *proc
}
fn force_active_appearance(hwnd: isize, enabled: bool) -> Option<bool> {
    let proc = composition_proc()?;
    let value = i32::from(enabled);
    let data = CompositionAttribute {
        attribute: 15,
        data: (&value as *const i32).cast(),
        size: std::mem::size_of::<i32>(),
    };
    Some(unsafe { proc(hwnd, &data) != 0 })
}
// Accent Acrylic is the common native popup fallback. Normal windows
// retain the existing system backdrop route.
#[repr(C)]
struct AccentPolicy {
    state: i32,
    flags: u32,
    color: u32,
    animation: i32,
}
fn submenu_accent(hwnd: isize, enabled: bool, dark: bool) -> Option<bool> {
    let proc = composition_proc()?;
    let policy = AccentPolicy {
        state: if enabled { 4 } else { 0 },
        flags: 0,
        color: if dark { 0x30242424 } else { 0x30F3F3F3 },
        animation: 0,
    };
    let data = CompositionAttribute {
        attribute: 19,
        data: (&policy as *const AccentPolicy).cast(),
        size: std::mem::size_of::<AccentPolicy>(),
    };
    Some(unsafe { proc(hwnd, &data) != 0 })
}
#[repr(C)]
struct ThemeOptions {
    flags: u32,
    mask: u32,
}
#[link(name = "uxtheme", kind = "raw-dylib")]
unsafe extern "system" {
    fn SetWindowThemeAttribute(
        hwnd: isize,
        kind: u32,
        options: *const std::ffi::c_void,
        size: u32,
    ) -> i32;
}
fn hide_popup_theme_caption(hwnd: isize) -> i32 {
    // WTA_NONCLIENT: WTNCA_NODRAWCAPTION | NODRAWICON | NOSYSMENU.
    let options = ThemeOptions { flags: 7, mask: 7 };
    unsafe {
        SetWindowThemeAttribute(
            hwnd,
            1,
            (&options as *const ThemeOptions).cast(),
            std::mem::size_of::<ThemeOptions>() as u32,
        )
    }
}
const DWM_COLOR_NONE: i32 = 0xFFFFFFFEu32 as i32;
fn acrylic_caption(hwnd: isize, dark: bool) -> i32 {
    // Firefox bug 2079087: removing NC geometry alone leaves the Windows
    // accent-coloured caption behind a transparent client area. COLOR_NONE
    // works on affected builds, although documented only for border colour.
    let result = attr(hwnd, 35, DWM_COLOR_NONE);
    if result < 0 {
        // On builds rejecting COLOR_NONE for captions, at least use a neutral
        // theme-matching titlebar rather than the system blue accent.
        let fallback = attr(hwnd, 35, if dark { 0x00242424 } else { 0x00F3F3F3 });
        crate::desktop::trace(&format!(
            "Acrylic caption COLOR_NONE rejected: {} neutral_caption={}",
            hr(Some(result)),
            hr(Some(fallback))
        ));
    }
    result
}

// A frameless WS_POPUP can get only the solid DWM fallback, even when
// DWMSBT_TRANSIENTWINDOW is accepted. Keep a real hidden caption frame and
// remove its *geometry* via WM_NCCALCSIZE. No system menu or caption buttons.
const WS_CAPTION: u32 = 0x00C00000;
const POPUP_FORBIDDEN: u32 = 0xC00F0000; // WS_POPUP | WS_CHILD | WS_SYSMENU | WS_THICKFRAME | MIN/MAX boxes
fn borderless_style(style: u32) -> u32 {
    (style & !POPUP_FORBIDDEN) | WS_CAPTION
}
// Unlike menus, the camera widget retains WS_THICKFRAME for Windows sizing
// constraints. The normal edge drag is non-modal (see live_resize).
// Only the visible non-client geometry is removed.
const WS_THICKFRAME: u32 = 0x00040000;
fn widget_style(style: u32) -> u32 {
    borderless_style(style) | WS_THICKFRAME
}
// A permanent non-client subclass prevents winit or Windows from restoring
// a caption when the window is resized, focused or re-shown.
#[repr(C)]
struct StyleStruct {
    old: u32,
    new: u32,
}
#[link(name = "comctl32", kind = "raw-dylib")]
unsafe extern "system" {
    fn SetWindowSubclass(
        hwnd: isize,
        callback: unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize,
        id: usize,
        data: usize,
    ) -> i32;
    fn RemoveWindowSubclass(
        hwnd: isize,
        callback: unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize,
        id: usize,
    ) -> i32;
    fn DefSubclassProc(hwnd: isize, msg: u32, w: usize, l: isize) -> isize;
}
// Keep the window off the taskbar, but allow an explicitly focused root
// menu to really activate. Non-activating reveal is a ShowWindow choice.
fn popup_ex_style(style: u32) -> u32 {
    (style | 0x80 | 0x200000) & !(0x40000 | 0x80000 | 0x08000000)
}
unsafe extern "system" fn popup_proc(
    hwnd: isize,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    _: usize,
) -> isize {
    match msg {
        0x007C if l != 0 => {
            let s = &mut *(l as *mut StyleStruct);
            if w as isize == -16 {
                s.new = borderless_style(s.new);
            } else if w as isize == -20 {
                s.new = popup_ex_style(s.new);
            }
            DefSubclassProc(hwnd, msg, w, l)
        }
        0x0083 | 0x0085 => 0, // WM_NCCALCSIZE and WM_NCPAINT: all client, no frame
        // Preserve the actual activation transition for winit/DWM; suppress
        // caption repaint only. Visual activation is a separate DWM hint.
        0x0086 => DefSubclassProc(hwnd, msg, w, -1),
        0x0084 => 1, // HTCLIENT: no caption or resize hit targets
        0x0112
            if matches!(
                w & 0xFFF0,
                0xF000 | 0xF010 | 0xF020 | 0xF030 | 0xF060 | 0xF100
            ) =>
        {
            0
        } // no frame system commands
        0x0082 => {
            RemoveWindowSubclass(hwnd, popup_proc, id);
            DefSubclassProc(hwnd, msg, w, l)
        }
        _ => DefSubclassProc(hwnd, msg, w, l),
    }
}
pub fn install_popup_chrome(hwnd: isize) -> anyhow::Result<()> {
    unsafe {
        if SetWindowSubclass(hwnd, popup_proc, 1, 0) == 0 {
            anyhow::bail!("SetWindowSubclass failed for popup");
        }
        let ex = GetWindowLongPtrW(hwnd, -20) as u32;
        SetWindowLongPtrW(hwnd, -20, popup_ex_style(ex) as i32 as isize);
        ensure_popup_borderless(hwnd);
        SetWindowPos(hwnd, 0, 0, 0, 0, 0, 0x0037);
        attr(hwnd, 34, DWM_COLOR_NONE);
        let theme = hide_popup_theme_caption(hwnd);
        let caption = attr(hwnd, 35, DWM_COLOR_NONE);
        crate::desktop::trace(&format!(
            "Popup theme hwnd=0x{hwnd:X} hide_caption={} caption={}",
            hr(Some(theme)),
            hr(Some(caption))
        ));
        Ok(())
    }
}
// Tooltips must never receive mouse focus or obstruct the hovered row.
unsafe extern "system" fn tooltip_proc(
    hwnd: isize,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    _: usize,
) -> isize {
    match msg {
        0x0084 => -1,
        0x0021 => 3,
        0x0082 => {
            RemoveWindowSubclass(hwnd, tooltip_proc, id);
            DefSubclassProc(hwnd, msg, w, l)
        }
        _ => DefSubclassProc(hwnd, msg, w, l),
    }
}
pub fn install_tooltip_chrome(hwnd: isize) -> anyhow::Result<()> {
    unsafe {
        if SetWindowSubclass(hwnd, tooltip_proc, 3, 0) == 0 {
            anyhow::bail!("SetWindowSubclass failed for tooltip");
        }
        Ok(())
    }
}
// Separate subclass: never block resize/move/close system commands here.
// It is detached while winit enters fullscreen, and restored on exit.
unsafe extern "system" fn widget_proc(
    hwnd: isize,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    _: usize,
) -> isize {
    match msg {
        0x007C if l != 0 && w as isize == -16 => {
            let s = &mut *(l as *mut StyleStruct);
            s.new = widget_style(s.new);
            DefSubclassProc(hwnd, msg, w, l)
        }
        0x0083 | 0x0085 => 0,
        0x0086 => DefSubclassProc(hwnd, msg, w, -1),
        0x0084 => 1, // egui provides its existing 6px resize handles
        0x0082 => {
            RemoveWindowSubclass(hwnd, widget_proc, id);
            DefSubclassProc(hwnd, msg, w, l)
        }
        _ => DefSubclassProc(hwnd, msg, w, l),
    }
}
pub fn install_widget_chrome(hwnd: isize) -> anyhow::Result<()> {
    unsafe {
        if SetWindowSubclass(hwnd, widget_proc, 2, 0) == 0 {
            anyhow::bail!("SetWindowSubclass failed for camera widget");
        }
        let target = widget_style(popup_style(hwnd));
        SetWindowLongPtrW(hwnd, -16, target as i32 as isize);
        let theme = hide_popup_theme_caption(hwnd);
        attr(hwnd, 34, DWM_COLOR_NONE);
        let caption = attr(hwnd, 35, DWM_COLOR_NONE);
        SetWindowPos(hwnd, 0, 0, 0, 0, 0, 0x0037);
        crate::desktop::trace(&format!(
            "Widget chrome hwnd=0x{hwnd:X} style=0x{:08X} hide_caption={} caption={}",
            popup_style(hwnd),
            hr(Some(theme)),
            hr(Some(caption))
        ));
        Ok(())
    }
}
pub fn remove_widget_chrome(hwnd: isize) {
    unsafe {
        RemoveWindowSubclass(hwnd, widget_proc, 2);
    }
}
pub fn popup_style(hwnd: isize) -> u32 {
    if hwnd == 0 {
        0
    } else {
        unsafe { GetWindowLongPtrW(hwnd, -16) as u32 }
    }
}
// Called on the GUI thread before measuring and again after native reveal.
// winit can reapply its style when visibility or focus changes. The common
// unchanged path only reads GWL_STYLE/GWL_EXSTYLE; it never redraws or resets the backdrop.
pub fn ensure_popup_borderless(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    let before = popup_style(hwnd);
    let target = borderless_style(before);
    let ex_before = unsafe { GetWindowLongPtrW(hwnd, -20) as u32 };
    let ex_target = popup_ex_style(ex_before);
    if before == target && ex_before == ex_target {
        return false;
    }
    unsafe {
        if before != target {
            SetWindowLongPtrW(hwnd, -16, target as i32 as isize);
        }
        if ex_before != ex_target {
            SetWindowLongPtrW(hwnd, -20, ex_target as i32 as isize);
        }
    }
    let actual = popup_style(hwnd);
    let ex_actual = unsafe { GetWindowLongPtrW(hwnd, -20) as u32 };
    // SWP_FRAMECHANGED | NOMOVE | NOSIZE | NOZORDER | NOACTIVATE.
    let frame_ok = unsafe { SetWindowPos(hwnd, 0, 0, 0, 0, 0, 0x0037) } != 0;
    crate::desktop::trace(&format!(
        "Popup chrome hwnd=0x{hwnd:X} before=0x{before:08X} after=0x{actual:08X} ex_before=0x{ex_before:08X} ex_after=0x{ex_actual:08X} hidden_caption={} frame_changed={frame_ok}",
        actual & WS_CAPTION == WS_CAPTION && actual & POPUP_FORBIDDEN == 0
    ));
    actual != before || ex_actual != ex_before
}

// Disable the legacy empty-region blur that winit may enable when a window is
// transparent. The native DirectComposition swapchain supplies the alpha instead.
fn disable_legacy_blur(hwnd: isize) -> i32 {
    unsafe {
        let bb = BlurBehind {
            flags: 1,
            enabled: 0,
            region: 0,
            transition: 0,
        };
        DwmEnableBlurBehindWindow(hwnd, &bb)
    }
}
fn apply(key: Key) -> Active {
    let mut active = Active {
        material: key.material,
        reason: "ok",
        system: key.system,
        ..Active::default()
    };
    if key.hwnd == 0 {
        return Active {
            fallback: true,
            ..Active::default()
        };
    }
    let h = key.hwnd;
    if key.popup && composed_material(h).is_some() {
        COMPOSED.with(|m| {
            m.borrow_mut().insert(
                h,
                PopupMaterial {
                    acrylic: key.material == Material::Acrylic,
                    rounded: key.rounded,
                },
            )
        });
        // Never install a second, independent DWM blur behind the animated layer.
        active.backend = if key.material == Material::Acrylic {
            "winrt-host-backdrop"
        } else {
            "winrt-solid"
        };
        active.report = NativeReport {
            style: popup_style(h),
            ex_style: unsafe { GetWindowLongPtrW(h, -20) },
            visible: key.visible,
            foreground: unsafe { GetForegroundWindow() } == h,
            ..Default::default()
        };
        return active;
    }
    let mut report = NativeReport::default();
    // Native DWM system backdrop path.
    // All native menus use the same Accent Acrylic fallback.
    // DirectComposition uses its own alpha swapchain, not WS_EX_LAYERED.
    let style = unsafe { GetWindowLongPtrW(h, -20) };
    if style & 0x80000 != 0 {
        unsafe {
            SetWindowLongPtrW(h, -20, style & !0x80000);
            SetWindowPos(h, 0, 0, 0, 0, 0, 0x0037);
        }
    }
    // Never reset an Acrylic window to NONE on focus/visibility changes:
    // doing so tears down its compositor material and can cause grey flashes.
    attr(h, 20, i32::from(key.dark));
    if key.popup || key.widget && key.material == Material::Acrylic {
        attr(h, 34, DWM_COLOR_NONE);
        report.nc_policy = Some(attr(h, 2, 2));
    } // DWMNCRP_ENABLED
    attr(h, 33, if key.rounded { 2 } else { 1 });
    report.legacy_blur_disabled = Some(disable_legacy_blur(h));
    if key.material == Material::Acrylic && key.popup {
        // The system transient backdrop can turn solid on a non-focused child.
        // Do not mix it with the accent effect: choose exactly one per HWND.
        report.backdrop = Some(attr(h, 38, 1));
        report.frame = Some(margins(h, -1));
        report.caption = Some(acrylic_caption(h, key.dark));
        report.force_active = force_active_appearance(h, true);
        report.submenu_accent = submenu_accent(h, true, key.dark);
        if report.submenu_accent == Some(true) {
            active.backend = "popup-accent-acrylic";
        } else {
            let _ = submenu_accent(h, false, key.dark);
            report.backdrop = Some(attr(h, 38, 3));
            if report.backdrop.is_some_and(|v| v >= 0) {
                active.backend = "dwm-desktop-acrylic";
                active.reason = "popup accent unavailable";
            } else {
                margins(h, 0);
                active.material = Material::Solid;
                active.fallback = true;
                active.backend = "solid";
                active.reason = "popup acrylic unavailable";
            }
        }
    } else if key.material == Material::Acrylic {
        report.frame = Some(margins(h, -1));
        report.backdrop = Some(attr(h, 38, 3)); // DWMSBT_TRANSIENTWINDOW / Desktop Acrylic
        if key.popup || key.widget {
            report.force_active = force_active_appearance(h, true);
        }
        let mut read = 0;
        let result = unsafe { DwmGetWindowAttribute(h, 38, (&mut read as *mut i32).cast(), 4) };
        report.readback = Some(result);
        if result >= 0 {
            report.read_type = Some(read);
        }
        let ok = report.frame.is_some_and(|v| v >= 0)
            && report.backdrop.is_some_and(|v| v >= 0)
            && report.read_type.is_none_or(|v| v == 3);
        if ok {
            active.backend = "dwm-desktop-acrylic";
            // Suppress accent caption in settings/TTS as well as popups.
            report.caption = Some(acrylic_caption(h, key.dark));
        } else {
            attr(h, 38, 1);
            margins(h, 0);
            active.material = Material::Solid;
            active.fallback = true;
            active.backend = "solid";
            active.reason = "Desktop Acrylic unavailable";
            if key.popup || key.widget {
                report.force_active = force_active_appearance(h, false);
            }
            report.caption = Some(attr(
                h,
                35,
                if key.popup || key.widget {
                    DWM_COLOR_NONE
                } else {
                    -1
                },
            ));
        }
    } else {
        if key.popup {
            report.submenu_accent = submenu_accent(h, false, key.dark);
        }
        if key.popup || key.widget {
            report.force_active = force_active_appearance(h, false);
            report.caption = Some(attr(h, 35, DWM_COLOR_NONE));
        } else if key.material == Material::Solid {
            report.caption = Some(attr(h, 35, -1));
        }
        report.backdrop = Some(attr(h, 38, 1));
        report.frame = Some(margins(h, 0));
        active.backend = "solid";
    }
    report.ex_style = unsafe { GetWindowLongPtrW(h, -20) };
    report.style = popup_style(h);
    report.visible = key.visible;
    report.foreground = unsafe { GetForegroundWindow() } == h;
    active.report = report;
    active
}
pub fn surface(base: Color32, material: Material, sidebar: bool) -> Color32 {
    let alpha = match material {
        Material::Solid => 255,
        Material::Acrylic => {
            if sidebar {
                116
            } else {
                64
            }
        }
    };
    Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha)
}
pub const COMPOSED_MENU_ALPHA: u8 = 176; // AirPlay 0.3.37: 69% tint, 31% backdrop.
pub const LEGACY_MENU_ALPHA: u8 = 32;
pub fn menu_surface(base: Color32, active: Active) -> Color32 {
    let alpha = match active.material {
        Material::Solid => 255,
        Material::Acrylic if active.backend == "winrt-host-backdrop" => COMPOSED_MENU_ALPHA,
        Material::Acrylic => LEGACY_MENU_ALPHA,
    };
    Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha)
}
// An egui menu on top of a video texture cannot have its own DWM backdrop.
// Keep its tint almost opaque so text remains readable over bright/dark video.
pub fn inline_menu(base: Color32, material: Material) -> Color32 {
    Color32::from_rgba_unmultiplied(
        base.r(),
        base.g(),
        base.b(),
        if material == Material::Solid {
            255
        } else {
            242
        },
    )
}
// Only the settings process stores this flag. Cards expose the system backdrop
// instead of covering nearly all of the central panel with opaque fills.
pub fn set_card_material(ctx: &egui::Context, material: Material) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("settings-glass-cards"), material));
}
pub fn card_fill(ui: &egui::Ui) -> Color32 {
    let base = ui.visuals().widgets.inactive.bg_fill;
    let material = ui
        .ctx()
        .data(|d| d.get_temp::<Material>(egui::Id::new("settings-glass-cards")))
        .unwrap_or(Material::Solid);
    if material == Material::Acrylic {
        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 100)
    } else {
        base
    }
}
pub fn window_base(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(24, 24, 24)
    } else {
        Color32::WHITE
    }
}
pub fn style(ctx: &egui::Context, _accent: Option<[u8; 3]>, menu: Material) {
    let base = window_base(ctx.style().visuals.dark_mode);
    ctx.style_mut(|s| s.visuals.window_fill = inline_menu(base, menu));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn popup_chrome_preserves_non_frame_bits() {
        let preserve = 0x14000000u32; // WS_VISIBLE | WS_CLIPSIBLINGS
        let target = preserve | WS_CAPTION;
        assert_eq!(borderless_style(preserve | POPUP_FORBIDDEN), target);
        assert_eq!(borderless_style(target), target);
        assert_eq!(borderless_style(0x10CF0000), 0x10C00000);
        assert_eq!(target & POPUP_FORBIDDEN, 0);
    }
    #[test]
    fn widget_preserves_resize_and_hides_caption_buttons() {
        let style = widget_style(0x10CF0000);
        assert_eq!(style & WS_THICKFRAME, WS_THICKFRAME);
        assert_eq!(style & WS_CAPTION, WS_CAPTION);
        assert_eq!(style & (POPUP_FORBIDDEN & !WS_THICKFRAME), 0);
        assert_eq!(widget_style(style), style);
    }
    #[test]
    fn popup_extended_style_allows_real_focus_without_taskbar_or_layered() {
        let style = popup_ex_style(0x08000000 | 0x40000 | 0x80000 | 8);
        assert_eq!(style, 0x200000 | 0x80 | 8);
        assert_eq!(popup_ex_style(style), style);
    }
    #[test]
    fn policy() {
        let s = Settings::default();
        let sys = System::default();
        assert_eq!(
            effective(Material::Acrylic, s, sys, false, false),
            Material::Acrylic
        );
        assert_eq!(
            effective(Material::Acrylic, s, sys, true, false),
            Material::Solid
        );
        assert_eq!(
            effective(Material::Acrylic, s, sys, false, true),
            Material::Solid
        );
        assert_eq!(
            effective(
                Material::Acrylic,
                s,
                System {
                    transparency: false,
                    ..sys
                },
                false,
                false
            ),
            Material::Solid
        );
        assert_eq!(
            effective(
                Material::Acrylic,
                s,
                System {
                    high_contrast: true,
                    ..sys
                },
                false,
                false
            ),
            Material::Solid
        );
    }
    #[test]
    fn legacy_composition_query_does_not_veto_modern_dwm() {
        let s = Settings::default();
        let sys = System {
            composition_reported: false,
            ..System::default()
        };
        assert_eq!(
            effective(Material::Acrylic, s, sys, false, false),
            Material::Acrylic
        );
    }
    #[test]
    fn system_material_exposes_backdrop() {
        assert_eq!(surface(Color32::WHITE, Material::Acrylic, false).a(), 64);
        assert_eq!(
            menu_surface(
                Color32::WHITE,
                Active {
                    material: Material::Acrylic,
                    backend: "winrt-host-backdrop",
                    ..Active::default()
                }
            )
            .a(),
            176
        );
        assert_eq!(menu_surface(Color32::WHITE, Active::default()).a(), 255);
    }
}
