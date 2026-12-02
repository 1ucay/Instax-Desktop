//! Isolated offline comparison. Output never enters the print worker or web jobs.
use crate::i18n::t;
use crate::style;
use crate::{
    color_lut::Lut,
    photo::{self, Adjustments, Crop},
    protocol::ModelProfile,
};
use image::RgbImage;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type JobResult<T> = Result<T, String>;
use crate::jpeg_research::{self, Measurement};
type JpegReport = Vec<(&'static str, JobResult<Measurement>)>;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum CropResolution {
    #[default]
    Current,
    MiniStandard,
    MiniDouble,
}
impl CropResolution {
    fn dimensions(self, profile: ModelProfile) -> (u32, u32) {
        match self {
            Self::Current => profile.dimensions(),
            Self::MiniStandard => (600, 800),
            Self::MiniDouble => (1200, 1600),
        }
    }
}

#[derive(Default)]
pub struct Studio {
    pub open: bool,
    crop_resolution: CropResolution,
    lut: Option<Lut>,
    loading_lut: Option<Receiver<JobResult<Lut>>>,
    source: Option<RgbImage>,
    loading_photo: Option<Receiver<JobResult<RgbImage>>>,
    result: Option<RgbImage>,
    before: Option<egui::TextureHandle>,
    after: Option<egui::TextureHandle>,
    error: Option<String>,
    jpeg_limit: Option<usize>,
    jpeg_job: Option<Receiver<JpegReport>>,
    jpeg_report: Option<JpegReport>,
    jpeg_stale: bool,
}
fn texture(ctx: &egui::Context, name: &str, img: &RgbImage) -> egui::TextureHandle {
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw()),
        egui::TextureOptions::LINEAR,
    )
}
fn bounded(img: RgbImage) -> RgbImage {
    let max = img.width().max(img.height());
    if max <= 1600 {
        return img;
    }
    let scale = 1600.0 / max as f64;
    image::imageops::resize(
        &img,
        (img.width() as f64 * scale).round().max(1.) as u32,
        (img.height() as f64 * scale).round().max(1.) as u32,
        image::imageops::FilterType::Lanczos3,
    )
}
fn poll<T>(slot: &mut Option<Receiver<JobResult<T>>>) -> Option<JobResult<T>> {
    let result = match slot.as_ref()?.try_recv() {
        Ok(r) => r,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err(t("Výzkumný worker byl ukončen").into()),
    };
    *slot = None;
    Some(result)
}
impl Studio {
    fn clear_jpeg(&mut self) {
        self.jpeg_stale = self.jpeg_job.is_some();
        self.jpeg_report = None;
    }
    fn rebuild(&mut self, ctx: &egui::Context) {
        self.clear_jpeg();
        self.result = self
            .lut
            .as_ref()
            .zip(self.source.as_ref())
            .map(|(lut, img)| lut.apply(img));
        self.after = self
            .result
            .as_ref()
            .map(|img| texture(ctx, "lut-after", img));
    }
    fn set_source(&mut self, ctx: &egui::Context, img: RgbImage) {
        self.before = Some(texture(ctx, "lut-before", &img));
        self.source = Some(img);
        self.rebuild(ctx);
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        current: Option<(&RgbImage, Crop, Adjustments, ModelProfile)>,
    ) {
        if !self.open {
            return;
        }
        if let Some(result) = poll(&mut self.loading_lut) {
            match result {
                Ok(lut) => {
                    self.lut = Some(lut);
                    self.rebuild(ctx);
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(result) = poll(&mut self.loading_photo) {
            match result {
                Ok(img) => self.set_source(ctx, img),
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(rx) = &self.jpeg_job {
            match rx.try_recv() {
                Ok(report) => {
                    if !self.jpeg_stale {
                        self.jpeg_report = Some(report);
                    }
                    self.jpeg_job = None;
                    self.jpeg_stale = false;
                }
                Err(TryRecvError::Disconnected) => {
                    self.jpeg_job = None;
                    self.jpeg_stale = false;
                    self.error = Some(t("JPEG worker byl ukončen").into());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let mut open = self.open;
        style::dialog(
            ctx,
            "lut",
            t("3D LUT · výzkumný náhled"),
            egui::vec2(850., 700.),
            &mut open,
            true,
            |ui| {
                ui.label(t("Mini Link 7.1.1 · LUT je součástí doložené cesty Rich. Náhled porovnává pouze digitální RGB, nikoliv skutečný film nebo celý obrazový engine."));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            self.loading_lut.is_none(),
                            egui::Button::new(t("Načíst LUT (ZIP / BIN)…")),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Instax LUT", &["zip", "bin"])
                            .pick_file()
                        {
                            self.clear_jpeg();
                            self.error = None;
                            self.lut = None;
                            self.result = None;
                            self.after = None;
                            let (tx, rx) = mpsc::channel();
                            self.loading_lut = Some(rx);
                            let ctx = ctx.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(Lut::load(&path).map_err(|e| format!("{e:#}")));
                                ctx.request_repaint();
                            });
                        }
                    }
                    if self.loading_lut.is_some() {
                        ui.spinner();
                        ui.label(t("Ověřuji SHA-256…"));
                    } else if self.lut.is_some() {
                        ui.strong(t("LUT ověřena · 64 MiB v RAM"));
                        if ui.button(t("Uvolnit LUT")).clicked() {
                            self.clear_jpeg();
                            self.lut = None;
                            self.result = None;
                            self.after = None;
                        }
                    } else {
                        ui.label(t("LUT nenačtena"));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            self.loading_photo.is_none(),
                            egui::Button::new(t("Otevřít zkušební fotografii…")),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(
                                t("Fotografie"),
                                &[
                                    "jpg", "jpeg", "png", "webp", "heic", "heif", "avif", "bmp",
                                    "tiff", "gif",
                                ],
                            )
                            .pick_file()
                        {
                            self.clear_jpeg();
                            self.error = None;
                            self.source = None;
                            self.before = None;
                            self.result = None;
                            self.after = None;
                            let (tx, rx) = mpsc::channel();
                            self.loading_photo = Some(rx);
                            let ctx = ctx.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(
                                    photo::load(&path)
                                        .map(bounded)
                                        .map_err(|e| format!("{e:#}")),
                                );
                                ctx.request_repaint();
                            });
                        }
                    }
                    ui.label(t("Rozlišení převzatého výřezu:"));
                    ui.selectable_value(
                        &mut self.crop_resolution,
                        CropResolution::Current,
                        t("Aktuální model"),
                    );
                    ui.selectable_value(
                        &mut self.crop_resolution,
                        CropResolution::MiniStandard,
                        "Mini 600 × 800",
                    );
                    ui.selectable_value(
                        &mut self.crop_resolution,
                        CropResolution::MiniDouble,
                        "Mini Link+ 1200 × 1600",
                    );
                    if ui
                        .add_enabled(
                            current.is_some() && self.loading_photo.is_none(),
                            egui::Button::new(t("Převzít aktuální výřez")),
                        )
                        .clicked()
                    {
                        if let Some((img, crop, adjust, profile)) = current {
                            self.error = None;
                            let (w, h) = self.crop_resolution.dimensions(profile);
                            self.set_source(ctx, adjust.apply(crop.render_for(img, w, h)));
                        }
                    }
                    if self.loading_photo.is_some() {
                        ui.spinner();
                    }
                });
                if let Some(e) = &self.error {
                    ui.label(egui::RichText::new(e).color(style::error(ui)));
                }
                if let Some(img) = &self.source {
                    ui.small(local_format!("{} × {} px · offline fotografie max. 1600 px, výřez v rozlišení zvoleném při převzetí","{} × {} px · offline photo max. 1600 px, crop at selected import resolution","{} × {} px · Offline-Foto max. 1600 px, Ausschnitt in gewählter Übernahmeauflösung",img.width(),img.height()));
                }
                ui.columns(2, |cols| {
                    cols[0].strong(t("Bez LUT (srovnávací základ)"));
                    if let Some(t) = &self.before {
                        let s = t.size_vec2();
                        let k = (cols[0].available_width() / s.x).min(320. / s.y).min(1.);
                        cols[0].image((t.id(), s * k));
                    }
                    cols[1].strong(t("Rich · pouze 3D LUT"));
                    if let Some(t) = &self.after {
                        let s = t.size_vec2();
                        let k = (cols[1].available_width() / s.x).min(320. / s.y).min(1.);
                        cols[1].image((t.id(), s * k));
                    }
                });
                if ui
                    .add_enabled(
                        self.result.is_some(),
                        egui::Button::new(t("Exportovat výzkumný PNG…")),
                    )
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PNG", &["png"])
                        .set_file_name("instax-lut-research.png")
                        .save_file()
                    {
                        if let Some(img) = &self.result {
                            if let Err(e) = img.save_with_format(path, image::ImageFormat::Png) {
                                self.error = Some(format!("Export: {e}"));
                            }
                        }
                    }
                }
                ui.separator();
                ui.strong(t("JPEG · velikost a ztráta kvality"));
                ui.small(t("Zkušební rozpočty, nikoli ověřené limity Mini Link+. Měří se výstup našeho JPEG enkodéru, bez rotace pro konkrétní transport."));
                let old = self.jpeg_limit.unwrap_or(105000);
                let mut limit = old;
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Rozpočet JPEG:"));
                    for n in [55000usize, 105000, 225000, 450000] {
                        ui.selectable_value(&mut limit, n, format!("{} kB", n / 1000));
                    }
                });
                if limit != old {
                    self.jpeg_limit = Some(limit);
                    self.clear_jpeg();
                }
                if ui
                    .add_enabled(
                        self.source.is_some()
                            && self.jpeg_job.is_none()
                            && self.loading_photo.is_none()
                            && self.loading_lut.is_none(),
                        egui::Button::new(t("Změřit JPEG offline")),
                    )
                    .clicked()
                {
                    if let Some(source) = self.source.clone() {
                        let rich = self.result.clone();
                        let (tx, rx) = mpsc::channel();
                        self.jpeg_job = Some(rx);
                        self.jpeg_report = None;
                        self.jpeg_stale = false;
                        let ctx = ctx.clone();
                        std::thread::spawn(move || {
                            let mut report = vec![(
                                "Bez LUT",
                                jpeg_research::measure(&source, limit, false)
                                    .map_err(|e| format!("{e:#}")),
                            )];
                            if let Some(img) = rich {
                                report.push((
                                    "Rich · LUT",
                                    jpeg_research::measure(&img, limit, true)
                                        .map_err(|e| format!("{e:#}")),
                                ));
                            }
                            let _ = tx.send(report);
                            ctx.request_repaint();
                        });
                    }
                }
                if self.jpeg_job.is_some() {
                    ui.spinner();
                    ui.label(if self.jpeg_stale {
                        t("Dokončuji předchozí měření…")
                    } else {
                        t("Kóduji a dekóduji JPEG v paměti…")
                    });
                }
                if let Some(report) = &self.jpeg_report {
                    for (name, result) in report {
                        ui.group(|ui|{
                        ui.strong(t(name));
                        match result {
                            Ok(m)=>{
                                ui.label(local_format!("{} B / {} B · kvalita {} / 100 · průměrná absolutní odchylka RGB {:.2} / 255","{} B / {} B · quality {} / 100 · mean absolute RGB error {:.2} / 255","{} B / {} B · Qualität {} / 100 · mittlere absolute RGB-Abweichung {:.2} / 255",m.bytes,limit,m.quality,m.mean_absolute_error));
                                if let Some(p)=m.payload {
                                    let hex=p.iter().map(|b|format!("{b:02X}")).collect::<Vec<_>>().join(" ");
                                    ui.monospace(local_format!("0x1000 (offline příklad): {hex}","0x1000 (offline example): {hex}","0x1000 (Offline-Beispiel): {hex}"));
                                }
                            }
                            Err(e)=>{ui.label(egui::RichText::new(e).color(style::error(ui)));}
                        }
                    });
                    }
                }
                ui.small(t("Výstup se neposílá do tiskárny. 1200 × 1600 je pouze příprava obrazu, nikoliv ověřený přenos. Soubor LUT se nekopíruje na disk ani do nastavení."));
            },
        );
        if !open {
            *self = Self::default();
        } // Drop LUT, photo, textures and any pending result receivers.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_dimensions_do_not_change_printer_profile() {
        let p = ModelProfile::LinkMiniPlus;
        assert_eq!(CropResolution::Current.dimensions(p), (600, 800));
        assert_eq!(CropResolution::MiniDouble.dimensions(p), (1200, 1600));
        assert_eq!(
            CropResolution::MiniStandard.dimensions(ModelProfile::Sp3),
            (600, 800)
        );
        assert_eq!(p.dimensions(), (600, 800));
        assert!(!p.printable());
    }
}
