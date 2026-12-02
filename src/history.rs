//! Bounded local print journal. Never used to replay a print request.
use anyhow::{Context, Result};
use image::RgbImage;
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
const LIMIT: usize = 60;
const MAX_FILE: u64 = 8 * 1024 * 1024;
pub type Shared = Arc<Mutex<History>>;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Printing,
    Printed,
    Failed,
    Uncertain,
}
impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Printing => "Probíhá tisk",
            Self::Printed => "Vytištěno",
            Self::Failed => "Selhalo",
            Self::Uncertain => "Výsledek neznámý",
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub started: u64,
    pub finished: Option<u64>,
    pub source: String,
    pub model: String,
    pub connection: String,
    pub width: u32,
    pub height: u32,
    pub outcome: Outcome,
    pub message: String,
    pub thumbnail: Vec<u8>,
    #[serde(default)]
    pub proof: bool,
}
impl Entry {
    pub fn metadata(&self) -> serde_json::Value {
        serde_json::json!({"id":self.id,"started":self.started,"finished":self.finished,"source":self.source,"model":self.model,"connection":self.connection,"width":self.width,"height":self.height,"outcome":self.outcome,"message":self.message,"thumbnail":!self.thumbnail.is_empty(),"proof":self.proof})
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Journal {
    version: u32,
    thumbnails: bool,
    #[serde(default)]
    save_proofs: bool,
    #[serde(default)]
    review_required: bool,
    entries: Vec<Entry>,
}
impl Default for Journal {
    fn default() -> Self {
        Self {
            version: 1,
            thumbnails: true,
            save_proofs: false,
            review_required: false,
            entries: Vec::new(),
        }
    }
}
pub struct History {
    path: Option<PathBuf>,
    _lock: Option<std::fs::File>,
    data: Journal,
    pub warning: Option<String>,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn identifier() -> Result<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("ID historie: {e}"))?;
    Ok(b.iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(""))
}
impl History {
    pub fn shared() -> Shared {
        let path = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("Instax Desktop").join("print-history.json"));
        Arc::new(Mutex::new(Self::open(path)))
    }
    fn open(path: Option<PathBuf>) -> Self {
        let mut h = Self {
            path,
            _lock: None,
            data: Journal::default(),
            warning: None,
        };
        let loaded = (|| -> Result<()> {
            let p = h.path.as_ref().context("LOCALAPPDATA není dostupné")?;
            let parent = p.parent().context("Adresář historie")?;
            std::fs::create_dir_all(parent)?;
            let lock = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(parent.join("print-history.lock"))?;
            lock.try_lock()
                .map_err(|e| anyhow::anyhow!("Historii používá jiná instance: {e}"))?;
            h._lock = Some(lock);
            match std::fs::metadata(p) {
                Ok(m) => {
                    anyhow::ensure!(m.len() <= MAX_FILE, "Historie překračuje limit");
                    let j: Journal = serde_json::from_slice(&std::fs::read(p)?)?;
                    anyhow::ensure!(
                        j.version == 1
                            && j.entries.len() <= LIMIT
                            && j.entries.iter().all(|e| e.thumbnail.len() <= 32768),
                        "Nepodporovaný formát historie"
                    );
                    h.data = j;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            };
            Ok(())
        })();
        if let Err(e) = loaded {
            h.warning = Some(format!(
                "Historie pouze v paměti, původní soubor zachován: {e:#}"
            ));
            h.path = None;
        }
        let mut changed = false;
        for e in &mut h.data.entries {
            if e.outcome == Outcome::Printing {
                e.outcome = Outcome::Uncertain;
                e.finished = Some(now());
                e.message =
                    "Aplikace skončila před potvrzením výsledku. Zkontrolujte tiskárnu ručně."
                        .into();
                changed = true;
            }
        }
        if changed {
            h.data.review_required = true;
            h.save_warn();
        }
        h
    }
    fn save(&self) -> Result<()> {
        let p = self
            .path
            .as_ref()
            .context("Trvalé úložiště není dostupné")?;
        let parent = p.parent().context("Adresář historie")?;
        std::fs::create_dir_all(parent)?;
        let mut f = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(f.as_file_mut(), &self.data)?;
        f.as_file_mut().flush()?;
        f.as_file().sync_all()?;
        anyhow::ensure!(
            f.as_file().metadata()?.len() <= MAX_FILE,
            "Historie překračuje limit"
        );
        f.persist(p).map_err(|e| e.error)?;
        Ok(())
    }
    fn save_warn(&mut self) {
        match self.save() {
            Ok(()) => self.warning = None,
            Err(e) => {
                if self.path.is_some() || self.warning.is_none() {
                    self.warning = Some(format!("Historii nelze uložit: {e:#}"));
                }
            }
        }
    }
    pub fn entries(&self) -> &[Entry] {
        &self.data.entries
    }
    pub fn review_required(&self) -> bool {
        self.data.review_required
    }
    pub fn acknowledge(&mut self) {
        if self.data.review_required {
            self.data.review_required = false;
            self.save_warn();
        }
    }
    pub fn thumbnails(&self) -> bool {
        self.data.thumbnails
    }
    pub fn set_thumbnails(&mut self, enabled: bool) {
        self.data.thumbnails = enabled;
        if !enabled {
            for e in &mut self.data.entries {
                e.thumbnail.clear();
            }
        }
        self.save_warn();
    }
    fn proof_path(&self, id: &str) -> Option<PathBuf> {
        if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        Some(
            self.path
                .as_ref()?
                .parent()?
                .join("print-proofs")
                .join(format!("{id}.png")),
        )
    }
    pub fn save_proofs(&self) -> bool {
        self.data.save_proofs
    }
    pub fn set_save_proofs(&mut self, value: bool) {
        self.data.save_proofs = value;
        if !value {
            let ids = self
                .data
                .entries
                .iter()
                .map(|e| e.id.clone())
                .collect::<Vec<_>>();
            for id in ids {
                if let Some(p) = self.proof_path(&id) {
                    let _ = std::fs::remove_file(p);
                }
            }
            for e in &mut self.data.entries {
                e.proof = false;
            }
        }
        self.save_warn();
    }
    fn write_proof(&self, id: &str, img: &RgbImage) -> Result<()> {
        let p = self.proof_path(id).context("Proof storage unavailable")?;
        anyhow::ensure!(
            img.width() <= 1600 && img.height() <= 1600 && img.width() > 0 && img.height() > 0,
            "Invalid proof dimensions"
        );
        let parent = p.parent().unwrap();
        std::fs::create_dir_all(parent)?;
        let mut f = tempfile::NamedTempFile::new_in(parent)?;
        use image::ImageEncoder;
        image::codecs::png::PngEncoder::new(f.as_file_mut()).write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )?;
        anyhow::ensure!(
            f.as_file().metadata()?.len() <= 8 * 1024 * 1024,
            "Proof too large"
        );
        f.persist(p).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn proof_bytes(&self, id: &str) -> Result<Vec<u8>> {
        let e = self
            .data
            .entries
            .iter()
            .find(|e| e.id == id && e.proof && e.outcome == Outcome::Printed)
            .context("No confirmed print raster")?;
        let p = self.proof_path(&e.id).context("Proof unavailable")?;
        use std::io::Read;
        let mut b = Vec::new();
        std::fs::File::open(p)?
            .take(8 * 1024 * 1024 + 1)
            .read_to_end(&mut b)?;
        anyhow::ensure!(b.len() <= 8 * 1024 * 1024, "Proof too large");
        Ok(b)
    }
    pub fn read_proof(&self, id: &str) -> Result<RgbImage> {
        let data = self.proof_bytes(id)?;
        let img = crate::photo::load_bytes(&data, "png")?;
        let e = self
            .data
            .entries
            .iter()
            .find(|e| e.id == id)
            .context("Unknown proof")?;
        anyhow::ensure!(
            img.dimensions() == (e.width, e.height),
            "Proof dimension mismatch"
        );
        Ok(img)
    }
    pub fn begin(
        &mut self,
        source: &str,
        model: &str,
        connection: &str,
        img: &RgbImage,
    ) -> Option<String> {
        let id = match identifier() {
            Ok(id) => id,
            Err(e) => {
                self.warning = Some(e.to_string());
                return None;
            }
        };
        let mut thumbnail = Vec::new();
        if self.data.thumbnails {
            let scale = 160.0 / (img.width().max(img.height()).max(1) as f32);
            let scale = scale.min(1.0);
            let t = image::imageops::thumbnail(
                img,
                (img.width() as f32 * scale).round().max(1.) as u32,
                (img.height() as f32 * scale).round().max(1.) as u32,
            );
            if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut thumbnail, 75)
                .encode_image(&t)
                .is_err()
                || thumbnail.len() > 32768
            {
                thumbnail.clear();
            }
        }
        let proof = self.data.save_proofs && self.write_proof(&id, img).is_ok();
        self.data.entries.insert(
            0,
            Entry {
                id: id.clone(),
                started: now(),
                finished: None,
                source: source.into(),
                model: model.into(),
                connection: connection.into(),
                width: img.width(),
                height: img.height(),
                outcome: Outcome::Printing,
                message: "Tisk předán workeru".into(),
                thumbnail,
                proof,
            },
        );
        for e in self.data.entries.iter().skip(LIMIT) {
            if let Some(p) = self.proof_path(&e.id) {
                let _ = std::fs::remove_file(p);
            }
        }
        self.data.entries.truncate(LIMIT);
        self.save_warn();
        Some(id)
    }
    pub fn finish(&mut self, id: &str, outcome: Outcome, message: &str) {
        if let Some(e) = self
            .data
            .entries
            .iter_mut()
            .find(|e| e.id == id && e.outcome == Outcome::Printing)
        {
            e.outcome = outcome;
            e.finished = Some(now());
            e.message = message.chars().take(1000).collect();
            if outcome == Outcome::Uncertain {
                self.data.review_required = true;
            }
            if outcome != Outcome::Printed {
                e.proof = false;
                if let Some(p) = self.proof_path(id) {
                    let _ = std::fs::remove_file(p);
                }
            }
            self.save_warn();
        }
    }
    pub fn clear(&mut self) {
        for e in self
            .data
            .entries
            .iter()
            .filter(|e| e.outcome != Outcome::Printing)
        {
            if let Some(p) = self.proof_path(&e.id) {
                let _ = std::fs::remove_file(p);
            }
        }
        self.data.entries.retain(|e| e.outcome == Outcome::Printing);
        self.save_warn();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_and_recovers_without_replay() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("history.json");
        let mut h = History::open(Some(p.clone()));
        let id = h
            .begin("desktop", "SP-3", "USB", &RgbImage::new(200, 100))
            .unwrap();
        assert!(h.warning.is_none());
        assert!(!h.entries()[0].thumbnail.is_empty());
        drop(h);
        let mut h = History::open(Some(p.clone()));
        assert_eq!(h.entries()[0].id, id);
        assert_eq!(h.entries()[0].outcome, Outcome::Uncertain);
        assert!(h.review_required());
        h.acknowledge();
        assert!(!h.review_required());
        h.set_thumbnails(false);
        assert!(h.entries()[0].thumbnail.is_empty());
        let id = h.begin("web", "SP-3", "USB", &RgbImage::new(1, 1)).unwrap();
        h.finish(&id, Outcome::Printed, "OK");
        drop(h);
        let mut h = History::open(Some(p));
        assert_eq!(h.entries()[0].outcome, Outcome::Printed);
        assert!(!h.review_required());
        h.clear();
        assert!(h.entries().is_empty());
    }
    #[test]
    fn corrupted_file_is_preserved() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("history.json");
        std::fs::write(&p, b"bad").unwrap();
        let mut h = History::open(Some(p.clone()));
        assert!(h.warning.is_some());
        h.begin("web", "SP-3", "USB", &RgbImage::new(1, 1));
        assert_eq!(std::fs::read(p).unwrap(), b"bad");
    }
}
/// Gregorian UTC date conversion; no OS locale dependency.
pub fn format_timestamp(seconds: u64) -> String {
    let days = (seconds / 86400).min(2_932_896) as i64;
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    format!(
        "{d:02}.{m:02}.{y} {:02}:{:02} UTC",
        seconds / 3600 % 24,
        seconds / 60 % 60
    )
}

#[cfg(test)]
#[test]
fn timestamp_known() {
    assert_eq!(format_timestamp(0), "01.01.1970 00:00 UTC");
    assert_eq!(format_timestamp(1709251200), "01.03.2024 00:00 UTC");
}
