// SPDX-License-Identifier: AGPL-3.0-only
//! Native D3D11 winit/egui host, based on the supplied Reolink Desktop 0.21.81.
//! Physical popup placement adapted from Reolink Desktop 0.21.84.
//! All HWND and DirectComposition operations run on the GUI thread.
use crate::{
    dx11::{Renderer, Surface},
    glass::{self, Material, WindowEffect},
    gui::App,
    gui::menus::{self, MenuWindow},
    popup_fade::{ANIMATION_FRAME, COMPOSITOR_TAIL, Fade},
    tray::{self, Action as TrayEvent, Tray},
};
use anyhow::{Context as _, Result};
use egui::{Context, ViewportBuilder, ViewportCommand, ViewportId};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Mutex,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    platform::windows::{WindowAttributesExtWindows, WindowExtWindows},
    window::{Window, WindowId},
};
scoped_tls::scoped_thread_local!(static ACTIVE_LOOP: ActiveEventLoop);
struct Wake(Instant);
fn hwnd(w: &Window) -> Result<isize> {
    match w.window_handle()?.as_raw() {
        RawWindowHandle::Win32(h) => Ok(h.hwnd.get()),
        _ => anyhow::bail!("Expected Win32 HWND"),
    }
}
#[link(name = "user32")]
unsafe extern "system" {
    fn EnableWindow(hwnd: isize, enable: i32) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
}
// The immediate viewport callback owns this HWND on the GUI thread.
fn popup_hwnd_id(id: ViewportId) -> egui::Id {
    egui::Id::new(("instax-popup-hwnd", id))
}

/// Place the real borderless client window in physical screen pixels, as in
/// Reolink 0.21.84. Avoid winit's decorated-window size conversion here.
pub(crate) fn place_popup(
    ctx: &Context,
    position: egui::Pos2,
    position_scale: f32,
    size: egui::Vec2,
) -> bool {
    use windows_sys::Win32::{
        Foundation::RECT,
        UI::WindowsAndMessaging::{
            GetClientRect, GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
        },
    };
    let Some(handle) = ctx.data(|d| d.get_temp::<isize>(popup_hwnd_id(ctx.viewport_id()))) else {
        return false;
    };
    let x = (position.x * position_scale).round() as i32;
    let y = (position.y * position_scale).round() as i32;
    let scale = ctx.pixels_per_point();
    let width = ((size.x * scale).round() as i32).max(1);
    let height = ((size.y * scale).round() as i32).max(1);
    // SAFETY: this is the current viewport's live HWND, owned by this GUI thread;
    // both RECT values are initialized writable buffers for the Win32 calls.
    unsafe {
        let hwnd = handle as _;
        let mut outer = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let mut client = outer;
        if GetWindowRect(hwnd, &mut outer) == 0 {
            return false;
        }
        if (outer.left != x
            || outer.top != y
            || outer.right - outer.left != width
            || outer.bottom - outer.top != height)
            && SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            ) == 0
        {
            return false;
        }
        GetClientRect(hwnd, &mut client) != 0
            && client.right - client.left == width
            && client.bottom - client.top == height
    }
}
/// Center a decorated window using physical desktop coordinates, including its title bar.
fn centered_outer_position(center: egui::Pos2, outer: egui::Vec2, work: egui::Rect) -> egui::Pos2 {
    let pos = center - outer * 0.5;
    egui::pos2(
        pos.x
            .clamp(work.left(), (work.right() - outer.x).max(work.left())),
        pos.y
            .clamp(work.top(), (work.bottom() - outer.y).max(work.top())),
    )
}
fn visible(w: &Window) -> bool {
    hwnd(w).is_ok_and(|h| unsafe { IsWindowVisible(h) != 0 })
}
fn input_enabled(w: &Window, enabled: bool) {
    if let Ok(h) = hwnd(w) {
        unsafe {
            EnableWindow(h, i32::from(enabled));
        }
    }
}
struct NativeWindow {
    surface: Surface,
    window: Window,
    state: egui_winit::State,
    info: egui::ViewportInfo,
    effect: WindowEffect,
    active: glass::Active,
    menu: bool,
    revealed: bool,
    cloaked: bool,
    closing: bool,
    reopening: bool,
    opacity: f32,
    fade: Option<Fade>,
    native_fade: bool,
    first: bool,
    desired_visible: bool,
    focus_after_show: bool,
    icon_theme: Option<(bool, bool)>,
}
impl NativeWindow {
    fn current_opacity(&self, now: Instant) -> f32 {
        self.fade.map_or(self.opacity, |fade| fade.sample(now).0)
    }
    fn begin_fade(&mut self, to: f32) {
        let now = Instant::now();
        let from = self.current_opacity(now);
        if (from - to).abs() < 0.001 || !self.surface.composed() || !glass::animations_enabled() {
            self.fade = None;
            self.native_fade = false;
            self.opacity = to;
            let _ = self.surface.set_opacity(to);
            return;
        }
        let mut fade = Fade::new(from, to, now);
        self.native_fade = self.surface.animate_opacity(from, to, fade.duration);
        fade.started = Instant::now();
        self.opacity = from;
        self.fade = Some(fade);
        crate::desktop::trace(&format!(
            "Popup fade {from:.3} -> {to:.3}, {}ms compositor={}",
            fade.duration.as_millis(),
            self.native_fade
        ));
    }
    fn advance_fade(&mut self, now: Instant) {
        let Some(fade) = self.fade else {
            return;
        };
        let (alpha, done) = fade.sample(now);
        self.opacity = alpha;
        if self.native_fade && now < fade.started + fade.duration + COMPOSITOR_TAIL {
            return;
        }
        if !self.native_fade && !done && self.surface.set_opacity(alpha) {
            return;
        }
        self.opacity = fade.to;
        self.fade = None;
        self.native_fade = false;
        let _ = self.surface.set_opacity(fade.to);
    }
    fn fade_deadline(&self) -> Option<Instant> {
        self.fade.map(|f| {
            if self.native_fade {
                f.started + f.duration + COMPOSITOR_TAIL
            } else {
                Instant::now() + ANIMATION_FRAME
            }
        })
    }
    fn reveal(&mut self) {
        if self.reopening {
            self.reopening = false;
            input_enabled(&self.window, true);
            self.begin_fade(1.);
        }
        if !self.revealed {
            self.window.set_visible(true);
            if self.cloaked {
                glass::flush_popup_composition();
                if let Ok(h) = hwnd(&self.window) {
                    if !glass::cloak_popup(h, false) {
                        self.window.set_visible(false);
                        return;
                    }
                }
                self.cloaked = false;
            }
            self.revealed = true;
            self.begin_fade(1.);
        }
        if self.focus_after_show {
            self.window.focus_window();
            self.focus_after_show = false;
        }
    }
}
struct Windows {
    windows: HashMap<ViewportId, NativeWindow>,
    renderer: Renderer,
    seen: HashSet<ViewportId>,
    fatal: Option<anyhow::Error>,
    close_root: bool,
    cancel_close: bool,
    epoch: Instant,
}
impl Windows {
    fn new() -> Result<Self> {
        Ok(Self {
            windows: HashMap::new(),
            renderer: Renderer::new()?,
            seen: HashSet::new(),
            fatal: None,
            close_root: false,
            cancel_close: false,
            epoch: Instant::now(),
        })
    }
    fn ensure(
        &mut self,
        ctx: &Context,
        ev: &ActiveEventLoop,
        id: ViewportId,
        parent: Option<ViewportId>,
        builder: ViewportBuilder,
    ) -> Result<()> {
        self.seen.insert(id);
        if let Some(w) = self.windows.get_mut(&id) {
            if w.closing {
                w.closing = false;
                w.reopening = true;
                w.desired_visible = false;
                // Discard all clicks directed at the retiring frame.
                let _ = w.state.take_egui_input(&w.window);
                // Keep the retiring geometry until the new content has been measured.
            }
            return Ok(());
        }
        let menu = id != ViewportId::ROOT && builder.decorations == Some(false);
        // Unlike winit's transparent GL windows, this HWND is backed only by DXGI/DComp.
        // Settings is always centered on the actual root HWND when created. Do not
        // feed child logical screen coordinates back into the parent viewport.
        let settings_center = if id == ViewportId::from_hash_of("instax-settings-native") {
            self.windows.get(&ViewportId::ROOT).and_then(|root| {
                let p = root.window.outer_position().ok()?;
                let size = root.window.outer_size();
                Some(egui::pos2(
                    p.x as f32 + size.width as f32 * 0.5,
                    p.y as f32 + size.height as f32 * 0.5,
                ))
            })
        } else {
            None
        };
        let mut attrs = egui_winit::create_winit_window_attributes(
            ctx,
            builder
                .clone()
                .with_visible(false)
                .with_active(false)
                .with_transparent(false)
                .with_decorations(true),
        )
        .with_no_redirection_bitmap(true);
        if id != ViewportId::ROOT && !menu {
            let owner = parent
                .and_then(|id| self.windows.get(&id))
                .filter(|w| !w.menu)
                .or_else(|| self.windows.get(&ViewportId::ROOT))
                .context("Missing native dialog owner")?;
            attrs = attrs.with_owner_window(hwnd(&owner.window)?);
        }
        if let Some(center) = settings_center {
            // Place on the parent monitor before measuring the decorated DPI-scaled size.
            attrs = attrs.with_position(winit::dpi::PhysicalPosition::new(
                center.x.round() as i32,
                center.y.round() as i32,
            ));
        }
        let window = ev.create_window(attrs)?;
        if let Some(center) = settings_center {
            let outer = window.outer_size();
            let work = menus::work_area(center, 1.0); // physical desktop pixels, not egui points
            let pos = centered_outer_position(
                center,
                egui::vec2(outer.width as f32, outer.height as f32),
                work,
            );
            window.set_outer_position(winit::dpi::PhysicalPosition::new(
                pos.x.round() as i32,
                pos.y.round() as i32,
            ));
        }
        if id == ViewportId::ROOT {
            if let Some(monitor) = window.current_monitor() {
                let p = monitor.position();
                let area = monitor.size();
                let scale = window.scale_factor() as f32;
                let center = egui::pos2(
                    (p.x as f32 + area.width as f32 / 2.) / scale,
                    (p.y as f32 + area.height as f32 / 2.) / scale,
                );
                let work = menus::work_area(center, scale);
                let inner = window.inner_size();
                let outer = window.outer_size();
                let chrome = egui::vec2(
                    outer.width.saturating_sub(inner.width) as f32 / scale,
                    outer.height.saturating_sub(inner.height) as f32 / scale,
                );
                let requested = builder.inner_size.unwrap_or(egui::vec2(1180., 920.));
                let size = egui::vec2(
                    requested.x.min((work.width() - chrome.x - 16.).max(320.)),
                    requested.y.min((work.height() - chrome.y - 16.).max(240.)),
                );
                window.set_min_inner_size(Some(LogicalSize::new(
                    820_f64.min(f64::from(size.x)),
                    640_f64.min(f64::from(size.y)),
                )));
                let _ = window
                    .request_inner_size(LogicalSize::new(f64::from(size.x), f64::from(size.y)));
                let pos = work.center() - (size + chrome) * 0.5;
                window.set_outer_position(winit::dpi::PhysicalPosition::new(
                    (pos.x * scale).round() as i32,
                    (pos.y * scale).round() as i32,
                ));
            }
        }
        let h = hwnd(&window)?;
        if menu {
            glass::install_popup_chrome(h)?;
        }
        let size = window.inner_size();
        let surface = self.renderer.surface(h, [size.width, size.height], menu)?;
        let cloaked = menu && surface.composed() && glass::cloak_popup(h, true);
        let opacity = if surface.composed() { 0. } else { 1. };
        let state = egui_winit::State::new(
            ctx.clone(),
            id,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(8192),
        );
        let mut info = egui::ViewportInfo {
            parent,
            ..Default::default()
        };
        egui_winit::update_viewport_info(&mut info, ctx, &window, true);
        let mut w = NativeWindow {
            surface,
            window,
            state,
            info,
            effect: WindowEffect::default(),
            active: glass::Active::default(),
            menu,
            revealed: false,
            cloaked,
            closing: false,
            reopening: false,
            opacity,
            fade: None,
            native_fade: false,
            first: true,
            desired_visible: !menu && builder.visible.unwrap_or(true),
            focus_after_show: false,
            icon_theme: None,
        };
        Self::update_effect(ctx, &mut w)?;
        self.windows.insert(id, w);
        Ok(())
    }
    fn update_effect(ctx: &Context, w: &mut NativeWindow) -> Result<()> {
        let h = hwnd(&w.window)?;
        if w.menu && glass::ensure_popup_borderless(h) {
            w.effect.invalidate();
        }
        let dark = crate::style::effective_dark(match w.window.theme() {
            Some(winit::window::Theme::Light) => false,
            Some(winit::window::Theme::Dark) => true,
            None => ctx.style().visuals.dark_mode,
        });
        w.active = if w.menu {
            w.effect.update_popup(
                h,
                Material::Acrylic,
                glass::Settings::default(),
                dark,
                false,
                false,
            )
        } else {
            w.effect.update(
                h,
                Material::Acrylic,
                glass::Settings::default(),
                dark,
                false,
                false,
            )
        };
        if w.menu {
            w.surface
                .sync_popup(h, w.window.scale_factor() as f32 * ctx.zoom_factor());
        }
        Ok(())
    }
    fn input(&mut self, ctx: &Context, id: ViewportId) -> egui::RawInput {
        for w in self.windows.values_mut() {
            egui_winit::update_viewport_info(&mut w.info, ctx, &w.window, false);
        }
        let infos = self
            .windows
            .iter()
            .map(|(id, w)| (*id, w.info.clone()))
            .collect();
        let w = self.windows.get_mut(&id).expect("viewport exists");
        if let Err(e) = Self::update_effect(ctx, w) {
            crate::desktop::trace(&format!("Glass update: {e:#}"));
        }
        let mut input = w.state.take_egui_input(&w.window);
        input.max_texture_side = Some(8192);
        input.viewports = infos;
        input.time = Some(self.epoch.elapsed().as_secs_f64());
        w.info.events.clear();
        input
    }
    fn finish(&mut self, ctx: &Context, id: ViewportId, output: egui::FullOutput) -> Result<()> {
        let egui::FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            viewport_output,
            ..
        } = output;

        // Respect explicit viewport commands. The popup's builder starts hidden;
        // its first real frame is rendered before it becomes visible.
        for (target, out) in viewport_output {
            let Some(w) = self.windows.get_mut(&target) else {
                continue;
            };
            for command in out.commands {
                match command {
                    ViewportCommand::Close => {
                        if target == ViewportId::ROOT {
                            self.close_root = true;
                        } else {
                            self.seen.remove(&target);
                        }
                    }
                    ViewportCommand::CancelClose => {
                        if target == ViewportId::ROOT {
                            self.cancel_close = true;
                        }
                    }
                    ViewportCommand::Visible(value) => {
                        if !w.menu || value {
                            w.desired_visible = value;
                            if !value {
                                w.window.set_visible(false);
                            }
                        }
                    }
                    ViewportCommand::Focus => {
                        w.focus_after_show = true;
                    }
                    ViewportCommand::Minimized(value) => w.window.set_minimized(value),
                    ViewportCommand::Fullscreen(value) => {
                        if target == ViewportId::ROOT {
                            w.window.set_fullscreen(if value {
                                Some(winit::window::Fullscreen::Borderless(None))
                            } else {
                                None
                            });
                        }
                    }
                    ViewportCommand::InnerSize(size) => {
                        let _ = w
                            .window
                            .request_inner_size(LogicalSize::new(size.x as f64, size.y as f64));
                    }
                    ViewportCommand::OuterPosition(pos) => w
                        .window
                        .set_outer_position(LogicalPosition::new(pos.x as f64, pos.y as f64)),
                    _ => {}
                }
            }
        }
        let root_available = self.windows.get(&ViewportId::ROOT).is_some_and(|root| {
            root.desired_visible
                && hwnd(&root.window).is_ok_and(|h| unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(h as _) == 0
                })
        });
        // Do not steal focus from a newly opened (or already active) dialog
        // when finishing the root frame after an immediate viewport callback.
        let foreground =
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize;
        let dialog_focused = id == ViewportId::ROOT
            && self.windows.iter().any(|(key, w)| {
                *key != ViewportId::ROOT
                    && !w.menu
                    && w.desired_visible
                    && hwnd(&w.window).is_ok_and(|h| h == foreground)
            });
        if let Some(w) = self.windows.get_mut(&id) {
            w.state.handle_platform_output(&w.window, platform_output);
            Self::update_effect(ctx, w)?;
            if !w.menu {
                let dark = crate::style::effective_dark(
                    w.window
                        .theme()
                        .map(|t| t == winit::window::Theme::Dark)
                        .unwrap_or(ctx.style().visuals.dark_mode),
                );
                let taskbar_dark = crate::tray::taskbar_dark();
                let key = (dark, taskbar_dark);
                if w.icon_theme != Some(key) {
                    let data = crate::style::app_icon(dark);
                    if let Ok(icon) =
                        winit::window::Icon::from_rgba(data.rgba, data.width, data.height)
                    {
                        w.window.set_window_icon(Some(icon));
                    }
                    if id == ViewportId::ROOT {
                        let data = crate::style::app_icon(taskbar_dark);
                        if let Ok(icon) =
                            winit::window::Icon::from_rgba(data.rgba, data.width, data.height)
                        {
                            w.window.set_taskbar_icon(Some(icon));
                        }
                    }
                    w.icon_theme = Some(key);
                }
            }
            let size = w.window.inner_size();
            let may_show = id == ViewportId::ROOT || w.menu || root_available;
            let draw = may_show
                && (w.menu || w.desired_visible || visible(&w.window))
                && size.width > 0
                && size.height > 0;
            self.renderer.render(
                &mut w.surface,
                [size.width, size.height],
                ctx,
                shapes,
                pixels_per_point,
                textures_delta,
                draw,
                None,
            )?;
            if w.menu {
                if w.desired_visible && draw {
                    w.reveal();
                }
            } else if w.desired_visible && may_show {
                if !visible(&w.window) {
                    w.window.set_visible(true);
                }
                if w.focus_after_show || w.first {
                    if !dialog_focused {
                        w.window.focus_window();
                    }
                    w.focus_after_show = false;
                }
                w.first = false;
            } else if !may_show {
                // Keep the dialog state in memory while its owner is in tray.
                if visible(&w.window) {
                    w.window.set_visible(false);
                }
            }
            if w.menu || id == ViewportId::ROOT {
                w.first = false;
            }
        }
        Ok(())
    }
    fn retire_unused(&mut self) {
        let seen = std::mem::take(&mut self.seen);
        let now = Instant::now();
        self.windows.retain(|id, w| {
            if seen.contains(id) {
                w.advance_fade(now);
                return true;
            }
            if !w.menu || !w.revealed {
                return false;
            }
            if !w.closing {
                input_enabled(&w.window, false);
                w.closing = true;
                w.begin_fade(0.);
            }
            w.advance_fade(now);
            if w.fade.is_some() {
                true
            } else {
                w.window.set_visible(false);
                false
            }
        });
    }
    fn popup_deadline(&self) -> Option<Instant> {
        self.windows
            .values()
            .filter_map(NativeWindow::fade_deadline)
            .min()
    }
}
struct Host {
    ctx: Context,
    shared: Option<Rc<RefCell<Windows>>>,
    gui: App,
    builder: ViewportBuilder,
    next: Option<Instant>,
    error: Option<anyhow::Error>,
    tray: Option<Tray>,
    tray_popup: Option<MenuWindow>,
}
impl Host {
    fn schedule(&mut self, t: Instant) {
        self.next = Some(self.next.map_or(t, |old| old.min(t)));
    }
    fn start(&mut self, ev: &ActiveEventLoop) -> Result<()> {
        let shared = Rc::new(RefCell::new(Windows::new()?));
        shared
            .borrow_mut()
            .ensure(&self.ctx, ev, ViewportId::ROOT, None, self.builder.clone())?;
        let root_hwnd = hwnd(&shared.borrow().windows[&ViewportId::ROOT].window)?;
        self.tray = Tray::new(root_hwnd);
        self.gui.tray_available = self.tray.as_ref().is_some_and(Tray::available);
        let weak = Rc::downgrade(&shared);
        Context::set_immediate_viewport_renderer(move |ctx, viewport| {
            let Some(shared) = weak.upgrade() else { return };
            let ids = viewport.ids;
            let builder = viewport.builder;
            let mut callback = viewport.viewport_ui_cb;
            let id = ids.this;
            let result = ACTIVE_LOOP.with(|ev| {
                shared
                    .borrow_mut()
                    .ensure(ctx, ev, id, Some(ids.parent), builder)
            });
            if let Err(e) = result {
                shared.borrow_mut().fatal = Some(e);
                let mut input = egui::RawInput {
                    viewport_id: id,
                    ..Default::default()
                };
                input.viewports.insert(id, Default::default());
                let _ = ctx.run(input, |ctx| callback(ctx));
                return;
            }
            let (input, active, handle) = {
                let mut w = shared.borrow_mut();
                let input = w.input(ctx, id);
                let native = &w.windows[&id];
                (input, native.active, hwnd(&native.window).unwrap_or(0))
            };
            ctx.data_mut(|d| {
                d.insert_temp(crate::gui::material_id(id), active);
                d.insert_temp(popup_hwnd_id(id), handle);
            });
            let output = ctx.run(input, |ctx| callback(ctx));
            let result = shared.borrow_mut().finish(ctx, id, output);
            if let Err(e) = result {
                shared.borrow_mut().fatal = Some(e);
            }
        });
        self.shared = Some(shared);
        self.schedule(Instant::now());
        Ok(())
    }
    fn restore(windows: &mut Windows) {
        let root = windows
            .windows
            .get_mut(&ViewportId::ROOT)
            .expect("root exists");
        root.desired_visible = true;
        root.window.set_minimized(false);
        root.focus_after_show = true;
    }
    fn hide(windows: &mut Windows) {
        let root = windows
            .windows
            .get_mut(&ViewportId::ROOT)
            .expect("root exists");
        root.desired_visible = false;
        root.window.set_visible(false);
        for (id, dialog) in &mut windows.windows {
            if *id != ViewportId::ROOT && !dialog.menu {
                dialog.window.set_visible(false);
            }
        }
    }
    fn paint(&mut self, ev: &ActiveEventLoop) -> Result<bool> {
        let Some(shared) = &self.shared else {
            return Ok(false);
        };
        let mut restarted = false;
        let mut control_quit = false;
        for event in tray::drain() {
            match event {
                TrayEvent::ExplorerRestarted => restarted = true,
                TrayEvent::Control(action) => {
                    use tray::Control;
                    self.tray_popup = None;
                    menus::dismiss(&self.ctx);
                    match action {
                        Control::Show => Self::restore(&mut shared.borrow_mut()),
                        Control::Hide if self.gui.tray_available => {
                            Self::hide(&mut shared.borrow_mut())
                        }
                        Control::Quit if self.gui.can_exit() => control_quit = true,
                        Control::Refresh => self.gui.refresh_from_tray(),
                        Control::Check => self.gui.check_from_tray(),
                        _ => {}
                    }
                }
                TrayEvent::Open => {
                    self.tray_popup = None;
                    menus::dismiss(&self.ctx);
                    Self::restore(&mut shared.borrow_mut());
                }
                TrayEvent::Popup(x, y) => {
                    menus::dismiss(&self.ctx);
                    if self
                        .tray_popup
                        .as_ref()
                        .is_some_and(MenuWindow::just_opened)
                    {
                        continue;
                    }
                    if self.tray_popup.is_some() {
                        self.tray_popup = None;
                    } else {
                        let scale = menus::monitor_scale(x, y)
                            .unwrap_or_else(|| self.ctx.pixels_per_point());
                        self.tray_popup = Some(MenuWindow::new(
                            egui::pos2(x as f32 / scale, y as f32 / scale),
                            scale,
                            350.0,
                            300.0,
                            true,
                        ));
                    }
                }
            }
        }
        if let Some(tray) = self.tray.as_mut() {
            tray.refresh(restarted);
        }
        self.gui.tray_available = self.tray.as_ref().is_some_and(Tray::available);
        // Never strand a hidden window when Explorer or icon registration fails.
        if !self.gui.tray_available && !shared.borrow().windows[&ViewportId::ROOT].desired_visible {
            Self::restore(&mut shared.borrow_mut());
        }
        let (input, active, root_visible) = {
            let mut w = shared.borrow_mut();
            w.seen.clear();
            w.seen.insert(ViewportId::ROOT);
            w.close_root = false;
            w.cancel_close = false;
            let input = w.input(&self.ctx, ViewportId::ROOT);
            (
                input,
                w.windows[&ViewportId::ROOT].active,
                w.windows[&ViewportId::ROOT].desired_visible,
            )
        };
        self.ctx
            .data_mut(|d| d.insert_temp(crate::gui::material_id(ViewportId::ROOT), active));
        let os_close = input
            .viewports
            .get(&ViewportId::ROOT)
            .is_some_and(|v| v.close_requested());
        let mut selected = None;
        let output = ACTIVE_LOOP.set(ev, || {
            self.ctx.run(input, |ctx| {
                self.gui.update(ctx);

                if let Some(popup) = self.tray_popup.as_mut() {
                    let items = [
                        ("Otevřít Instax Desktop", true),
                        (
                            if self.gui.keep_awake {
                                "Neuspávat tiskárnu: zapnuto"
                            } else {
                                "Neuspávat tiskárnu: vypnuto"
                            },
                            true,
                        ),
                        ("Obnovit stav tiskárny", self.gui.can_refresh()),
                        ("Skrýt do tray", root_visible && self.gui.tray_available),
                        ("Diagnostika", true),
                        ("Vypnout tiskárnu…", self.gui.can_power_off()),
                        ("Webové rozhraní / REST API", true),
                        ("Ukončit aplikaci", self.gui.can_exit()),
                    ];
                    let id = ViewportId::from_hash_of("instax-styled-tray");
                    let (choice, closed) = menus::native_menu(ctx, id, popup, &items);
                    selected = choice;
                    if closed {
                        self.tray_popup = None;
                    }
                }
            })
        });
        let mut w = shared.borrow_mut();
        let ipp_focus = self.gui.take_ipp_focus();
        w.finish(&self.ctx, ViewportId::ROOT, output)?;
        if let Some(e) = w.fatal.take() {
            return Err(e);
        }
        // The system minimize button is redirected only when the notification
        // icon has actually been registered. The close-to-tray preference is independent.
        let root = w.windows.get_mut(&ViewportId::ROOT).expect("root exists");
        let minimized = hwnd(&root.window).is_ok_and(|h| unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(h as _) != 0
        });
        if self.gui.minimize_to_tray && self.gui.tray_available && root.desired_visible && minimized
        {
            Self::hide(&mut w);
            menus::dismiss(&self.ctx);
        }
        let close_to_tray = os_close && self.gui.close_to_tray && self.gui.tray_available;
        if close_to_tray {
            Self::hide(&mut w);
            menus::dismiss(&self.ctx);
            self.tray_popup = None;
        }
        match selected {
            Some(0) => {
                Self::restore(&mut w);
                self.ctx.request_repaint();
            }
            Some(1) => self.gui.toggle_keep_awake(),
            Some(2) => self.gui.refresh_from_tray(),
            Some(3) if self.gui.tray_available => {
                Self::hide(&mut w);
                menus::dismiss(&self.ctx);
            }
            Some(4) => {
                self.gui.open_diagnostics();
                Self::restore(&mut w);
                self.ctx.request_repaint();
            }
            Some(5) => {
                Self::restore(&mut w);
                self.gui.confirm_power_off();
                self.ctx.request_repaint();
            }
            Some(6) => {
                Self::restore(&mut w);
                self.gui.open_web_settings();
                self.ctx.request_repaint();
            }
            Some(7) if self.gui.can_exit() => w.close_root = true,
            _ => {}
        }
        if ipp_focus && !control_quit && !w.close_root {
            // Apply after minimize/close-to-tray processing. A simultaneous
            // hide command cannot swallow a newly accepted Windows document.
            self.tray_popup = None;
            menus::dismiss(&self.ctx);
            Self::restore(&mut w);
            let root = w.windows.get_mut(&ViewportId::ROOT).expect("root exists");
            root.window.set_visible(true);
            root.window.set_minimized(false);
            root.window.focus_window();
            self.ctx.request_repaint();
        }
        tray::set_control_availability(
            self.gui.tray_available,
            self.gui.can_exit(),
            self.gui.can_refresh(),
        );
        w.retire_unused();
        Ok(
            (control_quit || w.close_root || (os_close && !close_to_tray && !w.cancel_close))
                && self.gui.can_exit(),
        )
    }
    fn fail(&mut self, ev: &ActiveEventLoop, e: anyhow::Error) {
        self.error = Some(e);
        ev.exit();
    }
}
impl ApplicationHandler<Wake> for Host {
    fn resumed(&mut self, ev: &ActiveEventLoop) {
        if self.shared.is_none() {
            if let Err(e) = self.start(ev) {
                self.fail(ev, e);
            }
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, event: Wake) {
        self.schedule(event.0);
    }
    fn window_event(&mut self, _: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(shared) = &self.shared else { return };
        let mut windows = shared.borrow_mut();
        if let Some(w) = windows.windows.values_mut().find(|w| w.window.id() == id) {
            if matches!(event, WindowEvent::CloseRequested) {
                w.info.events.push(egui::ViewportEvent::Close);
            }
            if w.closing {
                return;
            }
            let _ = w.state.on_window_event(&w.window, &event);
        } else {
            return;
        }
        drop(windows);
        self.schedule(Instant::now());
    }
    fn about_to_wait(&mut self, ev: &ActiveEventLoop) {
        if tray::pending() {
            self.schedule(Instant::now());
        }
        if self.next.is_some_and(|t| t <= Instant::now()) {
            self.next = None;
            match self.paint(ev) {
                Ok(true) => {
                    ev.exit();
                    return;
                }
                Ok(false) => {}
                Err(e) => {
                    self.fail(ev, e);
                    return;
                }
            }
        }
        let fade_deadline = self
            .shared
            .as_ref()
            .and_then(|w| w.borrow().popup_deadline());
        if let Some(deadline) = fade_deadline {
            self.schedule(deadline);
        }
        // Keep processing background Instax worker events and system appearance changes.
        if self.next.is_none() {
            self.schedule(Instant::now() + Duration::from_millis(200));
        }
        ev.set_control_flow(self.next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
pub fn run(builder: ViewportBuilder) -> Result<()> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .context("GUI COM initialization")?;
    }
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe {
                CoUninitialize();
            }
        }
    }
    let _com = Com;
    let event_loop = EventLoop::<Wake>::with_user_event().build()?;
    let proxy = Mutex::new(event_loop.create_proxy());
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    crate::gui::install_fonts(&ctx);
    crate::style::init(&ctx);
    ctx.set_request_repaint_callback(move |info| {
        if let Some(t) = Instant::now().checked_add(info.delay.min(Duration::from_secs(86400))) {
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(Wake(t));
            }
        }
    });
    let gui = App::new(&ctx);
    let mut host = Host {
        ctx,
        shared: None,
        gui,
        builder,
        next: None,
        error: None,
        tray: None,
        tray_popup: None,
    };
    let result = event_loop.run_app(&mut host);
    host.tray.take();
    host.shared.take();
    crate::composed_glass::shutdown();
    result?;
    if let Some(e) = host.error.take() {
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod settings_placement_tests {
    use super::*;
    #[test]
    fn centers_decorated_dialog_in_physical_pixels_and_clamps_to_work_area() {
        let work = egui::Rect::from_min_max(egui::pos2(-1920., 0.), egui::pos2(0., 1040.));
        let outer = egui::vec2(1000., 700.);
        assert_eq!(
            centered_outer_position(egui::pos2(-960., 520.), outer, work),
            egui::pos2(-1460., 170.)
        );
        assert_eq!(
            centered_outer_position(egui::pos2(-100., 990.), outer, work),
            egui::pos2(-1000., 340.)
        );
        assert_eq!(
            centered_outer_position(egui::pos2(-1900., 20.), outer, work),
            egui::pos2(-1920., 0.)
        );
    }
}
