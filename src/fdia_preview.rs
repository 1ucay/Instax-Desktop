//! Desktop preview controls, shared renderer with the HTTP research route.
use crate::style;
use crate::{
    engine_profiles::Catalog,
    fdia_render::{self, Output, PROFILES, Recipe},
    i18n::t,
    photo::{self, Adjustments, Crop},
    protocol::ModelProfile,
};
use image::RgbImage;
use std::sync::{
    Arc,
    mpsc::{self, Receiver, TryRecvError},
};
type Task = Result<(RgbImage, Output), String>;
#[derive(Default)]
pub struct Preview {
    recipe: Recipe,
    pending: Option<Receiver<Task>>,
    result: Option<Output>,
    before: Option<egui::TextureHandle>,
    after: Option<egui::TextureHandle>,
    source: Option<RgbImage>,
    error: Option<String>,
}
fn texture(ctx: &egui::Context, id: &str, img: &RgbImage) -> egui::TextureHandle {
    ctx.load_texture(
        id,
        egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw()),
        egui::TextureOptions::LINEAR,
    )
}
fn name(i: usize) -> &'static str {
    PROFILES[i].rsplit('/').next().unwrap_or(PROFILES[i])
}
impl Preview {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn start(
        &mut self,
        ctx: &egui::Context,
        catalog: Arc<Catalog>,
        get_source: impl FnOnce() -> anyhow::Result<RgbImage> + Send + 'static,
    ) {
        let recipe = self.recipe;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.result = None;
        self.before = None;
        self.after = None;
        self.error = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let source = fdia_render::bound(get_source()?);
                let output = fdia_render::render(&catalog, &source, recipe)?;
                Ok::<_, anyhow::Error>((source, output))
            })();
            let _ = tx.send(result.map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        match self.pending.as_ref().map(Receiver::try_recv) {
            Some(Ok(Ok((source, result)))) => {
                self.before = Some(texture(ctx, "fdia-before", &source));
                self.after = Some(texture(ctx, "fdia-after", &result.image));
                self.source = Some(source);
                self.result = Some(result);
                self.pending = None;
            }
            Some(Ok(Err(e))) => {
                self.error = Some(e);
                self.pending = None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.error = Some(t("Výzkumný worker byl ukončen").into());
                self.pending = None;
            }
            _ => {}
        }
    }
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        catalog: Arc<Catalog>,
        current: Option<(&Arc<RgbImage>, Crop, Adjustments, ModelProfile)>,
    ) {
        ui.label(t("Experimentální transformace RGB · pořadí os a interpolace nejsou ověřené jako originální algoritmus. Tisková data se nemění."));
        let old = self.recipe;
        ui.add_enabled_ui(self.pending.is_none(),|ui|{
            ui.collapsing(t("Automatické a prostorové korekce"),|ui|{
                ui.small(t("Nezávislé experimentální algoritmy, nikoli originální FDIA. Nula znamená vypnuto."));
                style::slider(ui,egui::Slider::new(&mut self.recipe.auto.exposure,0..=100).suffix(" %").text(t("Automatická expozice")));
                style::slider(ui,egui::Slider::new(&mut self.recipe.auto.white_balance,0..=100).suffix(" %").text(t("Automatické vyvážení bílé")));
                style::slider(ui,egui::Slider::new(&mut self.recipe.auto.noise,0..=100).suffix(" %").text(t("Redukce šumu")));
                style::slider(ui,egui::Slider::new(&mut self.recipe.auto.detail,0..=100).suffix(" %").text(t("Doostření detailů")));
                style::slider(ui,egui::Slider::new(&mut self.recipe.auto.softness,0..=100).suffix(" %").text(t("Jemné rozostření")));
                if ui.button(t("Reset korekcí")).clicked(){self.recipe.auto=Default::default();}
            });
            style::checkbox(ui,&mut self.recipe.profiles,t("Použít 3D profily"));
        });
        ui.add_enabled_ui(self.pending.is_none() && self.recipe.profiles, |ui| {
            egui::ComboBox::from_id_salt("fdia-first")
                .selected_text(name(self.recipe.first))
                .show_ui(ui, |ui| {
                    for i in 0..PROFILES.len() {
                        ui.selectable_value(&mut self.recipe.first, i, name(i));
                    }
                });
            ui.label(t("Druhá transformace (volitelná)"));
            egui::ComboBox::from_id_salt("fdia-second")
                .selected_text(
                    self.recipe
                        .second
                        .map(name)
                        .unwrap_or(t("Bez druhé transformace")),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.recipe.second, None, t("Bez druhé transformace"));
                    for i in 0..PROFILES.len() {
                        ui.selectable_value(&mut self.recipe.second, Some(i), name(i));
                    }
                });
            style::slider(
                ui,
                egui::Slider::new(&mut self.recipe.strength, 0..=100)
                    .suffix(" %")
                    .text(t("Intenzita transformace")),
            );
        });
        if old != self.recipe {
            self.result = None;
            self.after = None;
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.pending.is_none(),
                    egui::Button::new(t("Otevřít zkušební fotografii…")),
                )
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        t("Fotografie"),
                        &[
                            "jpg", "jpeg", "png", "webp", "heic", "heif", "avif", "bmp", "tiff",
                            "gif",
                        ],
                    )
                    .pick_file()
                {
                    self.source = None;
                    self.start(ctx, catalog.clone(), move || photo::load(&path));
                }
            }
            if ui
                .add_enabled(
                    self.pending.is_none() && current.is_some(),
                    egui::Button::new(t("Převzít aktuální výřez")),
                )
                .clicked()
            {
                if let Some((img, crop, adjust, profile)) = current {
                    let img = Arc::clone(img);
                    self.source = None;
                    self.start(ctx, catalog.clone(), move || {
                        Ok(photo::render_for(&img, crop, adjust, profile))
                    });
                }
            }
            if ui
                .add_enabled(
                    self.pending.is_none() && self.source.is_some(),
                    egui::Button::new(t("Přepočítat transformaci")),
                )
                .clicked()
            {
                if let Some(source) = self.source.clone() {
                    self.start(ctx, catalog.clone(), move || Ok(source));
                }
            }
            if self.pending.is_some() {
                ui.spinner();
                ui.label(t("Zpracovávám profil v paměti…"));
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(style::error(ui), e);
        }
        ui.columns(2, |cols| {
            for (i, tex) in [&self.before, &self.after].into_iter().enumerate() {
                cols[i].strong(t(if i == 0 {
                    "Před transformací"
                } else {
                    "Po transformaci"
                }));
                if let Some(tex) = tex {
                    let s = tex.size_vec2();
                    let factor = (cols[i].available_width() / s.x).min(300. / s.y).min(1.);
                    cols[i].image((tex.id(), s * factor));
                }
            }
        });
        if let Some(out) = &self.result {
            let a = &out.analysis;
            ui.label(local_format!(
                "Analýza vstupu: {} neutrálních vzorků / {} · návrh expozice {:+.2} EV",
                "Input analysis: {} neutral samples / {} · suggested exposure {:+.2} EV",
                "Eingangsanalyse: {} neutrale Stichproben / {} · Belichtungsvorschlag {:+.2} EV",
                a.neutral_samples,
                a.samples,
                a.exposure_ev
            ));
            ui.monospace(format!(
                "AWB RGB × {:.3} / {:.3} / {:.3}",
                a.wb_gain[0], a.wb_gain[1], a.wb_gain[2]
            ));
            let m = &out.metrics;
            ui.label(local_format!(
                "Změněné pixely: {} / {} · průměrná odchylka RGB {:.2} · maximum {}",
                "Changed pixels: {} / {} · mean RGB difference {:.2} · maximum {}",
                "Geänderte Pixel: {} / {} · mittlere RGB-Abweichung {:.2} · Maximum {}",
                m.changed,
                m.pixels,
                m.mean_abs_rgb,
                m.max_channel_delta
            ));
            if ui.button(t("Exportovat výzkumný PNG…")).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .set_file_name("instax-fdia-preview.png")
                    .save_file()
                {
                    if let Err(e) = out.image.save_with_format(path, image::ImageFormat::Png) {
                        self.error = Some(e.to_string());
                    }
                }
            }
        }
    }
}
