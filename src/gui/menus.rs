// SPDX-License-Identifier: AGPL-3.0-only
// Popup layout and vector geometry adapted from supplied Reolink Desktop 0.21.84.
//! Content-sized native Acrylic menus, following Reolink Desktop 0.21.84's
//! Area + Frame + ScrollArea layout and fixed-size vector action rows.
use super::material;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(crate) struct MenuWindow {
    anchor: egui::Pos2,
    work: egui::Rect,
    position: egui::Pos2,
    width: f32,
    scale: f32,
    height: f32,
    opened: Instant,
    revealed: Option<Instant>,
    focused: bool,
    tray: bool,
}
impl MenuWindow {
    pub(crate) fn new(anchor: egui::Pos2, scale: f32, width: f32, height: f32, tray: bool) -> Self {
        let work = work_area(anchor, scale);
        let mut state = Self {
            anchor,
            work,
            position: anchor,
            width: width.min(work.width().max(1.0)),
            scale,
            height: height.min(work.height().max(1.0)),
            opened: Instant::now(),
            revealed: None,
            focused: false,
            tray,
        };
        state.reposition();
        state
    }
    // Native popup helper retained for future native dialogs.
    #[allow(dead_code)]
    pub(super) fn centered(ctx: &egui::Context, width: f32, height: f32) -> Self {
        use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
        let mut point = POINT { x: 0, y: 0 };
        // SAFETY: point is a writable Win32 POINT.
        let ok = unsafe { GetCursorPos(&mut point) } != 0;
        let scale = if ok {
            monitor_scale(point.x, point.y).unwrap_or_else(|| ctx.pixels_per_point())
        } else {
            ctx.pixels_per_point()
        };
        let anchor = if ok {
            egui::pos2(point.x as f32 / scale, point.y as f32 / scale)
        } else {
            egui::Pos2::ZERO
        };
        let mut state = Self::new(anchor, scale, width, height, false);
        state.center();
        state
    }
    // Used by the retained native popup helper.
    #[allow(dead_code)]
    fn center(&mut self) {
        self.position = self.work.center() - egui::vec2(self.width, self.height) * 0.5;
    }
    pub(crate) fn just_opened(&self) -> bool {
        self.opened.elapsed() < Duration::from_millis(200)
    }
    fn reposition(&mut self) {
        let x = if self.tray {
            self.anchor.x - self.width * 0.5
        } else if self.anchor.x + self.width <= self.work.right() {
            self.anchor.x
        } else {
            self.anchor.x - self.width
        };
        let y = if self.tray {
            self.anchor.y - self.height
        } else {
            self.anchor.y
        };
        self.position = egui::pos2(
            x.clamp(
                self.work.left(),
                (self.work.right() - self.width).max(self.work.left()),
            ),
            y.clamp(
                self.work.top(),
                (self.work.bottom() - self.height).max(self.work.top()),
            ),
        );
    }
}
#[derive(Clone, Copy)]
// Context-menu state retained for the native popup path.
#[allow(dead_code)]
struct OpenMenu {
    id: egui::Id,
    window: MenuWindow,
    last_seen: Instant,
}
const MENU_KEY: &str = "instax-native-menu";
pub(crate) fn dismiss(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<OpenMenu>(egui::Id::new(MENU_KEY));
    });
}
// Reolink measures the Frame response rather than a viewport-filling CentralPanel.
const PANEL_CHROME: f32 = 2.0 * crate::style::SPACE_MD + 2.0;
const ROW_HEIGHT: f32 = crate::style::MENU_ROW;

fn panel_frame(
    ctx: &egui::Context,
    width: f32,
    cap: f32,
    fill: egui::Color32,
    border: egui::Color32,
    content: impl FnOnce(&mut egui::Ui),
) -> egui::Rect {
    egui::Area::new(egui::Id::new("instax-popup-panel-content"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::Pos2::ZERO)
        .default_size(egui::vec2(width, cap))
        .constrain(false)
        .movable(false)
        .show(ctx, |ui| {
            ui.set_max_size(egui::vec2(width, cap));
            ui.set_clip_rect(ui.clip_rect().intersect(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, cap),
            )));
            egui::Frame::new()
                .fill(fill)
                .corner_radius(crate::style::CARD_RADIUS)
                .inner_margin(crate::style::SPACE_MD as i8)
                .stroke(egui::Stroke::new(1.0_f32, border))
                .show(ui, |ui| {
                    ui.set_width((width - PANEL_CHROME).max(1.0));
                    ui.set_max_height((cap - PANEL_CHROME).max(1.0));
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .min_scrolled_height(1.0)
                        .max_height((cap - PANEL_CHROME).max(1.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = crate::style::SPACE_XS;
                            content(ui);
                        });
                })
                .response
                .rect
        })
        .inner
}

/// All app menus use the same measured popup and renderer.
/// Returns (selected row, dismissed). A retired popup cannot receive input.
pub(crate) fn native_menu(
    ctx: &egui::Context,
    id: egui::ViewportId,
    state: &mut MenuWindow,
    items: &[(&str, bool)],
) -> (Option<usize>, bool) {
    native_menu_with_icons(ctx, id, state, items, None)
}
fn native_menu_with_icons(
    ctx: &egui::Context,
    id: egui::ViewportId,
    state: &mut MenuWindow,
    items: &[(&str, bool)],
    icons: Option<&[(crate::style::Icon, bool)]>,
) -> (Option<usize>, bool) {
    let mut selected = None;
    let mut close = false;
    let width = state.width;
    let height = state.height;
    let cap = state.work.height().max(1.0);
    let shown = state.revealed;
    ctx.show_viewport_immediate(
        id,
        egui::ViewportBuilder::default()
            .with_title(if state.tray {
                "Instax Desktop tray menu"
            } else {
                "Instax Desktop context menu"
            })
            .with_inner_size([width, height])
            .with_position(state.position)
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top()
            .with_visible(shown.is_some())
            .with_active(false),
        |child, _| {
            super::apply_style(child);
            let focused = child.input(|i| i.viewport().focused.unwrap_or(false));
            state.focused |= focused;
            close = child
                .input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested())
                || (shown.is_some_and(|at| at.elapsed() > Duration::from_millis(200)) && !focused);
            let base = crate::glass::window_base(child.style().visuals.dark_mode);
            let fill = crate::glass::menu_surface(base, material(child));
            let border = child.style().visuals.widgets.noninteractive.bg_stroke.color;
            let frame = panel_frame(child, width, cap, fill, border, |ui| {
                if state.tray {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::Vec2::splat(crate::style::ICON_SIZE + crate::style::SPACE_XS),
                            egui::Sense::hover(),
                        );
                        icon(ui, Glyph::Chip, rect, super::accent(ui));
                        ui.vertical(|ui| {
                            ui.strong("Instax Desktop");
                            ui.label(
                                egui::RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                                    .small(),
                            );
                        });
                    });
                    ui.add_space(crate::style::SPACE_XS);
                    ui.separator();
                }
                for (index, (label, enabled)) in items.iter().enumerate() {
                    // No empty Button with its own padding/minimum size: same row as Reolink.
                    let response = if let Some((icon, separator)) = icons.and_then(|v| v.get(index))
                    {
                        if *separator {
                            ui.separator();
                        }
                        ui.add_enabled_ui(*enabled, |ui| {
                            crate::style::nav_item(ui, *icon, label, false)
                        })
                        .inner
                    } else {
                        menu_row(ui, label, *enabled)
                    };
                    if *enabled && response.clicked() && shown.is_some() {
                        selected = Some(index);
                    }
                }
            });
            let scale = child.pixels_per_point();
            let needed = ((frame.height() * scale).ceil() / scale).clamp(1.0, cap);
            // Request the actual measured client size BEFORE reveal. No elapsed-time
            // fallback which could show a still oversized measurement window.
            let stable = (needed - height).abs() * scale < 1.0;
            state.height = needed;
            state.reposition();
            let client_ready = crate::native_ui::place_popup(
                child,
                state.position,
                state.scale,
                egui::vec2(width, needed),
            );
            if !close && selected.is_none() && (shown.is_some() || (stable && client_ready)) {
                if shown.is_none() {
                    child.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    child.send_viewport_cmd(egui::ViewportCommand::Focus);
                    state.revealed = Some(Instant::now());
                } else if !state.focused
                    && shown.is_some_and(|at| at.elapsed() < Duration::from_millis(150))
                {
                    child.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
            if state.revealed.is_none() || !state.focused || !stable || !client_ready {
                child.request_repaint_after(Duration::from_millis(16));
            }
        },
    );
    if close || selected.is_some() {
        ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Close);
        ctx.request_repaint();
        return (selected, true);
    }
    if state.revealed.is_none() || !state.focused {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    (None, false)
}

/// A confirmation window uses the same measured HWND/Acrylic/fade path as a menu,
/// but does not dismiss when the user switches applications to save their work.
// Retained native HWND dialog implementation.
#[allow(dead_code)]
pub(super) fn native_dialog(
    ctx: &egui::Context,
    id: egui::ViewportId,
    state: &mut MenuWindow,
    cancellable: bool,
    mut content: impl FnMut(&mut egui::Ui),
) -> bool {
    let mut close = false;
    let width = state.width;
    let height = state.height;
    let cap = state.work.height().max(1.0);
    let shown = state.revealed;
    ctx.show_viewport_immediate(
        id,
        egui::ViewportBuilder::default()
            .with_title(crate::i18n::t("Instax Desktop – Potvrzení"))
            .with_inner_size([width, height])
            .with_position(state.position)
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top()
            .with_visible(shown.is_some())
            .with_active(false),
        |child, _| {
            super::apply_style(child);
            let focused = child.input(|i| i.viewport().focused.unwrap_or(false));
            state.focused |= focused;
            close = cancellable
                && child
                    .input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested());
            let base = crate::glass::window_base(child.style().visuals.dark_mode);
            let fill = crate::glass::menu_surface(base, material(child));
            let border = child.style().visuals.widgets.noninteractive.bg_stroke.color;
            let frame = panel_frame(child, width, cap, fill, border, |ui| {
                ui.add_enabled_ui(shown.is_some(), &mut content);
            });
            let scale = child.pixels_per_point();
            let needed = ((frame.height() * scale).ceil() / scale).clamp(1.0, cap);
            let stable = (needed - height).abs() * scale < 1.0;
            state.height = needed;
            state.center();
            let ready = crate::native_ui::place_popup(
                child,
                state.position,
                state.scale,
                egui::vec2(width, needed),
            );
            if !close && (shown.is_some() || (stable && ready)) {
                if shown.is_none() {
                    child.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    child.send_viewport_cmd(egui::ViewportCommand::Focus);
                    state.revealed = Some(Instant::now());
                } else if !state.focused
                    && shown.is_some_and(|at| at.elapsed() < Duration::from_millis(150))
                {
                    child.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
            if state.revealed.is_none() || !stable || !ready {
                child.request_repaint_after(Duration::from_millis(16));
            }
        },
    );
    if state.revealed.is_none() {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    close
}

// Retained native context-menu implementation.
#[allow(dead_code)]
pub(super) fn show(
    ui: &mut egui::Ui,
    trigger: &egui::Response,
    key: impl std::hash::Hash,
    context: bool,
    items: &[(&str, bool)],
) -> Option<usize> {
    show_with_icons(ui, trigger, key, context, items, None)
}
pub(super) fn show_with_icons(
    ui: &mut egui::Ui,
    trigger: &egui::Response,
    key: impl std::hash::Hash,
    context: bool,
    items: &[(&str, bool)],
    icons: Option<&[(crate::style::Icon, bool)]>,
) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let id = egui::Id::new(key);
    let storage = egui::Id::new(MENU_KEY);
    let open = trigger.enabled()
        && if context {
            trigger.secondary_clicked()
        } else {
            trigger.clicked()
        };
    let mut state = ctx
        .data(|d| d.get_temp::<OpenMenu>(storage))
        .filter(|s| s.last_seen.elapsed() < Duration::from_secs(1));
    if open {
        if state.is_some_and(|s| s.id == id) {
            dismiss(&ctx);
            ctx.request_repaint();
            return None;
        }
        let local = if context {
            trigger
                .interact_pointer_pos()
                .unwrap_or(trigger.rect.left_bottom())
        } else {
            trigger.rect.left_bottom()
        };
        let origin = ctx
            .input(|i| i.viewport().inner_rect.map(|r| r.min))
            .unwrap_or_default();
        let anchor = origin + local.to_vec2();
        state = Some(OpenMenu {
            id,
            window: MenuWindow::new(
                anchor,
                ctx.pixels_per_point(),
                260.0,
                18.0 + items.len() as f32 * 39.0,
                false,
            ),
            last_seen: Instant::now(),
        });
        ctx.data_mut(|d| d.insert_temp(storage, state.unwrap()));
    }
    let mut state = state.filter(|s| s.id == id)?;
    state.last_seen = Instant::now();
    if !trigger.enabled()
        || (!open && ctx.input(|i| i.pointer.any_pressed() || i.key_pressed(egui::Key::Escape)))
    {
        dismiss(&ctx);
        ctx.request_repaint();
        return None;
    }
    let viewport = egui::ViewportId::from_hash_of(("instax-menu", id));
    let (selected, closed) =
        native_menu_with_icons(&ctx, viewport, &mut state.window, items, icons);
    if closed {
        dismiss(&ctx);
        // The selected action may open an owned native dialog in this frame.
        // Do not enqueue a competing focus command for the parent.
    } else {
        ctx.data_mut(|d| d.insert_temp(storage, state));
    }
    selected
}
// 24 x 24 source geometry from Reolink's Icons.svg; uniformly scaled into
// a square target (including at fractional DPI). No font glyphs or image stretching.
#[derive(Clone, Copy)]
enum Glyph {
    Window,
    Refresh,
    Check,
    Remove,
    Exit,
    Copy,
    Apply,
    Chip,
    Restart,
}
fn icon(ui: &egui::Ui, glyph: Glyph, rect: egui::Rect, color: egui::Color32) {
    let size = rect.width().min(rect.height());
    let scale = size / 24.0;
    let origin = rect.center() - egui::vec2(size, size) * 0.5;
    let at = |x: f32, y: f32| origin + egui::vec2(x, y) * scale;
    let p = ui.painter();
    let stroke = egui::Stroke::new(1.6_f32, color);
    let line = |points: &[[f32; 2]]| {
        p.add(egui::Shape::line(
            points.iter().map(|v| at(v[0], v[1])).collect(),
            stroke,
        ));
    };
    let box_outline = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        p.rect_stroke(
            egui::Rect::from_min_size(at(x, y), egui::vec2(w, h) * scale),
            egui::CornerRadius::same((r * scale).round() as u8),
            stroke,
            egui::StrokeKind::Inside,
        );
    };
    match glyph {
        Glyph::Window => {
            box_outline(3.0, 4.0, 18.0, 16.0, 2.0);
            line(&[[3.0, 9.0], [21.0, 9.0]]);
            p.circle_filled(at(6.0, 6.5), 0.7 * scale, color);
        }
        Glyph::Restart => {
            line(&[
                [8.0, 5.0],
                [5.0, 8.0],
                [4.0, 12.0],
                [5.0, 16.0],
                [8.0, 19.0],
                [12.0, 20.0],
                [16.0, 19.0],
                [19.0, 16.0],
                [20.0, 12.0],
                [19.0, 8.0],
                [16.0, 5.0],
            ]);
            line(&[[12.0, 2.0], [12.0, 10.0]]);
        }
        Glyph::Refresh => {
            line(&[
                [20.0, 8.0],
                [17.0, 5.0],
                [7.0, 5.0],
                [3.0, 9.0],
                [3.0, 13.0],
            ]);
            line(&[[20.0, 3.0], [20.0, 8.0], [15.0, 8.0]]);
            line(&[
                [4.0, 16.0],
                [7.0, 19.0],
                [17.0, 19.0],
                [21.0, 15.0],
                [21.0, 11.0],
            ]);
            line(&[[4.0, 21.0], [4.0, 16.0], [9.0, 16.0]]);
        }
        Glyph::Check => {
            p.circle_stroke(at(10.0, 10.0), 6.5 * scale, stroke);
            line(&[[15.0, 15.0], [21.0, 21.0]]);
            line(&[[7.0, 10.0], [9.0, 12.0], [13.0, 8.0]]);
        }
        Glyph::Remove => {
            box_outline(3.0, 3.0, 18.0, 18.0, 3.0);
            line(&[[3.0, 8.0], [21.0, 8.0]]);
            line(&[[8.0, 14.5], [16.0, 14.5]]);
        }
        Glyph::Exit => {
            line(&[[10.0, 3.0], [4.0, 3.0], [4.0, 21.0], [10.0, 21.0]]);
            line(&[[10.0, 12.0], [22.0, 12.0]]);
            line(&[[17.0, 7.0], [22.0, 12.0], [17.0, 17.0]]);
        }
        Glyph::Copy => {
            box_outline(8.0, 8.0, 12.0, 13.0, 2.0);
            line(&[
                [15.0, 4.0],
                [15.0, 3.0],
                [3.0, 3.0],
                [3.0, 16.0],
                [4.0, 16.0],
            ]);
        }
        Glyph::Apply => line(&[[4.0, 12.0], [9.0, 17.0], [20.0, 6.0]]),
        Glyph::Chip => {
            box_outline(3.0, 7.0, 18.0, 12.0, 2.0);
            box_outline(7.0, 2.0, 10.0, 7.0, 1.0);
            box_outline(7.0, 13.0, 10.0, 9.0, 1.0);
            p.circle_filled(at(17.5, 10.0), 0.8 * scale, color);
        }
    }
}
fn menu_row(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let glyph = if label.starts_with("Kopírovat") {
        Glyph::Copy
    } else if label.starts_with("Neuspávat tiskárnu") {
        if label.ends_with(": zapnuto") {
            Glyph::Apply
        } else {
            Glyph::Restart
        }
    } else if label.starts_with("Obnovit") {
        Glyph::Refresh
    } else if label.starts_with("Zkontrolovat") {
        Glyph::Check
    } else if label.starts_with("Vypnout tiskárnu") {
        Glyph::Restart
    } else if label.starts_with("Restartovat") {
        Glyph::Restart
    } else if label.starts_with("Ukončit") {
        Glyph::Exit
    } else if label.starts_with("Skrýt") {
        Glyph::Remove
    } else if label.starts_with("Vybrat") {
        Glyph::Apply
    } else {
        Glyph::Window
    };
    let label = crate::i18n::t(label);
    let enabled = enabled && ui.is_enabled();
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (r, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    if enabled && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(
            r,
            crate::style::CONTROL_RADIUS,
            ui.visuals().widgets.hovered.bg_fill,
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                r,
                crate::style::CONTROL_RADIUS,
                egui::Stroke::new(1.0_f32, crate::style::raw_accent(ui)),
                egui::StrokeKind::Inside,
            );
        }
    }
    let text = if enabled {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let tint = if !enabled {
        text
    } else if matches!(glyph, Glyph::Check) {
        super::accent(ui)
    } else if matches!(glyph, Glyph::Exit) {
        if ui.visuals().dark_mode {
            egui::Color32::LIGHT_RED
        } else {
            egui::Color32::from_rgb(170, 38, 51)
        }
    } else {
        text
    };
    icon(
        ui,
        glyph,
        egui::Rect::from_center_size(
            egui::pos2(r.left() + 17.0, r.center().y),
            egui::Vec2::splat(crate::style::ICON_SIZE),
        ),
        tint,
    );
    ui.painter().text(
        egui::pos2(r.left() + 36.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(crate::style::TYPE_BODY),
        text,
    );
    response
}
/// Use the monitor under the tray icon rather than a hidden root window's DPI.
pub(crate) fn monitor_scale(x: i32, y: i32) -> Option<f32> {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint},
    };
    #[link(name = "shcore", kind = "raw-dylib")]
    unsafe extern "system" {
        fn GetDpiForMonitor(monitor: isize, kind: i32, x: *mut u32, y: *mut u32) -> i32;
    }
    let mut dx = 0;
    let mut dy = 0;
    // SAFETY: the monitor is retrieved by Win32 and the DPI outputs are writable.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        if !monitor.is_null()
            && GetDpiForMonitor(monitor as isize, 0, &mut dx, &mut dy) >= 0
            && dx > 0
        {
            Some(dx as f32 / 96.0)
        } else {
            None
        }
    }
}
pub(crate) fn work_area(anchor: egui::Pos2, scale: f32) -> egui::Rect {
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    };
    let point = POINT {
        x: (anchor.x * scale) as i32,
        y: (anchor.y * scale) as i32,
    };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        rcWork: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        dwFlags: 0,
    };
    // SAFETY: POINT is passed by value; MONITORINFO is writable and correctly sized.
    if unsafe { GetMonitorInfoW(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST), &mut info) } == 0
    {
        return egui::Rect::from_center_size(anchor, egui::vec2(800.0, 600.0));
    }
    let work = info.rcWork;
    egui::Rect::from_min_max(
        egui::pos2(work.left as f32 / scale, work.top as f32 / scale),
        egui::pos2(work.right as f32 / scale, work.bottom as f32 / scale),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panel_grows_shrinks_and_caps_even_in_short_viewport() {
        let ctx = egui::Context::default();
        let mut measured = 0.0_f32;
        for rows in [2, 12, 30, 2] {
            let expected = (PANEL_CHROME
                + rows as f32 * ROW_HEIGHT
                + (rows - 1) as f32 * crate::style::SPACE_XS)
                .min(600.0);
            for _ in 0..3 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(300.0, 100.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        measured = panel_frame(
                            ctx,
                            300.0,
                            600.0,
                            egui::Color32::TRANSPARENT,
                            egui::Color32::WHITE,
                            |ui| {
                                for _ in 0..rows {
                                    let _ = menu_row(ui, "Otevřít Instax Desktop", true);
                                }
                            },
                        )
                        .height();
                    },
                );
            }
            assert!(
                (measured - expected).abs() < 2.0,
                "{rows} rows: {measured} != {expected}"
            );
        }
    }
    #[test]
    fn tray_above_taskbar_and_context_flips_left() {
        let work = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1920.0, 1040.0));
        let mut state = MenuWindow {
            anchor: egui::pos2(1900.0, 1070.0),
            work,
            position: egui::Pos2::ZERO,
            width: 260.0,
            scale: 1.0,
            height: 200.0,
            opened: Instant::now(),
            revealed: None,
            focused: false,
            tray: true,
        };
        state.reposition();
        assert_eq!(state.position, egui::pos2(1660.0, 840.0));
        state.tray = false;
        state.anchor = egui::pos2(1900.0, 300.0);
        state.reposition();
        assert_eq!(state.position, egui::pos2(1640.0, 300.0));
    }
}
