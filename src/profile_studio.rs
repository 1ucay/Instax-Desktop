//! Offline FDIA archive inspector. Separate state from print and LUT workflows.
use crate::i18n::t;
use crate::style;
use crate::{engine_profiles::Catalog, fdia_parameters::Parameters, fdia_profile::Table};
use crate::{
    photo::{Adjustments, Crop},
    protocol::ModelProfile,
};
use image::RgbImage;
use std::sync::{
    Arc,
    mpsc::{self, Receiver, TryRecvError},
};
#[derive(Default)]
pub struct Studio {
    pub open: bool,
    catalog: Option<Arc<Catalog>>,
    preview: crate::fdia_preview::Preview,
    pending: Option<Receiver<Result<Catalog, String>>>,
    error: Option<String>,
    tab: Tab,
    filter: String,
    selected: Option<String>,
    coordinates: [f64; 3],
    slice: usize,
}
#[derive(Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Overview,
    Presets,
    Tables,
    Parameters,
    Files,
    Preview,
}
impl Studio {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        current: Option<(&Arc<RgbImage>, Crop, Adjustments, ModelProfile)>,
    ) {
        if !self.open {
            return;
        }
        self.preview.poll(ctx);
        let completed = self.pending.as_ref().map(Receiver::try_recv);
        match completed {
            Some(Ok(Ok(c))) => {
                self.selected = c.profiles.keys().next().cloned();
                self.catalog = Some(Arc::new(c));
                self.preview = Default::default();
                self.pending = None;
                self.error = None;
            }
            Some(Ok(Err(e))) => {
                self.error = Some(e);
                self.pending = None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.error = Some(t("Worker profilů byl ukončen").into());
                self.pending = None;
            }
            _ => {}
        }
        let mut open = self.open;
        style::dialog(
            ctx,
            "fdia",
            t("FDIA · obrazové profily"),
            egui::vec2(940., 740.),
            &mut open,
            true,
            |ui| {
                ui.label(t("Offline výzkum · vlastní archiv z Collector skriptu. Bez změny tisku, bez spouštění knihoven Fujifilm."));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            self.pending.is_none() && !self.preview.busy(),
                            egui::Button::new(t("Načíst INSTAX-ENGINE-PROFILES.zip…")),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(t("Profily Instax"), &["zip"])
                            .pick_file()
                        {
                            let (tx, rx) = mpsc::channel();
                            self.pending = Some(rx);
                            self.error = None;
                            let ctx = ctx.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(Catalog::load(&path).map_err(|e| format!("{e:#}")));
                                ctx.request_repaint();
                            });
                        }
                    }
                    if self.pending.is_some() {
                        ui.spinner();
                        ui.label(t("Ověřuji SHA-256 a dekóduji profily…"));
                    }
                    if ui
                        .add_enabled(
                            self.catalog.is_some()
                                && self.pending.is_none()
                                && !self.preview.busy(),
                            egui::Button::new(t("Uvolnit data")),
                        )
                        .clicked()
                    {
                        self.catalog = None;
                        self.selected = None;
                        self.preview = Default::default();
                    }
                    if ui
                        .add_enabled(
                            self.catalog.is_some() && self.pending.is_none(),
                            egui::Button::new(t("Exportovat report JSON…")),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .set_file_name("instax-fdia-report.json")
                            .save_file()
                        {
                            if let Some(c) = &self.catalog {
                                if let Err(e) =
                                    c.report().and_then(|s| Ok(std::fs::write(path, s)?))
                                {
                                    self.error = Some(format!("Export: {e:#}"));
                                }
                            }
                        }
                    }
                });
                if let Some(error) = &self.error {
                    ui.colored_label(style::error(ui), t(error));
                }
                let Some(c) = &self.catalog else {
                    ui.label(t("Načti svůj původní archiv se třemi balíky data.zip."));
                    return;
                };
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.tab, Tab::Overview, t("Přehled"));
                    ui.selectable_value(&mut self.tab, Tab::Presets, t("YAML parametry"));
                    ui.selectable_value(&mut self.tab, Tab::Tables, t("PRF tabulky"));
                    ui.selectable_value(&mut self.tab, Tab::Parameters, t("DAT parametry"));
                    ui.selectable_value(&mut self.tab, Tab::Files, t("Inventář"));
                    ui.selectable_value(&mut self.tab, Tab::Preview, t("Transformace fotografie"));
                });
                ui.separator();
                match self.tab {
                    Tab::Preview => self.preview.show(ui, ctx, Arc::clone(c), current),
                    Tab::Overview => {
                        ui.label(
                            egui::RichText::new(t("Ověřené balíky"))
                                .size(style::TYPE_SECTION)
                                .strong(),
                        );
                        for p in &c.packs {
                            ui.group(|ui| {
                                ui.strong(local_format!(
                                    "{} · {} souborů",
                                    "{} · {} files",
                                    "{} · {} Dateien",
                                    p.model,
                                    p.files.len()
                                ));
                                ui.monospace(&p.sha256);
                            });
                        }
                        ui.label(local_format!(
                            "{} PRF, {} YAML, {} rozdíly",
                            "{} PRF, {} YAML, {} differences",
                            "{} PRF, {} YAML, {} Unterschiede",
                            c.profiles.len(),
                            c.presets.len(),
                            c.differences.len()
                        ));
                        for kind in ["1D", "3D", "metadata"] {
                            ui.label(format!(
                                "{kind}: {}",
                                c.profiles
                                    .values()
                                    .filter(|p| p.table.label() == kind)
                                    .count()
                            ));
                        }
                        ui.strong(t("Odlišné soubory"));
                        for path in &c.differences {
                            ui.monospace(path);
                        }
                        ui.small(t("Shoda profilů mezi APK neprokazuje, že všechny tiskárny používají stejné algoritmy nebo výběr profilů."));
                    }
                    Tab::Presets => {
                        ui.small(t("Hodnoty přímo z YAML. Pomlčka = klíč není přítomen. Nejde o nastavení aktuálního tiskového jobu."));
                        let keys: std::collections::BTreeSet<_> =
                            c.presets.iter().flat_map(|p| p.fields.keys()).collect();
                        egui::ScrollArea::both()
                            .id_salt("fdia-presets")
                            .max_height(450.)
                            .show(ui, |ui| {
                                egui::Grid::new("fdia-preset-grid")
                                    .striped(true)
                                    .show(ui, |ui| {
                                        ui.strong(t("Parametr"));
                                        for p in &c.presets {
                                            ui.strong(p.path.rsplit('/').next().unwrap_or(&p.path));
                                        }
                                        ui.end_row();
                                        for key in keys {
                                            ui.monospace(key);
                                            for p in &c.presets {
                                                ui.monospace(
                                                    p.fields
                                                        .get(key)
                                                        .map(String::as_str)
                                                        .unwrap_or("—"),
                                                );
                                            }
                                            ui.end_row();
                                        }
                                    });
                            });
                    }
                    Tab::Parameters => {
                        ui.collapsing(t("Ověřené výstupní převody 10→8 bitů"), |ui| {
                            for row in crate::fdia_render::curve_audit(c) {
                                ui.label(format!(
                                    "{} · {} · {} / 3072",
                                    row["profile"].as_str().unwrap_or(""),
                                    row["formula"].as_str().unwrap_or(""),
                                    if row["verified"] == true { 3072 } else { 0 }
                                ));
                            }
                        });
                        ui.label(t(if c.lut_weights_verified() {
                            "Váhové tabulky lutw: ověřený vztah 10/12 bitů (1024 dvojic)."
                        } else {
                            "Váhové tabulky lutw: vztah nepotvrzen."
                        }));
                        ui.small(t("Přesné numerické mapování; význam váhy v originální pipeline není potvrzen."));
                        ui.small(t("Osm rozpoznaných binárních struktur. Číselné rozložení není důkaz významu koeficientů ani originálního algoritmu."));
                        egui::ScrollArea::vertical().id_salt("fdia-parameters").max_height(450.).show(ui,|ui|{
                        for (path,p) in &c.parameters{ui.collapsing(path,|ui|{match p{
                            Parameters::Awb{rows,curve_entries,formula_matches,curve_first,curve_last,opaque_bytes,..}=>{
                                ui.label(t("AWB: tři bloky po 31 hodnotách a exponenciální tabulka."));
                                ui.monospace(format!("10^(1.5 − i/512) → f32 → f64 · {curve_entries} · {curve_first:.8} … {curve_last:.8}"));
                                ui.label(t(if *formula_matches{"Shoda všech hodnot AWB tabulky"}else{"AWB tabulka: odlišné hodnoty"}));
                                ui.monospace(format!("{} B · {}",opaque_bytes,t("Nedekódovaná část")));
                                for (i,row) in rows.iter().enumerate(){ui.monospace(format!("{}: {row:.6?}",i+1));}
                            },
                            Parameters::Exposure{triples,tail}=>{ui.label(t("9 trojic f64 + 9 dalších hodnot"));for (i,row) in triples.iter().enumerate(){ui.monospace(format!("{}: {:.6} / {:.6} / {:.6}",i+1,row[0],row[1],row[2]));}ui.monospace(local_format!("Závěr: {tail:?}","Tail: {tail:?}","Rest: {tail:?}"));},
                            Parameters::SoftFocus{knots,rows}=>{ui.monospace(local_format!("6 hodnot i32: {knots:?}","6 i32 values: {knots:?}","6 i32-Werte: {knots:?}"));for (i,row) in rows.iter().enumerate(){ui.monospace(format!("{}: {row:?}",i+1));}},
                            Parameters::HyperTone{words,coefficients}=>{ui.monospace(format!("u16: {words:?}"));ui.monospace(format!("f64: {coefficients:?}"));},
                            Parameters::WordCurves{blocks}=>{if path.ends_with("/Setup12_10.dat"){ui.label(if crate::fdia_parameters::verify_setup12_to_10(p){t("Ověřeno: min(1023, floor(max(0, v − 256) / 2)) · všech 12 288 hodnot")}else{t("Tabulka neodpovídá očekávanému převodu")});ui.small(t("Pozice transformace v originální pipeline není potvrzena."));}for (i,b) in blocks.iter().enumerate(){ui.label(local_format!("Blok {}: {} hodnot, min {:?}, max {:?}","Block {}: {} values, min {:?}, max {:?}","Block {}: {} Werte, Min {:?}, Max {:?}",i+1,b.len(),b.iter().min(),b.iter().max()));}if blocks.len()==3{let curves=std::array::from_fn(|i|blocks[i].clone());graph(ui,&curves);}else if let Some(b)=blocks.first(){graph(ui,&[b.clone(),Vec::new(),Vec::new()]);}},
                        }});}
                    });
                    }
                    Tab::Files => {
                        ui.add(style::input(&mut self.filter));
                        let filter = self.filter.to_lowercase();
                        let files: Vec<_> = c.packs[0]
                            .files
                            .iter()
                            .filter(|(path, _)| path.to_lowercase().contains(&filter))
                            .collect();
                        let row_height = style::COMPACT_HEIGHT;
                        let path_width = (ui.available_width() - 180.).max(180.);
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [path_width, row_height],
                                egui::Label::new(egui::RichText::new(t("Cesta")).strong())
                                    .truncate(),
                            );
                            ui.add_sized(
                                [86., row_height],
                                egui::Label::new(egui::RichText::new(t("Bajtů (Mini)")).strong())
                                    .truncate(),
                            );
                            ui.strong(t("Shoda"));
                        });
                        egui::ScrollArea::vertical()
                            .id_salt("fdia-files")
                            .max_height(450.)
                            .show_rows(ui, row_height, files.len(), |ui, range| {
                                for index in range {
                                    let (path, f) = files[index];
                                    ui.horizontal(|ui| {
                                        ui.add_sized(
                                            [path_width, row_height],
                                            egui::Label::new(egui::RichText::new(path).monospace())
                                                .truncate(),
                                        )
                                        .on_hover_text(path);
                                        ui.add_sized(
                                            [86., row_height],
                                            egui::Label::new(f.bytes.to_string()).truncate(),
                                        );
                                        ui.label(if c.differences.contains(path) {
                                            t("Odlišné")
                                        } else {
                                            "3/3"
                                        });
                                    });
                                }
                            });
                    }
                    Tab::Tables => {
                        ui.horizontal(|ui| {
                            ui.label(t("Hledat"));
                            ui.add(style::input(&mut self.filter));
                        });
                        let filter = self.filter.to_lowercase();
                        egui::ScrollArea::vertical()
                            .id_salt("fdia-list")
                            .max_height(145.)
                            .show(ui, |ui| {
                                for (path, p) in &c.profiles {
                                    if !path.to_lowercase().contains(&filter) {
                                        continue;
                                    }
                                    if ui
                                        .selectable_label(
                                            self.selected.as_ref() == Some(path),
                                            format!("{} · {}", p.table.label(), path),
                                        )
                                        .clicked()
                                    {
                                        self.selected = Some(path.clone());
                                        self.coordinates = [0.; 3];
                                        self.slice = 0;
                                    }
                                }
                            });
                        ui.separator();
                        if let Some(p) = self.selected.as_ref().and_then(|s| c.profiles.get(s)) {
                            ui.strong(&p.data_name);
                            ui.monospace(local_format!(
                                "DATA typ 0x{:08X}",
                                "DATA type 0x{:08X}",
                                "DATA-Typ 0x{:08X}",
                                p.data_type
                            ));
                            match &p.table {
                                Table::Curves(curves) => {
                                    ui.label(local_format!("3 bloky × {} hodnot u16 (pořadí bloků, ne potvrzené RGB kanály)","3 blocks × {} u16 values (block order, not verified RGB channels)","3 Blöcke × {} u16-Werte (Blockreihenfolge, keine bestätigten RGB-Kanäle)",curves[0].len()));
                                    graph(ui, curves);
                                }
                                Table::Grid(grid) => {
                                    let [a, b, c] = grid.axes.each_ref().map(Vec::len);
                                    ui.label(local_format!(
                                        "{a} × {b} × {c} · {} uložených trojic",
                                        "{a} × {b} × {c} · {} stored triples",
                                        "{a} × {b} × {c} · {} gespeicherte Tripel",
                                        grid.values.len()
                                    ));
                                    for (i, axis) in grid.axes.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.label(local_format!(
                                                "Osa {}",
                                                "Axis {}",
                                                "Achse {}",
                                                i + 1
                                            ));
                                            style::slider(
                                                ui,
                                                egui::Slider::new(
                                                    &mut self.coordinates[i],
                                                    f64::from(axis[0])
                                                        ..=f64::from(*axis.last().unwrap()),
                                                )
                                                .fixed_decimals(2),
                                            );
                                        });
                                    }
                                    if let Some(v) = grid.sample(self.coordinates) {
                                        ui.monospace(local_format!(
                                            "Trilineární odhad: {:.2}, {:.2}, {:.2}",
                                            "Trilinear estimate: {:.2}, {:.2}, {:.2}",
                                            "Trilineare Schätzung: {:.2}, {:.2}, {:.2}",
                                            v[0],
                                            v[1],
                                            v[2]
                                        ));
                                    }
                                    style::slider(
                                        ui,
                                        egui::Slider::new(&mut self.slice, 0..=a - 1)
                                            .text(t("Řez první osou")),
                                    );
                                    self.slice = self.slice.min(a - 1);
                                    let samples: [Vec<u16>; 3] = std::array::from_fn(|channel| {
                                        (0..c)
                                            .map(|k| {
                                                grid.at(self.slice, b / 2, k).unwrap()[channel]
                                            })
                                            .collect()
                                    });
                                    graph(ui, &samples);
                                    ui.small(t("Graf: prostřední uzel druhé osy, změna třetí osy. Interpolace je nezávislá implementace, nikoli ověřený algoritmus FDIA."));
                                }
                                Table::Opaque => {
                                    ui.label(t("Struktura dat není plně dekódována. Zobrazuji pouze metadata kontejneru."));
                                }
                            }
                            ui.collapsing(t("Sekce FFPF"), |ui| {
                                egui::Grid::new("fdia-sections")
                                    .striped(true)
                                    .show(ui, |ui| {
                                        for s in &p.sections {
                                            ui.monospace(&s.tag);
                                            ui.monospace(format!("0x{:X}", s.offset));
                                            ui.label(format!("{} B", s.length));
                                            ui.end_row();
                                        }
                                    });
                            });
                        }
                    }
                }
            },
        );
        self.open = open;
        if !open {
            *self = Self::default();
        }
    }
}
fn graph(ui: &mut egui::Ui, curves: &[Vec<u16>; 3]) {
    let (rect, painter) = ui.allocate_painter(
        egui::vec2(ui.available_width().max(80.), 120.),
        egui::Sense::hover(),
    );
    let r = rect.rect.shrink(5.);
    let max = curves.iter().flatten().copied().max().unwrap_or(1).max(1) as f32;
    painter.line_segment(
        [r.left_bottom(), r.right_bottom()],
        egui::Stroke::new(1.0_f32, ui.visuals().weak_text_color()),
    );
    painter.line_segment(
        [r.left_bottom(), r.left_top()],
        egui::Stroke::new(1.0_f32, ui.visuals().weak_text_color()),
    );
    for (i, values) in curves.iter().enumerate() {
        let color = [
            style::error(ui),
            style::success(ui),
            if ui.visuals().dark_mode {
                egui::Color32::from_rgb(123, 181, 255)
            } else {
                egui::Color32::from_rgb(39, 94, 171)
            },
        ][i];
        let points: Vec<_> = values
            .iter()
            .enumerate()
            .map(|(i, &y)| {
                egui::pos2(
                    r.left()
                        + r.width() * i as f32 / (values.len().saturating_sub(1).max(1)) as f32,
                    r.bottom() - r.height() * y as f32 / max,
                )
            })
            .collect();
        if points.len() > 1 {
            painter.add(egui::Shape::line(points, egui::Stroke::new(1.5_f32, color)));
        }
    }
    ui.small(local_format!(
        "Rozsah grafu 0–{} · červená/zelená/modrá označují bloky 1/2/3",
        "Plot range 0–{} · red/green/blue denote blocks 1/2/3",
        "Diagrammbereich 0–{} · Rot/Grün/Blau markieren Blöcke 1/2/3",
        max as u16
    ));
}
