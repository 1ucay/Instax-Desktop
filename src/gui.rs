use crate::i18n::t;
use egui::{Color32, RichText};
use std::path::PathBuf;
pub(crate) mod menus;
pub(crate) fn material_id(id: egui::ViewportId) -> egui::Id {
    egui::Id::new(("dx11-material", id))
}
pub(crate) fn material(ctx: &egui::Context) -> crate::glass::Active {
    ctx.data(|d| d.get_temp::<crate::glass::Active>(material_id(ctx.viewport_id())))
        .unwrap_or_default()
}
use crate::style::{
    self, CONTROL_HEIGHT, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS, TYPE_BODY, TYPE_TITLE,
    accent, muted, section, section_frame,
};
pub(crate) use crate::style::{apply as apply_style, install_fonts};

use crate::web::{Phase, Printer, WebServer};
use crate::{
    photo::{self, Adjustments, Crop},
    protocol::{self, Info, Target},
    worker::{self, Command, Event, Worker},
};
use image::RgbImage;
use std::{
    sync::{
        Arc,
        atomic::Ordering,
        mpsc::{Receiver, TryRecvError},
    },
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Connect,
    Edit,
    Print,
    History,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    Idle,
    Connecting,
    Refreshing,
    Printing,
    Power,
    Diagnostic,
}
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
struct EditState {
    crop: Crop,
    adjustments: Adjustments,
    angle: f32,
    finish: crate::fdia_auto::AutoRecipe,
}
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct SavedDraft {
    path: PathBuf,
    len: u64,
    modified: std::time::SystemTime,
    edit: EditState,
}
impl SavedDraft {
    fn from_doc(doc: &Document) -> Option<Self> {
        let m = std::fs::metadata(&doc.path).ok()?;
        if !doc.path.is_absolute() || !m.is_file() {
            return None;
        }
        Some(Self {
            path: doc.path.clone(),
            len: m.len(),
            modified: m.modified().ok()?,
            edit: doc.state(),
        })
    }
    fn valid(&self) -> bool {
        std::fs::metadata(&self.path).is_ok_and(|m| {
            m.is_file() && m.len() == self.len && m.modified().ok() == Some(self.modified)
        }) && self.edit.angle.is_finite()
            && self.edit.crop.zoom.is_finite()
            && self.edit.crop.x.is_finite()
            && self.edit.crop.y.is_finite()
            && self.edit.finish.validate().is_ok()
    }
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct EverydayPrefs {
    aliases: std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing)]
    cost: f64,
    #[serde(skip_serializing)]
    currency: String,
    manual_prices: std::collections::BTreeMap<String, f64>,
    restore_draft: bool,
}
impl EverydayPrefs {
    fn read() -> Self {
        let mut p: Self = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Instax Desktop")
            .ok()
            .and_then(|k| k.get_value::<String, _>("EverydayPrefs").ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        p.migrate_prices();
        p.aliases.retain(|k, v| {
            k.len() == 64
                && k.bytes().all(|c| c.is_ascii_hexdigit())
                && v.chars().count() <= 48
                && !v.chars().any(char::is_control)
        });
        p
    }
    fn migrate_prices(&mut self) {
        self.manual_prices.retain(|c, n| {
            matches!(c.as_str(), "CZK" | "EUR" | "USD" | "GBP")
                && n.is_finite() && *n > 0. && *n <= 100000.
        });
        // Never reinterpret a price in another currency during migration.
        if self.cost.is_finite() && self.cost > 0. && self.cost <= 100000. {
            if matches!(self.currency.as_str(), "CZK" | "EUR" | "USD" | "GBP") {
                self.manual_prices.entry(self.currency.clone()).or_insert(self.cost);
            } else if self.currency.is_empty() {
                // Older preferences did not specify a currency.
                self.manual_prices.entry(crate::i18n::language().currency().into()).or_insert(self.cost);
            }
        }
        self.cost = 0.;
        self.currency.clear();
    }
    fn manual_cost(&self, currency: &str) -> f64 {
        self.manual_prices.get(currency).copied().unwrap_or(0.)
    }
    fn set_manual_cost(&mut self, currency: &str, amount: f64) {
        if amount.is_finite() && amount > 0. && amount <= 100000. {
            self.manual_prices.insert(currency.to_owned(), amount);
        } else {
            self.manual_prices.remove(currency);
        }
    }
    fn effective_cost(&self, profile: protocol::ModelProfile) -> (f64, &'static str, bool) {
        let currency = crate::i18n::language().currency();
        let manual = self.manual_cost(currency);
        if manual > 0. { return (manual, currency, false); }
        (crate::film_prices::estimate(profile, currency).unwrap_or(0.), currency, true)
    }
    fn save(&self) -> anyhow::Result<()> {
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(r"Software\Instax Desktop")?
            .0
            .set_value("EverydayPrefs", &serde_json::to_string(self)?)?;
        Ok(())
    }
}
#[cfg(test)]
mod everyday_price_tests {
    use super::EverydayPrefs;

    #[test]
    fn legacy_price_keeps_its_currency() {
        let mut prefs: EverydayPrefs = serde_json::from_str(r#"{"cost":24,"currency":"CZK"}"#).unwrap();
        prefs.migrate_prices();
        assert_eq!(prefs.manual_cost("CZK"), 24.);
        assert_eq!(prefs.manual_cost("USD"), 0.);
        prefs.set_manual_cost("USD", 1.25);
        let stored = serde_json::to_string(&prefs).unwrap();
        let mut restored: EverydayPrefs = serde_json::from_str(&stored).unwrap();
        restored.migrate_prices();
        assert_eq!(restored.manual_cost("CZK"), 24.);
        assert_eq!(restored.manual_cost("USD"), 1.25);
        restored.set_manual_cost("CZK", 0.);
        assert_eq!(restored.manual_cost("CZK"), 0.);
        assert_eq!(restored.manual_cost("USD"), 1.25);
    }
}
fn draft_key() -> Option<winreg::RegKey> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey(r"Software\Instax Desktop")
        .ok()
        .map(|x| x.0)
}
struct Document {
    queued_target: Option<String>,
    queued_source: Option<&'static str>,
    queued_route: Option<crate::virtual_printer::Route>,
    finish: crate::fdia_auto::AutoRecipe,
    finish_analysis: Option<crate::fdia_auto::Analysis>,
    wb_notice: Option<&'static str>,
    compare: bool,
    original_texture: egui::TextureHandle,
    histogram: [[u32; 256]; 3],
    histogram_key: Option<(EditState, u32, u32)>,
    grid: bool,
    exact_crop: bool,
    angle: f32,
    undo: Vec<EditState>,
    redo: Vec<EditState>,
    gesture: bool,
    path: PathBuf,
    image: Arc<RgbImage>,
    texture: egui::TextureHandle,
    preview: RgbImage,
    editor_tab: u8,
    preset_key: Option<(Crop, f32, u32, u32)>,
    preset_textures: Vec<egui::TextureHandle>,
    research_crop: Option<(Crop, f32, u32, u32, Arc<RgbImage>)>,
    crop_drag: Option<(Crop, egui::Pos2, Option<(bool, bool)>)>,
    crop: Crop,
    adjustments: Adjustments,
    print_stats: photo::PrintStats,
    final_image: Option<Arc<RgbImage>>,
    final_texture: Option<egui::TextureHandle>,
}
impl Document {
    fn new(ctx: &egui::Context, path: PathBuf, img: RgbImage) -> Self {
        let preview = if img.width().max(img.height()) > 1600 {
            {
                let scale = 1600.0 / img.width().max(img.height()) as f32;
                image::imageops::thumbnail(
                    &img,
                    (img.width() as f32 * scale).round().max(1.) as u32,
                    (img.height() as f32 * scale).round().max(1.) as u32,
                )
            }
        } else {
            img.clone()
        };
        let texture = ctx.load_texture(
            "photo",
            egui::ColorImage::from_rgb(
                [preview.width() as usize, preview.height() as usize],
                preview.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        );
        let original_texture = ctx.load_texture(
            "photo-original",
            egui::ColorImage::from_rgb(
                [preview.width() as usize, preview.height() as usize],
                preview.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        );
        Self {
            queued_target: None,
            queued_source: None,
            queued_route: None,
            finish: Default::default(),
            finish_analysis: None,
            wb_notice: None,
            compare: false,
            original_texture,
            histogram: [[0; 256]; 3],
            histogram_key: None,
            grid: true,
            exact_crop: false,
            angle: 0.,
            undo: Vec::new(),
            redo: Vec::new(),
            gesture: false,
            path,
            image: Arc::new(img),
            texture,
            preview,
            editor_tab: 0,
            preset_key: None,
            preset_textures: Vec::new(),
            research_crop: None,
            crop_drag: None,
            crop: Crop::default(),
            adjustments: Adjustments::default(),
            print_stats: photo::PrintStats::default(),
            final_image: None,
            final_texture: None,
        }
    }
    fn state(&self) -> EditState {
        EditState {
            crop: self.crop,
            adjustments: self.adjustments,
            angle: self.angle,
            finish: self.finish,
        }
    }
    fn set_angle(&mut self, angle: f32) {
        let angle = if !angle.is_finite() {
            0.
        } else if (-180.0..=180.0).contains(&angle) {
            angle
        } else {
            (angle + 180.).rem_euclid(360.) - 180.
        };
        if self.angle != angle {
            self.angle = angle;
            self.exact_crop = false;
            self.crop_drag = None;
            self.histogram_key = None;
            self.final_image = None;
            self.final_texture = None;
        }
    }
    fn rotate(&mut self, right: bool) {
        self.set_angle(self.angle + if right { 90. } else { -90. });
    }
    fn sample_crop(&self, w: u32, h: u32) -> RgbImage {
        if self.angle == 0. {
            self.crop.render_for(&self.preview, w, h)
        } else {
            photo::studio_crop(&self.preview, self.crop, w, h, self.angle, false, false)
        }
    }
    fn sample_analysis(&self, profile: protocol::ModelProfile) -> RgbImage {
        let (w, h) = profile.dimensions();
        let scale = 256. / w.max(h) as f32;
        self.sample_crop(
            (w as f32 * scale).round().max(1.) as u32,
            (h as f32 * scale).round().max(1.) as u32,
        )
    }
    fn research_source(&mut self, profile: protocol::ModelProfile) {
        if self.angle == 0. {
            self.research_crop = None;
            return;
        }
        let (w, h) = profile.dimensions();
        let key = (self.crop, self.angle, w, h);
        if !self
            .research_crop
            .as_ref()
            .is_some_and(|(crop, angle, w, h, _)| (*crop, *angle, *w, *h) == key)
        {
            let scale = 1600.0_f32 / w.max(h) as f32;
            let (w2, h2) = (
                (w as f32 * scale).round().max(1.) as u32,
                (h as f32 * scale).round().max(1.) as u32,
            );
            let image =
                photo::studio_crop(&self.image, self.crop, w2, h2, self.angle, false, false);
            self.research_crop = Some((key.0, key.1, key.2, key.3, Arc::new(image)));
        }
    }
    fn record(&mut self, before: EditState, held: bool) {
        if self.state() != before {
            if !self.gesture {
                if self.undo.len() >= 60 {
                    self.undo.remove(0);
                }
                self.undo.push(before);
            }
            self.redo.clear();
            self.gesture = held;
        } else if !held {
            self.gesture = false;
        }
    }
    fn history(&mut self, _ctx: &egui::Context, redo: bool) {
        let next = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(next) = next {
            let current = self.state();
            if redo {
                self.undo.push(current);
            } else {
                self.redo.push(current);
            }
            self.set_angle(next.angle);
            self.crop = next.crop;
            self.adjustments = next.adjustments;
            self.finish = next.finish;
            self.gesture = false;
            self.crop_drag = None;
            self.wb_notice = None;
            self.update_preview();
        }
    }
    fn update_preview(&mut self) {
        let preview = self.adjustments.apply(self.preview.clone());
        self.histogram_key = None;
        self.texture.set(
            egui::ColorImage::from_rgb(
                [preview.width() as usize, preview.height() as usize],
                preview.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        );
        self.final_image = None;
        self.final_texture = None;
    }
    fn prepare_print(
        &mut self,
        ctx: &egui::Context,
        profile: protocol::ModelProfile,
    ) -> anyhow::Result<()> {
        self.final_image = None;
        self.final_texture = None;
        self.finish_analysis = None;
        let prepared = photo::prepare_rotated(
            &self.image,
            self.crop,
            self.adjustments,
            profile,
            self.finish,
            self.angle,
        )?;
        self.finish_analysis = prepared.analysis;
        let img = prepared.image;
        self.print_stats = photo::PrintStats::from_image(&img);
        self.final_texture = Some(ctx.load_texture(
            "print-final",
            egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw()),
            egui::TextureOptions::LINEAR,
        ));
        self.final_image = Some(Arc::new(img));
        Ok(())
    }
    fn uv(&self, profile: protocol::ModelProfile) -> egui::Rect {
        let (w, h) = (self.image.width(), self.image.height());
        let (tw, th) = profile.dimensions();
        let (x, y, cw, ch) = self.crop.rect_for(w, h, tw, th);
        egui::Rect::from_min_max(
            egui::pos2(x as f32 / w as f32, y as f32 / h as f32),
            egui::pos2((x + cw) as f32 / w as f32, (y + ch) as f32 / h as f32),
        )
    }
    fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}
#[derive(Clone)]
enum PrinterAction { Refresh(String), Remove(String), RemoveAll }
pub(crate) struct App {
    everyday: EverydayPrefs,
    saved_draft: Option<SavedDraft>,
    restore_pending: Option<SavedDraft>,
    draft_due: Option<(SavedDraft, std::time::Instant)>,
    draft_checked: std::time::Instant,
    queue_open: bool,
    clipboard_notice: Option<String>,
    clipboard_sequence: u32,
    clipboard_image: bool,
    prepared_queue: crate::web::SharedQueue,
    alias_edit: String,
    alias_target: Option<String>,
    ipp_enabled: bool,
    ipp: Option<crate::virtual_printer::VirtualPrinter>,
    ipp_error: Option<String>,
    ipp_inbox: Option<crate::virtual_printer::Document>,
    ipp_active: Option<crate::virtual_printer::Document>,
    ipp_page: usize,
    ipp_focus: bool,
    ipp_confirm: Option<PrinterAction>,
    ipp_latency: Option<String>,
    wake_check_rx: Option<Receiver<Result<String, String>>>,
    wake_check_started: bool,
    usb_selected: Option<[u8; 32]>,
    device_return: Option<Step>,
    usb_seen: Vec<(protocol::UsbDevice, Info)>,
    usb_scan_at: std::time::Instant,
    usb_scan_running: bool,
    usb_keys: Vec<[u8; 32]>,
    wake_status: String,
    wake_rx: Option<Receiver<Result<String, String>>>,
    language_open: bool,
    auto_search: bool,
    next_search: std::time::Instant,
    connection_details: bool,
    connection_tab: u8,
    settings_page: usize,
    settings_geometry: style::SettingsGeometry,
    settings_error: Option<String>,
    offline_profile: protocol::ModelProfile,
    editor_fullscreen: bool,
    lut_studio: crate::lut_studio::Studio,
    profile_studio: crate::profile_studio::Studio,
    history: crate::history::Shared,
    history_job: Option<String>,
    history_open: bool,
    history_confirm_clear: bool,
    history_preview: Option<(String, egui::TextureHandle)>,
    history_gallery: std::collections::BTreeMap<String, egui::TextureHandle>,
    history_gallery_page: usize,
    history_gallery_selected: Option<String>,
    step: Step,
    job: Job,
    worker: Worker,
    info: Option<Info>,
    online: bool,
    web_server: Option<WebServer>,
    web_open: bool,
    web_port: String,
    web_lan: bool,
    web_error: Option<String>,
    web_job: Option<u64>,
    web_notice: Option<String>,
    show_pin: bool,
    address: String,
    pin: String,
    transport: protocol::Transport,
    doc: Option<Document>,
    loading: Option<Receiver<Result<(PathBuf, RgbImage), String>>>,
    power_config: Option<protocol::PowerConfig>,
    power_error: Option<String>,
    confirm_off: bool,
    off_after: bool,
    error: Option<String>,
    // Transport failures belong to connection UI, never the photo editor.
    connection_error: Option<String>,
    diagnostics: String,
    show_diagnostics: bool,
    probe_report: Option<protocol::ProbeReport>,
    probe_error: Option<String>,
    diagnostic_tab: bool,
    wake_ack_at: Option<std::time::Instant>,
    route_result: Option<String>,
    progress: f32,
    status: String,
    printed: bool,
    uncertain: bool,
    pub(crate) keep_awake: bool,
    wake_ack: bool,
    pub(crate) tray_available: bool,
    pub(crate) minimize_to_tray: bool,
    pub(crate) close_to_tray: bool,
    firmware_open: bool,
    share_plan: Option<crate::share_live::Plan>,
    share_message: Option<String>,
    share_confirm: bool,
    share_pending: bool,
    share_busy: bool,
    share_progress: f32,
    firmware_rx: Option<Receiver<Result<Vec<crate::firmware::Report>, String>>>,
    firmware_result: Option<Result<Vec<crate::firmware::Report>, String>>,
    research_rx: Option<Receiver<Result<String, String>>>,
    research_result: Option<Result<String, String>>,
    firmware_download: Option<Arc<crate::firmware_online::Progress>>,
    serial_candidates: Vec<crate::link_serial::Candidate>,
    serial_report: Option<String>,
    serial_test_consent: bool,
    ble_candidates: Vec<crate::ble::Candidate>,
    selected_ble: Option<String>,
    ble_scan_error: Option<String>,
    confirm_dry_run: bool,
    wifi: Vec<crate::wifi::Network>,
    selected_wifi: Option<crate::wifi::Network>,
    target_set: bool,
    auto_wifi: bool,
    wifi_rx: Option<Receiver<anyhow::Result<Vec<crate::wifi::Network>>>>,
}
impl App {
    pub(crate) fn new(ctx: &egui::Context) -> Self {
        crate::i18n::init();
        crate::film_prices::init();
        let everyday = EverydayPrefs::read();
        let saved_draft = if everyday.restore_draft {
            draft_key()
                .and_then(|k| k.get_value::<String, _>("PhotoDraft").ok())
                .and_then(|s| serde_json::from_str::<SavedDraft>(&s).ok())
                .filter(SavedDraft::valid)
        } else {
            None
        };
        let mut app = Self {
            everyday,
            saved_draft,
            restore_pending: None,
            draft_due: None,
            draft_checked: std::time::Instant::now(),
            queue_open: false,
            clipboard_notice: None,
            clipboard_sequence: u32::MAX,
            clipboard_image: false,
            prepared_queue: Default::default(),
            alias_edit: String::new(),
            alias_target: None,
            ipp_enabled: style::read_bool("WindowsPrinter", true),
            ipp: None,
            ipp_error: None,
            ipp_inbox: None,
            ipp_active: None,
            ipp_page: 0,
            ipp_focus: false,
            ipp_confirm: None,
            ipp_latency: None,
            wake_check_rx: None,
            wake_check_started: false,
            usb_selected: None,
            device_return: None,
            usb_seen: Vec::new(),
            usb_scan_at: std::time::Instant::now(),
            usb_scan_running: false,
            usb_keys: Vec::new(),
            wake_status: String::new(),
            wake_rx: None,
            language_open: false,
            auto_search: true,
            next_search: std::time::Instant::now(),
            connection_details: false,
            connection_tab: 0,
            settings_page: 0,
            settings_geometry: style::SettingsGeometry::load(),
            settings_error: None,
            offline_profile: protocol::ModelProfile::Sp3,
            editor_fullscreen: false,
            lut_studio: Default::default(),
            profile_studio: Default::default(),
            history: crate::history::History::shared(),
            history_job: None,
            history_open: false,
            history_confirm_clear: false,
            history_preview: None,
            history_gallery: Default::default(),
            history_gallery_page: 0,
            history_gallery_selected: None,
            serial_candidates: Vec::new(),
            serial_report: None,
            serial_test_consent: false,
            firmware_open: false,
            share_plan: None,
            share_message: None,
            share_confirm: false,
            share_pending: crate::share_live::pending(),
            share_busy: false,
            share_progress: 0.,
            firmware_rx: None,
            firmware_result: None,
            research_rx: None,
            research_result: None,
            firmware_download: None,
            ble_candidates: Vec::new(),
            selected_ble: None,
            ble_scan_error: None,
            confirm_dry_run: false,
            web_server: None,
            web_open: false,
            web_port: "8787".into(),
            web_lan: false,
            web_error: None,
            web_job: None,
            web_notice: None,
            show_pin: false,
            step: Step::Connect,
            job: Job::Idle,
            worker: Worker::new(ctx.clone()),
            info: None,
            online: false,
            address: protocol::DEFAULT_ADDRESS.into(),
            pin: "1111".into(),
            transport: protocol::Transport::Auto,
            doc: None,
            loading: None,
            power_config: None,
            power_error: None,
            confirm_off: false,
            off_after: false,
            error: None,
            connection_error: None,
            diagnostics: String::new(),
            show_diagnostics: false,
            probe_report: None,
            probe_error: None,
            diagnostic_tab: false,
            wake_ack_at: None,
            route_result: None,
            progress: 0.,
            status: "Připraveno".into(),
            printed: false,
            uncertain: false,
            keep_awake: false,
            wake_ack: false,
            tray_available: false,
            minimize_to_tray: style::read_bool("MinimizeToTray", true),
            close_to_tray: style::read_bool("CloseToTray", true),
            wifi: Vec::new(),
            selected_wifi: None,
            target_set: false,
            auto_wifi: false,
            wifi_rx: None,
        };
        let review = app.history.lock().unwrap().review_required();
        let warning = app.history.lock().unwrap().warning.is_some();
        app.uncertain = review;
        if app.share_pending {
            app.auto_search = false;
            app.firmware_open = true;
        } else if !review {
            app.connect(false);
        }
        app.history_open = review || warning;
        if !crate::windows_wake::background() { app.check_wake_task(ctx); }
        app
    }
    pub(crate) fn open_diagnostics(&mut self) {
        self.show_diagnostics = true;
    }
    fn check_wake_task(&mut self, ctx: &egui::Context) {
        if self.wake_check_started || self.wake_rx.is_some() || self.wake_check_rx.is_some() { return; }
        self.wake_check_started = true;
        let (tx, rx) = std::sync::mpsc::channel();
        self.wake_check_rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::windows_wake::check_task().map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
    }
    fn ipp_start(&mut self, ctx: &egui::Context) {
        if self.ipp_enabled && self.ipp.is_none() && self.ipp_error.is_none() {
            match crate::virtual_printer::VirtualPrinter::start(ctx.clone()) {
                Ok(server) => self.ipp = Some(server),
                Err(e) => self.ipp_error = Some(format!("{e:#}")),
            }
        }
    }
    fn ipp_tick(&mut self, ctx: &egui::Context) {
        self.ipp_start(ctx);
        if self.job == Job::Idle
            && !self.uncertain
            && !self.share_pending
            && !self.share_busy
            && !self.web_server.as_ref().is_some_and(|s| s.active())
            && !self.usb_scan_running
            && std::time::Instant::now() >= self.usb_scan_at
        {
            self.usb_scan_at = std::time::Instant::now() + Duration::from_secs(8);
            let keys = protocol::usb_devices()
                .unwrap_or_default()
                .into_iter()
                .map(|d| d.key)
                .collect::<Vec<_>>();
            self.usb_seen.retain(|(d, _)| keys.contains(&d.key));
            if self.ipp_active.is_none() && self.usb_selected.is_some_and(|k| !keys.contains(&k)) {
                self.usb_selected = None;
            }
            let missing = keys
                .iter()
                .any(|k| !self.usb_seen.iter().any(|(d, _)| &d.key == k));
            if keys != self.usb_keys || missing {
                self.usb_keys = keys;
                self.usb_scan_at = std::time::Instant::now() + Duration::from_secs(30);
                self.usb_scan_running = self.worker.tx.send(Command::DiscoverUsb).is_ok();
            }
        }
        if let Some(rx) = &self.wake_check_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.wake_check_rx = None;
                    if self.wake_rx.is_none() {
                        self.wake_status = match r.as_deref() {
                            Ok("current") => local_format!("Automatické spouštění: aktuální EXE.", "Automatic startup: current EXE.", "Autostart: aktuelle EXE."),
                            Ok("stale") => local_format!("Automatické spouštění odkazuje na starou verzi nebo má neúplné spouštěče. Zapněte je znovu.", "Automatic startup points to an old version or incomplete triggers. Enable it again.", "Autostart verweist auf eine alte Version oder unvollständige Trigger. Erneut aktivieren."),
                            Ok("missing" | "disabled") => local_format!("Automatické spouštění vypnuto.", "Automatic startup disabled.", "Automatischer Start deaktiviert."),
                            _ => local_format!("Stav automatického spouštění se nepodařilo ověřit.", "Could not verify automatic startup.", "Autostart konnte nicht geprüft werden."),
                        };
                    }
                }
                Err(TryRecvError::Disconnected) => self.wake_check_rx = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.wake_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.wake_rx = None;
                    self.wake_status = match r {
                        Ok(v) if v.contains("disabled") => local_format!(
                            "Automatické spouštění vypnuto.",
                            "Automatic startup disabled.",
                            "Automatischer Start deaktiviert."
                        ),
                        Ok(_) => local_format!(
                            "Automatické spouštění zapnuto.",
                            "Automatic startup enabled.",
                            "Automatischer Start aktiviert."
                        ),
                        Err(e) => {
                            self.diagnostics
                                .push_str(&format!("\nWindows startup: {e}\n"));
                            local_format!(
                                "Automatické spouštění se nepodařilo nastavit. Potvrďte oprávnění správce a zkuste znovu.",
                                "Could not configure automatic startup. Approve administrator access and retry.",
                                "Automatischer Start konnte nicht eingerichtet werden. Administratorzugriff bestätigen und erneut versuchen."
                            )
                        }
                    };
                }
                Err(TryRecvError::Disconnected) => {
                    self.wake_rx = None;
                    self.wake_status = local_format!(
                        "Operace přerušena.",
                        "Operation interrupted.",
                        "Vorgang unterbrochen."
                    );
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(server) = self.ipp.as_mut() {
            server.tick(ctx);
            if server.take_arrival() {
                self.ipp_focus = true;
                ctx.request_repaint();
            }
            if self.online {
                if let Some(route) = self
                    .info
                    .as_ref()
                    .and_then(crate::virtual_printer::Route::from_info)
                {
                    server.offer(route, ctx, false);
                }
            }
            for (device, info) in &self.usb_seen {
                if let Some(route) = crate::virtual_printer::Route::from_usb(info, device) {
                    server.offer(route, ctx, false);
                }
            }
        }
        if self.job != Job::Idle
            || self.loading.is_some()
            || self.uncertain
            || self.share_pending
            || self.share_busy
            || self.web_server.as_ref().is_some_and(|s| s.active())
        {
            return;
        }
        if self.ipp_inbox.is_none() {
            if let Some(job) = self.ipp.as_ref().and_then(|s| s.take()) {
                self.ipp_inbox = Some(job);
                if self.doc.is_none() || self.printed || self.step != Step::Print {
                    self.step = Step::Edit;
                }
                self.ipp_focus = true;
                ctx.request_repaint();
            }
        }
        if self.ipp_inbox.is_some() && (self.doc.is_none() || self.printed) {
            self.ipp_open(ctx);
        }
    }
    fn ipp_open(&mut self, ctx: &egui::Context) {
        if let Some(job) = self.ipp_inbox.take() {
            let ipp_ms = job.received_at.elapsed().as_millis();
            let spool_ms = job.submitted_at.and_then(|t| std::time::SystemTime::now().duration_since(t).ok()).map(|d| d.as_millis());
            self.ipp_latency = Some(match spool_ms {
                Some(ms) => format!("Windows spooler → editor: {ms} ms; IPP job → editor: {ipp_ms} ms"),
                None => format!("Windows submission time unavailable; IPP job → editor: {ipp_ms} ms"),
            });
            self.ipp_active = Some(job);
            self.ipp_page = 0;
            self.ipp_load_page(ctx);
            self.ipp_select_target();
        }
    }
    fn ipp_load_page(&mut self, ctx: &egui::Context) {
        let Some(job) = self.ipp_active.as_ref() else {
            return;
        };
        let Some(page) = job.pages.get(self.ipp_page) else {
            return;
        };
        let profile = job
            .route
            .as_ref()
            .and_then(|r| r.profile())
            .unwrap_or_else(|| {
                if self.online {
                    self.profile()
                } else {
                    self.offline_profile
                }
            });
        self.offline_profile = profile;
        let (w, h) = profile.dimensions();
        let image = crate::virtual_printer::editor_page(page, w, h, job.route.is_some());
        let name = format!(
            "{} · {}",
            job.name
                .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_"),
            self.ipp_page + 1
        );
        self.doc = Some(Document::new(ctx, PathBuf::from(name), image));
        self.step = Step::Edit;
        self.printed = false;
        self.error = None;
        self.progress = 0.;
        self.status = local_format!(
            "Dokument z Windows připraven",
            "Windows document ready",
            "Windows-Dokument bereit"
        );
        crate::desktop::trace(&format!(
            "IPP canvas: page {} / {} ({}x{})",
            self.ipp_page + 1,
            job.pages.len(),
            page.width(),
            page.height()
        ));
    }
    pub(crate) fn take_ipp_focus(&mut self) -> bool {
        std::mem::take(&mut self.ipp_focus)
    }
    fn ipp_matches(&self) -> bool {
        if let Some(doc) = self.doc.as_ref() {
            if let Some(id) = &doc.queued_target {
                if !self.online
                    || self.info.as_ref().and_then(|i| i.identity()).as_ref() != Some(id)
                {
                    return false;
                }
                if let Some(route) = &doc.queued_route {
                    if !self.info.as_ref().is_some_and(|i| {
                        route.matches(i, crate::virtual_printer::Route::usb_key(i))
                    }) {
                        return false;
                    }
                }
            }
        }
        self.ipp_active
            .as_ref()
            .and_then(|j| j.route.as_ref())
            .is_none_or(|r| {
                self.online
                    && self
                        .info
                        .as_ref()
                        .is_some_and(|i| r.matches(i, crate::virtual_printer::Route::usb_key(i)))
            })
    }
    fn ipp_select_target(&mut self) {
        if self.ipp_matches() {
            return;
        }
        let key = self
            .ipp_active
            .as_ref()
            .and_then(|j| j.route.as_ref())
            .and_then(|r| r.usb_key);
        if let Some(key) = key {
            if protocol::usb_for_key(key).is_ok()
                && self.job == Job::Idle
                && !self.share_pending
                && !self.uncertain
            {
                self.usb_selected = Some(key);
                self.transport = protocol::Transport::Usb;
                self.connect(false);
                self.step = Step::Edit;
            }
        }
    }
    fn devices(&self) -> Vec<crate::web::Device> {
        use crate::web::Device;
        let active = self
            .info
            .as_ref()
            .filter(|_| self.online)
            .and_then(|i| i.identity());
        let from_info = |i: &Info| -> Option<Device> {
            let id = i.identity()?;
            let transport = if i.usb_key.is_some() {
                "usb"
            } else if i.ble_key.is_some() {
                "ble"
            } else {
                "wifi"
            };
            let name = format!("INSTAX {}", i.model);
            Some(Device {
                id: id.clone(),
                name,
                model: Some(i.model.clone()),
                transport,
                connection: i.connection.clone(),
                active: active.as_ref() == Some(&id),
                verified: true,
                film: Some(i.film),
                battery_level: Some(i.battery_level()),
                charging: Some(i.charging()),
            })
        };
        let mut out = std::collections::BTreeMap::new();
        for (_, i) in &self.usb_seen {
            if let Some(d) = from_info(i) {
                out.insert(d.id.clone(), d);
            }
        }
        for b in &self.ble_candidates {
            let id = protocol::device_id("ble", b.id.as_bytes());
            let name = if b.name.is_empty() {
                "INSTAX Bluetooth".into()
            } else {
                b.name.clone()
            };
            out.insert(
                id.clone(),
                Device {
                    id,
                    name,
                    model: None,
                    transport: "ble",
                    connection: "Bluetooth LE".into(),
                    active: false,
                    verified: false,
                    film: None,
                    battery_level: None,
                    charging: None,
                },
            );
        }
        if let Some(i) = self.info.as_ref().filter(|_| self.online) {
            if let Some(d) = from_info(i) {
                out.insert(d.id.clone(), d);
            }
        }
        let mut list = out.into_values().collect::<Vec<_>>();
        for d in &mut list {
            if let Some(name) = self.everyday.aliases.get(&d.id) {
                d.name = name.clone();
            }
        }
        let names = list.iter().map(|d| d.name.clone()).collect::<Vec<_>>();
        for d in &mut list {
            if names.iter().filter(|n| **n == d.name).count() > 1 {
                d.name = format!("{} ({})", d.name, &d.id[..8]);
            }
        }
        list.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.cmp(&b.name)));
        list
    }
    fn can_select_device(&self) -> bool {
        self.job == Job::Idle
            && !self.uncertain
            && !self.share_pending
            && !self.share_busy
            && !self.usb_scan_running
            && !self.web_server.as_ref().is_some_and(|s| s.active())
    }
    fn select_device(&mut self, id: &str) {
        if !self.can_select_device() {
            return;
        }
        if self.online && self.info.as_ref().and_then(|i| i.identity()).as_deref() == Some(id) {
            return;
        }
        let usb = self
            .usb_seen
            .iter()
            .find(|(d, _)| protocol::device_id("usb", &d.key) == id)
            .map(|(d, _)| d.key);
        let ble = self
            .ble_candidates
            .iter()
            .find(|d| protocol::device_id("ble", d.id.as_bytes()) == id)
            .map(|d| d.id.clone());
        if let Some(key) = usb {
            self.usb_selected = Some(key);
            self.selected_ble = None;
            self.transport = protocol::Transport::Usb;
        } else if let Some(key) = ble {
            self.usb_selected = None;
            self.selected_ble = Some(key);
            self.transport = protocol::Transport::Ble;
        } else {
            self.connection_error = Some(local_format!(
                "Tiskárna již není dostupná.",
                "Printer is no longer available.",
                "Drucker nicht mehr verfügbar."
            ));
            return;
        }
        self.auto_search = false;
        self.device_return = Some(if self.doc.is_some() {
            Step::Edit
        } else {
            Step::Connect
        });
        self.connect(false);
        if self.job != Job::Connecting {
            self.device_return = None;
        }
    }
    fn scan_devices(&mut self, ble: bool) {
        if !self.can_select_device() {
            return;
        }
        if self
            .web_server
            .as_ref()
            .is_some_and(|s| !s.reserve_switch())
        {
            return;
        }
        self.job = Job::Diagnostic;
        self.usb_scan_running = !ble;
        if self
            .worker
            .tx
            .send(if ble {
                Command::ScanBle
            } else {
                Command::DiscoverUsb
            })
            .is_err()
        {
            self.job = Job::Idle;
            self.usb_scan_running = false;
        }
    }
    // One control, with film and battery painted INSIDE its clickable bounds.
    fn toolbar_printer_row(
        ui: &mut egui::Ui,
        name: &str,
        connection: &str,
        film: Option<u8>,
        level: Option<u8>,
        charging: bool,
        active: bool,
        dropdown: bool,
        item: bool,
        clickable: bool,
        width: f32,
    ) -> egui::Response {
        let height = if item { 48. } else { CONTROL_HEIGHT };
        let (r, response) = ui.allocate_exact_size(
            egui::vec2(width, height),
            if clickable {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let v = ui.style().interact(&response);
        if item || dropdown || clickable {
            let fill = if item && active {
                ui.visuals().widgets.hovered.bg_fill
            } else if item && !response.hovered() {
                egui::Color32::TRANSPARENT
            } else {
                v.bg_fill
            };
            ui.painter().rect_filled(r, style::CONTROL_RADIUS, fill);
            if !item || response.has_focus() {
                ui.painter().rect_stroke(
                    r,
                    style::CONTROL_RADIUS,
                    v.bg_stroke,
                    egui::StrokeKind::Inside,
                );
            }
        }
        let color = if active { accent(ui) } else { muted(ui) };
        let cy = r.center().y;
        style::paint_icon(
            ui,
            style::Icon::Printer,
            egui::Rect::from_center_size(egui::pos2(r.left() + 16., cy), egui::Vec2::splat(18.)),
            color,
        );
        let right = r.right() - 8.;
        let reserve = if dropdown || item { 22. } else { 0. };
        if dropdown || item {
            if dropdown || active {
                style::paint_icon(
                    ui,
                    if dropdown {
                        style::Icon::ChevronDown
                    } else {
                        style::Icon::Check
                    },
                    egui::Rect::from_center_size(
                        egui::pos2(right - 8., cy),
                        egui::Vec2::splat(16.),
                    ),
                    color,
                );
            }
        }
        let has_stats = film.is_some() || level.is_some() || item;
        let name_left = r.left() + 30.;
        let battery_right = right - reserve;
        let name_right = if has_stats {
            battery_right - 76.
        } else {
            battery_right
        };
        if has_stats {
            let br = egui::Rect::from_min_size(
                egui::pos2(battery_right - 29., cy - 8.),
                egui::vec2(29., 16.),
            );
            Self::paint_battery(ui, br, level, charging);
            ui.painter().text(
                egui::pos2(battery_right - 36., cy),
                egui::Align2::RIGHT_CENTER,
                film.map_or_else(|| "—".into(), |n| format!("{n}/10")),
                egui::FontId::proportional(TYPE_BODY),
                muted(ui),
            );
        }
        let clip = egui::Rect::from_min_max(
            egui::pos2(name_left, r.top()),
            egui::pos2(name_right.max(name_left), r.bottom()),
        );
        let painter = ui.painter().with_clip_rect(clip);
        painter.text(
            egui::pos2(name_left, if item { cy - 8. } else { cy }),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(TYPE_BODY),
            color,
        );
        if item {
            painter.text(
                egui::pos2(name_left, cy + 9.),
                egui::Align2::LEFT_CENTER,
                connection,
                egui::FontId::proportional(style::TYPE_META),
                muted(ui),
            );
        }
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                if clickable {
                    egui::WidgetType::Button
                } else {
                    egui::WidgetType::Label
                },
                ui.is_enabled(),
                name,
            )
        });
        let tip = format!(
            "{name} · {connection}\n{}: {} · {}: {}",
            t("Film"),
            film.map_or_else(|| "—".into(), |n| format!("{n}/10")),
            t("Baterie"),
            Self::battery_status(level, charging)
        );
        response.on_hover_text(tip)
    }
    fn device_picker(&mut self, ui: &mut egui::Ui) {
        let devices = self.devices();
        let enabled = self.can_select_device();
        let active = devices.iter().find(|d| d.active);
        let chosen = active.or_else(|| (devices.len() == 1).then(|| &devices[0]));
        let fallback = self.info.as_ref().filter(|_| self.online);
        let name = chosen
            .map(|d| d.name.clone())
            .or_else(|| fallback.map(|i| format!("INSTAX {}", i.model)))
            .unwrap_or_else(|| {
                if devices.is_empty() {
                    t("Nepřipojeno").to_owned()
                } else {
                    local_format!("Vybrat tiskárnu", "Select printer", "Drucker wählen")
                }
            });
        let connection = chosen
            .map(|d| d.connection.as_str())
            .or_else(|| fallback.map(|i| i.connection.as_str()))
            .unwrap_or("");
        let film = chosen
            .and_then(|d| d.film)
            .or_else(|| fallback.map(|i| i.film));
        let level = chosen
            .and_then(|d| d.battery_level)
            .or_else(|| fallback.map(|i| i.battery_level()));
        let charging = chosen
            .and_then(|d| d.charging)
            .or_else(|| fallback.map(|i| i.charging()))
            .unwrap_or(false);
        let multi = devices.len() > 1;
        let single_connect = devices.len() == 1 && active.is_none();
        let name_width = ui
            .painter()
            .layout_no_wrap(
                name.clone(),
                egui::FontId::proportional(TYPE_BODY),
                accent(ui),
            )
            .size()
            .x;
        let width = (name_width
            + 40.
            + if film.is_some() || level.is_some() {
                76.
            } else {
                0.
            }
            + if multi { 22. } else { 0. })
        .min(ui.available_width().max(100.))
        .min(330.);
        let response = ui
            .push_id("header-printer-control", |ui| {
                Self::toolbar_printer_row(
                    ui,
                    &name,
                    connection,
                    film,
                    level,
                    charging,
                    active.is_some() || fallback.is_some(),
                    multi,
                    false,
                    enabled && (multi || single_connect),
                    width,
                )
            })
            .inner;
        if single_connect && response.clicked() && enabled {
            self.select_device(&devices[0].id);
            return;
        }
        if !multi || !enabled {
            return;
        }
        let mut selected = None;
        egui::Popup::menu(&response).width(340.).show(|ui| {
            ui.small(local_format!(
                "Dostupné tiskárny ({})",
                "Available printers ({})",
                "Verfügbare Drucker ({})",
                devices.len()
            ));
            egui::ScrollArea::vertical()
                .max_height(280.)
                .show(ui, |ui| {
                    for d in &devices {
                        let r = ui
                            .push_id(&d.id, |ui| {
                                Self::toolbar_printer_row(
                                    ui,
                                    &d.name,
                                    &d.connection,
                                    d.film,
                                    d.battery_level,
                                    d.charging.unwrap_or(false),
                                    d.active,
                                    false,
                                    true,
                                    true,
                                    340.,
                                )
                            })
                            .inner;
                        if r.clicked() {
                            if !d.active {
                                selected = Some(d.id.clone());
                            }
                            ui.close();
                        }
                    }
                });
        });
        if let Some(id) = selected {
            self.select_device(&id);
        }
    }
    fn usb_picker(&mut self, ui: &mut egui::Ui) {
        let enabled = self.can_select_device();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    enabled,
                    egui::Button::new(local_format!("Vyhledat USB", "Find USB", "USB suchen")),
                )
                .clicked()
            {
                self.scan_devices(false);
            }
            if ui
                .add_enabled(
                    enabled,
                    egui::Button::new(local_format!(
                        "Vyhledat Bluetooth",
                        "Find Bluetooth",
                        "Bluetooth suchen"
                    )),
                )
                .clicked()
            {
                self.scan_devices(true);
            }
        });
    }
    // One control in the existing description row; no extra header height,
    // regardless of current/incoming documents, connection or page count.
    fn ipp_editor(&mut self, ui: &mut egui::Ui) {
        let pending = self.ipp_inbox.is_some();
        let active = self.ipp_active.as_ref().map(|j| {
            (
                j.route
                    .as_ref()
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| "INSTAX".into()),
                j.pages.len(),
                j.name.clone(),
            )
        });
        let mut open = false;
        let mut discard = false;
        let mut connect = false;
        let mut page = self.ipp_page;
        let mut rotation = None;
        let label = if pending {
            local_format!(
                "Windows · nový dokument",
                "Windows · new document",
                "Windows · neues Dokument"
            )
        } else if let Some((_, count, _)) = &active {
            if *count > 1 {
                format!("Windows · {}/{}", page + 1, count)
            } else {
                "Windows".into()
            }
        } else {
            "Windows".into()
        };
        let menu = ui.menu_button(egui::RichText::new(label).color(accent(ui)), |ui| {
            if let Some((target, count, name)) = &active {
                ui.strong(format!("Windows → {target}"));
                ui.add(egui::Label::new(name).truncate())
                    .on_hover_text(name);
                if !self.ipp_matches() {
                    if ui
                        .button(local_format!(
                            "Připojit cílovou tiskárnu",
                            "Connect target printer",
                            "Zieldrucker verbinden"
                        ))
                        .clicked()
                    {
                        connect = true;
                        ui.close();
                    }
                }
                if *count > 1 {
                    ui.horizontal(|ui| {
                        if ui.add_enabled(page > 0, egui::Button::new("◀")).clicked() {
                            page -= 1;
                            ui.close();
                        }
                        ui.label(format!("{}/{}", page + 1, count));
                        if ui
                            .add_enabled(page + 1 < *count, egui::Button::new("▶"))
                            .clicked()
                        {
                            page += 1;
                            ui.close();
                        }
                    });
                }
                if ui
                    .button(local_format!(
                        "Otočit vlevo o 90°",
                        "Rotate left 90°",
                        "90° nach links"
                    ))
                    .clicked()
                {
                    rotation = Some(false);
                    ui.close();
                }
                if ui
                    .button(local_format!(
                        "Otočit vpravo o 90°",
                        "Rotate right 90°",
                        "90° nach rechts"
                    ))
                    .clicked()
                {
                    rotation = Some(true);
                    ui.close();
                }
            }
            if pending {
                if active.is_some() {
                    ui.separator();
                }
                if ui
                    .button(local_format!(
                        "Otevřít nový dokument",
                        "Open new document",
                        "Neues Dokument öffnen"
                    ))
                    .on_hover_text(local_format!(
                        "Nahradí aktuální fotografii v editoru.",
                        "Replaces current photo.",
                        "Ersetzt aktuelles Foto."
                    ))
                    .clicked()
                {
                    open = true;
                    ui.close();
                }
                if ui
                    .button(local_format!(
                        "Odebrat čekající dokument",
                        "Discard pending document",
                        "Wartendes Dokument entfernen"
                    ))
                    .clicked()
                {
                    discard = true;
                    ui.close();
                }
            }
        });
        if let Some((target, _, name)) = &active {
            menu.response
                .on_hover_text(format!("{name}\nWindows → {target}"));
        }
        if connect {
            self.ipp_select_target();
        }
        if discard {
            self.ipp_inbox = None;
        }
        if open {
            self.ipp_open(ui.ctx());
        } else if page != self.ipp_page {
            self.ipp_page = page;
            self.ipp_load_page(ui.ctx());
        } else if let Some(right) = rotation {
            if let Some(doc) = self.doc.as_mut() {
                let before = doc.state();
                doc.rotate(right);
                doc.undo.push(before);
                doc.redo.clear();
            }
        }
    }
    fn ipp_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        section(
            ui,
            &local_format!("Tiskárna Windows", "Windows printer", "Windows-Drucker"),
            &local_format!(
                "Tisk z Wordu a dalších aplikací otevře náhled v Instaxu.",
                "Printing from Word or other apps opens the Instax editor.",
                "Drucken aus Word oder anderen Apps öffnet den Instax-Editor."
            ),
            |ui| {
                let old = self.ipp_enabled;
                let changing = self.ipp.as_ref().is_some_and(|s| s.changing());
                if let Err(e) = ui
                    .add_enabled_ui(!changing, |ui| {
                        style::bool_setting(
                            ui,
                            &mut self.ipp_enabled,
                            "WindowsPrinter",
                            &local_format!(
                                "Vytvářet tiskárnu INSTAX Desktop",
                                "Create INSTAX Desktop printer",
                                "INSTAX Desktop-Drucker erstellen"
                            ),
                        )
                    })
                    .inner
                {
                    self.settings_error = Some(e.to_string());
                }
                if old != self.ipp_enabled {
                    if !self.ipp_enabled {
                        self.ipp = None;
                    }
                    self.ipp_error = None;
                }
                self.check_wake_task(ctx);
                if let Some(server) = self.ipp.as_mut() {
                    server.poll_queue_states(ctx);
                    ui.label(&server.status);
                    let rows = server.rows();
                    let busy = server.changing();
                    if rows.is_empty() {
                        ui.small(local_format!(
                            "Připojte tiskárnu.",
                            "Connect a printer.",
                            "Drucker verbinden."
                        ));
                    }
                    let legacy = matches!(server.queue_state(crate::virtual_printer::NAME), Some(crate::spooler::QueueState::Owned { .. }));
                    if legacy { ui.small(local_format!("Nalezena také starší fronta INSTAX Desktop.", "Legacy INSTAX Desktop queue also found.", "Ältere INSTAX Desktop-Warteschlange gefunden.")); }
                    let has_routes = !rows.is_empty() || legacy;
                    for (route, disabled) in rows {
                        ui.push_id(&route.id,|ui|{
                            ui.horizontal_wrapped(|ui|{
                                ui.vertical(|ui|{
                                    ui.strong(&route.name);
                                    ui.small(if disabled { local_format!("Automatická registrace vypnuta", "Automatic registration disabled", "Automatische Registrierung deaktiviert") } else { local_format!("Automatická registrace povolena", "Automatic registration enabled", "Automatische Registrierung aktiviert") });
                                    use crate::spooler::QueueState;
                                    match server.queue_state(&route.name) {
                                        Some(QueueState::Owned { jobs, status }) => {
                                            let state = if *status & 0x00000080 != 0 { local_format!("Offline", "Offline", "Offline") }
                                            else if *status & 0x00000001 != 0 { local_format!("Pozastavena", "Paused", "Angehalten") }
                                            else if *status & 0x00000002 != 0 { local_format!("Chyba", "Error", "Fehler") }
                                            else if *status & 0x00000400 != 0 { local_format!("Tiskne", "Printing", "Druckt") }
                                            else if *status == 0 { local_format!("Připravena", "Ready", "Bereit") }
                                            else { format!("0x{status:X}") };
                                            ui.small(local_format!("Registrována · úloh: {} · {}", "Registered · jobs: {} · {}", "Registriert · Aufträge: {} · {}", jobs, state));
                                        }
                                        Some(QueueState::Missing) => { ui.small(local_format!("Ve Windows chybí", "Missing in Windows", "Fehlt in Windows")); }
                                        Some(QueueState::Foreign) => { ui.colored_label(style::error(ui), local_format!("Cizí fronta — nelze měnit", "Foreign queue — cannot change", "Fremde Warteschlange — nicht ändern")); }
                                        None => { ui.small(local_format!("Stav se ověřuje / neznámý", "Checking / unknown status", "Status wird geprüft / unbekannt")); }
                                    }
                                });
                                let foreign = matches!(server.queue_state(&route.name), Some(crate::spooler::QueueState::Foreign));
                                let absent = matches!(server.queue_state(&route.name), Some(crate::spooler::QueueState::Missing));
                                if ui.add_enabled(!busy && !foreign, egui::Button::new(if disabled || absent { local_format!("Zaregistrovat", "Register", "Registrieren") } else { local_format!("Obnovit", "Refresh", "Aktualisieren") })).clicked() {
                                    self.ipp_confirm = Some(PrinterAction::Refresh(route.id.clone()));
                                }
                                if ui.add_enabled(!busy && !foreign && (!disabled || !absent), egui::Button::new(local_format!("Odregistrovat", "Unregister", "Abmelden"))).clicked() {
                                    self.ipp_confirm = Some(PrinterAction::Remove(route.id.clone()));
                                }
                            });
                            ui.separator();
                        });
                    }
                    if has_routes && ui.add_enabled(!busy, egui::Button::new(local_format!("Odregistrovat všechny tiskárny Instax", "Unregister all Instax printers", "Alle Instax-Drucker abmelden"))).clicked() {
                        self.ipp_confirm = Some(PrinterAction::RemoveAll);
                    }
                    if let Some(action) = self.ipp_confirm.clone() {
                        let response = egui::Modal::new(egui::Id::new("instax-queue-confirm")).show(ctx, |ui| {
                            ui.heading(local_format!("Tiskárny Windows", "Windows printers", "Windows-Drucker"));
                            ui.label(match &action {
                                PrinterAction::Refresh(_) => local_format!("Zaregistrovat tiskárnu nebo obnovit její formáty?", "Register printer or refresh its paper formats?", "Drucker registrieren oder Papierformate aktualisieren?"),
                                PrinterAction::Remove(_) => local_format!("Odregistrovat tuto tiskárnu a vypnout její automatickou registraci?", "Remove this printer and disable automatic registration?", "Diesen Drucker entfernen und automatische Registrierung deaktivieren?"),
                                PrinterAction::RemoveAll => local_format!("Odregistrovat všechny známé tiskárny Instax? Fronty s čekajícími úlohami se neodstraní.", "Unregister all known Instax printers? Queues with pending jobs will not be removed.", "Alle bekannten Instax-Drucker abmelden? Warteschlangen mit Aufträgen bleiben bestehen."),
                            });
                            let mut decision = None;
                            ui.horizontal(|ui| {
                                if ui.button(t("Zrušit")).clicked() { decision = Some(false); }
                                if style::primary(ui, &local_format!("Potvrdit", "Confirm", "Bestätigen"), !busy).clicked() { decision = Some(true); }
                            });
                            decision
                        });
                        if response.inner == Some(true) {
                            match action {
                                PrinterAction::Refresh(id) => server.enable_route(&id, ctx),
                                PrinterAction::Remove(id) => server.remove_route(&id, ctx),
                                PrinterAction::RemoveAll => server.remove_all(ctx),
                            }
                            self.ipp_confirm = None;
                        } else if response.inner == Some(false) || response.should_close() {
                            self.ipp_confirm = None;
                        }
                    }
                    if busy { ui.spinner(); }
                    if let Some(latency) = &self.ipp_latency { ui.small(latency); }
                } else if let Some(e) = &self.ipp_error {
                    ui.colored_label(style::error(ui), e);
                    if ui
                        .button(local_format!("Zkusit znovu", "Retry", "Erneut versuchen"))
                        .clicked()
                    {
                        self.ipp_error = None;
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for (enable, label) in [
                        (
                            true,
                            local_format!(
                                "Zapnout automatické spuštění",
                                "Enable automatic wake",
                                "Automatischen Start aktivieren"
                            ),
                        ),
                        (
                            false,
                            local_format!(
                                "Vypnout automatické spuštění",
                                "Disable automatic wake",
                                "Automatischen Start deaktivieren"
                            ),
                        ),
                    ] {
                        if ui
                            .add_enabled(self.wake_rx.is_none() && self.wake_check_rx.is_none(), egui::Button::new(label))
                            .clicked()
                        {
                            let (tx, rx) = std::sync::mpsc::channel();
                            self.wake_rx = Some(rx);
                            let ctx = ctx.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(
                                    crate::windows_wake::configure(enable)
                                        .map_err(|e| format!("{e:#}")),
                                );
                                ctx.request_repaint();
                            });
                        }
                    }
                });
                if self.wake_rx.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.small(local_format!(
                            "Nastavuji automatické spouštění…",
                            "Configuring automatic startup…",
                            "Automatischen Start einrichten…"
                        ));
                    });
                } else if !self.wake_status.is_empty() {
                    ui.small(&self.wake_status);
                }
                ui.small(local_format!(
                    "Pouze na tomto počítači. Žádný film se nespotřebuje bez potvrzení tisku.",
                    "This PC only. No film is consumed without confirming the print.",
                    "Nur auf diesem PC. Kein Filmverbrauch ohne Druckbestätigung."
                ));
            },
        );
    }
    pub(crate) fn can_exit(&self) -> bool {
        self.research_rx.is_none()
            && !self.ipp.as_ref().is_some_and(|s| s.changing())
            && self.wake_rx.is_none()
            && self.job != Job::Printing
            && self.job != Job::Power
            && self.job != Job::Diagnostic
            && !self.web_server.as_ref().is_some_and(|s| s.active())
    }
    pub(crate) fn open_web_settings(&mut self) {
        self.web_open = true;
    }
    pub(crate) fn can_refresh(&self) -> bool {
        self.job == Job::Idle && self.target_set
    }
    pub(crate) fn refresh_from_tray(&mut self) {
        if self.can_refresh() {
            self.job = Job::Refreshing;
            if self.worker.tx.send(Command::Refresh).is_err() {
                self.job = Job::Idle;
                self.connection_error = Some("Síťový worker není dostupný".into());
            }
        }
    }
    fn is_ble(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|i| i.connection.starts_with("Bluetooth"))
    }
    pub(crate) fn can_power_off(&self) -> bool {
        !self.share_pending
            && !self.is_ble()
            && self.online
            && self.job == Job::Idle
            && !self.uncertain
            && self
                .info
                .as_ref()
                .is_some_and(|i| !i.ejecting && i.profile().is_some_and(|p| p.printable()))
    }
    pub(crate) fn confirm_power_off(&mut self) {
        if self.can_power_off() {
            self.confirm_off = true;
        }
    }
    fn power_off(&mut self) {
        if self.can_power_off() {
            self.auto_search = false;
            self.keep_awake = false;
            self.job = Job::Power;
            self.status = "Vypínám tiskárnu…".into();
            if self.worker.tx.send(Command::PowerOff).is_err() {
                self.job = Job::Idle;
                self.error = Some("Síťový worker není dostupný".into());
            }
        }
    }
    fn share_request(&mut self, command: Command) {
        if self.job != Job::Idle
            || self.uncertain
            || !self.online
            || self.web_server.as_ref().is_some_and(|s| s.active())
        {
            return;
        }
        if !self
            .info
            .as_ref()
            .is_some_and(|i| crate::share_live::read_supported(&i.model, &i.connection))
        {
            return;
        }
        if matches!(&command, Command::ShareVerify | Command::ShareFlash(_))
            && !self
                .info
                .as_ref()
                .is_some_and(|i| crate::share_live::write_supported(&i.model, &i.connection))
        {
            return;
        }
        if self.share_pending != matches!(&command, Command::ShareVerify) {
            return;
        }
        if matches!(&command, Command::ShareFlash(_))
            && (self.share_pending || !crate::share_live::enabled() || !self.share_confirm)
        {
            return;
        }
        if self.web_server.as_ref().is_some_and(|s| !s.reserve_share()) {
            return;
        }
        self.share_busy = true;
        self.share_progress = 0.;
        self.share_message = Some("SHARE · preparing…".into());
        self.share_confirm = false;
        self.job = Job::Diagnostic;
        self.sync_keep();
        if !matches!(&command, Command::ShareFlash(_)) {
            self.share_plan = None;
        }
        if self.worker.tx.send(command).is_err() {
            self.share_busy = false;
            self.job = Job::Idle;
            self.share_message = Some("Worker unavailable".into());
            self.sync_keep();
        }
    }
    fn start_probe(&mut self, kind: protocol::Probe) {
        if !self.online
            || self.job != Job::Idle
            || self.uncertain
            || self.web_server.as_ref().is_some_and(|s| s.active())
        {
            return;
        }
        self.probe_error = None;
        self.probe_report = None;
        self.job = Job::Diagnostic;
        self.diagnostic_tab = false;
        if self.worker.tx.send(Command::Probe(kind)).is_err() {
            self.job = Job::Idle;
            self.probe_error = Some("Síťový worker není dostupný".into());
        }
    }
    fn can_read_power(&self) -> bool {
        self.online
            && self.job == Job::Idle
            && !self.uncertain
            && !self.web_server.as_ref().is_some_and(|s| s.active())
            && self.info.as_ref().is_some_and(|i| !i.ejecting)
    }
    fn read_power(&mut self) {
        if self.can_read_power() {
            self.job = Job::Power;
            self.power_error = None;
            if self.worker.tx.send(Command::ReadPower).is_err() {
                self.job = Job::Idle;
                self.power_error = Some("Síťový worker není dostupný".into());
            }
        }
    }
    pub(crate) fn check_from_tray(&mut self) {
        self.refresh_from_tray();
    }
    pub(crate) fn toggle_keep_awake(&mut self) {
        if self.is_ble() {
            return;
        }
        self.keep_awake = !self.keep_awake;
        self.sync_keep();
    }
    fn sync_keep(&self) {
        self.worker.auto_wifi.store(
            self.auto_wifi && !self.share_pending && !self.share_busy,
            Ordering::Relaxed,
        );
        self.worker.keep.store(
            !self.share_pending
                && !self.share_busy
                && !self.is_ble()
                && self
                    .info
                    .as_ref()
                    .and_then(|i| i.profile())
                    .is_some_and(|p| p.printable())
                && (self.keep_awake
                    || (self.step != Step::Connect && !self.printed)
                    || self.job == Job::Printing),
            Ordering::Relaxed,
        );
    }
    fn connect(&mut self, retry: bool) {
        if self.share_pending && self.transport != protocol::Transport::Wifi {
            self.auto_search = false;
            self.connection_error =
                Some("Firmware review: reconnect manually over Wi-Fi only".into());
            return;
        }
        let parsed_addr = self.address.trim().parse::<std::net::SocketAddr>().ok();
        let parsed_pin = self.pin.parse::<u16>().ok().filter(|p| {
            self.pin.len() == 4 && self.pin.bytes().all(|b| b.is_ascii_digit()) && *p <= 9999
        });
        let wifi_valid = parsed_addr.is_some() && parsed_pin.is_some();
        if self.transport == protocol::Transport::Wifi && !wifi_valid {
            self.connection_error =
                Some("Zadejte platnou IP adresu s portem a čtyřmístný PIN tiskárny.".into());
            return;
        }
        let addr = parsed_addr.unwrap_or_else(|| protocol::DEFAULT_ADDRESS.parse().unwrap());
        let pin = if matches!(
            self.transport,
            protocol::Transport::Usb | protocol::Transport::Ble
        ) {
            0
        } else {
            parsed_pin.unwrap_or(0)
        };
        if self.job != Job::Idle
            || self.uncertain
            || self.web_server.as_ref().is_some_and(|s| s.active())
        {
            return;
        }
        if self
            .web_server
            .as_ref()
            .is_some_and(|s| !s.reserve_switch())
        {
            return;
        }
        self.next_search = std::time::Instant::now() + Duration::from_secs(15);
        self.sync_keep();
        if let Some(doc) = self.doc.as_mut() {
            doc.final_image = None;
            doc.final_texture = None;
        }
        self.step = Step::Connect;
        self.online = false;
        self.wake_ack = false;
        self.wake_ack_at = None;
        self.probe_report = None;
        self.probe_error = None;
        self.share_plan = None;
        self.share_confirm = false;
        self.route_result = None;
        self.info = None;
        self.power_config = None;
        self.power_error = None;
        self.connection_error = None;
        self.target_set = true;
        self.job = Job::Connecting;
        self.status = "Navazuji spojení s tiskárnou…".into();
        if self
            .worker
            .tx
            .send(Command::Connect(
                Target {
                    addr,
                    pin,
                    transport: self.transport,
                    usb_key: if matches!(
                        self.transport,
                        protocol::Transport::Usb | protocol::Transport::Auto
                    ) {
                        self.usb_selected
                    } else {
                        None
                    },
                },
                retry,
                self.selected_wifi.clone(),
                if matches!(
                    self.transport,
                    protocol::Transport::Auto | protocol::Transport::Ble
                ) {
                    self.selected_ble.clone()
                } else {
                    None
                },
                wifi_valid,
            ))
            .is_err()
        {
            self.job = Job::Idle;
            self.connection_error = Some("Síťový worker není dostupný".into());
        }
    }
    fn scan(&mut self, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::wifi::scan());
            ctx.request_repaint();
        });
        self.wifi_rx = Some(rx);
    }
    fn join(&mut self, n: crate::wifi::Network, ctx: &egui::Context) {
        if let Err(e) = crate::wifi::join(&n) {
            self.connection_error = Some(format!("{e:#}"));
            return;
        }
        self.transport = protocol::Transport::Wifi;
        self.address = protocol::DEFAULT_ADDRESS.into();
        self.selected_wifi = Some(n.clone());
        self.connect(true);
        self.status = local_format!(
            "Připojuji Wi-Fi {} a ověřuji SP-3…",
            "Connecting Wi-Fi {} and verifying SP-3…",
            "WLAN {} wird verbunden, SP-3 wird geprüft…",
            n.ssid
        );
        ctx.request_repaint();
    }
    fn draft_tick(&mut self, ctx: &egui::Context) {
        if !self.everyday.restore_draft
            || self.loading.is_some()
            || self.restore_pending.is_some()
            || self.job == Job::Printing
        {
            return;
        }
        let now = std::time::Instant::now();
        if now.duration_since(self.draft_checked) < Duration::from_secs(1) {
            return;
        }
        self.draft_checked = now;
        if self.printed || self.doc.is_none() {
            return;
        }
        let Some(next) = self.doc.as_ref().and_then(SavedDraft::from_doc) else {
            return;
        };
        if self.saved_draft.as_ref() == Some(&next) {
            self.draft_due = None;
            return;
        }
        if self.draft_due.as_ref().is_none_or(|(old, _)| old != &next) {
            self.draft_due = Some((next, now + Duration::from_secs(2)));
            ctx.request_repaint_after(Duration::from_secs(3));
            return;
        }
        if self.draft_due.as_ref().is_some_and(|(_, due)| now >= *due) {
            let (next, _) = self.draft_due.take().unwrap();
            if let Some(k) = draft_key() {
                if let Ok(v) = serde_json::to_string(&next) {
                    if k.set_value("PhotoDraft", &v).is_ok() {
                        self.saved_draft = Some(next);
                    }
                }
            }
        }
    }
    fn restore_draft(&mut self, ctx: &egui::Context) {
        if !self.can_select_device() || self.loading.is_some() {
            return;
        }
        if let Some(d) = self.saved_draft.clone().filter(SavedDraft::valid) {
            self.restore_pending = Some(d.clone());
            self.load(d.path, ctx);
        } else {
            self.error = Some(local_format!(
                "Původní soubor již není dostupný nebo se změnil.",
                "Original file is missing or changed.",
                "Originaldatei fehlt oder wurde geändert."
            ));
        }
    }
    // Metadata-only query; do not read pixels until the user actually pastes.
    fn clipboard_available(&mut self) -> bool {
        use windows_sys::Win32::System::DataExchange::{
            GetClipboardSequenceNumber, IsClipboardFormatAvailable, RegisterClipboardFormatW,
        };
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq != self.clipboard_sequence || seq == 0 {
            self.clipboard_sequence = seq;
            // arboard on Windows reads PNG and CF_DIBV5. CF_DIB/CF_BITMAP
            // are convertible by Windows when the DIBV5 format is available.
            static PNG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
            let png = *PNG
                .get_or_init(|| unsafe { RegisterClipboardFormatW([80u16, 78, 71, 0].as_ptr()) });
            self.clipboard_image = unsafe {
                IsClipboardFormatAvailable(17) != 0
                    || (png != 0 && IsClipboardFormatAvailable(png) != 0)
            };
            self.clipboard_notice = None;
        }
        self.clipboard_image
    }
    fn paste_image(&mut self, ctx: &egui::Context) {
        if !self.can_select_device() || self.loading.is_some() || !self.clipboard_available() {
            return;
        }
        let result = (|| -> anyhow::Result<RgbImage> {
            let mut cb = arboard::Clipboard::new()?;
            let data = cb.get_image()?;
            anyhow::ensure!(
                data.width > 0
                    && data.height > 0
                    && data.width <= 16384
                    && data.height <= 16384
                    && data.width.saturating_mul(data.height) <= 64000000,
                "Clipboard image too large"
            );
            let (w, h) = (data.width as u32, data.height as u32);
            let rgba = image::RgbaImage::from_raw(w, h, data.bytes.into_owned())
                .ok_or_else(|| anyhow::anyhow!("Invalid clipboard image"))?;
            Ok(RgbImage::from_fn(w, h, |x, y| {
                let p = rgba.get_pixel(x, y);
                let a = u32::from(p[3]);
                image::Rgb(std::array::from_fn(|i| {
                    ((u32::from(p[i]) * a + 255 * (255 - a) + 127) / 255) as u8
                }))
            }))
        })();
        match result {
            Ok(img) => {
                self.ipp_active = None;
                let exact = self.doc.as_ref().is_some_and(|d| d.exact_crop);
                let mut doc = Document::new(ctx, PathBuf::from("Clipboard"), img);
                doc.exact_crop = exact;
                self.doc = Some(doc);
                self.clipboard_notice = None;
                self.step = Step::Edit;
                self.printed = false;
                self.error = None;
            }
            Err(e) => {
                // Do not grow the wizard footer and resize the film on clipboard errors.
                self.clipboard_notice = Some(local_format!(
                    "Obrázek ze schránky nelze načíst.",
                    "Clipboard image could not be loaded.",
                    "Bild aus Zwischenablage konnte nicht geladen werden."
                ));
                crate::desktop::trace(&format!("Clipboard decode: {e}"));
            }
        }
    }
    fn everyday_settings(&mut self, ui: &mut egui::Ui) {
        section(
            ui,
            &local_format!(
                "Tiskárny a náklady",
                "Printers and costs",
                "Drucker und Kosten"
            ),
            "",
            |ui| {
                let devices = self.devices();
                let active = devices.iter().find(|d| d.active);
                let id = active.map(|d| d.id.clone());
                if id != self.alias_target {
                    self.alias_target = id.clone();
                    self.alias_edit = id
                        .as_ref()
                        .and_then(|id| self.everyday.aliases.get(id))
                        .cloned()
                        .unwrap_or_default();
                }
                if let Some(id) = id {
                    ui.label(local_format!(
                        "Vlastní název aktivní tiskárny",
                        "Active printer name",
                        "Name des aktiven Druckers"
                    ));
                    ui.horizontal(|ui| {
                        ui.add(style::input(&mut self.alias_edit).char_limit(48));
                        if ui.button(t("Uložit")).clicked() {
                            let name = self.alias_edit.trim().to_owned();
                            if name.is_empty() {
                                self.everyday.aliases.remove(&id);
                            } else if !name.chars().any(char::is_control)
                                && self.everyday.aliases.len() < 128
                                || self.everyday.aliases.contains_key(&id)
                                    && !name.chars().any(char::is_control)
                            {
                                self.everyday.aliases.insert(id.clone(), name);
                            }
                            if let Err(e) = self.everyday.save() {
                                self.settings_error = Some(e.to_string());
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.label(local_format!(
                        "Cena jednoho filmu",
                        "Price per film",
                        "Preis pro Film"
                    ));
                    let currency = crate::i18n::language().currency();
                    let mut manual = self.everyday.manual_cost(currency);
                    let cost = ui.push_id(currency, |ui| {
                        ui.add(egui::DragValue::new(&mut manual)
                            .range(0.0..=100000.)
                            .speed(0.1)
                            .max_decimals(2))
                    }).inner;
                    ui.label(crate::i18n::currency_symbol(currency));
                    if cost.changed() {
                        self.everyday.set_manual_cost(currency, manual);
                    }
                    if cost.lost_focus() || cost.drag_stopped() || cost.changed() && !cost.has_focus() && !cost.dragged() {
                        if let Err(e) = self.everyday.save() {
                            self.settings_error = Some(e.to_string());
                        }
                    }
                });
                let (amount, currency, approximate) = self.everyday.effective_cost(if self.online { self.profile() } else { self.offline_profile });
                ui.small(format!("{}: {}", if approximate { local_format!("Přibližná cena", "Approximate price", "Richtpreis") } else { local_format!("Vlastní cena", "Custom price", "Eigener Preis") }, crate::i18n::format_price(amount, currency)));
                ui.small(local_format!(
                    "0 = přibližná cena podle modelu. Měna podle jazyka. Výchozí ceny: film-prices.json vedle EXE (načtou se po restartu).",
                    "0 = approximate model price. Currency follows language. Defaults: film-prices.json next to EXE (reload on restart).",
                    "0 = Richtpreis je Modell. Währung gemäß Sprache. Standardwerte: film-prices.json neben EXE (Neustart erforderlich)."
                ));
            },
        );
    }
    fn everyday_storage(&mut self, ui: &mut egui::Ui) {
        if style::checkbox(
            ui,
            &mut self.everyday.restore_draft,
            &local_format!(
                "Obnovovat rozpracovaný soubor",
                "Restore unfinished file",
                "Unfertige Datei wiederherstellen"
            ),
        )
        .changed()
        {
            if !self.everyday.restore_draft {
                self.saved_draft = None;
                self.draft_due = None;
                if let Some(k) = draft_key() {
                    let _ = k.delete_value("PhotoDraft");
                }
            }
            if let Err(e) = self.everyday.save() {
                self.settings_error = Some(e.to_string());
            }
        }
        ui.small(local_format!("Ukládá pouze cestu a úpravy původního souboru, ne kopii obrázku. Schránka a Windows dokumenty se neukládají.","Stores only source path and edits, not a copy. Clipboard and Windows documents are excluded.","Speichert nur Quellpfad und Bearbeitungen, keine Kopie. Zwischenablage und Windows-Dokumente ausgenommen."));
        let mut proof = self.history.lock().unwrap().save_proofs();
        if style::checkbox(
            ui,
            &mut proof,
            &local_format!(
                "Ukládat tiskové rastry pro opakovaný tisk",
                "Keep print rasters for reprints",
                "Druckraster für Nachdrucke speichern"
            ),
        )
        .changed()
        {
            self.history.lock().unwrap().set_save_proofs(proof);
        }
        ui.small(local_format!(
            "Nejvýše 60 záznamů, pouze lokálně. Vypnutí odstraní uložené rastry.",
            "Up to 60 entries, local only. Disabling deletes stored rasters.",
            "Bis zu 60 Einträge, nur lokal. Deaktivieren löscht gespeicherte Raster."
        ));
    }
    fn queue_summary(&self) -> crate::web::QueueSummary {
        crate::web::QueueSummary {
            prepared: self.prepared_queue.lock().unwrap().len(),
            windows_waiting: u32::from(self.ipp_inbox.is_some()),
            windows_editing: self.ipp_active.is_some() && !self.printed,
            printing: if self.job == Job::Printing {
                Some(
                    if self.web_job.is_some()
                        || self.doc.as_ref().and_then(|d| d.queued_source) == Some("web")
                    {
                        "Web"
                    } else if self.ipp_active.is_some()
                        || self.doc.as_ref().and_then(|d| d.queued_source) == Some("windows")
                    {
                        "Windows"
                    } else {
                        "Desktop"
                    }
                    .into(),
                )
            } else {
                None
            },
            web_waiting: self.web_server.as_ref().map_or(0, |s| s.queued_count()),
            desktop_editing: self.doc.is_some() && !self.printed && self.ipp_active.is_none(),
        }
    }
    fn defer_current(&mut self) {
        if !self.can_select_device() || self.printed || !self.ipp_matches() {
            return;
        }
        let Some(info) = self.info.as_ref().filter(|_| self.online) else {
            return;
        };
        let Some(id) = info.identity() else {
            return;
        };
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let Some(img) = doc.final_image.clone() else {
            return;
        };
        if img.dimensions() != self.profile().dimensions() {
            return;
        }
        let source = doc.queued_source.unwrap_or(if self.ipp_active.is_some() {
            "windows"
        } else {
            "desktop"
        });
        let route = doc
            .queued_route
            .clone()
            .or_else(|| self.ipp_active.as_ref().and_then(|j| j.route.clone()));
        let ok = self
            .prepared_queue
            .lock()
            .unwrap()
            .push(source, id, info.model.clone(), img, route)
            .is_some();
        if ok {
            if self.ipp_active.is_some() {
                // Keep the remaining pages accessible; do not silently discard a multipage document.
                self.step = Step::Edit;
                if let Some(doc) = self.doc.as_mut() {
                    doc.final_image = None;
                    doc.final_texture = None;
                }
            } else {
                self.doc = None;
                self.step = Step::Edit;
            }
            self.queue_open = true;
        } else {
            self.error = Some(local_format!(
                "Fronta je plná nebo tiskárna není ověřena.",
                "Queue full or printer not verified.",
                "Warteschlange voll oder Drucker nicht verifiziert."
            ));
        }
    }
    fn queue_window(&mut self, ctx: &egui::Context) {
        let mut open = self.queue_open;
        let q = self.queue_summary();
        let rows = self.prepared_queue.lock().unwrap().rows();
        let mut review = None;
        let mut remove = None;
        style::dialog(
            ctx,
            "everyday-queue",
            &local_format!("Fronta tisku", "Print queue", "Druckwarteschlange"),
            egui::vec2(540., 430.),
            &mut open,
            false,
            |ui| {
                ui.heading(local_format!(
                    "Připravené úlohy",
                    "Prepared jobs",
                    "Vorbereitete Aufträge"
                ));
                ui.small(format!(
                    "{} / {}",
                    q.prepared,
                    crate::web::PreparedQueue::LIMIT
                ));
                if let Some(source) = &q.printing {
                    ui.strong(format!(
                        "{} · {source}",
                        local_format!("Probíhá tisk", "Printing", "Druck läuft")
                    ));
                }
                ui.small(format!(
                    "Windows: {} · Web: {}",
                    q.windows_waiting, q.web_waiting
                ));
                ui.separator();
                for j in &rows {
                    ui.push_id(j.id, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(format!("#{} · {} · {}", j.id, j.source, j.model));
                            let matching = self.info.as_ref().and_then(|i| i.identity()).as_ref()
                                == Some(&j.printer_id)
                                && self.online;
                            if ui
                                .add_enabled(
                                    matching && self.can_select_device() && self.loading.is_none(),
                                    egui::Button::new(local_format!(
                                        "Zkontrolovat",
                                        "Review",
                                        "Prüfen"
                                    )),
                                )
                                .clicked()
                            {
                                review = Some(j.id);
                            }
                            if ui
                                .button(local_format!("Odebrat", "Remove", "Entfernen"))
                                .clicked()
                            {
                                remove = Some(j.id);
                            }
                        });
                        ui.separator();
                    });
                }
                if rows.is_empty() {
                    ui.label(local_format!(
                        "Žádné odložené úlohy",
                        "No deferred jobs",
                        "Keine zurückgestellten Aufträge"
                    ));
                }
                ui.small(local_format!("Úlohy jsou jen v RAM do ukončení aplikace. Každý tisk potvrďte zvlášť. Pro jinou tiskárnu připravte nový náhled.","Jobs are held in RAM until exit. Confirm each print separately. Prepare a new proof for a different printer.","Aufträge bleiben bis zum Beenden im RAM. Jeden Druck einzeln bestätigen. Für andere Drucker neuen Entwurf erstellen."));
            },
        );
        if let Some(id) = remove {
            self.prepared_queue.lock().unwrap().remove(id);
        }
        if let Some(id) = review {
            let replace = self.doc.is_some() && !self.printed;
            if !replace
                || rfd::MessageDialog::new()
                    .set_title("INSTAX")
                    .set_description(local_format!(
                        "Nahradit rozpracovanou fotografii?",
                        "Replace current photo?",
                        "Aktuelles Foto ersetzen?"
                    ))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show()
                    == rfd::MessageDialogResult::Yes
            {
                let item = self.prepared_queue.lock().unwrap().remove(id);
                if let Some(j) = item {
                    self.ipp_active = None;
                    let mut doc = Document::new(ctx, PathBuf::from("Queue"), (*j.image).clone());
                    doc.queued_target = Some(j.printer_id);
                    doc.queued_source = Some(j.source);
                    doc.queued_route = j.route;
                    doc.print_stats = photo::PrintStats::from_image(&j.image);
                    doc.final_texture = Some(ctx.load_texture(
                        "queue-final",
                        egui::ColorImage::from_rgb(
                            [j.image.width() as usize, j.image.height() as usize],
                            j.image.as_raw(),
                        ),
                        egui::TextureOptions::LINEAR,
                    ));
                    doc.final_image = Some(j.image);
                    self.doc = Some(doc);
                    self.step = Step::Print;
                    self.printed = false;
                    self.error = None;
                    self.progress = 0.;
                    open = false;
                }
            }
        }
        self.queue_open = open;
    }
    fn load(&mut self, path: PathBuf, ctx: &egui::Context) {
        if self.loading.is_none() && self.job == Job::Idle && !self.uncertain {
            self.loading = Some(worker::load_async(path, ctx.clone()));
            self.error = None;
            self.printed = false;
            self.uncertain = false;
        }
    }
    fn pick(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                t("Fotografie"),
                &[
                    "jpg", "jpeg", "png", "avif", "webp", "heic", "heif", "bmp", "tiff", "tif",
                    "gif", "ico",
                ],
            )
            .pick_file()
        {
            self.load(path, ctx);
        }
    }
    fn profile(&self) -> protocol::ModelProfile {
        self.info
            .as_ref()
            .and_then(|i| i.profile())
            .unwrap_or(protocol::ModelProfile::Sp3)
    }
    fn web_status(&self) -> Printer {
        let connection_issue =
            if !self.online && self.job == Job::Idle && !self.uncertain && !self.auto_search {
                self.connection_error.as_ref().map(|e| {
                    let lower = e.to_lowercase();
                    match self.transport {
                        protocol::Transport::Usb => {
                            if lower.contains("access denied")
                                || lower.contains("permission denied")
                                || lower.contains("os error 5")
                                || lower.contains("obsazen")
                                || lower.contains("odepřen")
                            {
                                "usb_busy"
                            } else {
                                "usb_open"
                            }
                        }
                        protocol::Transport::Wifi
                            if lower.contains("pin") && lower.contains("adres") =>
                        {
                            "wifi_config"
                        }
                        _ => "connection_failed",
                    }
                })
            } else {
                None
            };
        let price_profile = if self.online { self.profile() } else { self.offline_profile };
        let (amount, currency, approximate) = self.everyday.effective_cost(price_profile);
        Printer {
            id: self
                .info
                .as_ref()
                .filter(|_| self.online)
                .and_then(|i| i.identity()),
            devices: self.devices(),
            cost_per_print: amount,
            cost_currency: currency.to_owned(),
            cost_approximate: approximate,
            cost_model: price_profile.name().to_owned(),
            queue: self.queue_summary(),
            connection_issue,
            firmware: self.info.as_ref().map(|i| i.firmware.clone()),
            total: self.info.as_ref().map(|i| i.total),
            width: self
                .info
                .as_ref()
                .and_then(|i| i.profile())
                .map(|p| p.dimensions().0),
            height: self
                .info
                .as_ref()
                .and_then(|i| i.profile())
                .map(|p| p.dimensions().1),
            online: self.online,
            ready: !self.share_pending
                && self.online
                && self.job == Job::Idle
                && !self.usb_scan_running
                && !self.uncertain
                && self.info.as_ref().is_some_and(|i| i.ready()),
            busy: self.job != Job::Idle || self.usb_scan_running,
            uncertain: self.uncertain,
            firmware_pending: self.share_pending,
            share_update: Some(crate::web::ShareStatus {
                experimental: crate::share_live::enabled(),
                pending: self.share_pending,
                busy: self.share_busy,
                progress: self.share_progress,
                plan: self.share_plan.clone(),
                message: self.share_message.clone(),
            }),
            model: self.info.as_ref().map(|i| i.model.clone()),
            connection: self
                .info
                .as_ref()
                .filter(|_| self.online)
                .map(|i| i.connection.clone()),
            film: self.info.as_ref().map(|i| i.film),
            battery: self.info.as_ref().map(|i| i.battery),
            battery_level: self.info.as_ref().map(|i| i.battery_level()),
            charging: self.info.as_ref().map(|i| i.charging()),
            cover_open_hint: self.info.as_ref().map(|i| i.cover_open_hint()),
            keep_awake: self.worker.keep.load(Ordering::Relaxed),
            wake_ack: self.wake_ack,
            printable: self
                .info
                .as_ref()
                .and_then(|i| i.profile())
                .is_some_and(|p| p.printable()),
            auto_search: self.auto_search,
        }
    }
    fn web_report(&self, id: u64, phase: Phase, progress: f32, message: String) {
        if let Some(s) = &self.web_server {
            s.report(id, phase, progress, message);
        }
    }
    fn web_tick(&mut self) {
        if let Some(action) = self.web_server.as_ref().and_then(|s| s.take_action()) {
            if self.job == Job::Idle
                && !self.uncertain
                && !self.web_server.as_ref().is_some_and(|s| s.active())
            {
                match action {
                    crate::web::StudioAction::Select(id) => self.select_device(&id),
                    crate::web::StudioAction::ScanUsb => self.scan_devices(false),
                    crate::web::StudioAction::ScanBle => self.scan_devices(true),
                    crate::web::StudioAction::Connect(mode) => {
                        if !self.online {
                            self.transport = mode;
                            self.auto_search = mode == protocol::Transport::Auto;
                            self.connect(false);
                        }
                    }
                    crate::web::StudioAction::Disconnect => self.disconnect_studio(),
                    crate::web::StudioAction::Refresh => self.refresh_from_tray(),
                    crate::web::StudioAction::Keep(value) => {
                        if self.online && !self.is_ble() {
                            self.keep_awake = value;
                            self.sync_keep();
                        }
                    }
                    crate::web::StudioAction::SharePrepare => {
                        self.share_request(Command::SharePreflight);
                    }
                    crate::web::StudioAction::ShareReview => {
                        self.firmware_open = true;
                        self.share_request(Command::ShareVerify);
                    }
                }
            }
        }
        if let Some(s) = &self.web_server {
            s.update(self.web_status());
        }
        let pending = self.web_server.as_ref().and_then(|s| s.take());
        if let Some((id, img, printer_id)) = pending {
            if !self.web_status().ready {
                self.web_report(
                    id,
                    Phase::Failed,
                    0.,
                    "Tiskárna není připravena; žádný tisk nebyl zahájen".into(),
                );
                return;
            }
            self.job = Job::Printing;
            self.web_job = Some(id);
            self.progress = 0.;
            self.error = None;
            self.status = "Web API: příprava tisku…".into();
            self.web_notice = Some(local_format!(
                "Web API · úloha #{id} · tisk",
                "Web API · job #{id} · printing",
                "Web-API · Auftrag #{id} · Druck"
            ));
            self.sync_keep();
            self.begin_history("web", &img);
            if self
                .worker
                .tx
                .send(Command::Print(img, false, None, printer_id))
                .is_err()
            {
                self.finish_history(
                    crate::history::Outcome::Failed,
                    "Tiskový worker není dostupný",
                );
                self.job = Job::Idle;
                self.web_job = None;
                self.web_report(id, Phase::Failed, 0., "Tiskový worker není dostupný".into());
                self.web_notice = Some(local_format!(
                    "Web API · úloha #{id} · selhala",
                    "Web API · job #{id} · failed",
                    "Web-API · Auftrag #{id} · fehlgeschlagen"
                ));
            }
            if let Some(s) = &self.web_server {
                s.update(self.web_status());
            }
        }
    }
    fn begin_history(&mut self, source: &str, img: &RgbImage) {
        let model = self
            .info
            .as_ref()
            .map(|i| i.model.as_str())
            .unwrap_or("Neznámý model");
        let connection = self
            .info
            .as_ref()
            .map(|i| i.connection.as_str())
            .unwrap_or("—");
        let mut history = self.history.lock().unwrap();
        self.history_job = history.begin(source, model, connection, img);
        if history.warning.is_some() {
            self.history_open = true;
        }
    }
    fn finish_history(&mut self, outcome: crate::history::Outcome, message: &str) {
        if let Some(id) = self.history_job.take() {
            let mut history = self.history.lock().unwrap();
            history.finish(&id, outcome, message);
            if history.warning.is_some() {
                self.history_open = true;
            }
        }
    }
    fn history_window(&mut self, ctx: &egui::Context) {
        let mut open = self.history_open;
        let (entries, mut thumbnails, warning) = {
            let h = self.history.lock().unwrap();
            (
                h.entries()
                    .iter()
                    .map(|e| {
                        (
                            e.id.clone(),
                            e.started,
                            e.source.clone(),
                            e.model.clone(),
                            e.connection.clone(),
                            e.outcome,
                            e.message.clone(),
                            !e.thumbnail.is_empty(),
                        )
                    })
                    .collect::<Vec<_>>(),
                h.thumbnails(),
                h.warning.clone(),
            )
        };
        style::dialog(
            ctx,
            "history-log",
            t("Historie tisku"),
            egui::vec2(760., 640.),
            &mut open,
            false,
            |ui| {
                ui.label(t(
                    "Společná lokální historie · posledních 60 pokusů · bez původních fotografií.",
                ));
                if style::checkbox(
                    ui,
                    &mut thumbnails,
                    t("Ukládat malé náhledy (vypnutí odstraní i stávající)"),
                )
                .changed()
                {
                    self.history.lock().unwrap().set_thumbnails(thumbnails);
                    self.history_preview = None;
                }
                if let Some(w) = &warning {
                    ui.colored_label(style::error(ui), t(w));
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            self.job != Job::Printing,
                            egui::Button::new(t("Vymazat historii…")),
                        )
                        .clicked()
                    {
                        self.history_confirm_clear = true;
                    }
                    if ui.button(t("Kopírovat metadata JSON")).clicked() {
                        let h = self.history.lock().unwrap();
                        let values = h.entries().iter().map(|e| e.metadata()).collect::<Vec<_>>();
                        if let Ok(json) = serde_json::to_string_pretty(&values) {
                            ctx.copy_text(json);
                        }
                    }
                });
                if self.history_confirm_clear {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("Odstranit všechny dokončené záznamy a náhledy?"));
                        if ui.button(t("Vymazat")).clicked() {
                            self.history.lock().unwrap().clear();
                            self.history_preview = None;
                            self.history_confirm_clear = false;
                        }
                        if ui.button(t("Zrušit")).clicked() {
                            self.history_confirm_clear = false;
                        }
                    });
                }
                ui.separator();
                if entries.is_empty() {
                    ui.label(t("Zatím žádný tisk."));
                }
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height())
                    .show(ui, |ui| {
                        for (id, started, source, model, connection, outcome, message, has_thumb) in
                            &entries
                        {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(model);
                                ui.label(t(outcome.label()));
                                ui.label(if source == "web" { "Web" } else { "Desktop" });
                                if *has_thumb && thumbnails && ui.button(t("Náhled")).clicked() {
                                    let data = self
                                        .history
                                        .lock()
                                        .unwrap()
                                        .entries()
                                        .iter()
                                        .find(|e| &e.id == id)
                                        .map(|e| e.thumbnail.clone());
                                    if let Some(data) = data {
                                        if let Ok(img) = image::load_from_memory(&data) {
                                            let img = img.to_rgb8();
                                            self.history_preview = Some((
                                                id.clone(),
                                                ctx.load_texture(
                                                    "history-preview",
                                                    egui::ColorImage::from_rgb(
                                                        [
                                                            img.width() as usize,
                                                            img.height() as usize,
                                                        ],
                                                        img.as_raw(),
                                                    ),
                                                    egui::TextureOptions::LINEAR,
                                                ),
                                            ));
                                        }
                                    }
                                }
                            });
                            ui.label(
                                RichText::new(format!(
                                    "{connection} · {} · {}",
                                    crate::history::format_timestamp(*started),
                                    crate::i18n::message(message)
                                ))
                                .small()
                                .color(muted(ui)),
                            );
                            if let Some((selected, texture)) = &self.history_preview {
                                if selected == id {
                                    ui.add(egui::Image::new(texture));
                                }
                            }
                            ui.separator();
                        }
                    });
            },
        );
        self.history_open = open;
    }
    fn web_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(t("Tisk z prohlížeče nebo vlastní aplikace. Originální soubor zpracuje Instax Desktop, nikoli tiskárna."));
        let running = self.web_server.as_ref().is_some_and(|s| s.alive());
        if self.web_server.is_some()
            && !running
            && !self.web_server.as_ref().is_some_and(|s| s.active())
        {
            self.web_server = None;
        }
        ui.add_enabled_ui(!running,|ui|{
                ui.strong(t("Přístup k serveru"));
                style::radio_value(ui,&mut self.web_lan,false,t("Pouze tento počítač (doporučeno)"));
                ui.indent("local-help",|ui|{ui.label(RichText::new(t("Přístup z prohlížeče a skriptů na tomto PC.")).small().color(muted(ui)));});
                style::radio_value(ui,&mut self.web_lan,true,t("Místní síť (LAN)"));
                ui.indent("lan-help",|ui|{ui.label(RichText::new(t("Přístup také z telefonu a jiného počítače.")).small().color(muted(ui)));});
                if self.web_lan{ui.label(RichText::new(t("HTTP bez TLS. Token a fotografie mohou být v síti odposlechnuty. Pouze důvěryhodná síť; nevystavovat do internetu.")).color(muted(ui)));}
                ui.label(t("TCP port"));ui.add_sized([120.,CONTROL_HEIGHT],style::input(&mut self.web_port).hint_text("8787").char_limit(5));self.web_port.retain(|c|c.is_ascii_digit());
            });
        if !running {
            if Self::primary(ui, t("Spustit webserver"), true) {
                match self.web_port.parse::<u16>().ok().filter(|p| *p > 0) {
                    Some(port) => match WebServer::start(
                        port,
                        self.web_lan,
                        ctx.clone(),
                        self.history.clone(),
                        self.prepared_queue.clone(),
                    ) {
                        Ok(s) => {
                            self.web_server = Some(s);
                            self.web_error = None;
                        }
                        Err(e) => self.web_error = Some(format!("{e:#}")),
                    },
                    None => self.web_error = Some("Port musí být 1–65535".into()),
                }
            }
        } else if let Some(server) = &self.web_server {
            let url = server.url();
            ui.separator();
            ui.strong(t("● Server běží").trim_start_matches("● "));
            ui.label(&url);
            if server.lan {
                ui.label(local_format!(
                    "LAN: http://IP-adresa-počítače:{}/ (případně povolit Windows Firewall)",
                    "LAN: http://computer-IP-address:{}/ (allow Windows Firewall if needed)",
                    "LAN: http://Computer-IP-Adresse:{}/ (ggf. Windows-Firewall freigeben)",
                    server.port
                ));
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(t("Otevřít webové GUI ↗").trim_end_matches(" ↗"))
                    .clicked()
                {
                    match server.launch_url() {
                        Ok(u) => ctx.open_url(egui::OpenUrl::new_tab(u)),
                        Err(e) => self.web_error = Some(format!("{e:#}")),
                    }
                }
                if ui.button(t("Kopírovat URL")).clicked() {
                    ctx.copy_text(url.clone());
                }
                if ui
                    .button(t("Dokumentace API ↗").trim_end_matches(" ↗"))
                    .clicked()
                {
                    match server.launch_url() {
                        Ok(u) => ctx.open_url(egui::OpenUrl::new_tab(
                            u.replace("/#launch=", "/docs-ui#launch="),
                        )),
                        Err(e) => self.web_error = Some(format!("{e:#}")),
                    };
                }
            });
            ui.label(t("API token · platí do zastavení serveru"));
            let mut token = server.token.clone();
            ui.add_sized(
                [ui.available_width(), CONTROL_HEIGHT],
                style::input(&mut token).password(true).interactive(false),
            );
            if ui.button(t("Kopírovat API token")).clicked() {
                ctx.copy_text(server.token.clone());
            }
            ui.label(RichText::new(t("Max. 128 MiB / fotografie. Náhled podle modelu. Jedna aktivní tisková úloha. Bez automatického opakování tisku.")).small().color(muted(ui)));
            if ui
                .add_enabled(!server.active(), egui::Button::new(t("Zastavit webserver")))
                .clicked()
                && server.stop()
            {
                self.web_server = None;
            }
        }
        if let Some(e) = &self.web_error {
            ui.label(RichText::new(t(e)).color(style::error(ui)));
        }
    }
    fn settings_window(&mut self, ctx: &egui::Context) {
        if self.web_open {
            self.settings_page = 1;
            self.language_open = true;
            self.web_open = false;
        }
        if !self.language_open {
            return;
        }
        let requested = self.settings_geometry.defaults();
        let (_, size) = style::dialog_geometry(ctx, requested);
        let viewport = egui::ViewportId::from_hash_of("instax-settings-native");
        let mut open = true;
        ctx.show_viewport_immediate(viewport,egui::ViewportBuilder::default().with_title(format!("Instax Desktop – {}",t("Nastavení"))).with_inner_size(size).with_min_inner_size([size.x.min(600.),size.y.min(380.)]).with_decorations(true).with_taskbar(false).with_minimize_button(false).with_maximize_button(false).with_resizable(true).with_visible(true),|child,_|{
            apply_style(child);
            if let Some(inner)=child.input(|i|i.viewport().inner_rect){self.settings_geometry.observe(inner.size());}
            if child.input(|i|i.viewport().close_requested()||i.key_pressed(egui::Key::Escape)){open=false;return;}
            let panel=style::dialog_fill(child,false);let sidebar=style::dialog_fill(child,true);
            let tabs=[(0,style::Icon::Monitor,local_format!("Vzhled a jazyk","Appearance and language","Darstellung und Sprache")),(2,style::Icon::Settings,local_format!("Ovládání a tisk","Controls and printing","Bedienung und Druck")),(3,style::Icon::History,local_format!("Historie a úložiště","History and storage","Verlauf und Speicher")),(1,style::Icon::Globe,"Web / REST API".to_owned()),(4,style::Icon::Info,local_format!("Nápověda","Help","Hilfe"))];
            egui::TopBottomPanel::bottom("settings-footer").frame(egui::Frame::new().fill(panel).inner_margin(SPACE_MD as i8)).show(child,|ui|{
                ui.horizontal(|ui|{if let Some(error)=&self.settings_error{ui.colored_label(style::error(ui),error);}ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if style::primary(ui,t("Zavřít"),true).clicked(){open=false;}});});
            });
            egui::SidePanel::left("settings-sidebar").resizable(false).exact_width(style::SETTINGS_NAV_WIDTH).frame(egui::Frame::new().fill(sidebar).inner_margin(SPACE_MD as i8)).show(child,|ui|{
                ui.horizontal(|ui|{let color=accent(ui);style::glyph(ui,style::Icon::Picture,style::ICON_SIZE,color);ui.strong("INSTAX Studio");});
                ui.small(t("Nastavení"));ui.add_space(SPACE_MD);
                for (i,icon,label) in &tabs{if style::nav_item(ui,*icon,label,self.settings_page==*i).clicked(){self.settings_page=*i;}}
                ui.separator();ui.small(env!("CARGO_PKG_VERSION"));
            });
            egui::CentralPanel::default().frame(egui::Frame::new().fill(panel).inner_margin(SPACE_LG as i8)).show(child,|ui|{
                if let Some((_,_,label))=tabs.iter().find(|(i,_,_)|*i==self.settings_page){ui.heading(label);}
                ui.small(local_format!("Změny se ukládají ihned.","Changes are saved immediately.","Änderungen werden sofort gespeichert."));ui.separator();
                egui::ScrollArea::vertical().id_salt(("settings-page-scroll",self.settings_page)).auto_shrink([false,false]).show(ui,|ui|{match self.settings_page{
                1=>self.web_controls(ui,child),
                2=>{self.everyday_settings(ui);self.ipp_settings(ui,child);section(ui,&local_format!("Chování aplikace","Application behavior","Anwendungsverhalten"),"",|ui|{if let Err(e)=style::bool_setting(ui,&mut self.minimize_to_tray,"MinimizeToTray",t("Minimalizovat do tray")){self.settings_error=Some(e.to_string());}if let Err(e)=style::bool_setting(ui,&mut self.close_to_tray,"CloseToTray",t("Zavřít do tray")){self.settings_error=Some(e.to_string());}});},
                3=>{self.everyday_storage(ui);section(ui,&local_format!("Ukládání fotografií","Photo storage","Fotospeicher"),&local_format!("Posledních 60 pokusů · malé náhledy.","Last 60 attempts · small previews.","Letzte 60 Versuche · kleine Vorschauen."),|ui|{let mut thumbs=self.history.lock().unwrap().thumbnails();if style::checkbox(ui,&mut thumbs,t("Ukládat malé náhledy (vypnutí odstraní i stávající)")).changed(){self.history.lock().unwrap().set_thumbnails(thumbs);self.history_gallery.clear();self.history_preview=None;}if ui.button(t("Historie tisku")).clicked(){self.history_open=true;}});},
                4=>{section(ui,&local_format!("Nápověda","Help","Hilfe"),"",|ui|{if ui.button(local_format!("Firmware a aktualizace","Firmware and updates","Firmware und Updates")).clicked(){self.firmware_open=true;}if ui.button(t("Diagnostika")).clicked(){self.show_diagnostics=true;}if ui.button("Web Studio").clicked(){self.open_studio(child);}});},
                _=>{section_frame(ui).show(ui,|ui|{ui.set_min_width(ui.available_width());style::theme_controls(ui);});ui.add_space(SPACE_MD);section_frame(ui).show(ui,|ui|{ui.set_min_width(ui.available_width());crate::i18n::controls(ui);});}
            } });
            });
        });
        self.language_open = open;
        if !open {
            self.ipp_confirm = None;
            self.wake_check_started = false;
            ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::Close);
            if let Err(e) = self.settings_geometry.close() {
                self.settings_error = Some(e.to_string());
            }
        }
    }

    fn events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.worker.rx.try_recv() {
            match event {
                Event::UsbDiscovered(items) => {
                    self.usb_seen = items;
                    self.usb_scan_running = false;
                    if self.job == Job::Diagnostic {
                        self.job = Job::Idle;
                    }
                    if !self.online
                        && self.usb_seen.len() == 1
                        && self.auto_search
                        && self.job == Job::Idle
                        && !self.share_pending
                        && !self.uncertain
                    {
                        self.usb_selected = Some(self.usb_seen[0].0.key);
                    }
                }
                Event::DetectedLinkUsb(items) => {
                    self.serial_candidates = items;
                    if !self.serial_candidates.is_empty() {
                        self.serial_report = Some(local_format!(
                            "Automaticky zjištěno {} Link USB portů. Pouze detekce; otevřete ruční diagnostiku.",
                            "Automatically detected {} Link USB ports. Detection only; open manual diagnostics.",
                            "{} Link-USB-Ports automatisch erkannt. Nur Erkennung; manuelle Diagnose öffnen.",
                            self.serial_candidates.len()
                        ));
                    } else {
                        self.serial_report = None;
                    }
                }
                Event::LinkSerialCandidates(result) => {
                    self.job = Job::Idle;
                    self.target_set = false;
                    match result {
                        Ok(items) => {
                            self.serial_candidates = items;
                            self.serial_report = Some(local_format!(
                                "Nalezeno {} portů",
                                "Found {} ports",
                                "{} Ports gefunden",
                                self.serial_candidates.len()
                            ));
                        }
                        Err(e) => self.serial_report = Some(e),
                    }
                }
                Event::LinkSerialReport(result) => {
                    self.job = Job::Idle;
                    self.target_set = false;
                    self.serial_report = Some(result.unwrap_or_else(|e| e));
                }
                Event::BleCandidates(result) => {
                    self.job = Job::Idle;
                    match result {
                        Ok(items) => {
                            self.ble_candidates = items;
                            if !self.online {
                                self.selected_ble = None;
                            }
                            self.ble_scan_error = None;
                            self.status = local_format!(
                                "Bluetooth · {} kandidátů",
                                "Bluetooth · {} candidates",
                                "Bluetooth · {} Kandidaten",
                                self.ble_candidates.len()
                            );
                        }
                        Err(e) => self.ble_scan_error = Some(e),
                    }
                }
                Event::BleDryRunDone(result) => {
                    self.job = Job::Idle;
                    match result {
                        Ok(()) => {
                            self.progress = 1.;
                            self.status =
                                "Test přenosu potvrzen · film i počítadlo beze změny".into();
                        }
                        Err(e) => {
                            self.online = false;
                            self.error = Some(e);
                            self.status = "Test přenosu nepotvrzen · tisk nebyl vyžádán".into();
                        }
                    }
                }
                Event::Discovering(stage) => {
                    self.status = stage;
                }
                Event::Connected(info) => {
                    if self.info.as_ref().is_none_or(|old| {
                        old.model != info.model
                            || old.connection != info.connection
                            || old.firmware != info.firmware
                    }) {
                        self.share_plan = None;
                        self.share_confirm = false;
                        if !self.share_pending {
                            self.share_message = None;
                        }
                    }
                    if self
                        .info
                        .as_ref()
                        .is_some_and(|old| old.model != info.model)
                        && self.job != Job::Printing
                    {
                        self.step = Step::Connect;
                        if let Some(doc) = self.doc.as_mut() {
                            doc.final_image = None;
                            doc.final_texture = None;
                        }
                    }
                    if self
                        .info
                        .as_ref()
                        .is_some_and(|old| old.identity() != info.identity())
                        && self.job != Job::Printing
                    {
                        if let Some(doc) = self.doc.as_mut() {
                            doc.final_image = None;
                            doc.final_texture = None;
                        }
                        if self.step == Step::Print {
                            self.step = Step::Edit;
                        }
                    }
                    self.info = Some(info);
                    self.online = true;
                    if let Some(step) = self.device_return.take() {
                        self.step = step;
                    }
                    if self.ipp_active.is_some() && self.job == Job::Connecting {
                        self.step = Step::Edit;
                    }
                    self.connection_error = None;
                    if matches!(self.job, Job::Connecting | Job::Refreshing) {
                        self.job = Job::Idle;
                    }
                    if !self.uncertain && !self.printed {
                        self.status = "Tiskárna připravena".into();
                    }
                }
                Event::WakeAck(ok) => {
                    self.wake_ack = ok;
                    self.wake_ack_at = if ok {
                        Some(std::time::Instant::now())
                    } else {
                        None
                    };
                }
                Event::Heartbeat(r) => {
                    self.online = true;
                    if let Some(i) = self.info.as_mut() {
                        i.battery = r.battery;
                        i.film = r.film;
                        i.status_bytes = r.status_bytes;
                        i.ejecting = r.ejecting;
                    }
                }
                Event::PowerConfig(result) => {
                    self.job = Job::Idle;
                    match result {
                        Ok(c) => {
                            self.power_config = Some(c);
                            self.power_error = None;
                        }
                        Err(e) => {
                            self.power_config = None;
                            self.power_error = Some(e);
                        }
                    }
                }
                Event::PoweredOff(result) => {
                    self.job = Job::Idle;
                    self.online = false;
                    self.target_set = false;
                    self.keep_awake = false;
                    self.wake_ack = false;
                    self.info = None;
                    self.selected_wifi = None;
                    self.power_config = None;
                    self.power_error = None;
                    match result {
                        Ok(()) => {
                            self.error = None;
                            self.status = "Tiskárna potvrdila vypnutí".into();
                        }
                        Err(e) => {
                            self.error = Some(local_format!(
                                "Vypnutí nebylo potvrzeno; zkontrolujte tiskárnu. {e}",
                                "Shutdown unconfirmed; check printer. {e}",
                                "Abschaltung unbestätigt; Drucker prüfen. {e}"
                            ));
                            self.status = "Stav napájení neznámý".into();
                        }
                    }
                }
                Event::Lost(e) => {
                    self.share_plan = None;
                    self.share_confirm = false;
                    self.next_search = std::time::Instant::now() + Duration::from_secs(15);
                    self.wake_ack = false;
                    self.online = false;
                    if self.job != Job::Printing {
                        if let Some(doc) = self.doc.as_mut() {
                            doc.final_image = None;
                            doc.final_texture = None;
                        }
                        if self.step == Step::Print && !self.printed {
                            self.step = Step::Edit;
                        }
                    }
                    if self.job == Job::Refreshing {
                        self.job = Job::Idle;
                    }
                    if !self.printed && !self.uncertain {
                        self.connection_error = Some(format!("Spojení přerušeno: {e}"));
                    }
                }
                Event::Diagnostics(log) => {
                    self.diagnostics = log;
                }
                Event::SharePreflight(result) => {
                    self.share_busy = false;
                    self.job = Job::Idle;
                    match result {
                        Ok(p) => {
                            self.share_message = Some(p.text());
                            self.share_plan = Some(p);
                        }
                        Err(e) => {
                            self.share_message = Some(e);
                            self.share_plan = None;
                        }
                    }
                    self.sync_keep();
                }
                Event::ShareProgress(p, status) => {
                    self.share_progress = p;
                    self.share_message = Some(status);
                }
                Event::ShareDone(result) => {
                    self.share_busy = false;
                    self.job = Job::Idle;
                    self.share_pending = crate::share_live::pending();
                    self.share_plan = None;
                    self.share_confirm = false;
                    if self.share_pending {
                        self.online = false;
                        self.info = None;
                        self.target_set = false;
                        self.auto_search = false;
                        self.keep_awake = false;
                        self.step = Step::Connect;
                        if let Some(d) = self.doc.as_mut() {
                            d.final_image = None;
                            d.final_texture = None;
                        }
                    }
                    self.share_message = Some(match result {
                        Ok(n) => format!(
                            "A7 acknowledged (program {n}); wait until printer finishes/restarts, reconnect manually and verify result. Do not power off during programming."
                        ),
                        Err(e) => format!(
                            "Update not confirmed: {e}. Do not retry or power off while the printer is programming."
                        ),
                    });
                    self.sync_keep();
                }
                Event::ShareVerified(result) => {
                    self.share_busy = false;
                    self.job = Job::Idle;
                    self.share_pending = crate::share_live::pending();
                    match result {
                        Ok(p) => {
                            self.share_message = Some(format!(
                                "Target version and new program number confirmed.\n{}",
                                p.text()
                            ));
                            self.share_plan = None;
                        }
                        Err(e) => self.share_message = Some(format!("Review required: {e}")),
                    }
                    self.sync_keep();
                }
                Event::ProbeUpdate(report) => {
                    self.probe_report = Some(report);
                }
                Event::ProbeDone(result) => {
                    self.job = Job::Idle;
                    match result {
                        Ok(report) => {
                            self.probe_report = Some(report);
                            self.probe_error = None;
                        }
                        Err(e) => self.probe_error = Some(e),
                    }
                }
                Event::PrintFailed { message, uncertain } => {
                    self.finish_history(
                        if uncertain {
                            crate::history::Outcome::Uncertain
                        } else {
                            crate::history::Outcome::Failed
                        },
                        &message,
                    );
                    if let Some(id) = self.web_job.take() {
                        self.web_report(
                            id,
                            if uncertain {
                                Phase::Uncertain
                            } else {
                                Phase::Failed
                            },
                            self.progress,
                            message.clone(),
                        );
                        self.web_notice = Some(local_format!(
                            "Web API · úloha #{id} · {}",
                            "Web API · job #{id} · {}",
                            "Web-API · Auftrag #{id} · {}",
                            if uncertain {
                                t("výsledek neznámý")
                            } else {
                                t("selhala")
                            }
                        ));
                    }
                    self.uncertain = uncertain;
                    self.job = Job::Idle;
                    self.online = false;
                    self.error = Some(message);
                    self.status = if uncertain {
                        "Výsledek tisku není potvrzen".into()
                    } else {
                        "Tisk nebyl zahájen".into()
                    };
                }
                Event::Error(e) => {
                    let connection_failure = matches!(self.job, Job::Connecting | Job::Refreshing);
                    if let Some(step) = self.device_return.take() {
                        self.step = step;
                    }
                    if self.job == Job::Connecting {
                        self.next_search = std::time::Instant::now() + Duration::from_secs(15);
                    }
                    if self.job == Job::Printing {
                        self.uncertain = true;
                        if let Some(id) = self.web_job.take() {
                            self.web_report(id, Phase::Uncertain, self.progress, e.clone());
                            self.web_notice = Some(local_format!(
                                "Web API · úloha #{id} · výsledek neznámý",
                                "Web API · job #{id} · outcome unknown",
                                "Web-API · Auftrag #{id} · Ergebnis unbekannt"
                            ));
                        }
                    }
                    self.finish_history(crate::history::Outcome::Uncertain, &e);
                    self.job = Job::Idle;
                    self.online = false;
                    if connection_failure {
                        self.connection_error = Some(e);
                    } else {
                        self.error = Some(e);
                    }
                    self.status = "Operace nebyla potvrzena".into();
                }
                Event::Progress(p, s) => {
                    if let Some(id) = self.web_job {
                        self.web_report(id, Phase::Printing, p, s.clone());
                    }
                    self.progress = p;
                    self.status = s;
                }
                Event::Printed => {
                    self.finish_history(crate::history::Outcome::Printed, "Tisk dokončen");
                    self.job = Job::Idle;
                    if let Some(id) = self.web_job.take() {
                        self.web_report(id, Phase::Printed, 1., "Tisk dokončen".into());
                        self.web_notice = Some(local_format!(
                            "Web API · úloha #{id} · dokončena",
                            "Web API · job #{id} · completed",
                            "Web-API · Auftrag #{id} · abgeschlossen"
                        ));
                    } else {
                        self.printed = true;
                        self.saved_draft = None;
                        self.draft_due = None;
                        if self.everyday.restore_draft {
                            if let Some(k) = draft_key() {
                                let _ = k.delete_value("PhotoDraft");
                            }
                        }
                        self.step = Step::History;
                        self.history_gallery_selected = None;
                        self.history_gallery_page = 0;
                    }
                    self.progress = 1.;
                    self.status = "Tisk dokončen".into();
                    self.error = None;
                }
                Event::Disconnected => {
                    self.connection_error = None;
                    self.share_plan = None;
                    self.share_confirm = false;
                    self.wake_ack = false;
                    self.target_set = false;
                    self.selected_wifi = None;
                    self.online = false;
                    self.info = None;
                    self.power_config = None;
                    self.power_error = None;
                    self.job = Job::Idle;
                }
            }
        }
        if let Some(rx) = &self.research_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.research_rx = None;
                    self.firmware_download = None;
                    self.research_result = Some(r);
                }
                Err(TryRecvError::Disconnected) => {
                    self.research_rx = None;
                    self.firmware_download = None;
                    self.research_result =
                        Some(Err(t("Výzkumná úloha skončila bez výsledku").into()));
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
            }
        }
        if let Some(rx) = &self.firmware_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.firmware_rx = None;
                    self.firmware_result = Some(r);
                }
                Err(TryRecvError::Disconnected) => {
                    self.firmware_rx = None;
                    self.firmware_result = Some(Err(t("Analýza skončila bez výsledku").into()));
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(r) => {
                    self.loading = None;
                    match r {
                        Ok((path, img)) => {
                            self.clipboard_notice = None;
                            self.ipp_active = None;
                            let mut doc = Document::new(ctx, path, img);
                            if let Some(saved) = self
                                .restore_pending
                                .take()
                                .filter(|s| s.path == doc.path && s.valid())
                            {
                                doc.crop = saved.edit.crop;
                                doc.adjustments = saved.edit.adjustments;
                                doc.finish = saved.edit.finish;
                                doc.set_angle(saved.edit.angle);
                                doc.update_preview();
                            }
                            self.doc = Some(doc);
                            self.step = Step::Edit;
                        }
                        Err(e) => {
                            self.restore_pending = None;
                            self.error = Some(e);
                        }
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.restore_pending = None;
                    self.loading = None;
                    self.error = Some("Dekodér ukončen bez výsledku".into());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.wifi_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.wifi_rx = None;
                    match r {
                        Ok(n) => {
                            self.wifi = n;
                            if self.wifi.is_empty() {
                                self.status="Nebyla nalezena síť INSTAX. Zkontrolujte napájení nebo otevřete Wi-Fi Windows.".into();
                            }
                        }
                        Err(e) => self.connection_error = Some(format!("Wi-Fi: {e:#}")),
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.wifi_rx = None;
                }
                _ => {}
            }
        }
        self.sync_keep();
    }
    fn headline(ui: &mut egui::Ui, kicker: &str, title: &str, description: &str) {
        ui.label(
            RichText::new(t(kicker))
                .size(TYPE_BODY)
                .color(accent(ui))
                .strong(),
        );
        ui.label(RichText::new(title).size(TYPE_TITLE).strong());
        ui.label(RichText::new(description).color(muted(ui)));
    }
    fn primary(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
        style::primary(ui, label, enabled).clicked()
    }
    fn battery_status(level: Option<u8>, charging: bool) -> String {
        let label = match level {
            Some(3) => local_format!("Vysoká", "High", "Hoch"),
            Some(2) => local_format!("Střední", "Medium", "Mittel"),
            Some(1) => local_format!("Nízká", "Low", "Niedrig"),
            Some(0) => local_format!("Vybitá", "Empty", "Leer"),
            _ => "—".to_owned(),
        };
        if charging {
            format!(
                "{} · {}",
                label,
                local_format!("Nabíjení", "Charging", "Lädt")
            )
        } else {
            label
        }
    }
    fn paint_battery(ui: &egui::Ui, r: egui::Rect, level: Option<u8>, charging: bool) {
        let body = egui::Rect::from_min_size(r.min + egui::vec2(0., 1.), egui::vec2(25., 14.));
        let ink = ui.visuals().weak_text_color();
        let fill = if level.is_some_and(|n| n <= 1) {
            style::error(ui)
        } else {
            style::success(ui)
        };
        let p = ui.painter();
        p.rect_stroke(
            body,
            3,
            egui::Stroke::new(1.2_f32, ink),
            egui::StrokeKind::Inside,
        );
        p.rect_filled(
            egui::Rect::from_min_size(
                body.right_center() + egui::vec2(1., -3.),
                egui::vec2(3., 6.),
            ),
            1,
            ink,
        );
        for n in 0..3 {
            let part = egui::Rect::from_min_size(
                body.min + egui::vec2(3. + n as f32 * 7., 3.),
                egui::vec2(5., 8.),
            );
            p.rect_filled(
                part,
                1,
                if level.is_some_and(|v| n < v) {
                    fill
                } else {
                    ui.visuals().widgets.inactive.bg_fill
                },
            );
        }
        if charging {
            let c = body.center();
            let pts = vec![
                c + egui::vec2(1., -7.),
                c + egui::vec2(-5., 1.),
                c + egui::vec2(-1., 1.),
                c + egui::vec2(-2., 7.),
                c + egui::vec2(5., -2.),
                c + egui::vec2(1., -2.),
            ];
            p.add(egui::Shape::convex_polygon(
                pts,
                ui.visuals().panel_fill,
                egui::Stroke::new(0.8_f32, ink),
            ));
        }
    }
    fn battery_indicator(ui: &mut egui::Ui, info: Option<&Info>, with_label: bool) {
        let level = info.map(|i| i.battery_level());
        let charging = info.is_some_and(|i| i.charging());
        let status = Self::battery_status(level, charging);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_XS;
            if with_label {
                ui.small(t("Baterie"));
            }
            let (r, response) = ui.allocate_exact_size(egui::vec2(29., 16.), egui::Sense::hover());
            Self::paint_battery(ui, r, level, charging);
            response.on_hover_text(format!("{}: {}", t("Baterie"), status));
            ui.small(status);
        });
    }
    fn printer_status(&self, ui: &mut egui::Ui) {
        let dot = if self.online {
            style::success(ui)
        } else {
            muted(ui)
        };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(10., 10.), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 4., dot);
            ui.strong(if self.online {
                t("Připojeno")
            } else {
                t("Nepřipojeno")
            });
        });
        if let Some(i) = &self.info {
            ui.label(format!("INSTAX · {} · {}", i.model, i.connection));
            ui.horizontal_wrapped(|ui| {
                ui.label(local_format!(
                    "Film: {} / 10",
                    "Film: {} / 10",
                    "Film: {} / 10",
                    i.film
                ));
                ui.separator();
                Self::battery_indicator(ui, self.online.then_some(i), true);
            });
            if self.online && i.film <= 2 {
                ui.colored_label(
                    style::error(ui),
                    local_format!("Dochází film", "Low film", "Wenig Film"),
                );
            }
            let (amount, currency, approximate) = self.everyday.effective_cost(i.profile().unwrap_or(self.offline_profile));
            if amount > 0. {
                ui.small(format!(
                    "{}: {}",
                    if approximate { local_format!("Přibližná cena za výtisk", "Approximate cost per print", "Richtpreis pro Ausdruck") } else { local_format!("Cena za výtisk", "Cost per print", "Preis pro Ausdruck") },
                    crate::i18n::format_price(amount, currency)
                ));
            }
            if self.online {
                if i.ejecting {
                    ui.label(if i.connection.starts_with("Bluetooth") {
                        t("Tiskový mechanismus pracuje")
                    } else {
                        t("Vysouvání filmu")
                    });
                }
                if i.connection.starts_with("Bluetooth") && i.status_bytes[1] & 4 != 0 {
                    ui.label(t("Tiskárna hlásí chybu mechanismu; tisk blokován."));
                }
                if i.film == 0 {
                    ui.label(if i.connection.starts_with("Bluetooth") {
                        t("Film hlášen jako 0 · zkontrolujte kazetu a krycí list; tisk blokován.")
                    } else {
                        t("Došel film")
                    });
                }
                if i.profile() == Some(protocol::ModelProfile::LinkWide)
                    && crate::ble::firmware_0100(&i.firmware)
                {
                    ui.label(RichText::new(t("Link WIDE: FW 0100 – aktualizujte firmware v oficiální aplikaci před tiskem (hlášená chyba BLE bufferu).")).color(style::warning(ui)));
                }
                if i.film > 10 {
                    ui.label(t("Neobvyklý stav filmu"));
                }
                if i.cover_open_hint() {
                    ui.label(t("Možná otevřený kryt (neověřený příznak)"));
                }
            }
        }
    }
    fn open_studio(&mut self, ctx: &egui::Context) {
        if !self.web_server.as_ref().is_some_and(|s| s.alive()) {
            let Some(port) = self.web_port.parse::<u16>().ok().filter(|p| *p > 0) else {
                self.web_open = true;
                return;
            };
            match WebServer::start(
                port,
                self.web_lan,
                ctx.clone(),
                self.history.clone(),
                self.prepared_queue.clone(),
            ) {
                Ok(s) => self.web_server = Some(s),
                Err(e) => {
                    self.web_error = Some(format!("{e:#}"));
                    self.web_open = true;
                    return;
                }
            }
        }
        if let Some(server) = &self.web_server {
            match server.launch_url() {
                Ok(u) => ctx.open_url(egui::OpenUrl::new_tab(u)),
                Err(e) => {
                    self.web_error = Some(format!("{e:#}"));
                    self.web_open = true;
                }
            }
        }
    }
    fn disconnect_studio(&mut self) {
        if self.job == Job::Idle
            && !self.uncertain
            && !self.web_server.as_ref().is_some_and(|s| s.active())
        {
            self.auto_search = false;
            self.keep_awake = false;
            self.worker.keep.store(false, Ordering::Relaxed);
            self.job = Job::Connecting;
            if self.worker.tx.send(Command::Disconnect).is_err() {
                self.job = Job::Idle;
            }
        }
    }
    fn printer_art(ui: &mut egui::Ui, model: &str) {
        let n = model.to_ascii_uppercase();
        let (key, bytes): (&str, &[u8]) = match n.as_str() {
            "SP-3" => ("sp3", include_bytes!("../assets/printers/sp3.png")),
            "MINI LINK 1" => ("mini1", include_bytes!("../assets/printers/mini1.png")),
            "MINI LINK 2" => ("mini2", include_bytes!("../assets/printers/mini2.png")),
            "MINI LINK 3" => ("mini3", include_bytes!("../assets/printers/mini3.png")),
            "MINI LINK+" => (
                "miniPlus",
                include_bytes!("../assets/printers/miniPlus.png"),
            ),
            "MINI LINK 1/2" | "MINI LINK (NEURČENO)" => {
                ("mini", include_bytes!("../assets/printers/mini.png"))
            }
            "SQUARE LINK" | "SQUARE LINK (NEURČENO)" => {
                ("square", include_bytes!("../assets/printers/square.png"))
            }
            "LINK WIDE" | "LINK WIDE (NEURČENO)" => {
                ("wide", include_bytes!("../assets/printers/wide.png"))
            }
            "LINK WIDE 2" => ("wide2", include_bytes!("../assets/printers/wide2.png")),
            _ => ("unknown", include_bytes!("../assets/printers/unknown.png")),
        };
        let id = egui::Id::new(("printer-art", key));
        let cached = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(id));
        let texture = cached.or_else(|| {
            let img = image::load_from_memory(bytes).ok()?.to_rgba8();
            let tex = ui.ctx().load_texture(
                key,
                egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(id, tex.clone()));
            Some(tex)
        });
        if let Some(texture) = texture {
            ui.add(egui::Image::new(&texture).fit_to_exact_size(egui::vec2(88., 79.2)));
        } else {
            let c = muted(ui);
            style::glyph(ui, style::Icon::Printer, 36., c);
        }
    }
    fn gallery_texture(&mut self, ctx: &egui::Context, id: &str) -> Option<egui::TextureHandle> {
        if let Some(tex) = self.history_gallery.get(id) {
            return Some(tex.clone());
        }
        let data = self
            .history
            .lock()
            .unwrap()
            .entries()
            .iter()
            .find(|e| e.id == id && e.outcome == crate::history::Outcome::Printed)
            .map(|e| e.thumbnail.clone())?;
        if data.is_empty() {
            return None;
        }
        let im = image::load_from_memory(&data).ok()?.to_rgb8();
        let tex = ctx.load_texture(
            format!("gallery-{id}"),
            egui::ColorImage::from_rgb([im.width() as usize, im.height() as usize], im.as_raw()),
            egui::TextureOptions::LINEAR,
        );
        self.history_gallery.insert(id.to_owned(), tex.clone());
        Some(tex)
    }
    fn restore_proof(&mut self, ctx: &egui::Context, id: &str) {
        if !self.can_select_device() || self.loading.is_some() {
            return;
        }
        let result = self.history.lock().unwrap().read_proof(id);
        match result {
            Ok(img) if self.online && img.dimensions() == self.profile().dimensions() => {
                self.ipp_active = None;
                let mut doc = Document::new(ctx, PathBuf::from("Reprint"), img);
                doc.print_stats = photo::PrintStats::from_image(&doc.image);
                doc.final_texture = Some(ctx.load_texture(
                    "reprint-final",
                    egui::ColorImage::from_rgb(
                        [doc.image.width() as usize, doc.image.height() as usize],
                        doc.image.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                ));
                doc.final_image = Some(doc.image.clone());
                self.doc = Some(doc);
                self.step = Step::Print;
                self.printed = false;
                self.error = None;
                self.progress = 0.;
            }
            Ok(_) => {
                self.error = Some(local_format!(
                    "Připojte tiskárnu stejného formátu.",
                    "Connect a printer of the same format.",
                    "Drucker desselben Formats verbinden."
                ))
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
    fn history_page(&mut self, ui: &mut egui::Ui) {
        Self::headline(
            ui,
            "TISKOVÉ STUDIO / 04",
            &local_format!("Historie tisku", "Print history", "Druckverlauf"),
            &local_format!(
                "Potvrzené výtisky z Windows a webu. Náhledy, nikoli originální fotografie.",
                "Confirmed Windows and web prints. Previews, not original photos.",
                "Bestätigte Windows- und Web-Drucke. Vorschauen, keine Originalfotos."
            ),
        );
        ui.add_space(SPACE_MD);
        let entries = {
            let h = self.history.lock().unwrap();
            h.entries()
                .iter()
                .filter(|e| e.outcome == crate::history::Outcome::Printed)
                .map(|e| {
                    (
                        e.id.clone(),
                        e.model.clone(),
                        e.connection.clone(),
                        e.source.clone(),
                        e.finished.unwrap_or(e.started),
                        !e.thumbnail.is_empty(),
                        e.proof,
                    )
                })
                .collect::<Vec<_>>()
        };
        self.history_gallery
            .retain(|id, _| entries.iter().any(|e| &e.0 == id && e.5));
        if entries.is_empty() {
            section_frame(ui).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let c = muted(ui);
                    style::glyph(ui, style::Icon::Picture, 32., c);
                    ui.heading(local_format!(
                        "Zatím žádné výtisky",
                        "No prints yet",
                        "Noch keine Ausdrucke"
                    ));
                    ui.label(local_format!(
                        "Po dokončení tisku se zde zobrazí fotografie.",
                        "Your photo will appear here after printing.",
                        "Nach dem Druck erscheint das Foto hier."
                    ));
                    if Self::primary(
                        ui,
                        &local_format!("Přejít na fotografie", "Go to photos", "Zu den Fotos"),
                        true,
                    ) {
                        self.step = Step::Edit;
                        self.printed = false;
                    }
                });
            });
            return;
        }
        let selected = self
            .history_gallery_selected
            .as_ref()
            .and_then(|id| entries.iter().find(|e| &e.0 == id))
            .unwrap_or(&entries[0]);
        let tex = if selected.5 {
            self.gallery_texture(ui.ctx(), &selected.0)
        } else {
            None
        };
        ui.columns(2, |cols| {
            section_frame(&cols[0]).show(&mut cols[0], |ui| {
                ui.set_min_width(ui.available_width());
                ui.heading(local_format!(
                    "Vybraný výtisk",
                    "Selected print",
                    "Ausgewählter Ausdruck"
                ));
                ui.vertical_centered(|ui| {
                    if let Some(tex) = &tex {
                        let size = tex.size_vec2();
                        let g = style::FilmGeometry::from_raster_aspect(size.x / size.y);
                        let side =
                            style::print_film_side(ui.available_width(), 250., size.x / size.y);
                        let (bounds, _) = g.rects(egui::Pos2::ZERO, side);
                        let (allocated, _) =
                            ui.allocate_exact_size(bounds.size(), egui::Sense::hover());
                        let (outer, pic) = g.rects(allocated.min, side);
                        ui.painter().rect_filled(outer, 2, Color32::from_gray(248));
                        ui.painter().image(
                            tex.id(),
                            pic,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.label(local_format!(
                            "Náhled není dostupný.",
                            "Preview is unavailable.",
                            "Vorschau nicht verfügbar."
                        ));
                    }
                });
            });
            section_frame(&cols[1]).show(&mut cols[1], |ui| {
                ui.set_min_width(ui.available_width());
                ui.colored_label(style::success(ui), t("Tisk dokončen"));
                ui.heading(&selected.1);
                ui.label(&selected.2);
                ui.small(crate::history::format_timestamp(selected.4));
                ui.small(if selected.3 == "web" {
                    "Web"
                } else {
                    "Windows"
                });
                if Self::primary(
                    ui,
                    &local_format!("Přejít na fotografie", "Go to photos", "Zu den Fotos"),
                    true,
                ) {
                    self.step = Step::Edit;
                    self.printed = false;
                }
                if selected.6
                    && ui
                        .add_enabled(
                            self.can_select_device() && self.loading.is_none() && self.online,
                            egui::Button::new(local_format!(
                                "Připravit opakovaný tisk",
                                "Prepare reprint",
                                "Erneuten Druck vorbereiten"
                            )),
                        )
                        .clicked()
                {
                    let replace = self.doc.is_some() && !self.printed;
                    if !replace
                        || rfd::MessageDialog::new()
                            .set_title("INSTAX")
                            .set_description(local_format!(
                                "Nahradit rozpracovanou fotografii?",
                                "Replace current photo?",
                                "Aktuelles Foto ersetzen?"
                            ))
                            .set_buttons(rfd::MessageButtons::YesNo)
                            .show()
                            == rfd::MessageDialogResult::Yes
                    {
                        self.restore_proof(ui.ctx(), &selected.0);
                    }
                }
                if ui.button(t("Historie tisku")).clicked() {
                    self.history_open = true;
                }
            });
        });
        ui.add_space(SPACE_MD);
        section_frame(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.heading(local_format!(
                "Předchozí výtisky",
                "Previous prints",
                "Frühere Ausdrucke"
            ));
            let pages = entries.len().div_ceil(12);
            self.history_gallery_page = self.history_gallery_page.min(pages - 1);
            let start = self.history_gallery_page * 12;
            let columns = ((ui.available_width() / 120.).floor() as usize).clamp(2, 6);
            for row in entries[start..(start + 12).min(entries.len())].chunks(columns) {
                ui.columns(columns, |cols| {
                    for (col, e) in cols.iter_mut().zip(row) {
                        section_frame(col).show(col, |ui| {
                            ui.set_min_width(ui.available_width());
                            if e.5 {
                                if let Some(tex) = self.gallery_texture(ui.ctx(), &e.0) {
                                    let size = tex.size_vec2();
                                    let scale = (ui.available_width() / size.x).min(80. / size.y);
                                    if ui
                                        .add(
                                            egui::Image::new(&tex)
                                                .fit_to_exact_size(size * scale)
                                                .sense(egui::Sense::click()),
                                        )
                                        .clicked()
                                    {
                                        self.history_gallery_selected = Some(e.0.clone());
                                    }
                                }
                            }
                            if ui.selectable_label(selected.0 == e.0, &e.1).clicked() {
                                self.history_gallery_selected = Some(e.0.clone());
                            }
                            ui.small(crate::history::format_timestamp(e.4));
                        });
                    }
                });
                ui.add_space(SPACE_SM);
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.history_gallery_page > 0, egui::Button::new(t("Zpět")))
                    .clicked()
                {
                    self.history_gallery_page -= 1;
                }
                ui.label(format!("{} / {}", self.history_gallery_page + 1, pages));
                if ui
                    .add_enabled(
                        self.history_gallery_page + 1 < pages,
                        egui::Button::new(t("Další")),
                    )
                    .clicked()
                {
                    self.history_gallery_page += 1;
                }
            });
        });
    }
    fn connect_page(&mut self, ui: &mut egui::Ui) {
        Self::headline(
            ui,
            "TISKOVÉ STUDIO / 01",
            t("Připojte tiskárnu"),
            &local_format!(
                "Zapněte tiskárnu. Aplikace ji automaticky vyhledá.",
                "Turn on your printer. The app will find it automatically.",
                "Schalten Sie den Drucker ein. Die App sucht automatisch danach."
            ),
        );
        ui.add_space(SPACE_MD);
        let connected = self.online;
        let idle = self.job == Job::Idle
            && !self.uncertain
            && !self.web_server.as_ref().is_some_and(|s| s.active());
        ui.columns(2, |cols| {
            section_frame(&cols[0]).show(&mut cols[0], |ui| {
                ui.set_min_width(ui.available_width());
                ui.heading(t("Způsob připojení"));
                self.usb_picker(ui);
                ui.add_space(SPACE_SM);
                let transports = [
                    (
                        protocol::Transport::Auto,
                        style::Icon::Plug,
                        t("Automaticky"),
                    ),
                    (protocol::Transport::Wifi, style::Icon::Globe, "Wi-Fi"),
                    (protocol::Transport::Usb, style::Icon::Usb, "USB"),
                    (
                        protocol::Transport::Ble,
                        style::Icon::Bluetooth,
                        "Bluetooth",
                    ),
                ];
                for pair in transports.chunks(2) {
                    ui.columns(2, |columns| {
                        for (col, (mode, icon, label)) in
                            columns.iter_mut().zip(pair.iter().copied())
                        {
                            if style::transport_tile(
                                col,
                                icon,
                                label,
                                self.transport == mode,
                                idle && !connected,
                            )
                            .clicked()
                            {
                                self.transport = mode;
                                self.selected_ble = None;
                                self.auto_search = mode == protocol::Transport::Auto;
                                self.next_search = std::time::Instant::now();
                                if mode != protocol::Transport::Auto {
                                    self.connect(false);
                                }
                            }
                        }
                    });
                    ui.add_space(SPACE_XS);
                }
                ui.add_space(SPACE_SM);
                if connected {
                    if ui
                        .add_enabled(idle, egui::Button::new(t("Odpojit tiskárnu")))
                        .clicked()
                    {
                        self.disconnect_studio();
                    }
                } else if self.job == Job::Connecting {
                    ui.horizontal(|ui| {
                        style::spinner_slot(ui, true);
                        ui.label(local_format!(
                            "Hledám tiskárnu…",
                            "Searching for printer…",
                            "Drucker wird gesucht…"
                        ));
                    });
                } else if Self::primary(ui, t("Připojit tiskárnu"), idle) {
                    self.auto_search = self.transport == protocol::Transport::Auto;
                    self.connect(false);
                }
                ui.add_space(SPACE_SM);
                if !connected && self.transport == protocol::Transport::Auto {
                    style::checkbox(
                        ui,
                        &mut self.auto_search,
                        &local_format!(
                            "Automaticky hledat tiskárnu",
                            "Find printer automatically",
                            "Drucker automatisch suchen"
                        ),
                    );
                }
                ui.separator();
                if ui
                    .button(local_format!(
                        "Možnosti připojení",
                        "Connection options",
                        "Verbindungsoptionen"
                    ))
                    .clicked()
                {
                    self.connection_tab = match self.transport {
                        protocol::Transport::Auto => 0,
                        protocol::Transport::Usb => 1,
                        protocol::Transport::Wifi => 2,
                        protocol::Transport::Ble => 3,
                    };
                    self.connection_details = true;
                }
                if ui
                    .add_enabled(idle, egui::Button::new(t("Otevřít editor bez tiskárny")))
                    .clicked()
                {
                    self.step = Step::Edit;
                }
                if ui.button("Web Studio").clicked() {
                    self.open_studio(ui.ctx());
                }
            });
            section_frame(&cols[1]).show(&mut cols[1], |ui| {
                ui.set_min_width(ui.available_width());
                ui.heading(local_format!(
                    "Stav tiskárny",
                    "Printer status",
                    "Druckerstatus"
                ));
                if !connected && self.connection_error.is_some() && self.job == Job::Idle {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(local_format!(
                            "Tiskárna není připojena.",
                            "Printer is not connected.",
                            "Drucker ist nicht verbunden."
                        ));
                        if ui.button(t("Diagnostika")).clicked() {
                            self.show_diagnostics = true;
                        }
                    });
                }
                ui.add_space(SPACE_SM);
                ui.horizontal(|ui| {
                    Self::printer_art(
                        ui,
                        self.info
                            .as_ref()
                            .filter(|_| connected)
                            .map(|i| i.model.as_str())
                            .unwrap_or("INSTAX"),
                    );
                    ui.vertical(|ui| {
                        ui.strong(
                            self.info
                                .as_ref()
                                .filter(|_| connected)
                                .map(|i| i.model.as_str())
                                .unwrap_or("INSTAX"),
                        );
                        ui.label(if connected {
                            t("Připojeno").to_owned()
                        } else if self.auto_search {
                            local_format!(
                                "Čekám na tiskárnu",
                                "Waiting for printer",
                                "Warte auf Drucker"
                            )
                        } else {
                            t("Nepřipojeno").to_owned()
                        });
                    });
                });
                ui.add_space(SPACE_SM);
                let film = self.info.as_ref().filter(|_| connected).map(|i| i.film);
                ui.label(format!(
                    "Film · {} / 10",
                    film.map(|v| v.to_string()).unwrap_or_else(|| "—".into())
                ));
                ui.horizontal(|ui| {
                    let w = ((ui.available_width() - 9. * SPACE_XS) / 10.).max(5.);
                    ui.spacing_mut().item_spacing.x = SPACE_XS;
                    for n in 0..10 {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(w, SPACE_XL), egui::Sense::hover());
                        ui.painter().rect_filled(
                            r,
                            3,
                            if film.is_some_and(|f| n < f) {
                                style::raw_accent(ui)
                            } else {
                                ui.visuals().widgets.inactive.bg_fill
                            },
                        );
                    }
                });
                ui.add_space(SPACE_SM);
                egui::Grid::new("studio-printer-facts")
                    .num_columns(2)
                    .spacing([SPACE_MD, SPACE_SM])
                    .show(ui, |ui| {
                        let i = self.info.as_ref().filter(|_| connected);
                        for (label, value) in [
                            (t("Připojení"), i.map(|i| i.connection.clone())),
                            ("Firmware", i.map(|i| i.firmware.clone())),
                            (t("Celkem vytištěno"), i.map(|i| i.total.to_string())),
                        ] {
                            ui.small(label);
                            ui.label(value.unwrap_or_else(|| "—".into()));
                            ui.end_row();
                        }
                        ui.small(t("Baterie"));
                        Self::battery_indicator(ui, i, false);
                        ui.end_row();
                    });
                ui.separator();
                ui.add_enabled(
                    connected && !self.is_ble(),
                    style::Checkbox::new(&mut self.keep_awake, t("Neuspávat tiskárnu i na pozadí")),
                );
                if connected
                    && ui
                        .add_enabled(idle, egui::Button::new(t("Obnovit stav")))
                        .clicked()
                {
                    self.refresh_from_tray();
                }
                if ui
                    .button(local_format!(
                        "Firmware a aktualizace",
                        "Firmware and updates",
                        "Firmware und Updates"
                    ))
                    .clicked()
                {
                    self.firmware_open = true;
                }
                if !connected {
                    ui.small(local_format!(
                        "Zapněte tiskárnu nebo připojte datový USB kabel.",
                        "Turn on the printer or connect its USB data cable.",
                        "Schalten Sie den Drucker ein oder verbinden Sie das USB-Datenkabel."
                    ));
                }
            });
        });
    }
    fn advanced_connection_page(&mut self, ui: &mut egui::Ui) {
        ui.heading(local_format!(
            "Možnosti připojení",
            "Connection options",
            "Verbindungsoptionen"
        ));
        ui.small(local_format!(
            "Vyberte způsob připojení nebo pokročilé možnosti.",
            "Choose a transport or advanced options.",
            "Verbindung oder erweiterte Optionen wählen."
        ));
        let advanced = local_format!("Pokročilé", "Advanced", "Erweitert");
        let tabs = [
            (0, style::Icon::Plug, t("Automaticky")),
            (1, style::Icon::Usb, "USB"),
            (2, style::Icon::Globe, "Wi-Fi"),
            (3, style::Icon::Bluetooth, "Bluetooth"),
            (4, style::Icon::Settings, advanced.as_str()),
        ];
        let width = (ui.available_width() - 4. * SPACE_XS) / 5.;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_XS;
            for (index, icon, label) in tabs {
                if style::editor_tab(ui, icon, label, width, self.connection_tab == index, true)
                    .clicked()
                {
                    self.connection_tab = index;
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("connection-options-content").auto_shrink([false,false]).show(ui,|ui|{
        if !self.online&&ui.add_enabled(self.job==Job::Idle&&!self.uncertain,egui::Button::new(t("Otevřít editor bez tiskárny"))).clicked(){self.step=Step::Edit;}
        if self.connection_tab==0{section(ui,t("Způsob připojení"),t("Auto ověří USB → Wi-Fi → Bluetooth LE. Neúspěšný handshake neznamená připojeno."),|ui|{
            ui.label(t("USB CDC · 04CB:5015 · automatické vyhledání COM portu. PIN ani IP pro USB nejsou potřeba."));
            ui.small(local_format!("Pro nastavení adresy a PINu otevřete kartu Wi-Fi.","Open the Wi-Fi tab to configure the address and PIN.","Adresse und PIN im WLAN-Tab konfigurieren."));
            if self.target_set{ui.small(t("Změna režimu se použije až po novém připojení; během tisku se transport nepřepíná."));}
        });}
        if self.connection_tab==1{section(ui,"USB",t("USB CDC · 04CB:5015 · automatické vyhledání COM portu. PIN ani IP pro USB nejsou potřeba."),|ui|{ui.small(local_format!("Zapněte tiskárnu a připojte datový kabel.","Turn on the printer and connect its data cable.","Drucker einschalten und Datenkabel anschließen."));});}
        if self.connection_tab==2 {
        section(ui,t("Wi-Fi připojení"),t("Vyberte síť INSTAX, nikoli domácí Wi-Fi. Pro souběžný REST API přístup použijte Ethernet nebo druhý Wi-Fi adaptér."),|ui|{
            ui.horizontal_wrapped(|ui|{if ui.add_enabled(self.wifi_rx.is_none()&&self.job==Job::Idle,egui::Button::new(t("Vyhledat tiskárny Wi-Fi"))).clicked(){self.scan(ui.ctx());}if ui.button(t("Otevřít Wi-Fi Windows ↗").trim_end_matches(" ↗")).clicked(){if let Err(e)=crate::wifi::settings(){self.connection_error=Some(e.to_string());}}style::spinner_slot(ui,self.wifi_rx.is_some());});
            ui.add_enabled(self.job==Job::Idle,style::Checkbox::new(&mut self.auto_wifi,t("Povolit automatické přepnutí na síť INSTAX (může odpojit internet)")));
            for network in self.wifi.clone(){ui.horizontal(|ui|{ui.strong(&network.ssid);ui.label(format!("{} %",network.signal));if ui.add_enabled(network.can_join()&&self.job==Job::Idle,egui::Button::new(t("Připojit Wi-Fi"))).clicked(){self.join(network.clone(),ui.ctx());}if !network.can_join(){ui.label(t("Připojte přes Windows"));}});}
            ui.label(RichText::new(t("Nebo se připojte k síti INSTAX ručně. Pokud Windows hlásí ‚Bez internetu‘, zůstaňte připojeni.")).small().color(muted(ui)));
        });
        }
        if self.connection_tab==3{
            section(ui,t("Bluetooth zařízení"),t("Vyberte konkrétní tiskárnu, pokud je v okolí více zařízení. Aktivní tiskárnu nejprve odpojte."),|ui|{
                if ui.add_enabled(!self.online&&self.job==Job::Idle&&!self.uncertain&&!self.web_server.as_ref().is_some_and(|s|s.active()),egui::Button::new(t("Vyhledat Bluetooth"))).clicked(){
                    self.ble_candidates.clear();self.selected_ble=None;self.ble_scan_error=None;self.job=Job::Diagnostic;
                    if self.worker.tx.send(Command::ScanBle).is_err(){self.job=Job::Idle;self.ble_scan_error=Some(t("Worker není dostupný").into());}
                }
                for candidate in &self.ble_candidates {ui.horizontal_wrapped(|ui|{
                    let label=if candidate.name.is_empty(){candidate.id.as_str()}else{candidate.name.as_str()};
                    Self::printer_art(ui,label);
                    if ui.add_enabled(!self.online&&self.job==Job::Idle,egui::Button::new(label).selected(self.selected_ble.as_ref()==Some(&candidate.id))).clicked(){self.selected_ble=Some(candidate.id.clone());self.transport=protocol::Transport::Ble;}
                    if let Some(rssi)=candidate.rssi{ui.label(format!("{rssi} dBm"));}ui.label(if candidate.service{"INSTAX GATT"}else{t("název INSTAX · ověřit")});
                });}
                if let Some(e)=&self.ble_scan_error{ui.label(t(e));}
                if self.selected_ble.is_some()&&ui.button(t("Zrušit výběr Bluetooth")).clicked(){self.selected_ble=None;}
            });
        }
        if self.connection_tab==4{if self.serial_candidates.iter().any(|c|c.kind.starts_with("USB")){ui.label(t("Nalezen Link USB port · podrobnosti a ruční ověření níže."));}
        ui.collapsing(t("Experimentální Link USB / Bluetooth Classic (COM)"),|ui|{
            ui.label(t("Spárujte INSTAX (ANDROID) ve Windows a vytvořte odchozí Bluetooth COM port, případně připojte Link USB 04CB:5019 / 501C / 0309. Vyberte pouze port patřící tiskárně. USB BOD/BO23/LINK3: ruční servisní BE diagnostika. BOD/BO23: volitelný syntetický RGB test po potvrzení 4F; LINK3 pouze čtení. Bluetooth Classic COM: JPEG test. Po USB testu tiskárnu vypněte a zapněte."));
            let enabled=!self.online&&self.job==Job::Idle&&!self.uncertain&&!self.web_server.as_ref().is_some_and(|s|s.active());
            if ui.add_enabled(enabled,egui::Button::new(t("Vyhledat Link COM porty"))).clicked(){self.serial_candidates.clear();self.serial_report=None;self.job=Job::Diagnostic;if self.worker.tx.send(Command::ScanLinkSerial).is_err(){self.job=Job::Idle;self.serial_report=Some(t("Worker není dostupný").into());}}
            style::checkbox(ui,&mut self.serial_test_consent,t("Povolit jednorázový test syntetického obrazu (může přepsat předchozí obraz v tiskárně)"));
            for candidate in &self.serial_candidates{ui.horizontal_wrapped(|ui|{ui.label(format!("{} · {}",candidate.port,candidate.kind));if ui.add_enabled(enabled&&self.job==Job::Idle,egui::Button::new(t(candidate.probe_label()))).clicked(){self.job=Job::Diagnostic;self.serial_report=None;if self.worker.tx.send(Command::ProbeLinkSerial(candidate.port.clone())).is_err(){self.job=Job::Idle;self.serial_report=Some(t("Worker není dostupný").into());}}if ui.add_enabled(enabled&&self.job==Job::Idle&&self.serial_test_consent&&candidate.allows_transfer_test(),egui::Button::new(if candidate.allows_service_transfer(){t("Test RGB (257 bloků)")}else{t("Test JPEG bez tisku")})).clicked(){self.serial_test_consent=false;self.job=Job::Diagnostic;self.progress=0.;self.serial_report=None;if self.worker.tx.send(Command::TestLinkSerial(candidate.port.clone())).is_err(){self.job=Job::Idle;self.serial_report=Some(t("Worker není dostupný").into());}}});}
            if let Some(report)=&self.serial_report{ui.horizontal_wrapped(|ui|{if ui.button(t("Kopírovat výsledek")).clicked(){ui.ctx().copy_text(report.clone());}if ui.button(t("Uložit diagnostiku TXT…")).clicked(){if let Some(path)=rfd::FileDialog::new().set_file_name("instax-link-usb-diagnostics.txt").add_filter("Text",&["txt"]).save_file(){if let Err(e)=std::fs::write(path,report){self.error=Some(local_format!("Export diagnostiky: {e}","Diagnostics export: {e}","Diagnoseexport: {e}"));}}}});if let Some(summary)=report.lines().find(|line|line.starts_with("STOP:")||line.starts_with("257/257")){ui.label(summary);}egui::ScrollArea::vertical().id_salt("link_serial_report").max_height(240.).show(ui,|ui|{ui.monospace(report);});}
        });}
        if self.connection_tab!=4{section(ui,t("Ověření tiskárny"),t("USB používá ověřený handshake BE. Wi-Fi používá vlastní síť SHARE, nikoli domácí adresu PC."),|ui|{
            if self.connection_tab==2 {

            ui.add_enabled_ui(self.job==Job::Idle,|ui|{ui.columns(2,|cols|{
                cols[0].label(RichText::new(t("Adresa tiskárny (ne PC)")).strong());let width=cols[0].available_width();if cols[0].add_sized([width,CONTROL_HEIGHT],style::input(&mut self.address).hint_text("192.168.0.251:8080")).changed(){self.route_result=None;}
                cols[1].label(RichText::new(t("PIN tiskárny")).strong());cols[1].horizontal(|ui|{let width=(ui.available_width()-style::PIN_ACTION_WIDTH-SPACE_SM).clamp(64.,160.);ui.add_sized([width,CONTROL_HEIGHT],style::input(&mut self.pin).password(!self.show_pin).char_limit(4).hint_text("1111"));if ui.add_sized([style::PIN_ACTION_WIDTH,CONTROL_HEIGHT],egui::Button::new(if self.show_pin{t("Skrýt")}else{t("Zobrazit")})).clicked(){self.show_pin=!self.show_pin;}});self.pin.retain(|c|c.is_ascii_digit());
            });});
            ui.label(RichText::new(t("PIN tiskárny je obvykle 1111. Pro přímé připojení použijte Wi-Fi INSTAX s DHCP; vlastní adresu zadejte jen při použití proxy nebo směrované sítě.")).small().color(muted(ui)));
            ui.horizontal_wrapped(|ui|{if ui.add_enabled(self.job==Job::Idle,egui::Button::new(t("Použít standardní adresu SHARE"))).clicked(){self.address=protocol::DEFAULT_ADDRESS.into();self.route_result=None;}if ui.button(t("Diagnostika protokolu")).clicked(){self.show_diagnostics=true;self.diagnostic_tab=false;}if ui.add_enabled(self.job==Job::Idle,egui::Button::new(t("Zkontrolovat trasu"))).clicked(){self.route_result=Some(match self.address.trim().parse::<std::net::SocketAddr>(){Ok(addr)=>match protocol::local_route(addr){Ok(ip)=>{let hint=if addr.to_string()==protocol::DEFAULT_ADDRESS && !matches!(ip,std::net::IpAddr::V4(v) if v.octets()[..3]==[192,168,0]){t(" · Pozor: zdrojová IP není v 192.168.0.x. Pokud nepoužíváte proxy/router, připojte Wi-Fi INSTAX.")}else{""};local_format!("Trasa Windows: {ip} → {addr}{hint}","Windows route: {ip} → {addr}{hint}","Windows-Route: {ip} → {addr}{hint}")},Err(e)=>local_format!("Windows nezvolil trasu k {addr}: {e}","Windows did not select a route to {addr}: {e}","Windows hat keine Route zu {addr} gewählt: {e}")},Err(_)=>t("Neplatná adresa tiskárny").into()});}});
            if let Some(route)=&self.route_result{ui.label(route);ui.label(RichText::new(t("Výsledek výběru trasy, ne test dostupnosti TCP ani ověření SSID.")).small().color(muted(ui)));}
            }else if ui.button(t("Diagnostika protokolu")).clicked(){self.show_diagnostics=true;self.diagnostic_tab=false;}
            if self.target_set&&self.online{ui.label(RichText::new(t("Změna režimu, adresy nebo PINu se projeví až po novém ověření.")).small().color(muted(ui)));}
            ui.horizontal_wrapped(|ui|{if Self::primary(ui,if self.online{t("Ověřit znovu")}else{t("Připojit tiskárnu")},self.job==Job::Idle&&!self.uncertain){self.transport=match self.connection_tab{1=>protocol::Transport::Usb,2=>protocol::Transport::Wifi,3=>protocol::Transport::Ble,_=>protocol::Transport::Auto};self.connect(false);}style::spinner_slot(ui,matches!(self.job,Job::Connecting|Job::Power));});
            self.printer_status(ui);
            if let Some(i)=&self.info {ui.label(local_format!("Firmware {} · Celkem vytištěno {}","Firmware {} · Total printed {}","Firmware {} · Insgesamt gedruckt {}",i.firmware,i.total));match i.profile(){Some(protocol::ModelProfile::Sp2)=>{ui.label(t("SP-2 · experimentální Wi-Fi tisk; fyzicky neověřený. Použijte nejprve jeden zkušební film."));},Some(protocol::ModelProfile::Sp1)=>{ui.label(t("SP-1 · pouze diagnostika; tisk zatím není podporovaný."));},Some(p) if self.is_ble()=>{ui.label(if !crate::ble::jpeg_supported(&i.spec){t("Bluetooth · JPEG není hlášen, tisk blokován.")}else if p.printable(){t("Bluetooth · experimentální tisk, dosud fyzicky neověřený.")}else{t("Bluetooth · pouze diagnostika tohoto modelu.")});},_=>{}}}if self.target_set{if ui.add_enabled(self.job==Job::Idle,egui::Button::new(t("Odpojit tiskárnu"))).clicked(){self.disconnect_studio();}}
        });}
        if self.connection_tab==4{if ui.button(t("Diagnostika protokolu")).clicked(){self.show_diagnostics=true;self.diagnostic_tab=false;}section(ui,t("Napájení tiskárny"),t("Dočasné prodlužování časovače nemění uložené nastavení."),|ui|{
            let ble=self.is_ble();ui.add_enabled(!ble,style::Checkbox::new(&mut self.keep_awake,t("Neuspávat tiskárnu i na pozadí")));if ble{ui.label(t("Bluetooth: automatická ochrana zatím vypnuta. Link WIDE má jednorázový test 0102/03 v diagnostice."));}if !self.online{ui.label(crate::i18n::message(&self.status)); }
            ui.horizontal_wrapped(|ui|{if ui.add_enabled(self.can_read_power(),egui::Button::new(t("Načíst časovače"))).clicked(){self.read_power();}if ui.add_enabled(self.can_power_off(),egui::Button::new(t("Vypnout tiskárnu…"))).clicked(){self.confirm_power_off();}});
            if let Some(c)=&self.power_config{ui.label(RichText::new(c.describe()).small().color(muted(ui)));if c.link_modes.is_some(){ui.label(t("Link: surové hodnoty, jednotky dosud neověřeny; pouze čtení."));}}
            if let Some(e)=&self.power_error{ui.label(local_format!("Časovače nejsou dostupné: {e}","Timers unavailable: {e}","Timer nicht verfügbar: {e}"));}
        });
        ui.add_enabled(self.selected_wifi.is_some(),style::Checkbox::new(&mut self.auto_wifi,t("Automaticky znovu připojit vybranou Wi-Fi INSTAX"))).on_hover_text(t("Jeden pokus po ztrátě spojení; může přerušit přístup k internetu. Nikdy během tisku."));
        ui.label(RichText::new(t("Aplikace každých 10 sekund prodlužuje časovač příkazem B8/01 z originální INSTAX SHARE aplikace. Nastavení tiskárny se nemění. Pokud příkaz není potvrzen, funguje pouze kontrola spojení.")).small().color(muted(ui)));}
        });
    }
    fn crop_canvas(
        ui: &mut egui::Ui,
        doc: &mut Document,
        available: egui::Vec2,
        profile: protocol::ModelProfile,
    ) {
        let (w, h) = doc.image.dimensions();
        let (tw, th) = profile.dimensions();
        let (area, _) = ui.allocate_exact_size(available, egui::Sense::hover());
        let scale = (area.width() / w as f32).min(area.height() / h as f32) * 0.94;
        let image_rect = egui::Rect::from_center_size(
            area.center(),
            egui::vec2(w as f32 * scale, h as f32 * scale),
        );
        let response = ui.interact(
            image_rect,
            ui.id().with("crop-workspace"),
            egui::Sense::click_and_drag(),
        );
        let old = doc.crop;
        let (_, _, cw, ch) = old.rect_for(w, h, tw, th);
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.01 {
                let (x, y, _, _) = old.rect_for(w, h, tw, th);
                let center = egui::vec2(x as f32 + cw as f32 / 2., y as f32 + ch as f32 / 2.);
                doc.crop.zoom = (old.zoom * (scroll * 0.002).exp()).clamp(1., 8.);
                let (_, _, nw, nh) = doc.crop.rect_for(w, h, tw, th);
                doc.crop.x = if w > nw {
                    ((center.x - nw as f32 / 2.) / (w - nw) as f32).clamp(0., 1.)
                } else {
                    0.5
                };
                doc.crop.y = if h > nh {
                    ((center.y - nh as f32 / 2.) / (h - nh) as f32).clamp(0., 1.)
                } else {
                    0.5
                };
            }
        }
        if response.drag_started() {
            if let Some(pos) = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos())
            {
                let (x, y, cw, ch) = doc.crop.rect_for(w, h, tw, th);
                let r = egui::Rect::from_min_size(
                    image_rect.min + egui::vec2(x as f32 * scale, y as f32 * scale),
                    egui::vec2(cw as f32 * scale, ch as f32 * scale),
                );
                let corner = [
                    (r.left_top(), false, false),
                    (r.right_top(), true, false),
                    (r.left_bottom(), false, true),
                    (r.right_bottom(), true, true),
                ]
                .into_iter()
                .find(|(p, _, _)| p.distance(pos) < 16.)
                .map(|(_, right, bottom)| (right, bottom));
                doc.crop_drag = if corner.is_some() || r.contains(pos) {
                    Some((doc.crop, pos, corner))
                } else {
                    None
                };
            }
        }
        if response.dragged() {
            if let (Some((initial, start, corner)), Some(pos)) =
                (doc.crop_drag, response.interact_pointer_pos())
            {
                let delta = (pos - start) / scale;
                let (x, y, cw, ch) = initial.rect_for(w, h, tw, th);
                let (mut nx, mut ny) = (x as f32 + delta.x, y as f32 + delta.y);
                if let Some((right, bottom)) = corner {
                    let ratio = tw as f32 / th as f32;
                    let sx = if right { 1. } else { -1. };
                    let sy = if bottom { 1. } else { -1. };
                    let ax = if right { x as f32 } else { (x + cw) as f32 };
                    let ay = if bottom { y as f32 } else { (y + ch) as f32 };
                    let base = (w as f32).min(h as f32 * ratio);
                    let max_w = (if right { w as f32 - ax } else { ax })
                        .min((if bottom { h as f32 - ay } else { ay }) * ratio)
                        .max(1.);
                    let desired =
                        ((cw as f32 + delta.x * sx) + (ch as f32 + delta.y * sy) * ratio) / 2.;
                    let target = desired.clamp((base / 8.).min(max_w), max_w).max(1.);
                    doc.crop.zoom = (base / target).clamp(1., 8.);
                    let (_, _, nw, nh) = doc.crop.rect_for(w, h, tw, th);
                    nx = if right { ax } else { ax - nw as f32 };
                    ny = if bottom { ay } else { ay - nh as f32 };
                }
                let (_, _, nw, nh) = doc.crop.rect_for(w, h, tw, th);
                doc.crop.x = if w > nw {
                    (nx / (w - nw) as f32).clamp(0., 1.)
                } else {
                    0.5
                };
                doc.crop.y = if h > nh {
                    (ny / (h - nh) as f32).clamp(0., 1.)
                } else {
                    0.5
                };
            }
        } else if !ui.input(|i| i.pointer.primary_down()) {
            doc.crop_drag = None;
        }
        let (x, y, cw, ch) = doc.crop.rect_for(w, h, tw, th);
        let r = egui::Rect::from_min_size(
            image_rect.min + egui::vec2(x as f32 * scale, y as f32 * scale),
            egui::vec2(cw as f32 * scale, ch as f32 * scale),
        );
        let p = ui.painter();
        p.rect_filled(area, 8, Color32::from_rgb(25, 27, 31));
        p.image(
            if doc.compare {
                doc.original_texture.id()
            } else {
                doc.texture.id()
            },
            image_rect,
            egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
            Color32::WHITE,
        );
        for mask in [
            egui::Rect::from_min_max(image_rect.min, egui::pos2(image_rect.right(), r.top())),
            egui::Rect::from_min_max(egui::pos2(image_rect.left(), r.bottom()), image_rect.max),
            egui::Rect::from_min_max(
                egui::pos2(image_rect.left(), r.top()),
                egui::pos2(r.left(), r.bottom()),
            ),
            egui::Rect::from_min_max(
                egui::pos2(r.right(), r.top()),
                egui::pos2(image_rect.right(), r.bottom()),
            ),
        ] {
            p.rect_filled(mask, 0, Color32::from_black_alpha(145));
        }
        let stroke = egui::Stroke::new(1.0_f32, Color32::from_white_alpha(150));
        if doc.grid {
            for f in [1. / 3., 2. / 3.] {
                let xx = r.left() + r.width() * f;
                let yy = r.top() + r.height() * f;
                p.line_segment(
                    [egui::pos2(xx, r.top()), egui::pos2(xx, r.bottom())],
                    stroke,
                );
                p.line_segment(
                    [egui::pos2(r.left(), yy), egui::pos2(r.right(), yy)],
                    stroke,
                );
            }
        }
        p.rect_stroke(
            r,
            0,
            egui::Stroke::new(2.0_f32, Color32::WHITE),
            egui::StrokeKind::Inside,
        );
        for corner in [
            r.left_top(),
            r.right_top(),
            r.left_bottom(),
            r.right_bottom(),
        ] {
            p.rect_filled(
                egui::Rect::from_center_size(corner, egui::vec2(8., 8.)),
                1,
                Color32::WHITE,
            );
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(if response.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }
        if old.zoom != doc.crop.zoom || old.x != doc.crop.x || old.y != doc.crop.y {
            doc.final_image = None;
            doc.final_texture = None;
        }
    }
    fn film(
        ui: &mut egui::Ui,
        doc: &mut Document,
        editable: bool,
        side: f32,
        profile: protocol::ModelProfile,
    ) -> bool {
        let (tw, th) = profile.dimensions();
        let g = style::FilmGeometry::from_raster_aspect(tw as f32 / th as f32);
        let (outer_size, _) = g.rects(egui::Pos2::ZERO, side);
        let (allocated, _) = ui.allocate_exact_size(outer_size.size(), egui::Sense::hover());
        let (outer, r) = g.rects(allocated.min, side);
        let width = r.width();
        let painter = ui.painter();
        painter.rect_filled(
            outer.translate(egui::vec2(2., 5.)),
            5,
            Color32::from_black_alpha(65),
        );
        painter.rect_filled(outer, 4, Color32::from_rgb(245, 245, 241));
        let response = ui.interact(
            r,
            ui.id().with("photo-canvas"),
            if editable {
                egui::Sense::click_and_drag()
            } else {
                egui::Sense::hover()
            },
        );
        let mut changed = false;
        let touch = ui.input(|i| i.multi_touch());
        if editable && touch.as_ref().is_some_and(|t| r.contains(t.start_pos)) {
            if let Some(t) = touch.as_ref() {
                doc.crop.zoom = (doc.crop.zoom * t.zoom_delta).clamp(1., 8.);
                doc.set_angle(doc.angle + t.rotation_delta.to_degrees());
                let g = photo::studio_geometry(
                    doc.image.dimensions(),
                    doc.crop,
                    tw,
                    th,
                    doc.angle,
                    false,
                    false,
                );
                g.pan(
                    &mut doc.crop,
                    f64::from(t.translation_delta.x / width) * f64::from(tw),
                    f64::from(t.translation_delta.y / side) * f64::from(th),
                );
                changed = true;
            }
        } else if editable && response.hovered() && touch.is_none() {
            let (scroll, shift) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.shift));
            if scroll.abs() > 0.01 {
                if shift {
                    doc.set_angle(
                        ((doc.angle + (scroll * 0.06).clamp(-15., 15.)) * 10.).round() / 10.,
                    );
                } else {
                    doc.crop.zoom = (doc.crop.zoom * (scroll * 0.002).exp()).clamp(1., 8.);
                }
                changed = true;
            }
        }
        if editable && response.dragged() && touch.is_none() {
            let (delta, shift, pos) = ui.input(|i| {
                (
                    i.pointer.delta(),
                    i.modifiers.shift,
                    i.pointer.interact_pos(),
                )
            });
            let (w, h) = (doc.image.width(), doc.image.height());
            if shift {
                if let Some(pos) = pos {
                    let a = pos - r.center();
                    let b = a - delta;
                    if a.length() > 8. && b.length() > 8. {
                        let angle = (a.y.atan2(a.x) - b.y.atan2(b.x)).to_degrees();
                        doc.set_angle(doc.angle + angle);
                    }
                }
            } else if doc.angle != 0. {
                let g = photo::studio_geometry((w, h), doc.crop, tw, th, doc.angle, false, false);
                g.pan(
                    &mut doc.crop,
                    f64::from(delta.x / width) * f64::from(tw),
                    f64::from(delta.y / side) * f64::from(th),
                );
            } else {
                let (_, _, cw, ch) = doc.crop.rect_for(w, h, tw, th);
                if w > cw {
                    doc.crop.x =
                        (doc.crop.x - delta.x * cw as f32 / width / (w - cw) as f32).clamp(0., 1.);
                }
                if h > ch {
                    doc.crop.y =
                        (doc.crop.y - delta.y * ch as f32 / side / (h - ch) as f32).clamp(0., 1.);
                }
            }
            changed = true;
        }
        let texture = if doc.compare && editable {
            doc.original_texture.id()
        } else {
            doc.texture.id()
        };
        if !editable && doc.final_texture.is_some() {
            ui.painter().image(
                doc.final_texture.as_ref().unwrap().id(),
                r,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        } else if doc.angle == 0. {
            ui.painter()
                .image(texture, r, doc.uv(profile), Color32::WHITE);
        } else {
            let g = photo::studio_geometry(
                doc.image.dimensions(),
                doc.crop,
                tw,
                th,
                doc.angle,
                false,
                false,
            );
            let mut mesh = egui::Mesh::with_texture(texture);
            for (pos, x, y) in [
                (r.left_top(), 0., 0.),
                (r.right_top(), f64::from(tw), 0.),
                (r.right_bottom(), f64::from(tw), f64::from(th)),
                (r.left_bottom(), 0., f64::from(th)),
            ] {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv: g.uv(x, y),
                    color: Color32::WHITE,
                });
            }
            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
            ui.painter().add(egui::Shape::mesh(mesh));
        }
        if editable && doc.grid {
            for fraction in [1. / 3., 2. / 3.] {
                let x = r.left() + width * fraction;
                let y = r.top() + side * fraction;
                let stroke = egui::Stroke::new(1.0_f32, Color32::from_white_alpha(120));
                ui.painter()
                    .line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], stroke);
                ui.painter()
                    .line_segment([egui::pos2(r.left(), y), egui::pos2(r.right(), y)], stroke);
            }
            if response.hovered() {
                ui.ctx().set_cursor_icon(if response.dragged() {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
        }
        changed
    }
    fn draw_histogram(ui: &mut egui::Ui, bins: &[[u32; 256]; 3]) {
        let (r, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(1.), 78.),
            egui::Sense::hover(),
        );
        let p = ui.painter();
        p.rect_filled(r, 5, Color32::from_rgb(25, 27, 31));
        let max = bins
            .iter()
            .flat_map(|b| b.iter())
            .copied()
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        for (c, color) in [
            Color32::from_rgb(235, 105, 110),
            Color32::from_rgb(85, 185, 130),
            Color32::from_rgb(105, 155, 240),
        ]
        .into_iter()
        .enumerate()
        {
            let points = (0..256)
                .map(|x| {
                    egui::pos2(
                        r.left() + x as f32 / 255. * r.width(),
                        r.bottom() - 2. - (bins[c][x] as f32 / max).sqrt() * (r.height() - 4.),
                    )
                })
                .collect();
            p.add(egui::Shape::line(points, egui::Stroke::new(1.0_f32, color)));
        }
        ui.horizontal(|ui| {
            ui.small(t("Stíny"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.small(t("Světla"));
            });
        });
    }
    fn can_review_print(&self) -> bool {
        !self.share_pending
            && self.ipp_matches()
            && self.doc.is_some()
            && self.loading.is_none()
            && self.job == Job::Idle
            && self.online
            && self.profile().printable()
            && !self.uncertain
    }
    fn open_print_review(&mut self, ctx: &egui::Context) {
        if !self.can_review_print() {
            return;
        }
        let profile = self.profile();
        if let Some(doc) = self.doc.as_mut() {
            match doc.prepare_print(ctx, profile) {
                Ok(()) => {
                    self.step = Step::Print;
                    self.printed = false;
                    self.progress = 0.;
                    self.status = "Připraveno k tisku".into();
                }
                Err(e) => {
                    self.error = Some(format!("{e:#}"));
                }
            }
        }
    }
    fn edit_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(t("TISKOVÉ STUDIO / 02"))
                .size(TYPE_BODY)
                .color(accent(ui))
                .strong(),
        );
        ui.label(
            RichText::new(t("Upravte fotografii"))
                .size(TYPE_TITLE)
                .strong(),
        );
        let mut profile = if self.online {
            self.profile()
        } else {
            self.offline_profile
        };
        ui.horizontal(|ui| {
            ui.set_min_height(CONTROL_HEIGHT);
            let description = local_format!(
                "Nedestruktivní úpravy, přesný rastr a export PNG.",
                "Non-destructive editing, exact raster and PNG export.",
                "Nichtdestruktive Bearbeitung, exaktes Raster und PNG-Export."
            );
            let before = profile;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!self.online, |ui| {
                    egui::ComboBox::from_id_salt("editor-format")
                        .selected_text(format!(
                            "{} × {} px",
                            profile.dimensions().0,
                            profile.dimensions().1
                        ))
                        .width(190.)
                        .show_ui(ui, |ui| {
                            for (name, value) in [
                                ("Mini · 600 × 800", protocol::ModelProfile::Sp2),
                                ("Square · 800 × 800", protocol::ModelProfile::Sp3),
                                ("WIDE · 1260 × 840", protocol::ModelProfile::LinkWide),
                            ] {
                                ui.selectable_value(&mut profile, value, name);
                            }
                        });
                });
                ui.label(t("Formát exportu"));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if self.ipp_active.is_some() || self.ipp_inbox.is_some() {
                        self.ipp_editor(ui);
                    } else {
                        ui.add(
                            egui::Label::new(RichText::new(description).color(muted(ui)))
                                .truncate(),
                        );
                    }
                });
            });
            if !self.online && before != profile {
                self.offline_profile = profile;
                if self.ipp_active.is_some() {
                    self.ipp_load_page(ui.ctx());
                }
                if let Some(doc) = self.doc.as_mut() {
                    doc.final_image = None;
                    doc.final_texture = None;
                    doc.histogram_key = None;
                }
            }
        });
        let (left, right) = style::editor_widths(ui.available_width());
        let height = (ui.available_height() - SPACE_XS).max(1.);
        let (workspace, _) = ui.allocate_exact_size(
            egui::vec2(left + SPACE_MD + right, height),
            egui::Sense::hover(),
        );
        let left_rect = egui::Rect::from_min_size(workspace.min, egui::vec2(left, height));
        let right_rect = egui::Rect::from_min_size(
            egui::pos2(left_rect.right() + SPACE_MD, workspace.top()),
            egui::vec2(right, height),
        );
        if !ui.ctx().wants_keyboard_input() {
            if let Some(doc) = self.doc.as_mut() {
                let (undo, redo) = ui.input(|i| {
                    (
                        i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                        i.modifiers.command
                            && (i.key_pressed(egui::Key::Y)
                                || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
                    )
                });
                if undo {
                    doc.history(ui.ctx(), false);
                } else if redo {
                    doc.history(ui.ctx(), true);
                }
            }
        }
        let mut before = self.doc.as_ref().map(Document::state);
        let clipboard_image = self.clipboard_available();
        style::bounded_child(ui, "editor-preview", left_rect, |ui| {
            ui.spacing_mut().scroll.floating = true;
            ui.spacing_mut().scroll.floating_allocated_width = 0.;
            egui::ScrollArea::vertical()
                .id_salt("editor-preview-scroll")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    section_frame(ui).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let raster_aspect =
                            profile.dimensions().0 as f32 / profile.dimensions().1 as f32;
                        let geometry = style::FilmGeometry::from_raster_aspect(raster_aspect);
                        let aspect = geometry.aspect();
                        let stage_height = (height - 244.).clamp(96., 760.);
                        let [margin_ratio, top_ratio, bottom_ratio] = geometry.margins();
                        let film_side = ((ui.available_width() - SPACE_LG * 2.)
                            / (aspect + 2. * margin_ratio))
                            .min((stage_height - SPACE_MD * 2.) / (1. + top_ratio + bottom_ratio))
                            .max(1.);
                        let stage_pad = ((stage_height
                            - SPACE_MD * 2.
                            - film_side * (1. + top_ratio + bottom_ratio))
                            / 2.)
                            .max(0.);
                        egui::Frame::new()
                            .fill(ui.visuals().faint_bg_color)
                            .corner_radius(style::CARD_RADIUS)
                            .inner_margin(SPACE_MD as i8)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if self
                                    .doc
                                    .as_ref()
                                    .is_some_and(|d| d.exact_crop && d.angle == 0.)
                                {
                                    if let Some(doc) = self.doc.as_mut() {
                                        let w = ui.available_width();
                                        Self::crop_canvas(
                                            ui,
                                            doc,
                                            egui::vec2(w, (stage_height - 2. * SPACE_MD).max(64.)),
                                            profile,
                                        );
                                    }
                                } else {
                                    ui.vertical_centered(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.;
                                        ui.set_min_height((stage_height - 2. * SPACE_MD).max(1.));
                                        ui.add_space(stage_pad);
                                        if let Some(doc) = self.doc.as_mut() {
                                            Self::film(ui, doc, true, film_side, profile);
                                        } else {
                                            let width = film_side * aspect;
                                            let margin = film_side * margin_ratio;
                                            let top = film_side * top_ratio;
                                            let bottom = film_side * bottom_ratio;
                                            let (r, _) = ui.allocate_exact_size(
                                                egui::vec2(
                                                    width + 2. * margin,
                                                    film_side + top + bottom,
                                                ),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().rect_filled(
                                                r.translate(egui::vec2(2., 5.)),
                                                4,
                                                Color32::from_black_alpha(65),
                                            );
                                            ui.painter().rect_filled(r, 4, Color32::from_gray(248));
                                            let pic = egui::Rect::from_min_size(
                                                r.min + egui::vec2(margin, top),
                                                egui::vec2(width, film_side),
                                            );
                                            for band in 0..24 {
                                                let y =
                                                    pic.top() + pic.height() * band as f32 / 24.;
                                                ui.painter().rect_filled(
                                                    egui::Rect::from_min_max(
                                                        egui::pos2(pic.left(), y),
                                                        egui::pos2(
                                                            pic.right(),
                                                            y + pic.height() / 24. + 0.5,
                                                        ),
                                                    ),
                                                    0,
                                                    Color32::from_gray(225 - band as u8 * 2),
                                                );
                                            }
                                        }
                                        ui.add_space(stage_pad);
                                    });
                                }
                            });
                        ui.add_space(SPACE_SM);
                        ui.vertical_centered(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                if style::primary(
                                    ui,
                                    t("Otevřít fotografii…"),
                                    self.loading.is_none() && self.job == Job::Idle,
                                )
                                .clicked()
                                {
                                    self.pick(ui.ctx());
                                }
                                if clipboard_image
                                    && ui
                                        .add_enabled(
                                            self.can_select_device() && self.loading.is_none(),
                                            egui::Button::new(local_format!(
                                                "Vložit ze schránky",
                                                "Paste image",
                                                "Bild einfügen"
                                            )),
                                        )
                                        .clicked()
                                {
                                    self.paste_image(ui.ctx());
                                }
                                if self.everyday.restore_draft
                                    && self.saved_draft.is_some()
                                    && self.doc.is_none()
                                    && ui
                                        .add_enabled(
                                            self.can_select_device() && self.loading.is_none(),
                                            egui::Button::new(local_format!(
                                                "Obnovit koncept",
                                                "Restore draft",
                                                "Entwurf wiederherstellen"
                                            )),
                                        )
                                        .clicked()
                                {
                                    self.restore_draft(ui.ctx());
                                }
                                style::spinner_slot(ui, self.loading.is_some());
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(if let Some(notice) = &self.clipboard_notice {
                                        notice.clone()
                                    } else if self.loading.is_some() {
                                        t("Načítání fotografie…").to_owned()
                                    } else {
                                        self.doc.as_ref().map(Document::name).unwrap_or_else(|| {
                                            t("Přetáhněte fotografii sem").to_owned()
                                        })
                                    })
                                    .small()
                                    .color(muted(ui)),
                                )
                                .truncate(),
                            );
                            ui.small("JPG · PNG · WEBP · HEIC · AVIF · TIFF · BMP · GIF");
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    self.doc.is_some()
                                        && self.job == Job::Idle
                                        && self.loading.is_none(),
                                    egui::Button::new(t("Export přesného PNG")),
                                )
                                .clicked()
                            {
                                if let Some(doc) = self.doc.as_ref() {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("PNG", &["png"])
                                        .set_file_name("instax-proof.png")
                                        .save_file()
                                    {
                                        match photo::prepare_rotated(
                                            &doc.image,
                                            doc.crop,
                                            doc.adjustments,
                                            profile,
                                            doc.finish,
                                            doc.angle,
                                        )
                                        .and_then(|p| {
                                            p.image
                                                .save_with_format(path, image::ImageFormat::Png)?;
                                            Ok(())
                                        }) {
                                            Ok(()) => {
                                                self.status =
                                                    "Tiskový náhled uložen (bez spotřeby filmu)"
                                                        .into()
                                            }
                                            Err(e) => self.error = Some(format!("{e:#}")),
                                        }
                                    }
                                }
                            }
                            if let Some(doc) = self.doc.as_mut() {
                                style::checkbox(ui, &mut doc.grid, t("Mřížka"));
                                style::checkbox(ui, &mut doc.compare, t("Před úpravou"));
                            } else {
                                ui.add_enabled_ui(false, |ui| {
                                    let mut grid = false;
                                    let mut compare = false;
                                    style::checkbox(ui, &mut grid, t("Mřížka"));
                                    style::checkbox(ui, &mut compare, t("Před úpravou"));
                                });
                            }
                        });
                        if let Some(doc) = self.doc.as_mut() {
                            let label = if doc.exact_crop {
                                local_format!("Filmový náhled", "Film preview", "Filmvorschau")
                            } else {
                                local_format!(
                                    "Přesný výřez v originálu",
                                    "Crop in original image",
                                    "Ausschnitt im Original"
                                )
                            };
                            if ui
                                .add_enabled(doc.angle == 0., egui::Button::new(label))
                                .clicked()
                            {
                                doc.exact_crop = !doc.exact_crop;
                            }
                            if doc.angle != 0. {
                                ui.small(local_format!(
                                    "Při rotaci upravujte výřez přímo ve filmu.",
                                    "Adjust the rotated crop directly in the film.",
                                    "Gedrehten Ausschnitt direkt im Film anpassen."
                                ));
                            }
                        }
                    });
                });
        });
        style::bounded_child(ui, "editor-tools", right_rect, |ui| {
            section_frame(ui).show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.small(t("RGB histogram · upravený výřez"));
                if let Some(doc)=self.doc.as_mut(){let(tw,th)=profile.dimensions();let key=(doc.state(),tw,th);if doc.histogram_key!=Some(key){doc.histogram=if doc.angle==0.{photo::histogram_for(&doc.preview,doc.crop,tw,th,doc.adjustments)}else{photo::histogram(&doc.adjustments.apply(doc.sample_analysis(profile)))};doc.histogram_key=Some(key);}Self::draw_histogram(ui,&doc.histogram);}else{Self::draw_histogram(ui,&[[0;256];3]);}
                let tab_width=(ui.available_width()-2.*SPACE_XS)/3.;
                ui.horizontal(|ui|{ui.spacing_mut().item_spacing.x=SPACE_XS;for (index,icon,label) in [(0,style::Icon::Crop,t("Ořez a rotace")),(1,style::Icon::Palette,t("Presety")),(2,style::Icon::Contrast,t("Korekce"))]{let selected=self.doc.as_ref().map_or(index==0,|d|d.editor_tab==index);if style::editor_tab(ui,icon,label,tab_width,selected,self.doc.is_some()).clicked(){if let Some(doc)=self.doc.as_mut(){doc.editor_tab=index;}}}});
                ui.separator();
                let Some(doc)=self.doc.as_mut()else{ui.label(t("Vyberte soubor"));return;};
                ui.horizontal(|ui|{ui.small(local_format!("Historie úprav","Edit history","Bearbeitungsverlauf"));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if style::icon_button(ui,style::Icon::Redo,t("↷ Vpřed"),!doc.redo.is_empty()).clicked(){doc.history(ui.ctx(),true);before=Some(doc.state());}if style::icon_button(ui,style::Icon::Undo,t("↶ Zpět"),!doc.undo.is_empty()).clicked(){doc.history(ui.ctx(),false);before=Some(doc.state());}});});
                let remaining=(right_rect.bottom()-ui.cursor().min.y-SPACE_MD-2.).max(1.);
                egui::ScrollArea::vertical().id_salt(("editor-tool-scroll",doc.editor_tab)).max_height(remaining).auto_shrink([false,false]).show(ui,|ui|{
                    if doc.editor_tab==0{ui.spacing_mut().item_spacing.y=SPACE_XS;
                        ui.horizontal(|ui|{if style::icon_button(ui,style::Icon::Undo,t("Otočit doleva"),true).clicked(){doc.rotate(false);}if style::icon_button(ui,style::Icon::Redo,t("Otočit doprava"),true).clicked(){doc.rotate(true);}ui.small("90°");});
                        let mut angle=doc.angle;ui.horizontal(|ui|{ui.label(local_format!("Rotace","Rotation","Drehung"));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if style::compact_button(ui,"0°").clicked(){angle=0.;}});});
                        if style::slider(ui,egui::Slider::new(&mut angle,-180.0..=180.0).step_by(0.1).fixed_decimals(1).suffix("°")).changed()||angle!=doc.angle{doc.set_angle(angle);}
                        ui.label(t("Přiblížení"));style::slider(ui,egui::Slider::new(&mut doc.crop.zoom,1.0..=8.0).logarithmic(true).suffix("×"));
                        ui.label(t("Vodorovná pozice"));style::slider(ui,egui::Slider::new(&mut doc.crop.x,0.0..=1.0).show_value(false));ui.label(t("Svislá pozice"));style::slider(ui,egui::Slider::new(&mut doc.crop.y,0.0..=1.0).show_value(false));
                        if style::compact_button(ui,t("Resetovat ořez")).clicked(){doc.crop=Crop::default();}
                        ui.small(format!("{} × {} px",doc.image.width(),doc.image.height()));
                    }else if doc.editor_tab==1{Self::preset_grid(ui,doc,profile);}else{
                section(ui,t("Barevné korekce"),t("Nedestruktivní úpravy"),|ui|{let before=doc.adjustments;

                    if ui.button(t("Automatický tón výřezu")).clicked(){let (tw,th)=profile.dimensions();let (brightness,contrast)=if doc.angle==0.{photo::auto_tone_for(&doc.preview,doc.crop,tw,th)}else{photo::auto_tone(&doc.sample_analysis(profile))};doc.adjustments.brightness=brightness;doc.adjustments.contrast=contrast;}
                    if ui.button(t("Automatické vyvážení bílé")).on_hover_text(t("Odhad z téměř neutrálních pixelů aktuálního výřezu. Mění pouze teplotu a odstín.")).clicked(){
                        let (tw,th)=profile.dimensions();
                        let wb=if doc.angle==0.{photo::auto_white_balance_for(&doc.preview,doc.crop,tw,th)}else{let sample=doc.sample_analysis(profile);photo::auto_white_balance_for(&sample,Crop::default(),sample.width(),sample.height())};
                        doc.wb_notice=Some(if let Some((warmth,tint))=wb{doc.adjustments.warmth=warmth;doc.adjustments.tint=tint;"Odhad aplikován; lze vrátit pomocí Zpět."}else{"Málo neutrálních pixelů. Beze změny."});
                    }
                    if let Some(notice)=doc.wb_notice{ui.small(t(notice));}
                    let a=&mut doc.adjustments;
                    for (label,value) in [(t("Jas"),&mut a.brightness),(t("Kontrast"),&mut a.contrast),(t("Sytost"),&mut a.saturation),(t("Teplota"),&mut a.warmth),(t("Odstín"),&mut a.tint)] {ui.label(label);style::slider(ui,egui::Slider::new(value,-100.0..=100.0).fixed_decimals(0));}
                    egui::CollapsingHeader::new(t("Tóny · stíny a světla")).default_open(false).show(ui,|ui|{for (label,value) in [(t("Stíny"),&mut a.shadows),(t("Světla"),&mut a.highlights),(t("Střední tóny"),&mut a.midtones)]{ui.label(label);style::slider(ui,egui::Slider::new(value,-100.0..=100.0).fixed_decimals(0));}});ui.label(t("Ostrost"));style::slider(ui,egui::Slider::new(&mut a.sharpness,0.0..=100.0).fixed_decimals(0));if ui.button(t("Reset korekcí")).clicked(){*a=Adjustments::default();}if before!=doc.adjustments{doc.update_preview();}
                });
                egui::CollapsingHeader::new(t("Finální obrazové korekce")).default_open(false).show(ui,|ui|{
                    ui.small(t("Aplikují se až na přesný tiskový náhled."));
                    ui.small(t("Vlastní algoritmy, nikoli originální FDIA. Živý výřez tyto korekce nezobrazuje."));
                    let f=&mut doc.finish;
                    for (label,value) in [(t("Automatická expozice"),&mut f.exposure),(t("Automatické vyvážení bílé"),&mut f.white_balance),(t("Redukce šumu"),&mut f.noise),(t("Doostření detailů"),&mut f.detail),(t("Jemné rozostření"),&mut f.softness)]{ui.label(label);style::slider(ui,egui::Slider::new(value,0..=100).suffix(" %"));}
                    ui.horizontal_wrapped(|ui|{if ui.button(t("Jemná automatika")).clicked(){*f=crate::fdia_auto::AutoRecipe{exposure:35,white_balance:35,noise:10,detail:15,softness:0};}if ui.button(t("Reset finálních korekcí")).clicked(){*f=Default::default();}});
                });
                    }
                });
            });
        });
        if let (Some(before), Some(doc)) = (before, self.doc.as_mut()) {
            if before.crop != doc.crop || before.angle != doc.angle || before.finish != doc.finish {
                doc.wb_notice = None;
                doc.final_image = None;
                doc.final_texture = None;
            }
            doc.record(
                before,
                ui.input(|i| i.pointer.primary_down() || i.multi_touch().is_some()),
            );
        }
    }
    fn preset_grid(ui: &mut egui::Ui, doc: &mut Document, profile: protocol::ModelProfile) {
        let presets = [
            (t("Originál"), Adjustments::default()),
            (
                t("Živá"),
                Adjustments {
                    brightness: 2.,
                    contrast: 12.,
                    saturation: 22.,
                    sharpness: 10.,
                    ..Default::default()
                },
            ),
            (
                t("Teplá"),
                Adjustments {
                    brightness: 3.,
                    contrast: 5.,
                    saturation: 4.,
                    warmth: 22.,
                    ..Default::default()
                },
            ),
            (
                t("ČB"),
                Adjustments {
                    contrast: 8.,
                    saturation: -100.,
                    ..Default::default()
                },
            ),
            (
                t("Jemný film"),
                Adjustments {
                    shadows: 30.,
                    highlights: -25.,
                    midtones: 8.,
                    contrast: -5.,
                    saturation: -4.,
                    ..Default::default()
                },
            ),
            (
                t("Studený tón"),
                Adjustments {
                    brightness: 2.,
                    contrast: 12.,
                    saturation: -8.,
                    warmth: -33.,
                    tint: 4.,
                    ..Default::default()
                },
            ),
            (
                t("Pastel"),
                Adjustments {
                    brightness: 10.,
                    contrast: -24.,
                    saturation: -22.,
                    warmth: 8.,
                    tint: 7.,
                    ..Default::default()
                },
            ),
            (
                t("Kino"),
                Adjustments {
                    brightness: -6.,
                    contrast: 25.,
                    saturation: -22.,
                    warmth: -12.,
                    tint: 8.,
                    ..Default::default()
                },
            ),
            (
                t("Retro"),
                Adjustments {
                    brightness: 5.,
                    contrast: -22.,
                    saturation: -38.,
                    warmth: 30.,
                    tint: 8.,
                    ..Default::default()
                },
            ),
        ];
        let (w, h) = profile.dimensions();
        let key = (doc.crop, doc.angle, w, h);
        if doc.preset_textures.is_empty()
            || (doc.preset_key != Some(key) && !ui.input(|i| i.pointer.primary_down()))
        {
            let scale = 112. / w.max(h) as f32;
            let base = doc.sample_crop(
                (w as f32 * scale).round().max(1.) as u32,
                (h as f32 * scale).round().max(1.) as u32,
            );
            doc.preset_textures = presets
                .iter()
                .enumerate()
                .map(|(i, (_, a))| {
                    let img = a.apply(base.clone());
                    ui.ctx().load_texture(
                        format!("preset-{i}"),
                        egui::ColorImage::from_rgb(
                            [img.width() as usize, img.height() as usize],
                            img.as_raw(),
                        ),
                        egui::TextureOptions::LINEAR,
                    )
                })
                .collect();
            doc.preset_key = Some(key);
        }
        let width = (ui.available_width() - 2. * SPACE_XS) / 3.;
        for row in 0..3 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_XS;
                for col in 0..3 {
                    let i = row * 3 + col;
                    let (label, a) = presets[i];
                    if style::preset_tile(
                        ui,
                        label,
                        &doc.preset_textures[i],
                        width,
                        doc.adjustments == a,
                    )
                    .clicked()
                    {
                        doc.adjustments = a;
                        doc.update_preview();
                    }
                }
            });
        }
    }
    fn print_page(&mut self, ui: &mut egui::Ui) {
        let title = if self.printed {
            t("Fotografie vytištěna")
        } else if self.job == Job::Printing {
            t("Probíhá tisk")
        } else {
            t("Připraveno k tisku")
        };
        Self::headline(
            ui,
            "TISKOVÉ STUDIO / 03",
            title,
            t("Zkontrolujte výsledný ořez a stav tiskárny. Jeden tisk spotřebuje jeden film."),
        );
        ui.add_space(SPACE_SM);
        let profile = self.profile();
        let (tw, th) = profile.dimensions();
        let model = self
            .info
            .as_ref()
            .map(|i| i.model.clone())
            .unwrap_or_else(|| "INSTAX".into());
        let (left, right) = style::print_widths(ui.available_width());
        let height = (ui.available_height() - SPACE_XS).max(1.);
        let (workspace, _) = ui.allocate_exact_size(
            egui::vec2(left + SPACE_MD + right, height),
            egui::Sense::hover(),
        );
        let left_rect = egui::Rect::from_min_size(workspace.min, egui::vec2(left, height));
        let right_rect = egui::Rect::from_min_size(
            egui::pos2(left_rect.right() + SPACE_MD, workspace.top()),
            egui::vec2(right, height),
        );
        // Both cards are sized from the viewport, never from their contents.
        style::bounded_child(ui, "print-preview", left_rect, |ui| {
            section_frame(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height((height - 2. * SPACE_MD - 2.).max(1.));
                ui.label(
                    RichText::new(local_format!(
                        "Náhled tisku",
                        "Print preview",
                        "Druckvorschau"
                    ))
                    .size(style::TYPE_SECTION)
                    .strong(),
                );
                let stage_height =
                    (height - 2. * SPACE_MD - SPACE_XL - SPACE_LG - SPACE_SM - 4.).max(1.);
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(style::CARD_RADIUS)
                    .inner_margin(SPACE_MD as i8)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let aspect = tw as f32 / th as f32;
                        let [_, top, bottom] = style::film_margins(aspect);
                        let inner_height = (stage_height - 2. * SPACE_MD).max(1.);
                        let side =
                            style::print_film_side(ui.available_width(), inner_height, aspect);
                        let pad = ((inner_height - side * (1. + top + bottom)) / 2.).max(0.);
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.;
                            ui.set_min_height(inner_height);
                            if let Some(doc) =
                                self.doc.as_mut().filter(|d| d.final_texture.is_some())
                            {
                                ui.add_space(pad);
                                Self::film(ui, doc, false, side, profile);
                            } else {
                                ui.label(t("Vyberte soubor"));
                            }
                        });
                    });
                ui.small(format!("{} × {} px · PNG", tw, th));
            });
        });
        style::bounded_child(ui, "print-details", right_rect, |ui| {
            section_frame(ui).show(ui,|ui|{
                ui.set_width(ui.available_width());
                let content_height=(height-2.*SPACE_MD-2.).max(1.);
                ui.set_min_height(content_height);
                egui::ScrollArea::vertical().id_salt("print-details-scroll").max_height(content_height).auto_shrink([false,false]).show(ui,|ui|{
                    ui.label(RichText::new(format!("INSTAX {model}")).size(style::TYPE_SECTION).strong());
                    ui.small(format!("{} · {tw} × {th} px",if tw==th{"SQUARE"}else if tw>th{"WIDE"}else{"MINI"}));
                self.printer_status(ui);ui.separator();ui.label(t("Počet kopií: 1"));ui.label(if tw==th{t("Ořez: 1 : 1")}else if tw>th{t("Ořez: 3 : 2")}else{t("Ořez: 3 : 4")});ui.label(if self.is_ble(){t("Výstup: JPEG · Bluetooth").into()}else{local_format!("Výstup: RGB · {} B","Output: RGB · {} B","Ausgabe: RGB · {} B",profile.rgb_bytes())});ui.add_enabled(!self.is_ble()&&self.job==Job::Idle&&!self.printed,style::Checkbox::new(&mut self.off_after,t("Vypnout po potvrzeném tisku")));
                if ui.add_enabled(self.job==Job::Idle&&self.online&&self.is_ble()&&!self.printed&&!self.uncertain&&self.info.as_ref().is_some_and(|i|i.ready())&&!self.web_server.as_ref().is_some_and(|s|s.active())&&self.doc.as_ref().and_then(|d|d.final_image.as_ref()).is_some(),egui::Button::new(t("Otestovat BLE přenos bez tisku…"))).clicked(){self.confirm_dry_run=true;}
                if ui.add_enabled(self.job==Job::Idle,egui::Button::new(t("Exportovat tiskový PNG…"))).clicked(){if let Some(img)=self.doc.as_ref().and_then(|d|d.final_image.as_ref()){if let Some(path)=rfd::FileDialog::new().add_filter("PNG",&["png"]).set_file_name("instax-preview.png").save_file(){let result=img.save_with_format(path,image::ImageFormat::Png);match result{Ok(())=>self.status="Tiskový náhled uložen (bez spotřeby filmu)".into(),Err(e)=>self.error=Some(format!("Export: {e:#}"))}}}}
                    ui.separator();
                    ui.label(RichText::new(if self.printed{t("Hotovo")}else{t("Průběh tisku")}).size(style::TYPE_SECTION).strong());
                    style::progress(ui,egui::ProgressBar::new(self.progress).show_percentage());ui.label(crate::i18n::message(&self.status));
                    if matches!(self.job,Job::Printing|Job::Diagnostic){ui.spinner();ui.label(RichText::new(t("Nevypínejte tiskárnu ani neodpojujte transport.")).small().color(muted(ui)));}
                    if self.uncertain {ui.label(t("Zkontrolujte tiskárnu a výtisk. Tisk se nebude opakovat automaticky."));if ui.button(t("Rozumím · odblokovat nový tisk")).clicked(){self.uncertain=false;self.history.lock().unwrap().acknowledge();self.progress=0.;self.error=None;self.refresh_from_tray();}}
                    if let Some(doc)=self.doc.as_ref(){if doc.final_image.is_some(){if let Some(a)=&doc.finish_analysis{ui.collapsing(t("Finální obrazové korekce"),|ui|{ui.small(local_format!("Odhad expozice: {:+.2} EV · neutrální vzorky: {} / {}","Estimated exposure: {:+.2} EV · neutral samples: {} / {}","Geschätzte Belichtung: {:+.2} EV · neutrale Stichproben: {} / {}",a.exposure_ev,a.neutral_samples,a.samples));ui.small(t("Odhad před použitím zvolené intenzity."));});}let s=doc.print_stats;ui.collapsing(t("Tonální kontrola tiskového PNG"),|ui|{ui.small(local_format!("Téměř černá: {:.1} % · téměř bílá: {:.1} %","Near black: {:.1} % · near white: {:.1} %","Fast schwarz: {:.1} % · fast weiß: {:.1} %",s.percent(s.near_black),s.percent(s.near_white)));ui.small(local_format!("Alespoň jeden kanál na 0/255: {:.1} %","At least one channel at 0/255: {:.1} %","Mindestens ein Kanal bei 0/255: {:.1} %",s.percent(s.channel_endpoints)));ui.small(t("Digitální hodnoty mohou být záměrné; nejde o simulaci filmu ani důvod blokovat tisk."));});}}
                });
            });
        });
    }
    fn start_print(&mut self) {
        if self.share_pending
            || !self.ipp_matches()
            || self.web_server.as_ref().is_some_and(|s| s.active())
            || !self.online
            || self.job != Job::Idle
            || self.uncertain
            || self.printed
            || !self.info.as_ref().is_some_and(|i| i.ready())
        {
            return;
        }
        if let Some(img) = self
            .doc
            .as_ref()
            .and_then(|d| d.final_image.clone())
            .filter(|img| {
                img.dimensions() == self.profile().dimensions() && self.profile().printable()
            })
        {
            self.job = Job::Printing;
            self.progress = 0.;
            self.status = "Příprava obrazových dat…".into();
            self.error = None;
            self.sync_keep();
            let source = self.doc.as_ref().and_then(|d| d.queued_source).unwrap_or(
                if self.ipp_active.is_some() {
                    "windows"
                } else {
                    "desktop"
                },
            );
            let route = self
                .doc
                .as_ref()
                .and_then(|d| d.queued_route.clone())
                .or_else(|| self.ipp_active.as_ref().and_then(|j| j.route.clone()));
            self.begin_history(source, &img);
            if self
                .worker
                .tx
                .send(Command::Print(
                    img,
                    self.off_after && !self.is_ble(),
                    route,
                    self.info.as_ref().and_then(|i| i.identity()),
                ))
                .is_err()
            {
                self.finish_history(
                    crate::history::Outcome::Failed,
                    "Tiskový worker není dostupný",
                );
                self.job = Job::Idle;
                self.error = Some("Síťový worker není dostupný".into());
            }
        }
    }
    fn firmware_window(&mut self, ctx: &egui::Context) {
        use crate::share_live::{self as live, VersionState};
        let mut open = self.firmware_open;
        style::dialog(
            ctx,
            "firmware",
            t("Firmware a aktualizace"),
            egui::vec2(660., 520.),
            &mut open,
            true,
            |ui| {
                let info = self.info.clone().filter(|_| self.online);
                let package_present = crate::firmware_bundle::available();
                let readable = info
                    .as_ref()
                    .is_some_and(|i| live::read_supported(&i.model, &i.connection));
                let writable = info
                    .as_ref()
                    .is_some_and(|i| live::write_supported(&i.model, &i.connection));
                let idle = self.can_read_power() && !self.share_busy;
                let plan = self.share_plan.clone().filter(|p| {
                    info.as_ref().is_some_and(|i| {
                        i.model == p.model
                            && i.connection == p.connection
                            && live::parse_version(&i.firmware) == Some(p.installed)
                    })
                });
                let state = info.as_ref().map_or(VersionState::Unknown, |i| {
                    live::version_state(&i.model, &i.firmware)
                });
                ui.label(
                    RichText::new(local_format!(
                        "Aktualizace tiskárny",
                        "Printer updates",
                        "Drucker-Updates"
                    ))
                    .size(TYPE_TITLE)
                    .strong(),
                );
                ui.label(
                    RichText::new(local_format!(
                        "Zkontrolujte software své tiskárny. Balíčky jsou již součástí aplikace.",
                        "Check your printer software. Update packages are included with the app.",
                        "Prüfen Sie die Druckersoftware. Updatepakete sind bereits enthalten."
                    ))
                    .color(muted(ui)),
                );
                if let Some(i) = &info {
                    section_frame(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            Self::printer_art(ui, &i.model);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!("INSTAX {}", i.model))
                                        .size(TYPE_TITLE)
                                        .strong(),
                                );
                                ui.colored_label(style::success(ui), t("Připojeno"));
                                ui.label(RichText::new(&i.connection).color(muted(ui)));
                            });
                        });
                        ui.separator();
                        ui.columns(3, |cols| {
                            cols[0].small(local_format!(
                                "Nainstalováno",
                                "Installed",
                                "Installiert"
                            ));
                            cols[0].label(RichText::new(&i.firmware).size(TYPE_TITLE).strong());
                            cols[1].small(local_format!("V balíčku", "Included", "Im Paket"));
                            cols[1].label(
                                RichText::new(
                                    live::target_version(&i.model)
                                        .map_or_else(|| "—".into(), live::version),
                                )
                                .size(TYPE_TITLE)
                                .strong(),
                            );
                            cols[2].small(local_format!("Baterie", "Battery", "Akku"));
                            Self::battery_indicator(&mut cols[2], Some(i), false);
                        });
                    });
                    ui.add_space(SPACE_XS);
                }
                section_frame(ui).show(ui,|ui|{
                ui.set_min_width(ui.available_width());
                if self.share_busy{
                    ui.horizontal(|ui|{ui.spinner();ui.strong(if self.share_progress>=0.85 {local_format!("Instaluji firmware…","Installing firmware…","Firmware wird installiert…")} else if self.share_progress>0. {local_format!("Přenáším aktualizaci…","Transferring update…","Update wird übertragen…")}else{local_format!("Kontroluji tiskárnu…","Checking printer…","Drucker wird geprüft…")});});
                    if self.share_progress>0. {style::progress(ui,egui::ProgressBar::new(self.share_progress).show_percentage());}
                    ui.label(local_format!("Ponechte tiskárnu připojenou a zapnutou.","Keep your printer connected and powered on.","Drucker verbunden und eingeschaltet lassen."));
                }else if self.share_pending{
                    ui.colored_label(style::error(ui),local_format!("Aktualizace čeká na ověření","Update needs verification","Update muss geprüft werden"));
                    ui.label(local_format!("Po dokončení programování znovu připojte stejnou tiskárnu původním způsobem a ověřte výsledek. Tisk je do té doby pozastaven.","After programming finishes, reconnect the same printer using its original connection and verify the result. Printing is paused until then.","Nach der Programmierung denselben Drucker über die ursprüngliche Verbindung verbinden und das Ergebnis prüfen. Drucken bleibt bis dahin gesperrt."));
                    if style::primary(ui,&local_format!("Ověřit výsledek","Verify result","Ergebnis prüfen"),idle&&writable).clicked(){self.share_request(Command::ShareVerify);}
                }else if info.is_none(){
                    ui.strong(local_format!("Připojte tiskárnu","Connect your printer","Drucker verbinden"));
                    ui.label(local_format!("Jakmile bude připojena, zobrazíme její verzi a dostupný balíček.","Once connected, we will show its version and available package.","Nach dem Verbinden werden Version und verfügbares Paket angezeigt."));
                }else if !package_present && !matches!(state,VersionState::Current|VersionState::Newer|VersionState::NoPackage){
                    ui.strong(local_format!("Firmware balíček chybí","Firmware package missing","Firmwarepaket fehlt"));
                    ui.label(local_format!("Vložte firmware.zip do složky firmware vedle aplikace.","Place firmware.zip in the firmware folder next to the executable.","Firmware.zip im Ordner firmware neben der Anwendung ablegen."));
                }else{
                    match state{
                        VersionState::Current|VersionState::Newer=>{
                            ui.colored_label(style::success(ui),local_format!("Aktualizace není potřeba","No update needed","Kein Update erforderlich"));
                            ui.label(local_format!("Tiskárna má stejnou nebo novější verzi než balíček v aplikaci.","The printer has the same or a newer version than the included package.","Der Drucker hat dieselbe oder eine neuere Version als das mitgelieferte Paket."));
                        },
                        VersionState::NoPackage=>{
                            ui.strong(local_format!("Aktualizace v aplikaci není dostupná","In-app update unavailable","Update in der App nicht verfügbar"));
                            ui.label(local_format!("Pro tento model zatím není podporovaný postup aktualizace. Použijte aplikaci výrobce.","This model does not yet have a supported update procedure. Use the manufacturer's app.","Für dieses Modell wird das Updateverfahren noch nicht unterstützt. Verwenden Sie die Hersteller-App."));
                        },
                        VersionState::Older|VersionState::Unknown=>{
                            ui.strong(if state==VersionState::Older{local_format!("Je k dispozici novější balíček","A newer package is available","Ein neueres Paket ist verfügbar")}else{local_format!("Verzi je potřeba ověřit","Version needs checking","Version muss geprüft werden")});
                            if readable&&!writable{
                                ui.label(local_format!("Připojení USB je v pořádku. Verzi lze zkontrolovat; zápis firmware přes USB ještě nemáme ověřený.","USB is connected correctly. Version checks are available; USB firmware programming is not yet verified.","USB ist verbunden. Die Version kann geprüft werden; Firmware-Schreiben über USB ist noch nicht verifiziert."));
                            }else if writable&&!live::enabled(){
                                ui.label(local_format!("Verzi lze zkontrolovat. Instalace zatím není v běžném režimu dostupná.","You can check the version. Installation is not yet available in normal mode.","Die Version kann geprüft werden. Die Installation ist im normalen Modus noch nicht verfügbar."));
                            }
                            if style::primary(ui,&local_format!("Zkontrolovat tiskárnu","Check printer","Drucker prüfen"),readable&&idle).clicked(){self.share_request(Command::SharePreflight);}
                            if let Some(p)=&plan{
                                if writable&&live::enabled()&&p.check().is_ok(){
                                    ui.add_space(SPACE_SM);
                                    ui.colored_label(style::error(ui),local_format!("Vývojový režim: instalace nebyla ověřena na skutečné tiskárně. Selhání ji může znefunkčnit.","Developer mode: installation has not been verified on a real printer. Failure may render it unusable.","Entwicklermodus: Installation am Drucker nicht verifiziert. Ein Fehler kann ihn unbrauchbar machen."));
                                    style::checkbox(ui,&mut self.share_confirm,&local_format!("Rozumím riziku a ověřil jsem hardwarovou revizi.","I understand the risk and have checked the hardware revision.","Ich verstehe das Risiko und habe die Hardwareversion geprüft."));
                                    if style::primary(ui,&local_format!("Nainstalovat aktualizaci (test)","Install update (test)","Update installieren (Test)"),idle&&self.share_confirm).clicked(){self.share_request(Command::ShareFlash(p.clone()));}
                                }else if p.battery_level<3&&writable{
                                    ui.label(local_format!("Před instalací baterii plně nabijte.","Fully charge the battery before installation.","Akku vor der Installation vollständig aufladen."));
                                }else{
                                    ui.label(local_format!("Kontrola dokončena. Podrobnosti jsou níže.","Check completed. Details are below.","Prüfung abgeschlossen. Details stehen unten."));
                                }
                            }else if self.share_message.is_some(){ui.label(local_format!("Kontrolu se nepodařilo dokončit. Podrobnosti jsou níže; firmware se nezměnil.","The check could not be completed. See details below; the firmware was not changed.","Die Prüfung konnte nicht abgeschlossen werden. Details stehen unten; die Firmware wurde nicht geändert."));}
                        }
                    }
                }
            });
                ui.add_space(SPACE_SM);
                ui.small(local_format!("Porovnáváme s firmware přibaleným k aplikaci, nikoli s aktuálním online katalogem výrobce.","Compared with firmware included in the app, not the manufacturer's live online catalog.","Vergleich mit der enthaltenen Firmware, nicht mit dem aktuellen Online-Katalog des Herstellers."));
                ui.collapsing(
                    local_format!("Podrobnosti kontroly", "Check details", "Prüfdetails"),
                    |ui| {
                        if !self.share_pending
                            && style::primary(
                                ui,
                                &local_format!(
                                    "Načíst podrobnosti",
                                    "Read details",
                                    "Details lesen"
                                ),
                                readable && idle,
                            )
                            .clicked()
                        {
                            self.share_request(Command::SharePreflight);
                        }
                        if let Some(msg) = &self.share_message {
                            ui.label(msg);
                            if ui.button(t("Kopírovat výsledek")).clicked() {
                                ctx.copy_text(msg.clone());
                            }
                        }
                    },
                );
                ui.collapsing(local_format!("Pokročilé nástroje a firmware balíčky","Advanced tools and firmware packages","Erweiterte Werkzeuge und Firmwarepakete"),|ui|{
                ui.separator();ui.strong(local_format!("Přibalené firmware balíčky","Bundled firmware packages","Mitgelieferte Firmwarepakete"));
                let mut groups=std::collections::BTreeMap::new();
                if !package_present {ui.label(local_format!("Chybí firmware/firmware.zip","Missing firmware/firmware.zip","Firmware/firmware.zip fehlt"));}
                for e in &crate::firmware_bundle::catalog().files{*groups.entry((&e.model,&e.variant,&e.version)).or_insert(0usize)+=1;}
                for ((model,variant,version),count) in groups{ui.label(format!("{model} · {variant} · {version} · {count} files"));}
                if ui.add_enabled(package_present,egui::Button::new(local_format!("Uložit firmware ZIP","Save firmware ZIP","Firmware-ZIP speichern"))).clicked(){
                    if let Some(path)=rfd::FileDialog::new().add_filter("ZIP",&["zip"]).set_file_name("instax-firmware.zip").save_file(){
                        self.research_result=Some(crate::firmware_bundle::verified_zip().and_then(|bytes|{std::fs::write(path,bytes)?;Ok(local_format!("Firmware uložen; zápis do tiskárny není ověřen.","Firmware saved; device update is unverified.","Firmware gespeichert; Geräteupdate nicht verifiziert.").to_string())}).map_err(|e|format!("{e:#}")));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for model in ["SP-2", "SP-3"] {
                        let label = local_format!("Ověřit a simulovat {}", "Verify and simulate {}", "{} prüfen und simulieren", model);
                        if ui.add_enabled(package_present && self.firmware_rx.is_none(), egui::Button::new(label)).clicked() {
                            let (tx, rx) = std::sync::mpsc::channel();
                            let ctx = ctx.clone();
                            self.firmware_result = None;
                            self.firmware_rx = Some(rx);
                            std::thread::spawn(move || {
                                let _ = tx.send(crate::firmware_bundle::inspect_share(model).map_err(|e| format!("{e:#}")));
                                ctx.request_repaint();
                            });
                        }
                    }
                });
                ui.separator();
                let can_read=self.can_read_power()&&!self.share_pending&&self.info.as_ref().is_some_and(|i|crate::share_live::read_supported(&i.model,&i.connection));
                if ui.add_enabled(can_read,egui::Button::new(local_format!("Načíst výsledek aktualizace (C6)","Read firmware update result (C6)","Firmware-Update-Ergebnis lesen (C6)"))).clicked(){self.start_probe(protocol::Probe::FirmwareResult);}
                if self.job==Job::Diagnostic{ui.spinner();}
                if let Some(report)=&self.probe_report{if report.kind==protocol::Probe::FirmwareResult{let text=report.text();ui.label(&text);if ui.button(t("Kopírovat výsledek")).clicked(){ctx.copy_text(text);}}}
                if let Some(e)=&self.probe_error{ui.label(e);}
                ui.separator();ui.strong(t("Oficiální zdroje a popisy změn"));
                for source in crate::firmware::SOURCES{ui.horizontal_wrapped(|ui|{ui.hyperlink_to(source.model,source.url);ui.label(source.method);});}
                ui.hyperlink_to(t("Oficiální Windows ovladače WIDE / WIDE 2"),"https://www.instax.com/link_print/en/");
                ui.collapsing(t("Veřejné balíčky fotoaparátů (katalog 29. 11. 2026)"),|ui|{
                    ui.label(t("Stažení do vybraného souboru pro offline analýzu. Nejde o firmware pro SHARE/Link tiskárny. Verze jsou katalogové, nikoli živě ověřené."));
                    for entry in crate::firmware_online::PACKAGES.iter().copied() {
                        ui.horizontal_wrapped(|ui|{
                            ui.strong(format!("{} · {} · {}",entry.model,entry.version,entry.variant));
                            ui.hyperlink_to(t("Zdroj"),entry.url);
                            if ui.add_enabled(self.research_rx.is_none(),egui::Button::new(t("Stáhnout…"))).clicked(){
                                let suggested=format!("{}-{}-{}.DAT",entry.model.replace(' ',"-"),entry.version,if entry.variant=="z 1.00"{"from100"}else if entry.variant=="standard"{"standard"}else{"from101"});
                                if let Some(path)=rfd::FileDialog::new().set_file_name(&suggested).save_file(){
                                    let (tx,rx)=std::sync::mpsc::channel();let ctx=ctx.clone();let progress=Arc::new(crate::firmware_online::Progress::default());let p=progress.clone();self.research_result=None;self.research_rx=Some(rx);self.firmware_download=Some(progress);
                                    std::thread::spawn(move||{let _=tx.send(crate::firmware_online::download(entry,&path,&p).map_err(|e|format!("{e:#}")));ctx.request_repaint();});
                                }
                            }
                        });
                    }
                    ui.hyperlink_to(t("Mini LiPlay+ – postup výrobce"), "https://www.instax.com/mini_liplay_plus/en/support/firmware/");
                    ui.hyperlink_to(t("WIDE Evo – výběr podle instalované verze"), "https://www.instax.com/wide_evo/en/support/firmware/");
                });
                ui.separator();ui.strong(t("Výzkum firmware / APK všech modelů"));
                ui.label(t("Inventář balíčků (včetně INSTAX-NEW-MODELS.zip), SHA-256, referenční shody, kandidátní firmware položky a URL v DEX. Neznámé soubory se nespouštějí; žádný zápis do zařízení."));
                if ui.add_enabled(self.research_rx.is_none(),egui::Button::new("Analyzovat APK / APKM / XAPK / ZIP / DAT…")).clicked(){
                    if let Some(path)=rfd::FileDialog::new().add_filter(t("Firmware a aplikace"),&["apk","apkm","apks","xapk","zip","dat","bin","hex","dfu"]).pick_file(){let(tx,rx)=std::sync::mpsc::channel();let ctx=ctx.clone();self.research_result=None;self.research_rx=Some(rx);std::thread::spawn(move||{let _=tx.send(crate::firmware_inventory::inspect(&path).map_err(|e|format!("{e:#}")));ctx.request_repaint();});}
                }
                if let Some(p)=&self.firmware_download{let n=p.bytes.load(Ordering::Relaxed);let total=p.total.load(Ordering::Relaxed);if total>0{style::progress(ui,egui::ProgressBar::new((n as f64/total as f64) as f32).text(format!("{:.1} / {:.1} MiB",n as f64/1048576.,total as f64/1048576.)));}else{ui.label(local_format!("Staženo {:.1} MiB","Downloaded {:.1} MiB","Heruntergeladen {:.1} MiB",n as f64/1048576.));}if ui.button(t("Zrušit stahování")).clicked(){p.cancel.store(true,Ordering::Relaxed);}}
                style::spinner_slot(ui,self.research_rx.is_some());
                if let Some(result)=&self.research_result{match result{Ok(text)=>{if ui.button(t("Kopírovat výzkumný report")).clicked(){ctx.copy_text(text.clone());}ui.label(text);},Err(e)=>{ui.label(RichText::new(t(e)).color(style::error(ui)));}}}
                ui.separator();ui.strong(t("Kontrola lokálního balíčku SHARE"));
                ui.label(t("APK / ZIP / Intel HEX · kontrolní součty, adresní rozsah, SHA-256 a porovnání s dříve analyzovanými obrazy. Bez zápisu do tiskárny. Shoda hashe není ověření podpisu ani nejnovější verze."));
                if ui.add_enabled(self.firmware_rx.is_none(),egui::Button::new("Vybrat APK / ZIP / HEX…")).clicked(){
                    if let Some(path)=rfd::FileDialog::new().add_filter("Firmware SHARE",&["apk","zip","hex"]).pick_file(){let(tx,rx)=std::sync::mpsc::channel();let ctx=ctx.clone();self.firmware_result=None;self.firmware_rx=Some(rx);std::thread::spawn(move||{let _=tx.send(crate::firmware::inspect(&path).map_err(|e|format!("{e:#}")));ctx.request_repaint();});}
                }
                style::spinner_slot(ui,self.firmware_rx.is_some());
                if let Some(result)=&self.firmware_result{match result{Ok(reports)=>{let text=reports.iter().map(|r|r.text()).collect::<Vec<_>>().join("\n\n");if ui.button(t("Kopírovat výsledek")).clicked(){ctx.copy_text(text.clone());}ui.label(text);},Err(e)=>{ui.label(RichText::new(t(e)).color(style::error(ui)));}}}
            });
            },
        );
        self.firmware_open = open;
    }
    fn diagnostics_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_diagnostics;
        let mut log = format!(
            "Instax Desktop {} | {}\nAdresa Wi-Fi v editoru: {}\nPIN a obrazová data nejsou v logu.\n",
            env!("CARGO_PKG_VERSION"),
            if self.online { "online" } else { "offline" },
            self.address
        );
        if let Some(i) = &self.info {
            log.push_str(&format!("Transport {} | Model {} firmware {} | film {} | battery {} | flags {:02X?} | eject {} | 4F {:02X?}\n",i.connection,i.model,i.firmware,i.film,i.battery,i.status_bytes,i.ejecting,i.spec));
        }
        if let Some(c) = &self.power_config {
            log.push_str(&format!("{}\n", c.describe()));
        }
        if let Some(r) = &self.probe_report {
            log.push_str(&r.text());
        }
        if let Some(e) = &self.probe_error {
            log.push_str(&format!("Diagnostika: {e}\n"));
        }
        if let Some(e) = &self.error {
            log.push_str(&format!("Poslední chyba: {e}\n"));
        }
        if let Some(e) = &self.connection_error {
            log.push_str(&format!("Connection: {e}\n"));
        }
        if !self.wake_status.is_empty() { log.push_str(&format!("\n{}\n", self.wake_status)); }
        if let Some(latency) = &self.ipp_latency { log.push_str(&format!("\n{latency}\n")); }
        log.push_str(&self.diagnostics);
        let busy = self.job == Job::Diagnostic;
        let enabled = self.online
            && self.job == Job::Idle
            && !self.uncertain
            && !self.web_server.as_ref().is_some_and(|s| s.active());
        style::dialog(
            ctx,
            "diagnostics",
            t("Diagnostika tiskárny"),
            egui::vec2(800., 680.),
            &mut open,
            true,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(egui::Button::new(t("Testy protokolu")).selected(!self.diagnostic_tab))
                        .clicked()
                    {
                        self.diagnostic_tab = false;
                    }
                    if ui
                        .add(egui::Button::new("USB / TCP log").selected(self.diagnostic_tab))
                        .clicked()
                    {
                        self.diagnostic_tab = true;
                    }
                    if ui.button(t("Kopírovat vše")).clicked() {
                        ctx.copy_text(log.clone());
                    }
                    if ui.button(t("Uložit TXT…")).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("instax-diagnostics.txt")
                            .add_filter("Text", &["txt"])
                            .save_file()
                        {
                            if let Err(e) = std::fs::write(path, &log) {
                                self.probe_error = Some(format!("Export: {e}"));
                            }
                        }
                    }
                });
                ui.separator();
                if self.diagnostic_tab {
                    ui.label(
                        RichText::new(t(
                            "TCP adresy, rámování, stav, latence · nejvýše 512 záznamů",
                        ))
                        .color(muted(ui)),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut log)
                            .font(egui::TextStyle::Monospace)
                            .interactive(false)
                            .desired_width(f32::INFINITY),
                    );
                    return;
                }
                section(
                    ui,
                    t("Stav tiskárny"),
                    t("Testy neodesílají fotografii ani příkaz k fyzickému tisku."),
                    |ui| {
                        self.printer_status(ui);
                        if let Some(i) = &self.info {
                            ui.label(local_format!(
                                "Firmware {} · {} výtisků · stav {:02X?}",
                                "Firmware {} · {} prints · status {:02X?}",
                                "Firmware {} · {} Drucke · Status {:02X?}",
                                i.firmware,
                                i.total,
                                i.status_bytes
                            ));
                        }
                        let requested = self.worker.keep.load(Ordering::Relaxed);
                        ui.label(if requested {
                            t("Ochrana před uspáním: požadována")
                        } else {
                            t("Ochrana před uspáním: vypnuta")
                        });
                        if self.wake_ack {
                            if let Some(t) = self.wake_ack_at {
                                ui.label(local_format!(
                                    "Poslední ACK B8/01 před {} s (nepotvrzuje dobu do vypnutí)",
                                    "Last B8/01 ACK {} s ago (does not confirm shutdown time)",
                                    "Letztes B8/01-ACK vor {} s (bestätigt keine Abschaltzeit)",
                                    t.elapsed().as_secs()
                                ));
                            }
                        }
                        if ui
                            .add_enabled(
                                self.can_refresh(),
                                egui::Button::new(t("Obnovit spojení")),
                            )
                            .clicked()
                        {
                            self.refresh_from_tray();
                        }
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    for kind in [
                        protocol::Probe::Status,
                        protocol::Probe::Capabilities,
                        protocol::Probe::Timers,
                        protocol::Probe::Extend,
                    ] {
                        let label = if self.is_ble() {
                            match kind {
                                protocol::Probe::Timers => t("Časovače 0102"),
                                protocol::Probe::Extend => t("Prodloužit 0102/03 (test)"),
                                _ => t(kind.label()),
                            }
                        } else {
                            t(kind.label())
                        };
                        let allowed = enabled
                            && (!self.is_ble()
                                || kind != protocol::Probe::Extend
                                || self.info.as_ref().and_then(|i| i.profile())
                                    == Some(protocol::ModelProfile::LinkWide));
                        if ui.add_enabled(allowed, egui::Button::new(label)).clicked() {
                            self.start_probe(kind);
                        }
                    }
                });
                ui.label(RichText::new(t("SHARE: C4 a B8/01. Link WIDE: 0102/03 je jednorázový experiment, bez změny uložených nastavení a bez automatického opakování. ACK neprokazuje skutečný čas do vypnutí.")).small().color(muted(ui)));
                if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.strong(t("Probíhá test · tisk dočasně nedostupný"));
                    });
                } else if !enabled {
                    ui.label(RichText::new(t("Testy jsou dostupné po ověření tiskárny, mimo tisk a bez nejasného výsledku předchozího tisku.")).small().color(muted(ui)));
                }
                if let Some(e) = &self.probe_error {
                    ui.label(t(e));
                }
                if let Some(report) = &self.probe_report {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(t(report.kind.label()));
                        ui.label(report.address.to_string());
                        ui.label(format!(
                            "{} / {} OK",
                            report.rows.iter().filter(|r| r.passed).count(),
                            report.rows.len()
                        ));
                    });
                    for row in &report.rows {
                        section_frame(ui).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(if row.passed {
                                        "OK"
                                    } else {
                                        t("○ Nepotvrzeno").trim_start_matches("○ ")
                                    })
                                    .color(if row.passed {
                                        style::success(ui)
                                    } else {
                                        muted(ui)
                                    }),
                                );
                                ui.strong(&row.command);
                                ui.label(format!("{} ms", row.elapsed_ms));
                            });
                            ui.label(RichText::new(&row.detail).small());
                        });
                        ui.add_space(SPACE_XS);
                    }
                } else if !busy {
                    ui.label(t(
                        "Vyberte skupinu testů. Výsledky lze zkopírovat nebo uložit do TXT.",
                    ));
                }
            },
        );
        self.show_diagnostics = open;
    }
    pub(crate) fn update(&mut self, ctx: &egui::Context) {
        apply_style(ctx);
        self.events(ctx);
        if self.queue_open {
            self.queue_window(ctx);
        }
        self.draft_tick(ctx);
        self.web_tick();
        self.ipp_tick(ctx);
        if !self.share_pending
            && self.auto_search
            && !self.online
            && !self.uncertain
            && self.job == Job::Idle
            && self.step == Step::Connect
            && !self.connection_details
            && !self.show_diagnostics
            && self.transport == protocol::Transport::Auto
            && (self.usb_keys.len() < 2 || self.usb_selected.is_some())
            && std::time::Instant::now() >= self.next_search
            && !self.web_server.as_ref().is_some_and(|s| s.active())
        {
            self.connect(false);
        }
        if self.editor_fullscreen
            && (self.step != Step::Edit || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
        {
            self.editor_fullscreen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        if self.step == Step::Edit && self.loading.is_none() {
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()))
            {
                self.load(path, ctx);
            }
        }
        let fill = ctx.style().visuals.panel_fill;
        egui::TopBottomPanel::top("wizard_header")
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(SPACE_LG as i8, SPACE_MD as i8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    {
                        let color = accent(ui);
                        style::glyph(ui, style::Icon::Picture, 24., color)
                    };
                    ui.label(RichText::new("INSTAX Studio").size(TYPE_TITLE).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if style::icon_button(ui, style::Icon::Settings, t("Nastavení"), true)
                            .clicked()
                        {
                            if !self.language_open {
                                self.settings_page = 0;
                            }
                            self.language_open = true;
                            ctx.send_viewport_cmd_to(
                                egui::ViewportId::from_hash_of("instax-settings-native"),
                                egui::ViewportCommand::Focus,
                            );
                        }
                        let more_label = local_format!("Další", "More", "Mehr");
                        let more = ui
                            .push_id("header-more", |ui| {
                                let w = ui
                                    .painter()
                                    .layout_no_wrap(
                                        more_label.clone(),
                                        egui::FontId::proportional(TYPE_BODY),
                                        ui.visuals().text_color(),
                                    )
                                    .size()
                                    .x
                                    + 40.;
                                let (r, response) = ui.allocate_exact_size(
                                    egui::vec2(w, CONTROL_HEIGHT),
                                    egui::Sense::click(),
                                );
                                let v = ui.style().interact(&response);
                                ui.painter()
                                    .rect_filled(r, style::CONTROL_RADIUS, v.bg_fill);
                                ui.painter().rect_stroke(
                                    r,
                                    style::CONTROL_RADIUS,
                                    v.bg_stroke,
                                    egui::StrokeKind::Inside,
                                );
                                style::paint_icon(
                                    ui,
                                    style::Icon::More,
                                    egui::Rect::from_center_size(
                                        egui::pos2(r.left() + 16., r.center().y),
                                        egui::Vec2::splat(18.),
                                    ),
                                    ui.visuals().text_color(),
                                );
                                ui.painter().text(
                                    egui::pos2(r.left() + 30., r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    &more_label,
                                    egui::FontId::proportional(TYPE_BODY),
                                    ui.visuals().text_color(),
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        &more_label,
                                    )
                                });
                                response
                            })
                            .inner;
                        let queue_label =
                            local_format!("Fronta tisku", "Print queue", "Druckwarteschlange");
                        let items = [
                            (t("Historie"), true),
                            (t("Diagnostika"), true),
                            ("Firmware", true),
                            ("3D LUT", true),
                            (t("FDIA profily"), true),
                            ("Web Studio", true),
                            ("Web API", true),
                            (t("Celá obrazovka"), self.step == Step::Edit),
                            (t("Skrýt do tray"), self.tray_available),
                            (queue_label.as_str(), true),
                        ];
                        let icons = [
                            (style::Icon::History, false),
                            (style::Icon::Info, true),
                            (style::Icon::Chip, false),
                            (style::Icon::Palette, true),
                            (style::Icon::Contrast, false),
                            (style::Icon::Globe, true),
                            (style::Icon::Code, false),
                            (style::Icon::Monitor, true),
                            (style::Icon::ChevronDown, false),
                            (style::Icon::Printer, true),
                        ];
                        match menus::show_with_icons(
                            ui,
                            &more,
                            "header-more-native",
                            false,
                            &items,
                            Some(&icons),
                        ) {
                            Some(0) => self.history_open = true,
                            Some(1) => self.show_diagnostics = true,
                            Some(2) => self.firmware_open = true,
                            Some(3) => self.lut_studio.open = true,
                            Some(4) => self.profile_studio.open = true,
                            Some(5) => self.open_studio(ctx),
                            Some(6) => self.web_open = true,
                            Some(7) if self.step == Step::Edit => {
                                self.editor_fullscreen = !self.editor_fullscreen;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                                    self.editor_fullscreen,
                                ));
                            }
                            Some(8) if self.tray_available => {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true))
                            }
                            Some(9) => self.queue_open = true,
                            _ => {}
                        }
                        self.device_picker(ui);
                    });
                });
                ui.add_space(SPACE_SM);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_SM;
                    let width = style::wizard_tab_width(ui.available_width());
                    for (target, icon, label) in [
                        (Step::Connect, style::Icon::Plug, t("01  Připojení")),
                        (Step::Edit, style::Icon::Picture, t("02  Fotografie")),
                        (Step::Print, style::Icon::Printer, t("03  Tisk")),
                        (
                            Step::History,
                            style::Icon::History,
                            &local_format!("04  Historie", "04  History", "04  Verlauf"),
                        ),
                    ] {
                        let enabled = self.job == Job::Idle
                            && !self.uncertain
                            && (target != Step::Print
                                || self.step == Step::Print
                                || self.can_review_print());
                        if style::wizard_tab(ui, icon, label, width, self.step == target, enabled)
                            .clicked()
                        {
                            if target == Step::Print {
                                if self.step != Step::Print {
                                    self.open_print_review(ctx);
                                }
                            } else {
                                self.step = target;
                                if target == Step::Edit {
                                    self.printed = false;
                                }
                            }
                        }
                    }
                });
            });
        egui::TopBottomPanel::bottom("wizard_footer")
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(SPACE_LG as i8, SPACE_MD as i8)),
            )
            .show(ctx, |ui| {
                if let Some(notice) = self.web_notice.clone() {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(t(&notice));
                        if self.web_job.is_some() {
                            style::progress(
                                ui,
                                egui::ProgressBar::new(self.progress)
                                    .desired_width(150.)
                                    .show_percentage(),
                            );
                            ui.label(crate::i18n::message(&self.status));
                        } else if ui.button(t("Zavřít")).clicked() {
                            self.web_notice = None;
                        }
                    });
                }
                if self.share_pending {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            style::error(ui),
                            local_format!(
                                "Firmware vyžaduje kontrolu · tisk blokován",
                                "Firmware review required · printing blocked",
                                "Firmware-Prüfung erforderlich · Drucken gesperrt"
                            ),
                        );
                        if ui.button("Firmware").clicked() {
                            self.firmware_open = true;
                        }
                    });
                }
                if self.uncertain && self.step != Step::Print {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t(
                            "Výsledek posledního tisku není potvrzen. Zkontrolujte výtisk.",
                        ));
                        if ui.button(t("Rozumím · odblokovat nový tisk")).clicked() {
                            self.uncertain = false;
                            self.history.lock().unwrap().acknowledge();
                            self.error = None;
                            self.refresh_from_tray();
                        }
                    });
                }
                if let Some(error) = self
                    .error
                    .as_ref()
                    .filter(|_| self.step != Step::Connect || self.connection_details)
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(crate::i18n::message(error)).color(style::error(ui)),
                        );
                        if ui.button(t("Kopírovat")).clicked() {
                            ctx.copy_text(error.clone());
                        }
                    });
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    if self.step != Step::Connect
                        && ui
                            .add_enabled(
                                self.job == Job::Idle && !self.uncertain,
                                egui::Button::new(t("← Zpět").trim_start_matches("← ")),
                            )
                            .clicked()
                    {
                        self.step = if matches!(self.step, Step::Print | Step::History) {
                            Step::Edit
                        } else {
                            Step::Connect
                        };
                        self.printed = false;
                    }
                    ui.small(concat!("INSTAX Studio · ", env!("CARGO_PKG_VERSION")));
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| match self.step {
                            Step::Connect => {
                                if Self::primary(
                                    ui,
                                    t("Pokračovat →").trim_end_matches(" →"),
                                    self.online
                                        && self.job == Job::Idle
                                        && self.profile().printable(),
                                ) {
                                    self.step = Step::Edit;
                                    self.printed = false;
                                    self.progress = 0.;
                                }
                            }
                            Step::Edit => {
                                if Self::primary(
                                    ui,
                                    t("Náhled tisku →").trim_end_matches(" →"),
                                    self.can_review_print(),
                                ) {
                                    self.open_print_review(ctx);
                                }
                            }
                            Step::History => {
                                if Self::primary(
                                    ui,
                                    t("Další fotografie"),
                                    self.job == Job::Idle && !self.uncertain,
                                ) {
                                    self.doc = None;
                                    self.step = Step::Edit;
                                    self.printed = false;
                                    self.progress = 0.;
                                }
                            }
                            Step::Print => {
                                if self.printed {
                                    if Self::primary(ui, t("Další fotografie"), true) {
                                        self.doc = None;
                                        self.step = Step::Edit;
                                        self.printed = false;
                                        self.progress = 0.;
                                    }
                                } else {
                                    let ready = !self.share_pending
                                        && self.ipp_matches()
                                        && self.online
                                        && self.job == Job::Idle
                                        && !self.uncertain
                                        && self.info.as_ref().is_some_and(|i| i.ready())
                                        && self
                                            .doc
                                            .as_ref()
                                            .and_then(|d| d.final_image.as_ref())
                                            .is_some_and(|im| {
                                                im.dimensions() == self.profile().dimensions()
                                            });
                                    if ui
                                        .add_enabled(
                                            ready
                                                && !self
                                                    .web_server
                                                    .as_ref()
                                                    .is_some_and(|s| s.active()),
                                            egui::Button::new(local_format!(
                                                "Odložit do fronty",
                                                "Defer to queue",
                                                "Zur Warteschlange"
                                            )),
                                        )
                                        .clicked()
                                    {
                                        self.defer_current();
                                    }
                                    if Self::primary(ui, t("Vytisknout 1 fotografii"), ready) {
                                        self.start_print();
                                    }
                                    if !self.online
                                        && self.job == Job::Idle
                                        && ui.button(t("Obnovit spojení")).clicked()
                                    {
                                        if self.target_set {
                                            self.refresh_from_tray();
                                        } else {
                                            self.step = Step::Connect;
                                        }
                                    }
                                }
                            }
                        },
                    );
                });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(SPACE_LG as i8, SPACE_MD as i8)),
            )
            .show(ctx, |ui| {
                if self.step == Step::Edit {
                    self.edit_page(ui);
                } else if self.step == Step::Print {
                    self.print_page(ui);
                } else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| match self.step {
                            Step::Connect => self.connect_page(ui),
                            Step::History => self.history_page(ui),
                            Step::Edit | Step::Print => unreachable!(),
                        });
                }
            });
        if self.connection_details {
            let mut open = true;
            let previous = self.step;
            style::dialog(
                ctx,
                "connection-options",
                &local_format!(
                    "Možnosti připojení",
                    "Connection options",
                    "Verbindungsoptionen"
                ),
                egui::vec2(800., 660.),
                &mut open,
                false,
                |ui| self.advanced_connection_page(ui),
            );
            self.connection_details = open && self.step == previous;
        }
        self.settings_window(ctx);
        let research_profile = if self.online {
            self.profile()
        } else {
            self.offline_profile
        };
        if let Some(doc) = self.doc.as_mut() {
            if self.profile_studio.open || self.lut_studio.open {
                doc.research_source(research_profile);
            } else {
                doc.research_crop = None;
            }
        }
        if self.profile_studio.open {
            let current = self.doc.as_ref().map(|d| {
                let (image, crop) = d
                    .research_crop
                    .as_ref()
                    .map_or((&d.image, d.crop), |(_, _, _, _, image)| {
                        (image, Crop::default())
                    });
                (image, crop, d.adjustments, research_profile)
            });
            self.profile_studio.show(ctx, current);
        }
        if self.lut_studio.open {
            let current = self.doc.as_ref().map(|d| {
                let (image, crop) = d
                    .research_crop
                    .as_ref()
                    .map_or((&*d.image, d.crop), |(_, _, _, _, image)| {
                        (&**image, Crop::default())
                    });
                (image, crop, d.adjustments, research_profile)
            });
            self.lut_studio.show(ctx, current);
        }
        if self.history_open {
            self.history_window(ctx);
        }
        if self.confirm_off {
            let mut open = true;
            style::dialog(
                ctx,
                "power-off",
                t("Vypnout tiskárnu?"),
                egui::vec2(490., 280.),
                &mut open,
                true,
                |ui| {
                    ui.label(t("Tiskárnu bude nutné znovu ručně zapnout. Ochrana před uspáním se deaktivuje."));
                    ui.horizontal(|ui| {
                        if ui.button(t("Zrušit")).clicked() {
                            self.confirm_off = false;
                        }
                        if ui
                            .add_enabled(
                                self.can_power_off(),
                                egui::Button::new(t("Vypnout tiskárnu")),
                            )
                            .clicked()
                        {
                            self.confirm_off = false;
                            self.power_off();
                        }
                    });
                },
            );
            if !open {
                self.confirm_off = false;
            }
        }
        if self.show_diagnostics {
            self.diagnostics_window(ctx);
        }
        if self.firmware_open {
            self.firmware_window(ctx);
        }
        if self.confirm_dry_run {
            let mut open = true;
            style::dialog(
                ctx,
                "dry-run",
                t("Test obrazového přenosu"),
                egui::vec2(560., 320.),
                &mut open,
                true,
                |ui| {
                    ui.label(t("Odešle celý JPEG, potvrdí konec přenosu a požádá o zrušení. Neodesílá příkaz 1080 k tisku. Může přepsat předchozí obraz v tiskárně; zatím neověřeno na fyzickém BLE zařízení."));
                    ui.horizontal(|ui| {
                        if ui.button(t("Zrušit")).clicked() {
                            self.confirm_dry_run = false;
                        }
                        if ui
                            .add_enabled(
                                self.online
                                    && self.is_ble()
                                    && self.job == Job::Idle
                                    && !self.uncertain
                                    && !self.web_server.as_ref().is_some_and(|s| s.active()),
                                egui::Button::new(t("Spustit test")),
                            )
                            .clicked()
                        {
                            self.confirm_dry_run = false;
                            if let Some(img) = self.doc.as_ref().and_then(|d| d.final_image.clone())
                            {
                                self.job = Job::Diagnostic;
                                self.progress = 0.;
                                self.status = "Test BLE přenosu…".into();
                                self.error = None;
                                if self.worker.tx.send(Command::BleDryRun(img)).is_err() {
                                    self.job = Job::Idle;
                                    self.error = Some("Worker není dostupný".into());
                                }
                            }
                        }
                    });
                },
            );
            if !open {
                self.confirm_dry_run = false;
            }
        }

        self.sync_keep();
    }
}
pub fn run() -> anyhow::Result<()> {
    let icon = style::app_icon(style::effective_dark(crate::tray::taskbar_dark()));
    crate::native_ui::run(
        egui::ViewportBuilder::default()
            .with_title("Instax Desktop")
            .with_visible(!crate::windows_wake::background())
            .with_icon(icon)
            .with_inner_size([1180., 920.])
            .with_min_inner_size([820., 640.]),
    )
}
