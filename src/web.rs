//! Opt-in HTTP service. Only the GUI dispatches print commands to the existing worker.
use crate::photo::{self, Adjustments, Crop};
use image::RgbImage;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{Cursor, Read},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server as Http, StatusCode};
const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_JOBS: usize = 12;
#[derive(Clone, Serialize, Default)]
pub struct ShareStatus {
    pub experimental: bool,
    pub pending: bool,
    pub busy: bool,
    pub progress: f32,
    pub plan: Option<crate::share_live::Plan>,
    pub message: Option<String>,
}
// Explicitly deferred proofs only; RAM-only, never sent to hardware from here.
#[derive(Clone)]
pub struct PreparedJob {
    pub id: u64,
    pub source: &'static str,
    pub printer_id: String,
    pub model: String,
    pub image: Arc<RgbImage>,
    pub route: Option<crate::virtual_printer::Route>,
}
#[derive(Default)]
pub struct PreparedQueue {
    next: u64,
    rows: VecDeque<PreparedJob>,
}
pub type SharedQueue = Arc<Mutex<PreparedQueue>>;
impl PreparedQueue {
    pub const LIMIT: usize = 8;
    pub fn push(
        &mut self,
        source: &'static str,
        printer_id: String,
        model: String,
        image: Arc<RgbImage>,
        route: Option<crate::virtual_printer::Route>,
    ) -> Option<u64> {
        if self.rows.len() >= Self::LIMIT
            || printer_id.len() != 64
            || !printer_id.bytes().all(|c| c.is_ascii_hexdigit())
            || !matches!(
                image.dimensions(),
                (480, 640) | (600, 800) | (800, 800) | (1260, 840)
            )
        {
            return None;
        }
        self.next = self.next.checked_add(1)?;
        let id = self.next;
        self.rows.push_back(PreparedJob {
            id,
            source,
            printer_id,
            model,
            image,
            route,
        });
        Some(id)
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn rows(&self) -> Vec<PreparedJob> {
        self.rows.iter().cloned().collect()
    }
    pub fn remove(&mut self, id: u64) -> Option<PreparedJob> {
        self.rows
            .iter()
            .position(|j| j.id == id)
            .and_then(|i| self.rows.remove(i))
    }
}
#[derive(Clone, Serialize, Default)]
pub struct QueueSummary {
    pub prepared: usize,
    pub windows_waiting: u32,
    pub windows_editing: bool,
    pub printing: Option<String>,
    pub web_waiting: u32,
    pub desktop_editing: bool,
}
#[derive(Clone, Serialize, Default)]
pub struct Printer {
    pub cost_per_print: f64,
    pub cost_currency: String,
    pub cost_approximate: bool,
    pub cost_model: String,
    pub queue: QueueSummary,
    pub id: Option<String>,
    pub devices: Vec<Device>,
    pub share_update: Option<ShareStatus>,
    pub firmware_pending: bool,
    pub online: bool,
    pub ready: bool,
    pub busy: bool,
    pub uncertain: bool,
    pub firmware: Option<String>,
    pub total: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub model: Option<String>,
    pub connection: Option<String>,
    pub film: Option<u8>,
    pub battery: Option<u8>,
    pub battery_level: Option<u8>,
    pub charging: Option<bool>,
    pub cover_open_hint: Option<bool>,
    pub connection_issue: Option<&'static str>,
    pub keep_awake: bool,
    pub wake_ack: bool,
    pub printable: bool,
    pub auto_search: bool,
}
#[derive(Clone, Serialize, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub model: Option<String>,
    pub transport: &'static str,
    pub connection: String,
    pub active: bool,
    pub verified: bool,
    pub film: Option<u8>,
    pub battery_level: Option<u8>,
    pub charging: Option<bool>,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Draft,
    Deferred,
    Queued,
    Printing,
    Printed,
    Failed,
    Uncertain,
}
impl Phase {
    fn active(self) -> bool {
        matches!(self, Self::Queued | Self::Printing)
    }
}
#[derive(Serialize)]
struct Job {
    id: u64,
    generation: u64,
    printer_id: Option<String>,
    model: Option<String>,
    phase: Phase,
    progress: f32,
    message: String,
    print_stats: photo::PrintStats,
    finish_analysis: Option<crate::fdia_auto::Analysis>,
    #[serde(skip)]
    image: Option<Arc<RgbImage>>,
}
#[derive(Clone, Debug)]
pub enum StudioAction {
    Select(String),
    ScanUsb,
    ScanBle,
    Connect(crate::protocol::Transport),
    Disconnect,
    Refresh,
    Keep(bool),
    SharePrepare,
    ShareReview,
}
struct State {
    action: Option<StudioAction>,
    generation: u64,
    sessions: VecDeque<(String, Instant)>,
    launch: Option<(String, Instant)>,
    accepting: bool,
    next: u64,
    printer: Printer,
    jobs: VecDeque<Job>,
}
impl State {
    fn new() -> Self {
        Self {
            action: None,
            generation: 0,
            sessions: VecDeque::new(),
            launch: None,
            accepting: true,
            next: 1,
            printer: Printer::default(),
            jobs: VecDeque::new(),
        }
    }
    fn active(&self) -> bool {
        self.jobs.iter().any(|j| j.phase.active())
    }
    fn insert(
        &mut self,
        img: RgbImage,
        finish_analysis: Option<crate::fdia_auto::Analysis>,
    ) -> Option<u64> {
        if !self.accepting {
            return None;
        }
        if self.jobs.len() >= MAX_JOBS {
            let pos = self
                .jobs
                .iter()
                .position(|j| j.phase == Phase::Draft)
                .or_else(|| self.jobs.iter().position(|j| !j.phase.active()))?;
            self.jobs.remove(pos);
        }
        let id = self.next;
        self.next = self.next.checked_add(1)?;
        self.jobs.push_back(Job {
            id,
            generation: self.generation,
            printer_id: self.printer.id.clone(),
            model: self.printer.model.clone(),
            phase: Phase::Draft,
            progress: 0.,
            message: "Náhled připraven".into(),
            print_stats: photo::PrintStats::from_image(&img),
            finish_analysis,
            image: Some(Arc::new(img)),
        });
        Some(id)
    }
    fn queue(&mut self, id: u64) -> Result<Value, (u16, &'static str)> {
        let j = self
            .jobs
            .iter()
            .find(|j| j.id == id)
            .ok_or((404, "Neznámá úloha"))?;
        // Repeating the same request returns the current job, never another print.
        if j.phase != Phase::Draft {
            return Ok(json!(j));
        }
        if j.model != self.printer.model
            || j.generation != self.generation
            || j.printer_id != self.printer.id
        {
            return Err((
                409,
                "Spojení nebo model tiskárny se změnil; připravte nový náhled",
            ));
        }
        if !self.accepting
            || self.action.is_some()
            || self.active()
            || !self.printer.ready
            || self.printer.busy
            || self.printer.uncertain
            || self.printer.firmware_pending
        {
            return Err((409, "Tiskárna není připravena nebo je obsazená"));
        }
        let j = self.jobs.iter_mut().find(|j| j.id == id).unwrap();
        j.phase = Phase::Queued;
        j.message = "Čeká na tiskový worker".into();
        Ok(json!(j))
    }
}
pub struct WebServer {
    state: Arc<Mutex<State>>,
    pub token: String,
    pub port: u16,
    pub lan: bool,
}
impl WebServer {
    pub fn start(
        port: u16,
        lan: bool,
        ctx: egui::Context,
        history: crate::history::Shared,
        prepared: SharedQueue,
    ) -> anyhow::Result<Self> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("Generování API tokenu: {e}"))?;
        let token = bytes
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join("");
        let host = if lan { "0.0.0.0" } else { "127.0.0.1" };
        let server =
            Http::http((host, port)).map_err(|e| anyhow::anyhow!("HTTP {host}:{port}: {e}"))?;
        let state = Arc::new(Mutex::new(State::new()));
        let shared = state.clone();
        let key = token.clone();
        std::thread::Builder::new()
            .name("instax-http".into())
            .spawn(move || {
                loop {
                    if !shared.lock().unwrap().accepting {
                        break;
                    }
                    match server.recv_timeout(Duration::from_millis(250)) {
                        Ok(Some(req)) => handle(req, &shared, &key, &ctx, &history, &prepared),
                        Ok(None) => {}
                        Err(_) => break,
                    }
                }
                shared.lock().unwrap().accepting = false;
                ctx.request_repaint();
            })?;
        Ok(Self {
            state,
            token,
            port,
            lan,
        })
    }
    pub fn launch_url(&self) -> anyhow::Result<String> {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("Launch token: {e}"))?;
        let code = b
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join("");
        self.state.lock().unwrap().launch =
            Some((code.clone(), Instant::now() + Duration::from_secs(60)));
        Ok(format!("{}#launch={code}", self.url()))
    }
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }
    pub fn alive(&self) -> bool {
        self.state.lock().unwrap().accepting
    }
    pub fn active(&self) -> bool {
        self.state.lock().unwrap().active()
    }
    pub fn stop(&self) -> bool {
        let mut s = self.state.lock().unwrap();
        if s.active() {
            false
        } else {
            s.accepting = false;
            true
        }
    }
    pub fn update(&self, p: Printer) {
        let mut s = self.state.lock().unwrap();
        if s.printer.id != p.id
            || s.printer.model != p.model
            || s.printer.connection != p.connection
            || s.printer.online != p.online
        {
            s.generation = s.generation.wrapping_add(1);
        }
        s.printer = p;
    }
    pub fn reserve_switch(&self) -> bool {
        let mut s = self.state.lock().unwrap();
        if !s.accepting || s.active() || s.action.is_some() {
            return false;
        }
        s.generation = s.generation.wrapping_add(1);
        s.printer.ready = false;
        s.printer.busy = true;
        true
    }
    pub fn reserve_share(&self) -> bool {
        let mut s = self.state.lock().unwrap();
        if !s.accepting || s.active() || s.action.is_some() {
            return false;
        }
        s.printer.ready = false;
        s.printer.busy = true;
        true
    }
    pub fn take_action(&self) -> Option<StudioAction> {
        let mut s = self.state.lock().unwrap();
        let action = s.action.take();
        if matches!(
            &action,
            Some(
                StudioAction::SharePrepare
                    | StudioAction::ShareReview
                    | StudioAction::Select(_)
                    | StudioAction::ScanUsb
                    | StudioAction::ScanBle
            )
        ) {
            s.printer.ready = false;
            s.printer.busy = true;
        }
        action
    }
    pub fn queued_count(&self) -> u32 {
        self.state
            .lock()
            .unwrap()
            .jobs
            .iter()
            .filter(|j| j.phase == Phase::Queued)
            .count() as u32
    }
    pub fn take(&self) -> Option<(u64, Arc<RgbImage>, Option<String>)> {
        let mut s = self.state.lock().unwrap();
        let generation = s.generation;
        let printer_id = s.printer.id.clone();
        let j = s.jobs.iter_mut().find(|j| j.phase == Phase::Queued)?;
        if j.generation != generation || j.printer_id != printer_id {
            j.phase = Phase::Failed;
            j.message = "Spojení se změnilo; připravte nový náhled".into();
            return None;
        }
        let img = j.image.clone()?;
        j.phase = Phase::Printing;
        j.message = "Příprava tisku".into();
        Some((j.id, img, j.printer_id.clone()))
    }
    pub fn report(&self, id: u64, phase: Phase, progress: f32, message: String) {
        let mut s = self.state.lock().unwrap();
        if let Some(j) = s.jobs.iter_mut().find(|j| j.id == id) {
            j.phase = phase;
            j.progress = progress;
            j.message = message;
        }
        if phase == Phase::Uncertain {
            s.printer.uncertain = true;
            s.printer.ready = false;
        }
        if phase == Phase::Failed {
            s.printer.ready = false;
        }
    }
}
impl Drop for WebServer {
    fn drop(&mut self) {
        self.state.lock().unwrap().accepting = false;
    }
}
fn send(req: Request, status: u16, mime: &str, data: Vec<u8>) {
    let mut res = Response::from_data(data).with_status_code(StatusCode(status));
    for (name, value) in [
        ("Content-Type", mime),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        ("X-Frame-Options", "DENY"),
        (
            "Content-Security-Policy",
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    ] {
        res.add_header(Header::from_bytes(name.as_bytes(), value.as_bytes()).unwrap());
    }
    let _ = req.respond(res);
}
fn reply(req: Request, status: u16, v: Value) {
    send(
        req,
        status,
        "application/json; charset=utf-8",
        v.to_string().into_bytes(),
    )
}
fn error(req: Request, status: u16, msg: impl Into<String>) {
    let msg: String = msg.into();
    reply(req, status, json!({"error":msg}))
}
fn authorized(req: &Request, key: &str) -> bool {
    req.headers()
        .iter()
        .filter(|h| h.field.equiv("Authorization"))
        .count()
        == 1
        && req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .is_some_and(|h| {
                let val = h.value.as_str().strip_prefix("Bearer ").unwrap_or("");
                val.len() == key.len()
                    && val
                        .bytes()
                        .zip(key.bytes())
                        .fold(0u8, |a, (b, c)| a | (b ^ c))
                        == 0
            })
}
#[derive(Default)]
struct Options {
    printer_id: Option<String>,
    studio_geometry: bool,
    angle: Option<f32>,
    fit: bool,
    gamma: Option<f32>,
    crop: Crop,
    rotation: u32,
    mirror: bool,
    adjust: Adjustments,
    finish: crate::fdia_auto::AutoRecipe,
}
impl Options {
    fn parse(query: &str) -> Result<Self, &'static str> {
        let mut o = Self::default();
        let mut seen = std::collections::BTreeSet::new();
        for pair in query.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = pair.split_once('=').ok_or("Neplatný parametr")?;
            if !seen.insert(k) {
                return Err("Duplicitní parametr");
            }
            let number = |min: f32, max: f32| -> Result<f32, &'static str> {
                let n = v.parse::<f32>().map_err(|_| "Neplatné číslo")?;
                if n.is_finite() && (min..=max).contains(&n) {
                    Ok(n)
                } else {
                    Err("Parametr mimo rozsah")
                }
            };
            let strength = || -> Result<u8, &'static str> {
                let n = v.parse::<u8>().map_err(|_| "Neplatná intenzita")?;
                if n <= 100 {
                    Ok(n)
                } else {
                    Err("Parametr mimo rozsah")
                }
            };
            match k {
                "printer_id" => {
                    if v.len() != 64
                        || !v
                            .bytes()
                            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
                    {
                        return Err("Invalid printer_id");
                    }
                    o.printer_id = Some(v.to_owned());
                }
                "geometry" => {
                    if v != "studio" {
                        return Err("Neplatná geometrie");
                    }
                    o.studio_geometry = true;
                }
                "fit" => {
                    o.fit = match v {
                        "cover" => false,
                        "fit" => true,
                        _ => return Err("Neplatný režim výřezu"),
                    }
                }
                "gamma" => o.gamma = Some(number(0.4, 2.5)?),
                "finish-exposure" => o.finish.exposure = strength()?,
                "finish-wb" => o.finish.white_balance = strength()?,
                "finish-noise" => o.finish.noise = strength()?,
                "finish-detail" => o.finish.detail = strength()?,
                "finish-softness" => o.finish.softness = strength()?,
                "mirror" => {
                    o.mirror = match v {
                        "0" => false,
                        "1" => true,
                        _ => return Err("Mirror musí být 0 nebo 1"),
                    }
                }
                "zoom" => o.crop.zoom = number(1., 8.)?,
                "x" => o.crop.x = number(0., 1.)?,
                "y" => o.crop.y = number(0., 1.)?,
                "rotate" => o.angle = Some(number(-180., 270.)?),
                "brightness" => o.adjust.brightness = number(-100., 100.)?,
                "contrast" => o.adjust.contrast = number(-100., 100.)?,
                "saturation" => o.adjust.saturation = number(-100., 100.)?,
                "warmth" => o.adjust.warmth = number(-100., 100.)?,
                "tint" => o.adjust.tint = number(-100., 100.)?,
                "sharpness" => o.adjust.sharpness = number(0., 100.)?,
                "shadows" => o.adjust.shadows = number(-100., 100.)?,
                "highlights" => o.adjust.highlights = number(-100., 100.)?,
                "midtones" => o.adjust.midtones = number(-100., 100.)?,
                _ => return Err("Neznámý parametr"),
            }
        }
        if let Some(angle) = o.angle {
            if o.studio_geometry {
                if angle > 180. {
                    return Err("Rotace mimo rozsah");
                }
            } else {
                if ![0., 90., 180., 270.].contains(&angle) {
                    return Err("Rotace musí být 0, 90, 180 nebo 270");
                }
                o.rotation = angle as u32;
            }
        }
        Ok(o)
    }
    fn render(
        self,
        data: &[u8],
        profile: crate::protocol::ModelProfile,
    ) -> anyhow::Result<photo::PreparedPhoto> {
        let img = photo::load_bytes(data, "")?;
        if self.studio_geometry {
            self.finish.validate()?;
            let (w, h) = profile.dimensions();
            let mut base = self.adjust.apply(studio_crop(
                &img,
                self.crop,
                w,
                h,
                self.angle.unwrap_or(0.),
                self.mirror,
                self.fit,
            ));
            let gamma = self.gamma.unwrap_or(1.);
            if gamma != 1. {
                let lut: [u8; 256] = std::array::from_fn(|i| {
                    ((i as f32 / 255.).powf(1. / gamma) * 255.).round() as u8
                });
                for p in base.pixels_mut() {
                    p.0 = p.0.map(|v| lut[v as usize]);
                }
            }
            if self.finish == crate::fdia_auto::AutoRecipe::default() {
                return Ok(photo::PreparedPhoto {
                    image: base,
                    analysis: None,
                });
            }
            let (image, analysis) = crate::fdia_auto::apply(&base, self.finish)?;
            return Ok(photo::PreparedPhoto {
                image,
                analysis: Some(analysis),
            });
        }
        let img = match self.rotation {
            90 => image::imageops::rotate90(&img),
            180 => image::imageops::rotate180(&img),
            270 => image::imageops::rotate270(&img),
            _ => img,
        };
        let img = if self.mirror {
            image::imageops::flip_horizontal(&img)
        } else {
            img
        };
        if !self.fit && self.gamma.unwrap_or(1.) == 1. {
            return photo::prepare_photo(&img, self.crop, self.adjust, profile, self.finish);
        }
        self.finish.validate()?;
        let (w, h) = profile.dimensions();
        let mut base = if self.fit {
            fit_photo(&img, self.crop, w, h)
        } else {
            self.crop.render_for(&img, w, h)
        };
        base = self.adjust.apply(base);
        let gamma = self.gamma.unwrap_or(1.);
        if gamma != 1. {
            let lut: [u8; 256] =
                std::array::from_fn(|i| ((i as f32 / 255.).powf(1. / gamma) * 255.).round() as u8);
            for pixel in base.pixels_mut() {
                pixel.0 = pixel.0.map(|v| lut[v as usize]);
            }
        }
        if self.finish == crate::fdia_auto::AutoRecipe::default() {
            return Ok(photo::PreparedPhoto {
                image: base,
                analysis: None,
            });
        }
        let (image, analysis) = crate::fdia_auto::apply(&base, self.finish)?;
        Ok(photo::PreparedPhoto {
            image,
            analysis: Some(analysis),
        })
    }
}
/// Inverse-map the Studio crop geometry directly into the bounded output raster.
/// No intermediate rotated full-size allocation. Screen-space reflection matches Canvas.
fn studio_crop(
    img: &RgbImage,
    crop: Crop,
    w: u32,
    h: u32,
    angle: f32,
    mirror: bool,
    fit: bool,
) -> RgbImage {
    photo::studio_crop(img, crop, w, h, angle, mirror, fit)
}

/// Contain with zoom/pan, using only the visible source crop and a bounded output canvas.
fn fit_photo(img: &RgbImage, crop: Crop, w: u32, h: u32) -> RgbImage {
    let (sw, sh) = (img.width() as f64, img.height() as f64);
    let scale = (w as f64 / sw).min(h as f64 / sh) * crop.zoom as f64;
    let (dw, dh) = (sw * scale, sh * scale);
    let x = (w as f64 - dw) * if dw > w as f64 { crop.x as f64 } else { 0.5 };
    let y = (h as f64 - dh) * if dh > h as f64 { crop.y as f64 } else { 0.5 };
    let dx = x.round().clamp(0., w as f64 - 1.) as u32;
    let dy = y.round().clamp(0., h as f64 - 1.) as u32;
    let ex = (x + dw).round().clamp((dx + 1) as f64, w as f64) as u32;
    let ey = (y + dh).round().clamp((dy + 1) as f64, h as f64) as u32;
    let sx = ((-x / scale).max(0.).round() as u32).min(img.width() - 1);
    let sy = ((-y / scale).max(0.).round() as u32).min(img.height() - 1);
    let cw = (((ex - dx) as f64 / scale).round() as u32).clamp(1, img.width() - sx);
    let ch = (((ey - dy) as f64 / scale).round() as u32).clamp(1, img.height() - sy);
    let cut = image::imageops::crop_imm(img, sx, sy, cw, ch).to_image();
    let scaled = image::imageops::resize(
        &cut,
        ex - dx,
        ey - dy,
        image::imageops::FilterType::Lanczos3,
    );
    let mut out = RgbImage::from_pixel(w, h, image::Rgb([255; 3]));
    image::imageops::replace(&mut out, &scaled, i64::from(dx), i64::from(dy));
    out
}
fn handle(
    mut req: Request,
    state: &Arc<Mutex<State>>,
    key: &str,
    ctx: &egui::Context,
    history: &crate::history::Shared,
    prepared: &SharedQueue,
) {
    let url = req.url().to_owned();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let method = req.method().clone();
    if method == Method::Get && path == "/style.css" {
        let mut css = include_str!("../assets/web/style.css").to_owned();
        if let Some([r, g, b]) = crate::glass::system_accent() {
            let ink = crate::style::contrast(egui::Color32::from_rgb(r, g, b));
            css.push_str(&format!(
                ":root{{--accent:#{r:02x}{g:02x}{b:02x};--accent-ink:#{:02x}{:02x}{:02x}}}",
                ink.r(),
                ink.g(),
                ink.b()
            ));
        }
        send(req, 200, "text/css; charset=utf-8", css.into_bytes());
        return;
    }
    if method == Method::Get && path == "/locale.js" {
        let js = format!(
            "window.InstaxDesktopLanguage = {:?};",
            crate::i18n::language().code()
        );
        send(req, 200, "text/javascript; charset=utf-8", js.into_bytes());
        return;
    }
    if method == Method::Get {
        let asset = match path {
            "/" => Some((
                "text/html; charset=utf-8",
                include_bytes!("../assets/web/studio-original.html").as_slice(),
            )),
            "/docs-ui" => Some((
                "text/html; charset=utf-8",
                include_bytes!("../assets/web/studio-original.html").as_slice(),
            )),
            "/advanced" => Some((
                "text/html; charset=utf-8",
                include_bytes!("../assets/web/index.html").as_slice(),
            )),
            "/original.css" => Some((
                "text/css; charset=utf-8",
                include_bytes!("../assets/web/studio-original.css").as_slice(),
            )),
            "/original.js" => Some((
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/web/studio-original.js").as_slice(),
            )),
            "/app.js" => Some((
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/web/app.js").as_slice(),
            )),
            "/i18n.js" => Some((
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/web/i18n.js").as_slice(),
            )),
            "/i18n-catalog.js" => Some((
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/web/i18n-catalog.js").as_slice(),
            )),
            "/studio.js" => Some((
                "text/javascript; charset=utf-8",
                include_bytes!("../assets/web/studio.js").as_slice(),
            )),
            "/docs" => Some((
                "text/plain; charset=utf-8",
                include_bytes!("../REST-API.md").as_slice(),
            )),
            _ => None,
        };
        if let Some((mime, data)) = asset {
            send(req, 200, mime, data.to_vec());
            return;
        }
    }
    if !path.starts_with("/api/v1/") {
        error(req, 404, "Nenalezeno");
        return;
    }
    if method == Method::Post && path == "/api/v1/session" {
        let local = req.remote_addr().is_some_and(|a| a.ip().is_loopback());
        let mut s = state.lock().unwrap();
        let valid = local
            && s.launch
                .as_ref()
                .is_some_and(|(code, expires)| Instant::now() < *expires && authorized(&req, code));
        if !valid {
            drop(s);
            error(
                req,
                401,
                "Odkaz již není platný; otevřete web z desktopové aplikace.",
            );
            return;
        }
        let mut bytes = [0u8; 32];
        if getrandom::fill(&mut bytes).is_err() {
            drop(s);
            error(req, 500, "Nelze vytvořit relaci");
            return;
        }
        let session = bytes
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join("");
        s.launch = None;
        s.sessions.retain(|(_, expires)| *expires > Instant::now());
        if s.sessions.len() >= 16 {
            s.sessions.pop_front();
        }
        s.sessions.push_back((
            session.clone(),
            Instant::now() + Duration::from_secs(8 * 3600),
        ));
        drop(s);
        reply(req, 200, json!({"token":session}));
        return;
    }
    let local = req.remote_addr().is_some_and(|a| a.ip().is_loopback());
    let scoped = local
        && state
            .lock()
            .unwrap()
            .sessions
            .iter()
            .any(|(token, expires)| *expires > Instant::now() && authorized(&req, token));
    if !authorized(&req, key) && !scoped {
        error(req, 401, "Zadejte API token z Instax Desktop");
        return;
    }
    if !state.lock().unwrap().accepting {
        error(req, 503, "Server se vypíná");
        return;
    }
    // Persistent journal contains personal previews: never expose it to LAN clients.
    if path == "/api/v1/history" || path.starts_with("/api/v1/history/") {
        if !local {
            error(
                req,
                403,
                "Trvalá historie je dostupná pouze na tomto počítači",
            );
            return;
        }
        if method == Method::Get && path == "/api/v1/history" {
            let h = history.lock().unwrap();
            let entries = h.entries().iter().map(|e| e.metadata()).collect::<Vec<_>>();
            let response =
                json!({"entries":entries,"warning":h.warning,"thumbnails":h.thumbnails()});
            drop(h);
            reply(req, 200, response);
            return;
        }
        if method == Method::Get {
            if let Some(id) = path
                .strip_prefix("/api/v1/history/")
                .and_then(|s| s.strip_suffix("/proof"))
            {
                let data = history.lock().unwrap().proof_bytes(id);
                match data {
                    Ok(bytes) => send(req, 200, "image/png", bytes),
                    Err(_) => error(req, 404, "Print raster unavailable"),
                }
                return;
            }
        }
        if method == Method::Get {
            if let Some(id) = path
                .strip_prefix("/api/v1/history/")
                .and_then(|p| p.strip_suffix("/thumbnail"))
            {
                let data = history
                    .lock()
                    .unwrap()
                    .entries()
                    .iter()
                    .find(|e| e.id == id && !e.thumbnail.is_empty())
                    .map(|e| e.thumbnail.clone());
                if let Some(data) = data {
                    send(req, 200, "image/jpeg", data);
                    return;
                }
            }
        }
        error(req, 404, "Záznam nebo náhled nenalezen");
        return;
    }
    if method == Method::Get && path == "/api/v1/firmware" {
        let sources = crate::firmware::SOURCES
            .iter()
            .map(|s| json!({"model":s.model,"url":s.url,"method":s.method}))
            .collect::<Vec<_>>();
        let p = state.lock().unwrap().printer.clone();
        reply(
            req,
            200,
            json!({"model":p.model,"installed":p.firmware,"sources":sources,"bundled":crate::firmware_bundle::metadata(),"flash_supported":false}),
        );
        return;
    }
    if path == "/api/v1/firmware/update" {
        if !local {
            error(req, 403, "Firmware operations are local only");
            return;
        }
        if method == Method::Get {
            let s = state.lock().unwrap();
            let p = &s.printer;
            let model = p.model.as_deref().unwrap_or("");
            let connection = p.connection.as_deref().unwrap_or("");
            let installed = p.firmware.as_deref().unwrap_or("");
            let r = json!({"update":p.share_update,"online":p.online,"connection":p.connection,"model":p.model,"installed":p.firmware,"target":crate::share_live::target_version(model).map(crate::share_live::version),"version_state":crate::share_live::version_state(model,installed),"read_supported":crate::share_live::read_supported(model,connection),"write_supported":crate::share_live::write_supported(model,connection),"package_available":crate::firmware_bundle::available(),"battery_level":p.battery_level,"charging":p.charging,"busy":p.busy,"uncertain":p.uncertain,"write_requires_desktop_confirmation":true});
            drop(s);
            reply(req, 200, r);
            return;
        }
        if method == Method::Post {
            let action = match query {
                "action=prepare" => StudioAction::SharePrepare,
                "action=verify" => StudioAction::ShareReview,
                _ => {
                    error(
                        req,
                        400,
                        "Unsupported action; writes require native confirmation",
                    );
                    return;
                }
            };
            let mut s = state.lock().unwrap();
            let pending = s.printer.share_update.as_ref().is_some_and(|x| x.pending);
            let model = s.printer.model.as_deref().unwrap_or("");
            let connection = s.printer.connection.as_deref().unwrap_or("");
            let allowed = s.printer.online
                && !s.printer.uncertain
                && ((pending
                    && matches!(action, StudioAction::ShareReview)
                    && crate::share_live::write_supported(model, connection))
                    || (!pending
                        && matches!(action, StudioAction::SharePrepare)
                        && crate::share_live::read_supported(model, connection)));
            if !allowed || s.printer.busy || s.active() || s.action.is_some() {
                drop(s);
                error(
                    req,
                    409,
                    "Connect an idle supported SHARE printer; verification needs the original update connection",
                );
                return;
            }
            s.action = Some(action);
            drop(s);
            ctx.request_repaint();
            reply(
                req,
                202,
                json!({"accepted":true,"write_requires_desktop_confirmation":true}),
            );
            return;
        }
        error(req, 405, "Method not allowed");
        return;
    }
    if method == Method::Get && path == "/api/v1/firmware/bundle" {
        match crate::firmware_bundle::verified_zip() {
            Ok(bytes) => send(req, 200, "application/zip", bytes),
            Err(e) => error(req, 422, format!("{e:#}")),
        }
        return;
    }
    if method == Method::Get && path == "/api/v1/firmware/share" {
        let model = match query {
            "model=SP-2" => "SP-2",
            "model=SP-3" => "SP-3",
            _ => {
                error(req, 400, "Unsupported SHARE model");
                return;
            }
        };
        let busy = {
            let s = state.lock().unwrap();
            s.active() || s.printer.busy
        };
        if busy {
            error(req, 409, "Tiskárna je obsazená");
            return;
        }
        match crate::firmware_bundle::inspect_share(model) {
            Ok(reports) => reply(
                req,
                200,
                json!({"model":model,"reports":reports.iter().map(|r|r.text()).collect::<Vec<_>>(),"reference_match":true,"simulation":reports.first().and_then(|r|r.simulation.as_ref()),"flash_supported":false}),
            ),
            Err(e) => error(req, 422, format!("{e:#}")),
        };
        return;
    }
    if method == Method::Post && path == "/api/v1/firmware/inspect" {
        if !local {
            error(
                req,
                403,
                "Kontrola firmware je dostupná pouze na tomto počítači",
            );
            return;
        }
        let busy = {
            let s = state.lock().unwrap();
            s.active() || s.printer.busy
        };
        if busy {
            error(req, 409, "Tiskárna je obsazená");
            return;
        }
        let ext = match query {
            "format=hex" => "hex",
            "format=zip" => "zip",
            "format=apk" => "apk",
            _ => {
                error(req, 400, "Neplatný formát");
                return;
            }
        };
        let Some(n) = req.body_length() else {
            error(req, 411, "Je vyžadována délka Content-Length");
            return;
        };
        const LIMIT: usize = 16 * 1024 * 1024;
        let limit = if ext == "apk" {
            64 * 1024 * 1024
        } else {
            LIMIT
        };
        if n == 0 || n > limit {
            error(
                req,
                413,
                format!("Maximální velikost je {} MiB", limit / (1024 * 1024)),
            );
            return;
        }
        let mut data = Vec::new();
        if req
            .as_reader()
            .take(limit as u64 + 1)
            .read_to_end(&mut data)
            .is_err()
            || data.len() != n
        {
            error(req, 400, "Neúplný upload");
            return;
        }
        match crate::firmware::inspect_bytes(&data, ext) {
            Ok(reports) => reply(
                req,
                200,
                json!({"reports":reports.iter().map(|r|r.text()).collect::<Vec<_>>(),"flash_supported":false}),
            ),
            Err(e) => error(req, 422, format!("{e:#}")),
        };
        return;
    }
    if method == Method::Post && path == "/api/v1/logout" {
        state
            .lock()
            .unwrap()
            .sessions
            .retain(|(token, _)| !authorized(&req, token));
        reply(req, 200, json!({"ok":true}));
        return;
    }
    if method == Method::Get && path == "/api/v1/printers" {
        let s = state.lock().unwrap();
        let data = json!({"printers":s.printer.devices,"active_id":s.printer.id,"generation":s.generation,
            "can_select":local&&!s.active()&&!s.printer.busy&&!s.printer.uncertain&&!s.printer.firmware_pending&&s.action.is_none()});
        drop(s);
        reply(req, 200, data);
        return;
    }
    if method == Method::Post && path.starts_with("/api/v1/printers/") {
        if !local {
            error(req, 403, "Printer selection is local to the desktop");
            return;
        }
        let tail = path.trim_start_matches("/api/v1/printers/");
        let mut s = state.lock().unwrap();
        if s.active()
            || s.printer.busy
            || s.printer.uncertain
            || s.printer.firmware_pending
            || s.action.is_some()
        {
            drop(s);
            error(req, 409, "Printer is busy or requires review");
            return;
        }
        let action = if tail == "scan" {
            match query {
                "transport=usb" => StudioAction::ScanUsb,
                "transport=ble" => StudioAction::ScanBle,
                _ => {
                    drop(s);
                    error(req, 400, "Choose transport=usb or ble");
                    return;
                }
            }
        } else if let Some(id) = tail.strip_suffix("/select") {
            if !s.printer.devices.iter().any(|d| d.id == id) {
                drop(s);
                error(req, 404, "Unknown printer; refresh discovery");
                return;
            }
            if s.printer.id.as_deref() == Some(id) && s.printer.online {
                drop(s);
                reply(req, 200, json!({"accepted":true,"active":true}));
                return;
            }
            s.generation = s.generation.wrapping_add(1);
            StudioAction::Select(id.to_owned())
        } else {
            drop(s);
            error(req, 404, "Unknown printer action");
            return;
        };
        s.printer.ready = false;
        s.printer.busy = true;
        s.action = Some(action);
        drop(s);
        ctx.request_repaint();
        reply(req, 202, json!({"accepted":true}));
        return;
    }
    if method == Method::Post && path == "/api/v1/studio/action" {
        if !local {
            error(
                req,
                403,
                "Připojení tiskárny spravuje desktop na tomto počítači",
            );
            return;
        }
        let action = match query {
            "connect=auto" => StudioAction::Connect(crate::protocol::Transport::Auto),
            "connect=usb" => StudioAction::Connect(crate::protocol::Transport::Usb),
            "connect=wifi" => StudioAction::Connect(crate::protocol::Transport::Wifi),
            "connect=ble" => StudioAction::Connect(crate::protocol::Transport::Ble),
            "disconnect=1" => StudioAction::Disconnect,
            "refresh=1" => StudioAction::Refresh,
            "keep=1" => StudioAction::Keep(true),
            "keep=0" => StudioAction::Keep(false),
            _ => {
                error(req, 400, "Neplatná akce");
                return;
            }
        };
        let mut s = state.lock().unwrap();
        if s.active()
            || s.printer.busy
            || s.printer.uncertain
            || s.printer.firmware_pending
            || s.action.is_some()
        {
            drop(s);
            error(req, 409, "Tiskárna je obsazená nebo vyžaduje kontrolu");
            return;
        }
        s.action = Some(action);
        drop(s);
        ctx.request_repaint();
        reply(req, 202, json!({"accepted":true}));
        return;
    }
    if method == Method::Get && path == "/api/v1/status" {
        let s = state.lock().unwrap();
        let mut printer = s.printer.clone();
        if !local {
            printer.share_update = None;
        }
        let value = json!({"version":env!("CARGO_PKG_VERSION"),"language":crate::i18n::language().code(),"accent":crate::glass::system_accent(),"local":local,"printer":printer,"generation":s.generation,"instance":format!("{:x}",<sha2::Sha256 as sha2::Digest>::digest(key.as_bytes())),"web_busy":s.active(),"max_upload_bytes":MAX_BYTES});
        drop(s);
        reply(req, 200, value);
        return;
    }
    // Stateless, authenticated experiment. Input is a 4-byte BE ZIP length,
    // verified archive, and a bounded PNG. No job insertion or disk writes.
    if method == Method::Post && path == "/api/v1/research/fdia-preview" {
        const ZIP_LIMIT: usize = 24 * 1024 * 1024;
        const PNG_LIMIT: usize = 16 * 1024 * 1024;
        const LIMIT: usize = 4 + ZIP_LIMIT + PNG_LIMIT;
        let recipe = match crate::fdia_render::Recipe::parse(query) {
            Ok(r) => r,
            Err(e) => {
                error(req, 400, e.to_string());
                return;
            }
        };
        let Some(n) = req.body_length() else {
            error(req, 411, "Je vyžadována délka Content-Length");
            return;
        };
        if !(5..=LIMIT).contains(&n) {
            error(req, 413, "Neplatná velikost výzkumného požadavku");
            return;
        }
        let blocked = {
            let s = state.lock().unwrap();
            s.active() || s.printer.busy
        };
        if blocked {
            error(req, 409, "Výzkum profilů není dostupný během tisku");
            return;
        }
        let mut data = Vec::new();
        if req
            .as_reader()
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut data)
            .is_err()
            || data.len() != n
        {
            error(req, 400, "Neúplný upload");
            return;
        }
        let result = (|| -> anyhow::Result<Vec<u8>> {
            let z = u32::from_be_bytes(data[..4].try_into()?) as usize;
            anyhow::ensure!(
                (1..=ZIP_LIMIT).contains(&z)
                    && 4 + z < data.len()
                    && data.len() - 4 - z <= PNG_LIMIT,
                "Invalid archive/image envelope"
            );
            let archive = crate::engine_profiles::Catalog::from_bytes(&data[4..4 + z])?;
            let mut reader = image::ImageReader::with_format(
                Cursor::new(&data[4 + z..]),
                image::ImageFormat::Png,
            );
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(crate::fdia_render::MAX_EDGE);
            limits.max_image_height = Some(crate::fdia_render::MAX_EDGE);
            limits.max_alloc = Some(48 * 1024 * 1024);
            reader.limits(limits);
            let rgba = reader.decode()?.to_rgba8();
            let img = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
                let p = rgba.get_pixel(x, y);
                let a = u32::from(p[3]);
                image::Rgb(std::array::from_fn(|i| {
                    ((u32::from(p[i]) * a + 255 * (255 - a) + 127) / 255) as u8
                }))
            });
            let out = crate::fdia_render::render(&archive, &img, recipe)?;
            let mut bytes = Cursor::new(Vec::new());
            out.image.write_to(&mut bytes, image::ImageFormat::Png)?;
            Ok(bytes.into_inner())
        })();
        match result {
            Ok(png) => send(req, 200, "image/png", png),
            Err(e) => error(req, 422, format!("FDIA: {e:#}")),
        };
        return;
    }
    // Separate read-only research route, never inserts a print job or writes to disk.
    if method == Method::Post && path == "/api/v1/research/fdia" {
        const LIMIT: usize = 24 * 1024 * 1024;
        let Some(n) = req.body_length() else {
            error(req, 411, "Je vyžadována délka Content-Length");
            return;
        };
        if n > LIMIT {
            error(req, 413, "Maximální velikost FDIA archivu je 24 MiB");
            return;
        }
        if n == 0 {
            error(req, 400, "Prázdný archiv");
            return;
        }
        // Avoid delaying live status queries while a print is in progress.
        let blocked = {
            let s = state.lock().unwrap();
            s.active() || s.printer.busy
        };
        if blocked {
            error(req, 409, "Výzkum profilů není dostupný během tisku");
            return;
        }
        let mut data = Vec::new();
        if req
            .as_reader()
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut data)
            .is_err()
            || data.len() != n
        {
            error(req, 400, "Neúplný upload");
            return;
        }
        match crate::engine_profiles::Catalog::from_bytes(&data).map(|c| c.research_report()) {
            Ok(v) => reply(req, 200, v),
            Err(e) => error(req, 422, format!("FDIA: {e:#}")),
        }
        return;
    }
    let proof = match path {
        "/api/v1/proof/sp1" => Some(crate::protocol::ModelProfile::Sp1),
        "/api/v1/proof/mini" => Some(crate::protocol::ModelProfile::Sp2),
        "/api/v1/proof/square" => Some(crate::protocol::ModelProfile::Sp3),
        "/api/v1/proof/wide" => Some(crate::protocol::ModelProfile::LinkWide),
        _ => None,
    };
    if method == Method::Post
        && (path == "/api/v1/jobs" || path == "/api/v1/source-preview" || proof.is_some())
    {
        let opts = match Options::parse(query) {
            Ok(o) => o,
            Err(e) => {
                error(req, 400, e);
                return;
            }
        };
        let Some(n) = req.body_length() else {
            error(req, 411, "Je vyžadována délka Content-Length");
            return;
        };
        if n > MAX_BYTES {
            error(req, 413, "Maximální velikost je 128 MiB");
            return;
        }
        if n == 0 {
            error(req, 400, "Prázdný soubor");
            return;
        }
        let mut data = Vec::new();
        if req
            .as_reader()
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut data)
            .is_err()
            || data.len() != n
        {
            error(req, 400, "Neúplný upload");
            return;
        }
        if path == "/api/v1/source-preview" {
            match photo::load_bytes(&data, "") {
                Ok(img) => {
                    let (w, h) = img.dimensions();
                    let scale = (1600.0 / w.max(h) as f64).min(1.0);
                    let small = if scale < 1.0 {
                        image::imageops::resize(
                            &img,
                            (w as f64 * scale).round().max(1.0) as u32,
                            (h as f64 * scale).round().max(1.0) as u32,
                            image::imageops::FilterType::Triangle,
                        )
                    } else {
                        img
                    };
                    let mut out = Cursor::new(Vec::new());
                    match small.write_to(&mut out, image::ImageFormat::Png) {
                        Ok(()) => send(req, 200, "image/png", out.into_inner()),
                        Err(_) => error(req, 500, "Export náhledu selhal"),
                    }
                }
                Err(e) => error(req, 422, format!("Dekódování fotografie: {e:#}")),
            }
            return;
        }
        if let Some(profile) = proof {
            // No job creation, no hardware access; authentication and size checks above.
            match opts.render(&data, profile) {
                Ok(prepared) => {
                    let mut out = Cursor::new(Vec::new());
                    match prepared.image.write_to(&mut out, image::ImageFormat::Png) {
                        Ok(()) => send(req, 200, "image/png", out.into_inner()),
                        Err(_) => error(req, 500, "Export PNG selhal"),
                    }
                }
                Err(e) => error(req, 422, format!("{e:#}")),
            }
            return;
        }
        let (model, generation, printer_id) = {
            let s = state.lock().unwrap();
            if opts.printer_id.as_ref().is_some_and(|id| {
                s.printer.id.as_ref() != Some(id)
                    || !s.printer.online
                    || s.printer.busy
                    || s.action.is_some()
            }) {
                drop(s);
                error(
                    req,
                    409,
                    "Select the target printer before preparing the job",
                );
                return;
            }
            (s.printer.model.clone(), s.generation, s.printer.id.clone())
        };
        let profile = model
            .as_deref()
            .and_then(crate::protocol::ModelProfile::from_name)
            .unwrap_or(crate::protocol::ModelProfile::Sp3);
        if !profile.printable() {
            error(req, 409, "Model podporuje pouze diagnostiku");
            return;
        }
        let prepared = match opts.render(&data, profile) {
            Ok(i) => i,
            Err(e) => {
                error(req, 422, format!("Dekódování fotografie: {e:#}"));
                return;
            }
        };
        drop(data);
        let mut s = state.lock().unwrap();
        if s.printer.model != model
            || s.generation != generation
            || s.printer.id != printer_id
            || s.action.is_some()
        {
            drop(s);
            error(req, 409, "Model se během přípravy změnil");
            return;
        }
        let result = s
            .insert(prepared.image, prepared.analysis)
            .and_then(|id| s.jobs.iter().find(|j| j.id == id).map(|j| json!(j)));
        drop(s);
        match result {
            Some(j) => reply(req, 201, j),
            None => error(req, 503, "Server není dostupný"),
        };
        return;
    }
    if method == Method::Get && path == "/api/v1/jobs" {
        let s = state.lock().unwrap();
        let jobs: Vec<_> = s
            .jobs
            .iter()
            .rev()
            .filter(|j| j.phase != Phase::Draft)
            .map(|j| json!(j))
            .collect();
        drop(s);
        reply(req, 200, json!({"jobs":jobs}));
        return;
    }
    if let Some(tail) = path.strip_prefix("/api/v1/jobs/") {
        let (id, action) = tail.split_once('/').unwrap_or((tail, ""));
        let Ok(id) = id.parse::<u64>() else {
            error(req, 404, "Neznámá úloha");
            return;
        };
        if method == Method::Post && action == "defer" {
            let mut s = state.lock().unwrap();
            let generation = s.generation;
            let printer_id = s.printer.id.clone();
            let model = s.printer.model.clone();
            let Some(j) = s.jobs.iter_mut().find(|j| j.id == id) else {
                drop(s);
                error(req, 404, "Unknown job");
                return;
            };
            if j.phase == Phase::Deferred {
                let v = json!(j);
                drop(s);
                reply(req, 200, v);
                return;
            }
            if j.phase != Phase::Draft
                || j.generation != generation
                || j.printer_id != printer_id
                || j.model != model
            {
                drop(s);
                error(req, 409, "Prepare a new preview");
                return;
            }
            let queued = match (printer_id, model, j.image.clone()) {
                (Some(p), Some(m), Some(img)) => {
                    prepared.lock().unwrap().push("web", p, m, img, None)
                }
                _ => None,
            };
            if queued.is_none() {
                drop(s);
                error(req, 409, "Queue full or printer not identified");
                return;
            }
            j.phase = Phase::Deferred;
            j.message = "Waiting for local review".into();
            j.image = None;
            let v = json!(j);
            drop(s);
            ctx.request_repaint();
            reply(req, 202, v);
            return;
        }
        if method == Method::Post && action == "print" {
            let result = state.lock().unwrap().queue(id);
            match result {
                Ok(j) => {
                    ctx.request_repaint();
                    reply(req, 202, j)
                }
                Err((code, msg)) => error(req, code, msg),
            }
            return;
        }
        if method == Method::Get && action == "" {
            let job = state
                .lock()
                .unwrap()
                .jobs
                .iter()
                .find(|j| j.id == id)
                .map(|j| json!(j));
            match job {
                Some(j) => reply(req, 200, j),
                None => error(req, 404, "Neznámá úloha"),
            };
            return;
        }
        if method == Method::Get && action == "preview" {
            let image = state
                .lock()
                .unwrap()
                .jobs
                .iter()
                .find(|j| j.id == id)
                .and_then(|j| j.image.clone());
            if let Some(img) = image {
                let mut out = Cursor::new(Vec::new());
                match img.write_to(&mut out, image::ImageFormat::Png) {
                    Ok(()) => send(req, 200, "image/png", out.into_inner()),
                    Err(_) => error(req, 500, "Export PNG selhal"),
                }
            } else {
                error(req, 404, "Náhled již není dostupný")
            }
            return;
        }
    }
    error(req, 404, "Neznámý endpoint");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deferred_queue_is_bounded_and_manual() {
        let mut q = PreparedQueue::default();
        let image = Arc::new(RgbImage::new(800, 800));
        let target = "a".repeat(64);
        assert!(
            q.push("web", "invalid".into(), "SP-3".into(), image.clone(), None)
                .is_none()
        );
        for i in 1..=PreparedQueue::LIMIT {
            assert_eq!(
                q.push(
                    "desktop",
                    target.clone(),
                    "SP-3".into(),
                    image.clone(),
                    None
                ),
                Some(i as u64)
            );
        }
        assert!(
            q.push("web", target.clone(), "SP-3".into(), image.clone(), None)
                .is_none()
        );
        let j = q.remove(1).unwrap();
        assert_eq!(j.printer_id, target);
        assert!(Arc::ptr_eq(&j.image, &image));
        assert!(q.remove(1).is_none());
        assert_eq!(q.len(), PreparedQueue::LIMIT - 1);
    }
    #[test]
    fn original_studio_fit_gamma_and_control_guard() {
        let image = RgbImage::from_pixel(100, 50, image::Rgb([30, 60, 90]));
        let fit = fit_photo(&image, Crop::default(), 100, 100);
        assert_eq!(fit.get_pixel(50, 0).0, [255; 3]);
        assert_eq!(fit.get_pixel(50, 50).0, [30, 60, 90]);
        let options = Options::parse("fit=fit&gamma=1.2").unwrap();
        assert!(options.fit);
        assert_eq!(options.gamma, Some(1.2));
        assert!(Options::parse("gamma=0").is_err());
        assert!(Options::parse("fit=stretch").is_err());
        let mut state = State::new();
        state.printer.ready = true;
        let id = state.insert(RgbImage::new(1, 1), None).unwrap();
        state.action = Some(StudioAction::Disconnect);
        assert_eq!(state.queue(id).unwrap_err().0, 409);
    }
    #[test]
    fn finishing_options_and_exact_proof() {
        let o = Options::parse(
            "finish-exposure=50&finish-wb=20&finish-noise=10&finish-detail=15&finish-softness=0",
        )
        .unwrap();
        assert_eq!(
            o.finish,
            crate::fdia_auto::AutoRecipe {
                exposure: 50,
                white_balance: 20,
                noise: 10,
                detail: 15,
                softness: 0
            }
        );
        for q in [
            "finish-exposure=101",
            "finish-wb=-1",
            "finish-detail=1.5",
            "finish-noise=NaN",
            "finish-softness=1&finish-softness=2",
        ] {
            assert!(Options::parse(q).is_err(), "{q}");
        }
        assert_eq!(Options::parse("").unwrap().finish, Default::default());
        let source = RgbImage::from_pixel(19, 31, image::Rgb([80, 85, 90]));
        let mut png = Cursor::new(Vec::new());
        source.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let profile = crate::protocol::ModelProfile::Sp2;
        let p = o.render(png.get_ref(), profile).unwrap();
        assert_eq!(p.image.dimensions(), (600, 800));
        assert!(p.analysis.is_some());
        let expected = photo::prepare_photo(
            &source,
            Crop::default(),
            Adjustments::default(),
            profile,
            crate::fdia_auto::AutoRecipe {
                exposure: 50,
                white_balance: 20,
                noise: 10,
                detail: 15,
                softness: 0,
            },
        )
        .unwrap();
        assert_eq!(p.image, expected.image);
    }
    #[test]
    fn options() {
        let o = Options::parse("rotate=90&zoom=2&x=0.1&brightness=-10").unwrap();
        assert_eq!(o.rotation, 90);
        assert_eq!(o.crop.zoom, 2.);
        assert!(Options::parse("zoom=NaN").is_err());
        assert!(Options::parse("rotate=91").is_err());
    }
    #[test]
    fn studio_rotation_options() {
        let o = Options::parse("rotate=-35.4&geometry=studio").unwrap();
        assert_eq!(o.angle, Some(-35.4));
        assert!(Options::parse("geometry=studio&rotate=181").is_err());
        assert!(Options::parse("rotate=-35.4").is_err());
        assert!(Options::parse("geometry=studio&rotate=NaN").is_err());
    }
    #[test]
    fn studio_crop_identity_and_cover() {
        let img = RgbImage::from_fn(4, 4, |x, y| image::Rgb([x as u8, y as u8, 17]));
        assert_eq!(
            studio_crop(&img, Crop::default(), 4, 4, 0., false, false),
            img
        );
        let flipped = studio_crop(&img, Crop::default(), 4, 4, 0., true, false);
        assert_eq!(flipped, image::imageops::flip_horizontal(&img));
        let solid = RgbImage::from_pixel(17, 11, image::Rgb([1, 2, 3]));
        for a in [-179., -90., -45., 0., 23.4, 90., 179.] {
            for mirror in [false, true] {
                let out = studio_crop(&solid, Crop::default(), 23, 19, a, mirror, false);
                assert!(out.pixels().all(|p| p.0 == [1, 2, 3]));
            }
        }
        let fit = studio_crop(&solid, Crop::default(), 23, 19, 45., false, true);
        assert_eq!(fit.get_pixel(0, 0).0, [255; 3]);
    }
    #[test]
    fn mirror_options() {
        assert!(Options::parse("mirror=1").unwrap().mirror);
        assert!(!Options::parse("mirror=0").unwrap().mirror);
        assert!(!Options::parse("").unwrap().mirror);
        assert!(Options::parse("mirror=2").is_err());
        assert!(Options::parse("mirror=true").is_err());
    }
    #[test]
    fn tone_options() {
        let o = Options::parse("shadows=20&highlights=-15&midtones=5").unwrap();
        assert_eq!(
            (o.adjust.shadows, o.adjust.highlights, o.adjust.midtones),
            (20., -15., 5.)
        );
        assert!(Options::parse("shadows=101").is_err());
        assert!(Options::parse("highlights=NaN").is_err());
        assert_eq!(Options::parse("").unwrap().adjust, Adjustments::default());
    }
    #[test]
    fn connection_generation_invalidates_drafts() {
        let mut s = State::new();
        s.printer.ready = true;
        let id = s.insert(RgbImage::new(1, 1), None).unwrap();
        s.generation += 1;
        assert_eq!(s.queue(id).unwrap_err().0, 409);
    }
    #[test]
    fn no_duplicate_or_concurrent_print() {
        let mut s = State::new();
        s.printer.ready = true;
        let a = s.insert(RgbImage::new(1, 1), None).unwrap();
        let b = s.insert(RgbImage::new(1, 1), None).unwrap();
        assert!(s.queue(a).is_ok());
        assert!(s.queue(a).is_ok());
        assert_eq!(s.queue(b).unwrap_err().0, 409);
        s.jobs[0].phase = Phase::Uncertain;
        s.printer.uncertain = true;
        assert_eq!(s.queue(b).unwrap_err().0, 409);
        assert_eq!(s.queue(a).unwrap()["phase"], "uncertain");
    }
    #[test]
    fn exact_printer_binding() {
        let mut s = State::new();
        s.printer.ready = true;
        s.printer.id = Some("a".repeat(64));
        s.printer.model = Some("SP-3".into());
        let id = s.insert(RgbImage::new(1, 1), None).unwrap();
        assert_eq!(s.jobs[0].printer_id, s.printer.id);
        s.printer.id = Some("b".repeat(64));
        assert_eq!(s.queue(id).unwrap_err().0, 409);
        assert!(Options::parse(&format!("printer_id={}", "a".repeat(64))).is_ok());
        assert!(Options::parse("printer_id=other").is_err());
    }
}
