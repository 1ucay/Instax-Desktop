//! Shared Windows 11 design tokens and egui widgets. All dimensions are logical points.
use egui::{Color32, RichText};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU8, Ordering},
};
pub const TYPE_TITLE: f32 = 18.0;
pub const TYPE_SECTION: f32 = 14.0;
pub const TYPE_BODY: f32 = 12.0;
pub const TYPE_META: f32 = 10.5;
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;
pub const CONTROL_HEIGHT: f32 = 34.0;
pub const CONTROL_RADIUS: u8 = 5;
pub const CARD_RADIUS: u8 = 12;
pub const CHECK_SIZE: f32 = 17.0;
// Optical alignment: move the square above the label center, in logical points.
pub const CHECK_CENTER_OFFSET_Y: f32 = 0.0;
pub const SLIDER_HEIGHT: f32 = 22.0;
pub const SLIDER_RAIL: f32 = 4.0;
pub const ICON_SIZE: f32 = 18.0;
pub const WIZARD_TAB_HEIGHT: f32 = 72.0;
pub const WIZARD_ICON_SIZE: f32 = 24.0;
pub const WIZARD_TAB_COUNT: usize = 4;
pub const MENU_ROW: f32 = 30.0;
pub const COMPACT_HEIGHT: f32 = 26.0;
pub const SETTINGS_NAV_WIDTH: f32 = 216.0;
pub const VALUE_WIDTH: f32 = 64.0;
pub const ACTION_WIDTH: f32 = 176.0;
pub const PIN_ACTION_WIDTH: f32 = 100.0;
pub const INPUT_MARGIN: egui::Margin = egui::Margin::symmetric(8, 7);
const REGISTRY: &str = r"Software\Instax Desktop";
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Theme {
    System = 0,
    Light = 1,
    Dark = 2,
}
static THEME: AtomicU8 = AtomicU8::new(0);
impl Theme {
    fn parse(s: &str) -> Self {
        match s {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }
    fn code(self) -> &'static str {
        match self {
            Self::System => "auto",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
    fn label(self) -> &'static str {
        use crate::i18n::t;
        match self {
            Self::System => t("Podle systému"),
            Self::Light => t("Světlý"),
            Self::Dark => t("Tmavý"),
        }
    }
}
fn theme() -> Theme {
    match THEME.load(Ordering::Relaxed) {
        1 => Theme::Light,
        2 => Theme::Dark,
        _ => Theme::System,
    }
}
pub fn effective_dark(system_dark: bool) -> bool {
    match theme() {
        Theme::System => system_dark,
        Theme::Light => false,
        Theme::Dark => true,
    }
}
fn set_context_theme(ctx: &egui::Context, mode: Theme) {
    ctx.set_theme(match mode {
        Theme::System => egui::ThemePreference::System,
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
    });
}
pub fn init(ctx: &egui::Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    let root = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let mode = Theme::parse(
        &root
            .open_subkey(REGISTRY)
            .and_then(|k| k.get_value::<String, _>("Theme"))
            .unwrap_or_default(),
    );
    THEME.store(mode as u8, Ordering::Relaxed);
    set_context_theme(ctx, mode);
}
pub fn theme_controls(ui: &mut egui::Ui) {
    let old = theme();
    let mut selected = old;
    ui.label(crate::i18n::t("Vzhled"));
    egui::ComboBox::from_id_salt("appearance-theme")
        .selected_text(selected.label())
        .width(220.0)
        .show_ui(ui, |ui| {
            for m in [Theme::System, Theme::Light, Theme::Dark] {
                ui.selectable_value(&mut selected, m, m.label());
            }
        });
    if selected != old {
        let result = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(REGISTRY)
            .and_then(|(k, _)| k.set_value("Theme", &selected.code()));
        let id = egui::Id::new("theme-save-error");
        ui.ctx().data_mut(|d| d.insert_temp(id, result.is_err()));
        if result.is_ok() {
            THEME.store(selected as u8, Ordering::Relaxed);
            set_context_theme(ui.ctx(), selected);
            ui.ctx().request_repaint();
        }
    }
    if ui
        .ctx()
        .data(|d| d.get_temp::<bool>(egui::Id::new("theme-save-error")))
        .unwrap_or(false)
    {
        ui.colored_label(error(ui), crate::i18n::t("Nastavení vzhledu nelze uložit."));
    }
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
pub fn contrast(c: Color32) -> Color32 {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b());
    if l > 0.179 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}
pub fn accent(ui: &egui::Ui) -> Color32 {
    ui.visuals().hyperlink_color
}
pub fn raw_accent(ui: &egui::Ui) -> Color32 {
    ui.ctx()
        .data(|d| d.get_temp::<Color32>(egui::Id::new("instax-raw-accent")))
        .unwrap_or_else(|| accent(ui))
}
pub fn muted(ui: &egui::Ui) -> Color32 {
    ui.visuals().weak_text_color()
}
pub fn error(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::LIGHT_RED
    } else {
        Color32::from_rgb(176, 32, 49)
    }
}
pub(crate) fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    if let Some(windows) = std::env::var_os("WINDIR") {
        for (name, filename, primary) in [
            ("windows-ui", "segoeui.ttf", true),
            ("windows-symbols", "seguisym.ttf", false),
        ] {
            if let Ok(bytes) = std::fs::read(
                PathBuf::from(windows.as_os_str())
                    .join("Fonts")
                    .join(filename),
            ) {
                fonts
                    .font_data
                    .insert(name.into(), egui::FontData::from_owned(bytes).into());
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                    let list = fonts.families.entry(family.clone()).or_default();
                    if primary && family == egui::FontFamily::Proportional {
                        list.insert(0, name.into());
                    } else {
                        list.push(name.into());
                    }
                }
            }
        }
    }
    ctx.set_fonts(fonts);
}
pub(crate) fn apply(ctx: &egui::Context) {
    let dark = effective_dark(
        ctx.input(|i| i.raw.system_theme)
            .map(|theme| theme == egui::Theme::Dark)
            .unwrap_or_else(|| ctx.style().visuals.dark_mode),
    );
    let mut style = (*ctx.style()).clone();
    if style.visuals.dark_mode != dark {
        style.visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
    }
    let base = crate::glass::window_base(dark);
    let active = crate::gui::material(ctx);
    let [r, g, b] =
        crate::glass::system_accent().unwrap_or(if dark { [230, 230, 230] } else { [55, 55, 55] });
    let raw = Color32::from_rgb(r, g, b);
    let brightness = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000;
    let accent = if dark && brightness < 145 {
        mix(raw, Color32::WHITE, 0.42)
    } else if !dark && brightness > 145 {
        mix(raw, Color32::BLACK, 0.42)
    } else {
        raw
    };
    // Match DriveLocator: the foreground is opaque; only surfaces carry tint alpha.
    let fg = if dark {
        Color32::WHITE
    } else {
        Color32::from_rgb(29, 47, 69)
    };
    style.visuals.override_text_color = Some(fg);
    style.visuals.error_fg_color = if dark {
        Color32::LIGHT_RED
    } else {
        Color32::from_rgb(176, 32, 49)
    };
    style.visuals.warn_fg_color = if dark {
        Color32::from_rgb(240, 190, 103)
    } else {
        Color32::from_rgb(138, 83, 12)
    };
    style.visuals.weak_text_color = Some(if dark {
        Color32::from_gray(200)
    } else {
        Color32::from_rgb(76, 91, 109)
    });
    style.visuals.disabled_alpha = 0.50;
    let outline = if dark {
        Color32::from_gray(64)
    } else {
        Color32::from_rgb(204, 215, 228)
    };
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.open,
    ] {
        widget.fg_stroke.color = fg;
        widget.bg_stroke = egui::Stroke::new(1.0_f32, outline);
        widget.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);
        widget.expansion = 0.0;
    }
    let widgets = &mut style.visuals.widgets;
    widgets.inactive.bg_fill = if dark {
        Color32::from_gray(35)
    } else {
        Color32::from_rgb(241, 245, 250)
    };
    widgets.inactive.weak_bg_fill = widgets.inactive.bg_fill;
    widgets.hovered.bg_fill = mix(widgets.inactive.bg_fill, accent, 0.16);
    widgets.hovered.weak_bg_fill = widgets.hovered.bg_fill;
    widgets.active.bg_fill = mix(widgets.inactive.bg_fill, accent, 0.30);
    widgets.active.weak_bg_fill = widgets.active.bg_fill;
    widgets.open.bg_fill = widgets.active.bg_fill;
    widgets.open.weak_bg_fill = widgets.open.bg_fill;
    style.visuals.panel_fill = crate::glass::surface(base, active.material, false);
    style.visuals.window_fill = crate::glass::inline_menu(base, active.material);
    style.visuals.selection.bg_fill = mix(base, raw, 0.28);
    style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, accent);
    style.visuals.hyperlink_color = accent;
    style.visuals.widgets.active.bg_stroke.color = accent;
    style.visuals.widgets.hovered.bg_stroke.color = accent;
    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::proportional(TYPE_TITLE),
        ),
        (egui::TextStyle::Body, egui::FontId::proportional(TYPE_BODY)),
        (
            egui::TextStyle::Button,
            egui::FontId::proportional(TYPE_BODY),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::proportional(TYPE_META),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::monospace(TYPE_META),
        ),
    ]
    .into_iter()
    .collect();
    style.spacing.item_spacing = egui::vec2(SPACE_SM, SPACE_SM);
    style.spacing.button_padding = egui::vec2(SPACE_SM, SPACE_XS);
    style.spacing.interact_size.y = CONTROL_HEIGHT;
    style.spacing.icon_width = CHECK_SIZE;
    style.spacing.icon_width_inner = 9.0;
    style.spacing.icon_spacing = SPACE_MD;
    style.spacing.slider_rail_height = SLIDER_RAIL;
    style.visuals.handle_shape = egui::style::HandleShape::Circle;
    style.spacing.window_margin = egui::Margin::same(SPACE_MD as i8);
    style.spacing.menu_margin = egui::Margin::same(SPACE_SM as i8);
    style.visuals.window_corner_radius = egui::CornerRadius::same(CARD_RADIUS);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, raw);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("instax-raw-accent"), raw));
    style.visuals.extreme_bg_color = if dark {
        Color32::from_gray(27)
    } else {
        Color32::WHITE
    };
    style.animation_time = if crate::glass::animations_enabled() {
        0.3
    } else {
        0.0
    };
    ctx.set_style(style);
}

pub fn primary(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let fill = raw_accent(ui);
    let ink = contrast(fill);
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.override_text_color = Some(ink);
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.fg_stroke.color = ink;
            widget.bg_stroke.color = ink;
        }
        ui.add_enabled(
            enabled,
            egui::Button::new(RichText::new(label).strong().color(ink))
                .fill(fill)
                .min_size(egui::vec2(ACTION_WIDTH, CONTROL_HEIGHT)),
        )
    })
    .inner
}
pub fn input(value: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(value)
        .margin(INPUT_MARGIN)
        .font(egui::TextStyle::Body)
        .vertical_align(egui::Align::Center)
        .min_size(egui::vec2(0.0, CONTROL_HEIGHT))
}
pub fn slider(ui: &mut egui::Ui, slider: egui::Slider<'_>) -> egui::Response {
    let accent = raw_accent(ui);
    ui.scope(|ui| {
        ui.spacing_mut().interact_size = egui::vec2(VALUE_WIDTH, SLIDER_HEIGHT);
        let width = (ui.available_width() - VALUE_WIDTH - 2.0 * SPACE_SM).clamp(72.0, 300.0);
        ui.spacing_mut().slider_width = width;
        let v = ui.visuals_mut();
        v.selection.bg_fill = accent;
        for w in [&mut v.widgets.hovered, &mut v.widgets.active] {
            w.bg_fill = accent;
            w.weak_bg_fill = accent;
            w.fg_stroke.color = contrast(accent);
            w.bg_stroke.color = accent;
            w.expansion = 0.;
        }
        ui.add(
            slider
                .handle_shape(egui::style::HandleShape::Circle)
                .trailing_fill(true),
        )
    })
    .inner
}
pub fn progress(ui: &mut egui::Ui, bar: egui::ProgressBar) -> egui::Response {
    let color = raw_accent(ui);
    ui.add(bar.fill(color))
}
pub struct Checkbox<'a> {
    value: &'a mut bool,
    label: &'a str,
}
impl<'a> Checkbox<'a> {
    pub fn new(value: &'a mut bool, label: &'a str) -> Self {
        Self { value, label }
    }
}
impl egui::Widget for Checkbox<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let color = if ui.is_enabled() {
            ui.visuals().text_color()
        } else {
            muted(ui)
        };
        let galley = ui.painter().layout(
            self.label.to_owned(),
            egui::FontId::proportional(TYPE_BODY),
            color,
            (ui.available_width() - CHECK_SIZE - SPACE_MD).max(40.0),
        );
        let size = egui::vec2(
            CHECK_SIZE + SPACE_MD + galley.size().x,
            CONTROL_HEIGHT.max(galley.size().y + SPACE_XS),
        );
        let (r, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
        if response.clicked() {
            *self.value = !*self.value;
            response.mark_changed();
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                ui.is_enabled(),
                *self.value,
                self.label,
            )
        });
        let center = egui::pos2(
            r.left() + CHECK_SIZE / 2.0,
            r.center().y + CHECK_CENTER_OFFSET_Y,
        );
        let check = egui::Rect::from_center_size(center, egui::Vec2::splat(CHECK_SIZE));
        let accent = raw_accent(ui);
        let fill = if *self.value {
            if ui.is_enabled() {
                accent
            } else {
                mix(ui.visuals().widgets.inactive.bg_fill, accent, 0.3)
            }
        } else {
            ui.visuals().widgets.inactive.bg_fill
        };
        let stroke = if response.has_focus() || response.hovered() {
            accent
        } else {
            ui.visuals().widgets.inactive.bg_stroke.color
        };
        let p = ui.painter();
        p.rect_filled(check, 3, fill);
        p.rect_stroke(
            check,
            3,
            egui::Stroke::new(1.0_f32, stroke),
            egui::StrokeKind::Inside,
        );
        if *self.value {
            p.add(egui::Shape::line(
                vec![
                    center + egui::vec2(-4.5, 0.0),
                    center + egui::vec2(-1.0, 3.5),
                    center + egui::vec2(5.0, -4.0),
                ],
                egui::Stroke::new(1.8_f32, contrast(fill)),
            ));
        }
        if response.has_focus() {
            p.rect_stroke(
                check.expand(2.0),
                4,
                egui::Stroke::new(1.0_f32, accent),
                egui::StrokeKind::Outside,
            );
        }
        p.galley(
            egui::pos2(
                r.left() + CHECK_SIZE + SPACE_MD,
                r.center().y - galley.size().y / 2.0,
            ),
            galley,
            color,
        );
        response
    }
}
pub fn checkbox(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    ui.add(Checkbox::new(value, label))
}
pub fn spinner_slot(ui: &mut egui::Ui, busy: bool) {
    ui.allocate_ui_with_layout(
        egui::vec2(ICON_SIZE, CONTROL_HEIGHT),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            if busy {
                ui.add(egui::Spinner::new().size(ICON_SIZE));
            }
        },
    );
}
pub fn section_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(if ui.visuals().dark_mode {
            Color32::from_rgba_unmultiplied(255, 255, 255, 9)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 180)
        })
        .stroke(egui::Stroke::new(
            1.0_f32,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(CARD_RADIUS)
        .inner_margin(SPACE_MD as i8)
}
pub fn section(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    content: impl FnOnce(&mut egui::Ui),
) {
    section_frame(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new(title).size(TYPE_SECTION).strong());
        if !description.is_empty() {
            ui.label(RichText::new(description).small().color(muted(ui)));
        }
        ui.add_space(SPACE_XS);
        content(ui);
    });
    ui.add_space(SPACE_XS);
}

#[derive(Clone, Copy)]
pub enum Icon {
    Undo,
    Redo,
    More,
    Chip,
    Code,
    ChevronDown,
    Check,
    Picture,
    Settings,
    Globe,
    Monitor,
    Plug,
    Usb,
    Bluetooth,
    Printer,
    History,
    Crop,
    Palette,
    Contrast,
    Info,
}
pub(crate) fn paint_icon(ui: &egui::Ui, icon: Icon, rect: egui::Rect, color: Color32) {
    let unit = rect.width().min(rect.height()) / 24.0;
    let origin = rect.center() - egui::Vec2::splat(12.0 * unit);
    let at = |x: f32, y: f32| origin + egui::vec2(x * unit, y * unit);
    let stroke = egui::Stroke::new(1.6_f32, color);
    let p = ui.painter();
    let line = |pts: &[[f32; 2]]| {
        p.add(egui::Shape::line(
            pts.iter().map(|a| at(a[0], a[1])).collect(),
            stroke,
        ));
    };
    let outline = |x, y, w, h| {
        p.rect_stroke(
            egui::Rect::from_min_max(at(x, y), at(x + w, y + h)),
            2,
            stroke,
            egui::StrokeKind::Inside,
        );
    };
    match icon {
        Icon::More => {
            for x in [5., 12., 19.] {
                p.circle_filled(at(x, 12.), 1.8 * unit, color);
            }
        }
        Icon::Chip => {
            outline(6., 6., 12., 12.);
            for n in [8., 12., 16.] {
                line(&[[n, 3.], [n, 6.]]);
                line(&[[n, 18.], [n, 21.]]);
                line(&[[3., n], [6., n]]);
                line(&[[18., n], [21., n]]);
            }
            outline(9., 9., 6., 6.);
        }
        Icon::Code => {
            line(&[[8., 6.], [3., 12.], [8., 18.]]);
            line(&[[16., 6.], [21., 12.], [16., 18.]]);
            line(&[[14., 4.], [10., 20.]]);
        }
        Icon::ChevronDown => line(&[[6., 9.], [12., 15.], [18., 9.]]),
        Icon::Check => line(&[[5., 12.], [10., 17.], [20., 7.]]),
        Icon::Undo | Icon::Redo => {
            let mirror = matches!(icon, Icon::Redo);
            let a = |x: f32, y: f32| if mirror { [24.0 - x, y] } else { [x, y] };
            line(&[a(10., 4.), a(4., 10.), a(10., 16.)]);
            line(&[
                a(4., 10.),
                a(15., 10.),
                a(19., 12.),
                a(20., 15.),
                a(19., 19.),
            ]);
        }
        Icon::Picture => {
            outline(3., 3., 18., 18.);
            p.circle_stroke(at(8., 8.), 2.0 * unit, stroke);
            line(&[[4., 18.], [10., 12.], [14., 16.], [17., 13.], [20., 16.]]);
        }
        Icon::Settings => {
            for y in [6., 12., 18.] {
                line(&[[3., y], [21., y]]);
            }
            for (x, y) in [(8., 6.), (16., 12.), (10., 18.)] {
                p.circle_filled(at(x, y), 2.5 * unit, color);
            }
        }
        Icon::Globe => {
            p.circle_stroke(at(12., 12.), 9. * unit, stroke);
            line(&[[3., 12.], [21., 12.]]);
            line(&[
                [12., 3.],
                [8., 8.],
                [8., 16.],
                [12., 21.],
                [16., 16.],
                [16., 8.],
                [12., 3.],
            ]);
        }
        Icon::Plug => {
            outline(7., 8., 10., 7.);
            line(&[[9., 3.], [9., 8.]]);
            line(&[[15., 3.], [15., 8.]]);
            line(&[[12., 15.], [12., 21.]]);
        }
        Icon::Usb => {
            line(&[[12., 21.], [12., 3.], [9., 6.]]);
            line(&[[12., 3.], [15., 6.]]);
            line(&[[12., 15.], [6., 9.]]);
            line(&[[12., 12.], [18., 7.]]);
            p.circle_stroke(at(6., 8.), 1.8 * unit, stroke);
            outline(16., 4., 4., 4.);
        }
        Icon::Bluetooth => {
            line(&[
                [7., 7.],
                [17., 17.],
                [12., 21.],
                [12., 3.],
                [17., 7.],
                [7., 17.],
            ]);
        }
        Icon::Printer => {
            outline(3., 9., 18., 9.);
            outline(7., 3., 10., 6.);
            outline(7., 14., 10., 7.);
        }
        Icon::History => {
            p.circle_stroke(at(12., 12.), 8. * unit, stroke);
            line(&[[3., 4.], [3., 12.], [10., 12.]]);
            line(&[[12., 7.], [12., 12.], [16., 14.]]);
        }
        Icon::Crop => {
            line(&[[6., 3.], [6., 18.], [21., 18.]]);
            line(&[[3., 6.], [18., 6.], [18., 21.]]);
        }
        Icon::Palette => {
            p.circle_stroke(at(12., 12.), 9. * unit, stroke);
            for (x, y) in [(7., 10.), (10., 6.), (15., 7.), (18., 11.)] {
                p.circle_filled(at(x, y), 1.4 * unit, color);
            }
        }
        Icon::Contrast => {
            p.circle_stroke(at(12., 12.), 9. * unit, stroke);
            let mut pts = vec![at(12., 3.)];
            for i in 0..=12 {
                let a = std::f32::consts::PI * i as f32 / 12.;
                pts.push(at(12. + 9. * a.sin(), 12. - 9. * a.cos()));
            }
            p.add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
        }
        Icon::Info => {
            p.circle_stroke(at(12., 12.), 9. * unit, stroke);
            p.circle_filled(at(12., 7.), 1.3 * unit, color);
            line(&[[12., 11.], [12., 17.]]);
        }
        Icon::Monitor => {
            outline(3., 4., 18., 13.);
            line(&[[12., 17.], [12., 21.], [7., 21.], [17., 21.]]);
        }
    }
}
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, label: &str, enabled: bool) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (r, response) =
            ui.allocate_exact_size(egui::Vec2::splat(CONTROL_HEIGHT), egui::Sense::click());
        let v = ui.style().interact(&response);
        ui.painter().rect_filled(r, CONTROL_RADIUS, v.bg_fill);
        ui.painter()
            .rect_stroke(r, CONTROL_RADIUS, v.bg_stroke, egui::StrokeKind::Inside);
        paint_icon(
            ui,
            icon,
            egui::Rect::from_center_size(r.center(), egui::Vec2::splat(ICON_SIZE)),
            if ui.is_enabled() {
                ui.visuals().text_color()
            } else {
                muted(ui)
            },
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
        });
        response.on_hover_text(label)
    })
    .inner
}
// Shared sidebar component retained for optional sidebar layouts.
pub fn nav_item(ui: &mut egui::Ui, icon: Icon, label: &str, selected: bool) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), CONTROL_HEIGHT),
        egui::Sense::click(),
    );
    let fill = if selected {
        Some(ui.visuals().selection.bg_fill)
    } else if response.hovered() {
        Some(ui.visuals().widgets.hovered.bg_fill)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(r, CONTROL_RADIUS, fill);
    }
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(r.left() + 2., r.center().y),
                egui::vec2(3., 18.),
            ),
            2,
            raw_accent(ui),
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            r,
            CONTROL_RADIUS,
            egui::Stroke::new(1.0_f32, raw_accent(ui)),
            egui::StrokeKind::Inside,
        );
    }
    let color = ui.visuals().text_color();
    let center = egui::pos2(r.left() + SPACE_SM + ICON_SIZE / 2., r.center().y);
    paint_icon(
        ui,
        icon,
        egui::Rect::from_center_size(center, egui::Vec2::splat(ICON_SIZE)),
        if selected { accent(ui) } else { color },
    );
    ui.painter().text(
        egui::pos2(r.left() + SPACE_SM + ICON_SIZE + SPACE_SM, r.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(TYPE_BODY),
        color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    response
}
// Shared placeholder component retained for optional views.
#[allow(dead_code)]
pub fn picture_placeholder(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(2.0 * ICON_SIZE), egui::Sense::hover());
    paint_icon(ui, Icon::Picture, r, accent(ui));
}

/// Store only logical content size; native host centers the window on every open.
/// Registry reads happen once; writes happen only on closing an actually resized dialog.
#[derive(Default)]
pub struct SettingsGeometry {
    saved: Option<[f32; 4]>,
    initial: Option<[f32; 2]>,
    last: Option<[f32; 2]>,
}
impl SettingsGeometry {
    pub fn load() -> Self {
        let root = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let saved = root
            .open_subkey(REGISTRY)
            .and_then(|k| k.get_value::<String, _>("SettingsGeometry"))
            .ok()
            .and_then(|s| serde_json::from_str::<[f32; 4]>(&s).ok())
            .filter(|g| g[2..].iter().all(|v| v.is_finite()) && g[2] >= 320. && g[3] >= 220.);
        Self {
            saved,
            ..Default::default()
        }
    }
    // Legacy registry array stays readable; only the saved content size is used.
    pub fn defaults(&self) -> egui::Vec2 {
        let g = self.saved.unwrap_or([0., 0., 860., 560.]);
        egui::vec2(g[2].clamp(600., 1600.), g[3].clamp(380., 1200.))
    }
    pub fn observe(&mut self, content: egui::Vec2) {
        let value = [content.x, content.y];
        if !value.iter().all(|v| v.is_finite()) || value[0] < 320. || value[1] < 220. {
            return;
        }
        self.initial.get_or_insert(value);
        self.last = Some(value);
    }
    pub fn close(&mut self) -> std::io::Result<()> {
        let initial = self.initial.take();
        let last = self.last.take();
        if let (Some(a), Some(b)) = (initial, last) {
            if different(a, b) && self.saved.is_none_or(|s| different([s[2], s[3]], b)) {
                let value = [0., 0., b[0], b[1]];
                let encoded = serde_json::to_string(&value).map_err(std::io::Error::other)?;
                let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
                    .create_subkey(REGISTRY)?;
                key.set_value("SettingsGeometry", &encoded)?;
                self.saved = Some(value);
            }
        }
        Ok(())
    }
}
fn different(a: [f32; 2], b: [f32; 2]) -> bool {
    a.into_iter().zip(b).any(|(a, b)| (a - b).abs() > 1.)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_film_proportions_all_models() {
        use crate::protocol::ModelProfile::*;
        for (profile, fw, iw) in [
            (Sp1, 54., 46.),
            (Sp2, 54., 46.),
            (LinkMini, 54., 46.),
            (LinkMini3, 54., 46.),
            (LinkMiniPlus, 54., 46.),
            (LinkMiniUnknown, 54., 46.),
            (Sp3, 72., 62.),
            (LinkSquare, 72., 62.),
            (LinkSquareUnknown, 72., 62.),
            (LinkWide, 108., 99.),
            (LinkWide2, 108., 99.),
            (LinkWideUnknown, 108., 99.),
        ] {
            let (w, h) = profile.dimensions();
            let g = FilmGeometry::from_raster_aspect(w as f32 / h as f32);
            for scale in [0.5, 1., 2., 10.] {
                let (outer, pic) = g.rects(egui::pos2(10., 20.), 62. * scale);
                assert!((outer.width() / scale - fw).abs() < 0.001);
                assert!((outer.height() / scale - 86.).abs() < 0.001);
                assert!((pic.width() / scale - iw).abs() < 0.001);
                assert!((pic.height() / scale - 62.).abs() < 0.001);
                assert!(((pic.top() - outer.top()) / scale - 7.5).abs() < 0.001);
                assert!(((outer.bottom() - pic.bottom()) / scale - 16.5).abs() < 0.001);
            }
        }
    }
    #[test]
    fn tokens() {
        assert_eq!(CONTROL_HEIGHT, 34.);
        assert_eq!(CHECK_SIZE, 17.);
        assert_eq!(CHECK_CENTER_OFFSET_Y, 0.);
        assert_eq!(TYPE_META, 10.5);
        assert_eq!(SLIDER_HEIGHT, 22.);
        assert_eq!(SPACE_MD, 12.);
    }
    #[test]
    fn settings_size_ignores_legacy_position() {
        let mut g = SettingsGeometry {
            saved: Some([9000., -8000., 860., 560.]),
            ..Default::default()
        };
        assert_eq!(g.defaults(), egui::vec2(860., 560.));
        g.observe(egui::vec2(860., 560.));
        g.observe(egui::vec2(860., 560.));
        assert_eq!(g.initial, g.last);
        assert!(g.close().is_ok()); // unchanged size: no registry write
        assert_eq!(g.saved, Some([9000., -8000., 860., 560.]));
    }
    #[test]
    fn contrast_and_geometry() {
        assert_eq!(contrast(Color32::WHITE), Color32::BLACK);
        assert_eq!(contrast(Color32::BLACK), Color32::WHITE);
        assert!(!different([600., 400.], [600.5, 400.]));
        assert!(different([600., 400.], [610., 400.]));
    }
}

pub fn radio_value(
    ui: &mut egui::Ui,
    value: &mut bool,
    choice: bool,
    label: &str,
) -> egui::Response {
    let color = if ui.is_enabled() {
        ui.visuals().text_color()
    } else {
        muted(ui)
    };
    let galley = ui.painter().layout(
        label.to_owned(),
        egui::FontId::proportional(TYPE_BODY),
        color,
        (ui.available_width() - CHECK_SIZE - SPACE_MD).max(40.0),
    );
    let (r, mut response) = ui.allocate_exact_size(
        egui::vec2(
            CHECK_SIZE + SPACE_MD + galley.size().x,
            CONTROL_HEIGHT.max(galley.size().y + SPACE_XS),
        ),
        egui::Sense::click(),
    );
    if response.clicked() && *value != choice {
        *value = choice;
        response.mark_changed();
    }
    let selected = *value == choice;
    let accent = raw_accent(ui);
    let center = egui::pos2(
        r.left() + CHECK_SIZE / 2.,
        r.center().y + CHECK_CENTER_OFFSET_Y,
    );
    let fill = if selected {
        if ui.is_enabled() {
            accent
        } else {
            mix(ui.visuals().widgets.inactive.bg_fill, accent, 0.3)
        }
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    ui.painter().circle(
        center,
        CHECK_SIZE / 2.,
        fill,
        egui::Stroke::new(
            1.0_f32,
            if selected || response.has_focus() || response.hovered() {
                accent
            } else {
                ui.visuals().widgets.inactive.bg_stroke.color
            },
        ),
    );
    if selected {
        ui.painter().circle_filled(center, 3.0, contrast(fill));
    }
    if response.has_focus() {
        ui.painter().circle_stroke(
            center,
            CHECK_SIZE / 2. + 2.,
            egui::Stroke::new(1.0_f32, accent),
        );
    }
    ui.painter().galley(
        egui::pos2(
            r.left() + CHECK_SIZE + SPACE_MD,
            r.center().y - galley.size().y / 2.,
        ),
        galley,
        color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::RadioButton,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    response
}
pub fn compact_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = COMPACT_HEIGHT;
        ui.add(egui::Button::new(label))
    })
    .inner
}
pub fn warning(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(240, 190, 103)
    } else {
        Color32::from_rgb(138, 83, 12)
    }
}
pub fn success(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(105, 209, 155)
    } else {
        Color32::from_rgb(25, 112, 71)
    }
}

// Preferences are written only after an explicit user change.
pub fn read_bool(name: &str, default: bool) -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(REGISTRY)
        .and_then(|k| k.get_value::<u32, _>(name))
        .map(|v| v != 0)
        .unwrap_or(default)
}
pub fn bool_setting(
    ui: &mut egui::Ui,
    value: &mut bool,
    name: &str,
    label: &str,
) -> std::io::Result<()> {
    let old = *value;
    if checkbox(ui, value, label).changed() {
        let result = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(REGISTRY)
            .and_then(|(k, _)| k.set_value(name, &u32::from(*value)));
        if result.is_err() {
            *value = old;
        }
        result
    } else {
        Ok(())
    }
}

pub fn glyph(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    paint_icon(ui, icon, r, color);
}
/// Four equal slots across the header; the gaps are outside the slots.
pub fn wizard_tab_width(available: f32) -> f32 {
    ((available - SPACE_SM * (WIZARD_TAB_COUNT - 1) as f32) / WIZARD_TAB_COUNT as f32).max(1.0)
}
pub fn wizard_tab(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    width: f32,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (r, response) =
            ui.allocate_exact_size(egui::vec2(width, WIZARD_TAB_HEIGHT), egui::Sense::click());
        let on = ui
            .ctx()
            .animate_bool(response.id.with("selected"), selected);
        let color = if !enabled {
            muted(ui)
        } else if selected {
            accent(ui)
        } else {
            ui.visuals().text_color()
        };
        let fill = mix(
            ui.visuals().widgets.inactive.bg_fill,
            raw_accent(ui),
            on * 0.18
                + if response.hovered() && enabled {
                    0.06
                } else {
                    0.0
                },
        );
        ui.painter().rect_filled(r, CARD_RADIUS, fill);
        let border = if selected || response.has_focus() {
            raw_accent(ui)
        } else {
            ui.visuals().widgets.inactive.bg_stroke.color
        };
        ui.painter().rect_stroke(
            r,
            CARD_RADIUS,
            egui::Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        let galley = ui.painter().layout(
            label.to_owned(),
            egui::FontId::proportional(TYPE_BODY),
            color,
            (width - 2.0 * SPACE_SM).max(1.0),
        );
        let group_height = WIZARD_ICON_SIZE + SPACE_XS + galley.size().y;
        let top = r.center().y - group_height / 2.0;
        paint_icon(
            ui,
            icon,
            egui::Rect::from_center_size(
                egui::pos2(r.center().x, top + WIZARD_ICON_SIZE / 2.0),
                egui::Vec2::splat(WIZARD_ICON_SIZE),
            ),
            color,
        );
        ui.painter().galley(
            egui::pos2(
                r.center().x - galley.size().x / 2.0,
                top + WIZARD_ICON_SIZE + SPACE_XS,
            ),
            galley,
            color,
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, selected, label)
        });
        response
    })
    .inner
}
pub fn transport_tile(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (r, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 72.), egui::Sense::click());
        let progress = ui
            .ctx()
            .animate_bool(response.id.with("selected"), selected);
        let base = ui.visuals().widgets.inactive.bg_fill;
        let color = if enabled {
            ui.visuals().text_color()
        } else {
            muted(ui)
        };
        let fill = mix(
            base,
            raw_accent(ui),
            progress * 0.17 + if response.hovered() { 0.06 } else { 0. },
        );
        ui.painter().rect_filled(r, CARD_RADIUS, fill);
        ui.painter().rect_stroke(
            r,
            CARD_RADIUS,
            egui::Stroke::new(
                1.0_f32,
                if selected || response.has_focus() {
                    raw_accent(ui)
                } else {
                    ui.visuals().widgets.inactive.bg_stroke.color
                },
            ),
            egui::StrokeKind::Inside,
        );
        paint_icon(
            ui,
            icon,
            egui::Rect::from_center_size(
                egui::pos2(
                    r.left() + SPACE_LG + ICON_SIZE / 2.,
                    r.top() + SPACE_LG + ICON_SIZE / 2.,
                ),
                egui::Vec2::splat(ICON_SIZE),
            ),
            if selected { accent(ui) } else { color },
        );
        ui.painter().text(
            egui::pos2(r.left() + SPACE_MD, r.bottom() - SPACE_LG),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(TYPE_BODY),
            color,
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, selected, label)
        });
        response
    })
    .inner
}

/// Window/titlebar icon, same monochrome geometry as the tray resource.
pub(crate) fn app_icon(dark: bool) -> egui::IconData {
    static DARK: std::sync::OnceLock<egui::IconData> = std::sync::OnceLock::new();
    static LIGHT: std::sync::OnceLock<egui::IconData> = std::sync::OnceLock::new();
    let (cache, bytes) = if dark {
        (&DARK, include_bytes!("../assets/app-dark.png").as_slice())
    } else {
        (&LIGHT, include_bytes!("../assets/app-light.png").as_slice())
    };
    cache
        .get_or_init(|| {
            let img = image::load_from_memory(bytes)
                .expect("Bundled PNG icon")
                .into_rgba8();
            egui::IconData {
                width: img.width(),
                height: img.height(),
                rgba: img.into_raw(),
            }
        })
        .clone()
}
/// Independent Acrylic HWND, rather than a tinted in-client floating panel.
pub fn dialog_fill(ctx: &egui::Context, sidebar: bool) -> Color32 {
    let dark = ctx.style().visuals.dark_mode;
    let base = crate::glass::window_base(dark);
    let active = crate::gui::material(ctx);
    if !dark && active.material == crate::glass::Material::Acrylic {
        Color32::from_rgba_unmultiplied(
            base.r(),
            base.g(),
            base.b(),
            if sidebar { 235 } else { 220 },
        )
    } else {
        crate::glass::surface(base, active.material, sidebar)
    }
}
/// Screen coordinates in egui logical points. Clamp to the parent's monitor.
pub fn dialog_geometry(ctx: &egui::Context, requested: egui::Vec2) -> (egui::Pos2, egui::Vec2) {
    let root = ctx
        .input(|i| i.viewport().outer_rect)
        .unwrap_or(ctx.content_rect());
    let work = crate::gui::menus::work_area(root.center(), ctx.pixels_per_point());
    let size = egui::vec2(
        requested.x.min((work.width() - 32.).max(320.)),
        requested.y.min((work.height() - 64.).max(240.)),
    );
    let pos = root.center() - size * 0.5;
    (
        egui::pos2(
            pos.x
                .clamp(work.left(), (work.right() - size.x).max(work.left())),
            pos.y
                .clamp(work.top(), (work.bottom() - size.y - 32.).max(work.top())),
        ),
        size,
    )
}
pub fn dialog(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    size: egui::Vec2,
    open: &mut bool,
    scroll: bool,
    mut body: impl FnMut(&mut egui::Ui),
) {
    if !*open {
        return;
    }
    let (pos, size) = dialog_geometry(ctx, size);
    let viewport = egui::ViewportId::from_hash_of(("instax-dialog", id));
    let builder = egui::ViewportBuilder::default()
        .with_title(format!("Instax Desktop – {title}"))
        .with_position(pos)
        .with_inner_size(size)
        .with_min_inner_size([size.x.min(480.), size.y.min(320.)])
        .with_decorations(true)
        .with_taskbar(false)
        .with_maximize_button(false)
        .with_minimize_button(false)
        .with_resizable(true)
        .with_visible(true);
    ctx.show_viewport_immediate(viewport, builder, |child, _| {
        apply(child);
        if child.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            *open = false;
            return;
        }
        let fill = dialog_fill(child, false);
        egui::TopBottomPanel::bottom("dialog-footer")
            .frame(egui::Frame::new().fill(fill).inner_margin(SPACE_MD as i8))
            .show(child, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary(ui, crate::i18n::t("Zavřít"), true).clicked() {
                        *open = false;
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(fill).inner_margin(SPACE_LG as i8))
            .show(child, |ui| {
                if scroll {
                    egui::ScrollArea::vertical()
                        .id_salt("dialog-content")
                        .auto_shrink([false, false])
                        .show(ui, |ui| body(ui));
                } else {
                    body(ui);
                }
            });
    });
    if !*open {
        ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::Close);
    }
}
/// Nominal dimensions from Fujifilm film specifications, in mm.
/// Top/bottom placement approximated from official product artwork.
/// Physical window geometry is independent of the protocol raster.
#[derive(Clone, Copy, Debug)]
pub struct FilmGeometry {
    pub film_width: f32,
    pub film_height: f32,
    pub image_width: f32,
    pub image_height: f32,
    pub top: f32,
}
impl FilmGeometry {
    pub fn from_raster_aspect(aspect: f32) -> Self {
        let (film_width, image_width) = if aspect < 0.9 {
            (54., 46.)
        } else if aspect > 1.1 {
            (108., 99.)
        } else {
            (72., 62.)
        };
        Self {
            film_width,
            film_height: 86.,
            image_width,
            image_height: 62.,
            top: 7.5,
        }
    }
    pub fn aspect(self) -> f32 {
        self.image_width / self.image_height
    }
    pub fn margins(self) -> [f32; 3] {
        [
            (self.film_width - self.image_width) / 2. / self.image_height,
            self.top / self.image_height,
            (self.film_height - self.image_height - self.top) / self.image_height,
        ]
    }
    pub fn rects(self, origin: egui::Pos2, image_height: f32) -> (egui::Rect, egui::Rect) {
        let scale = image_height / self.image_height;
        let outer = egui::Rect::from_min_size(
            origin,
            egui::vec2(self.film_width * scale, self.film_height * scale),
        );
        let pic = egui::Rect::from_min_size(
            origin
                + egui::vec2(
                    (self.film_width - self.image_width) * 0.5 * scale,
                    self.top * scale,
                ),
            egui::vec2(self.image_width * scale, image_height),
        );
        (outer, pic)
    }
}
pub fn film_margins(raster_aspect: f32) -> [f32; 3] {
    FilmGeometry::from_raster_aspect(raster_aspect).margins()
}
/// Split like the Web Studio 1.6:1 workspace, with a readable bounded inspector.
pub fn editor_widths(width: f32) -> (f32, f32) {
    let width = (width - SPACE_MD).max(2.);
    let tools = (width / 2.6).clamp(280_f32.min(width * 0.48), 410_f32.min(width * 0.48));
    (width - tools, tools)
}
/// Equal-width review cards, independent of status messages and film aspect.
pub fn print_widths(width: f32) -> (f32, f32) {
    let half = (width - SPACE_MD).max(2.) / 2.;
    (half, half)
}
/// Fit the complete film (including its white margins and shadow) into the stage.
pub fn print_film_side(width: f32, height: f32, aspect: f32) -> f32 {
    let [margin, top, bottom] = film_margins(aspect);
    let physical = FilmGeometry::from_raster_aspect(aspect).aspect();
    ((width - SPACE_XS).max(1.) / (physical + 2. * margin))
        .min((height - SPACE_SM).max(1.) / (1. + top + bottom))
}
pub fn bounded_child(
    ui: &mut egui::Ui,
    id: &str,
    rect: egui::Rect,
    body: impl FnOnce(&mut egui::Ui),
) {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.set_width(rect.width());
    body(&mut child);
}
pub fn editor_tab(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    width: f32,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (r, response) = ui.allocate_exact_size(egui::vec2(width, 66.), egui::Sense::click());
        let on = ui
            .ctx()
            .animate_bool(response.id.with("selected"), selected);
        let color = if selected {
            accent(ui)
        } else {
            ui.visuals().text_color()
        };
        let fill = mix(
            ui.visuals().widgets.inactive.bg_fill,
            raw_accent(ui),
            on * 0.18 + if response.hovered() { 0.06 } else { 0. },
        );
        ui.painter().rect_filled(r, CONTROL_RADIUS, fill);
        if selected || response.has_focus() {
            ui.painter().rect_stroke(
                r,
                CONTROL_RADIUS,
                egui::Stroke::new(1.0_f32, raw_accent(ui)),
                egui::StrokeKind::Inside,
            );
        }
        let galley = ui.painter().layout(
            label.to_owned(),
            egui::FontId::proportional(TYPE_BODY),
            color,
            (width - 8.).max(1.),
        );
        let group_height = ICON_SIZE + SPACE_XS + galley.size().y;
        let top = r.center().y - group_height / 2.;
        paint_icon(
            ui,
            icon,
            egui::Rect::from_center_size(
                egui::pos2(r.center().x, top + ICON_SIZE / 2.),
                egui::Vec2::splat(ICON_SIZE),
            ),
            color,
        );
        ui.painter().galley(
            egui::pos2(
                r.center().x - galley.size().x / 2.,
                top + ICON_SIZE + SPACE_XS,
            ),
            galley,
            color,
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, selected, label)
        });
        response
    })
    .inner
}
pub fn preset_tile(
    ui: &mut egui::Ui,
    label: &str,
    texture: &egui::TextureHandle,
    width: f32,
    selected: bool,
) -> egui::Response {
    let (r, response) =
        ui.allocate_exact_size(egui::vec2(width, width + 30.), egui::Sense::click());
    ui.painter().rect_filled(
        r,
        CARD_RADIUS,
        if selected || response.hovered() {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().widgets.inactive.bg_fill
        },
    );
    let image = egui::Rect::from_min_size(
        r.min + egui::vec2(4., 4.),
        egui::Vec2::splat((width - 8.).max(1.)),
    );
    let size = texture.size_vec2();
    let factor = (image.width() / size.x).min(image.height() / size.y);
    let dest = egui::Rect::from_center_size(image.center(), size * factor);
    ui.painter().image(
        texture.id(),
        dest,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
        Color32::WHITE,
    );
    let color = ui.visuals().text_color();
    let galley = ui.painter().layout(
        label.to_owned(),
        egui::FontId::proportional(TYPE_META),
        color,
        (width - 6.).max(1.),
    );
    ui.painter().galley(
        egui::pos2(r.center().x - galley.size().x / 2., r.top() + width),
        galley,
        color,
    );
    ui.painter().rect_stroke(
        r,
        CARD_RADIUS,
        egui::Stroke::new(
            1.0_f32,
            if selected || response.has_focus() {
                raw_accent(ui)
            } else {
                ui.visuals().widgets.inactive.bg_stroke.color
            },
        ),
        egui::StrokeKind::Inside,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    response
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    #[test]
    fn wizard_navigation_four_equal_slots() {
        for available in [320.0, 600.0, 788.0, 1000.0, 1180.0, 1920.0, 3840.0] {
            let width = wizard_tab_width(available);
            assert!(width > 0.0);
            assert!((width * 4.0 + SPACE_SM * 3.0 - available).abs() < 0.01);
        }
        assert_eq!(wizard_tab_width(824.0), 200.0);
    }
    #[test]
    fn print_review_equal_columns_and_film_fit() {
        for width in [320., 600., 820., 1000., 1280., 1920.] {
            let (left, right) = print_widths(width);
            assert_eq!(left, right);
            assert!((left + SPACE_MD + right - width).abs() < 0.01);
            for height in [160., 320., 600., 900.] {
                for aspect in [0.75, 1., 1.5] {
                    let [margin, top, bottom] = film_margins(aspect);
                    let side = print_film_side(left, height, aspect);
                    assert!(side > 0.);
                    assert!(
                        side * (FilmGeometry::from_raster_aspect(aspect).aspect() + 2. * margin)
                            + SPACE_XS
                            <= left + 0.01
                    );
                    assert!(side * (1. + top + bottom) + SPACE_SM <= height + 0.01);
                }
            }
        }
    }
    #[test]
    fn editor_split_uses_available_width_without_content_growth() {
        for width in [320., 600., 820., 1000., 1280., 1920.] {
            let (left, right) = editor_widths(width);
            assert!(left >= right);
            assert!((left + SPACE_MD + right - width).abs() < 0.01);
            assert!(right <= 410.);
            if width >= 820. {
                assert!(right >= 280.);
            }
        }
    }
}
