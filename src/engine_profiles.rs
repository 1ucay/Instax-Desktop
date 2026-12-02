//! Read-only research archive loader. No vendor binary execution or print path.
use crate::{fdia_parameters::Parameters, fdia_profile::Profile};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Cursor, Read, Seek},
    path::Path,
};
const PACKS: [(&str, &str); 3] = [
    (
        "MINILINK-7.1.1/data.zip",
        "92ea149e42135be40a5078ca22ff0747bf893fa8cf1072a6c93d98b61aba62d5",
    ),
    (
        "SQUARE-1.6.3/data.zip",
        "83e084b5f5a922c03045344bd4d0c0a5eb8ee45ee86caae959c96a1ed0b598af",
    ),
    (
        "WIDE-2.0.0/data.zip",
        "a0e895d1f809ce4320910eeb725e6045649bf7d9ec9a99f534b2c8fe6b7b6ce1",
    ),
];
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn read_bounded(mut f: impl Read, limit: usize) -> Result<Vec<u8>> {
    let mut b = Vec::new();
    (&mut f).take(limit as u64 + 1).read_to_end(&mut b)?;
    ensure!(b.len() <= limit, "Překročen limit velikosti");
    Ok(b)
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FileInfo {
    pub bytes: usize,
    pub sha256: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct PackInfo {
    pub model: String,
    pub sha256: String,
    pub files: BTreeMap<String, FileInfo>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub path: String,
    pub fields: BTreeMap<String, String>,
}
impl Preset {
    // Restricted scalar-only YAML subset matching the three audited profiles.
    // Reject unsupported syntax rather than silently treating general YAML as this subset.
    fn parse(path: String, bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes)?;
        let mut stack: Vec<String> = Vec::new();
        let mut fields = BTreeMap::new();
        let mut nodes = BTreeSet::new();
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let indent = line.bytes().take_while(|b| *b == b' ').count();
            ensure!(
                indent % 2 == 0 && indent / 2 <= stack.len() && !line.contains('\t'),
                "Neplatné odsazení YAML"
            );
            stack.truncate(indent / 2);
            let (key, value) = line[indent..]
                .split_once(':')
                .context("Chybí dvojtečka YAML")?;
            ensure!(
                !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                "Nepodporovaný klíč YAML"
            );
            stack.push(key.into());
            let full = stack.join(".");
            ensure!(nodes.insert(full.clone()), "Duplicitní klíč YAML");
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            ensure!(
                matches!(value, "true" | "false") || value.parse::<f64>().is_ok_and(f64::is_finite),
                "Nepodporovaná hodnota YAML"
            );
            fields.insert(full, value.into());
            stack.pop();
        }
        for key in [
            "setup.setupSwitch",
            "setup.awbLevel",
            "setup.aeLevel",
            "structure.sharpness.power",
        ] {
            ensure!(fields.contains_key(key), "Chybí {key}");
        }
        Ok(Self { path, fields })
    }
}
#[derive(Debug)]
pub struct Catalog {
    pub packs: Vec<PackInfo>,
    pub profiles: BTreeMap<String, Profile>,
    pub presets: Vec<Preset>,
    pub differences: Vec<String>,
    pub parameters: BTreeMap<String, Parameters>,
}
impl Catalog {
    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        ensure!(
            file.metadata()?.len() <= 24 * 1024 * 1024,
            "ZIP příliš velký"
        );
        Self::load_reader(file)
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 24 * 1024 * 1024, "ZIP příliš velký");
        Self::load_reader(Cursor::new(bytes))
    }
    fn load_reader(reader: impl Read + Seek) -> Result<Self> {
        let mut outer = zip::ZipArchive::new(reader)?;
        ensure!(outer.len() == 4, "Očekávány tři balíky a manifest");
        let mut names = BTreeSet::new();
        for i in 0..outer.len() {
            ensure!(
                names.insert(outer.by_index(i)?.name().to_owned()),
                "Duplicitní položka ZIP"
            );
        }
        ensure!(names.contains("manifest.json"), "Chybí manifest");
        let mut catalog = Self {
            packs: Vec::new(),
            profiles: BTreeMap::new(),
            presets: Vec::new(),
            differences: Vec::new(),
            parameters: BTreeMap::new(),
        };
        for (index, (name, expected)) in PACKS.into_iter().enumerate() {
            let bytes = read_bounded(outer.by_name(name)?, 6 * 1024 * 1024)?;
            let digest = hash(&bytes);
            ensure!(
                digest == expected,
                "SHA-256 balíku {name} nesouhlasí s auditovanou verzí"
            );
            let mut inner = zip::ZipArchive::new(Cursor::new(bytes))?;
            ensure!(inner.len() <= 150, "Příliš mnoho položek");
            let mut files = BTreeMap::new();
            let mut total = 0usize;
            let mut seen = BTreeSet::new();
            for i in 0..inner.len() {
                let mut member = inner.by_index(i)?;
                let key = member.name().to_owned();
                ensure!(seen.insert(key.clone()), "Duplicitní cesta");
                ensure!(
                    key.starts_with("data/")
                        && !key.contains('\\')
                        && !key.split('/').any(|p| p == ".." || p == "."),
                    "Neplatná cesta"
                );
                if member.is_dir() {
                    continue;
                }
                ensure!(member.size() <= 2 * 1024 * 1024, "Člen příliš velký");
                let b = read_bounded(&mut member, 2 * 1024 * 1024)?;
                ensure!(b.len() as u64 == member.size(), "Nesouhlasí velikost členu");
                total += b.len();
                ensure!(total <= 24 * 1024 * 1024, "Překročen limit rozbalených dat");
                files.insert(
                    key.clone(),
                    FileInfo {
                        bytes: b.len(),
                        sha256: hash(&b),
                    },
                );
                if index == 0 {
                    if key.ends_with(".prf") {
                        catalog.profiles.insert(
                            key.clone(),
                            Profile::parse(&b).map_err(|e| anyhow::anyhow!("{key}: {e}"))?,
                        );
                    }
                    if let Some(parameter) =
                        Parameters::parse(&key, &b).map_err(|e| anyhow::anyhow!("{key}: {e}"))?
                    {
                        catalog.parameters.insert(key.clone(), parameter);
                    }
                    if key.ends_with(".yml") {
                        catalog.presets.push(Preset::parse(key, b.as_slice())?);
                    }
                }
            }
            ensure!(files.len() == 97, "Neočekávaný počet souborů");
            catalog.packs.push(PackInfo {
                model: name.split('/').next().unwrap_or(name).into(),
                sha256: digest,
                files,
            });
        }
        let base = &catalog.packs[0].files;
        let all: BTreeSet<_> = catalog.packs.iter().flat_map(|p| p.files.keys()).collect();
        catalog.differences = all
            .into_iter()
            .filter(|k| {
                catalog
                    .packs
                    .iter()
                    .any(|p| p.files.get(*k) != base.get(*k))
            })
            .cloned()
            .collect();
        ensure!(
            !catalog
                .differences
                .iter()
                .any(|k| k.ends_with(".prf") || k.ends_with(".yml")),
            "Profily nejsou shodné"
        );
        ensure!(
            catalog.profiles.len() == 56
                && catalog.presets.len() == 3
                && catalog.parameters.len() == 8,
            "Neočekávaný počet profilů"
        );
        Ok(catalog)
    }
    pub fn lut_weights_verified(&self) -> bool {
        let a = self.parameters.get("data/Param/Setup/Dsc/lutw.dat");
        let b = self.parameters.get("data/Param/Setup/Dsc/lutw12.dat");
        matches!((a,b),(Some(a),Some(b)) if crate::fdia_parameters::verify_lut_weights(a,b))
    }
    /// Bounded research snapshot. Profiles stay in raw stored coordinates;
    /// graph samples do not imply a verified FDIA color-space mapping.
    pub fn research_report(&self) -> serde_json::Value {
        use crate::fdia_profile::Table;
        let profiles:Vec<_>=self.profiles.iter().map(|(path,p)|{
            let (dimensions,samples,scope)=match &p.table{
                Table::Curves(curves)=>(vec![3,curves[0].len()],curves.to_vec(),"Three stored u16 blocks; channel semantics unverified"),
                Table::Grid(g)=>{
                    let [a,b,c]=g.axes.each_ref().map(Vec::len);
                    let samples:Vec<Vec<u16>>=(0..3).map(|ch|(0..c).filter_map(|z|g.at(a/2,b/2,z).map(|v|v[ch])).collect()).collect();
                    (vec![a,b,c],samples,"Central stored nodes of axes 1/2, scan axis 3; not an RGB mapping")
                },
                Table::Opaque=>(Vec::new(),Vec::new(),"Metadata only"),
            };
            serde_json::json!({"path":path,"type":p.data_type,"name":p.data_name,"table":p.table.label(),"dimensions":dimensions,"samples":samples,"sample_scope":scope,"sections":p.sections})
        }).collect();
        let setup12:Vec<_>=self.parameters.iter().filter(|(path,_)|path.ends_with("/Setup12_10.dat")).map(|(path,p)|serde_json::json!({"path":path,"matches_exact_formula":crate::fdia_parameters::verify_setup12_to_10(p),"entries":12288})).collect();
        // Full stored DAT word curves are small and useful for offline numerical analysis.
        serde_json::json!({"scope":"offline research, no vendor algorithm equivalence","packs":self.packs,"differences":self.differences,"presets":self.presets,"profiles":profiles,"parameters":self.parameters,"setup12_10":setup12,"output10_8":crate::fdia_render::curve_audit(self),"lut_weights_verified":self.lut_weights_verified(),"setup12_10_formula":"min(1023, floor(max(0, v - 256) / 2)); raw 12-bit input, pipeline position unverified"})
    }
    pub fn report(&self) -> Result<String> {
        let profiles:Vec<_>=self.profiles.iter().map(|(path,p)|serde_json::json!({"path":path,"type":p.data_type,"name":p.data_name,"table":p.table.label(),"sections":p.sections})).collect();
        Ok(serde_json::to_string_pretty(
            &serde_json::json!({"scope":"offline metadata; no vendor algorithm equivalence","packs":self.packs,"differences":self.differences,"presets":self.presets,"profiles":profiles,"parameter_paths":self.parameters.keys().collect::<Vec<_>>(),"awb":self.parameters.get("data/Param/Setup/Dsc/Awb.dat"),"output10_8":crate::fdia_render::curve_audit(self),"lut_weights_verified":self.lut_weights_verified()}),
        )?)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn yaml_subset() {
        let text=b"setup:\n  setupSwitch: true\n  awbLevel: 100\n  aeLevel: 100\nstructure:\n  sharpness:\n    power: 35\n";
        let p = Preset::parse("test".into(), text).unwrap();
        assert_eq!(p.fields["structure.sharpness.power"], "35");
        assert!(Preset::parse("x".into(), b"a: [1,2]").is_err());
        assert!(Preset::parse("x".into(), b"a: 1\na: 2").is_err());
    }
    #[test]
    fn supplied_profiles() {
        let Some(path) = std::env::var_os("INSTAX_TEST_PROFILES") else {
            return;
        };
        let c = Catalog::load(Path::new(&path)).unwrap();
        assert_eq!(c.profiles.len(), 56);
        assert_eq!(c.parameters.len(), 8);
        assert!(c.lut_weights_verified());
        assert!(matches!(
            c.parameters.get("data/Param/Setup/Dsc/Awb.dat"),
            Some(Parameters::Awb {
                formula_matches: true,
                ..
            })
        ));
        assert_eq!(
            c.differences,
            vec!["data/AipLicense.slic", "data/ffaipii.ini"]
        );
        assert_eq!(
            c.profiles
                .values()
                .filter(|p| p.table.label() == "3D")
                .count(),
            26
        );
        assert_eq!(
            c.profiles
                .values()
                .filter(|p| p.table.label() == "1D")
                .count(),
            19
        );
        assert!(c.report().is_ok());
        let data = std::fs::read(path).unwrap();
        let mem = Catalog::from_bytes(&data).unwrap();
        let r = mem.research_report();
        assert_eq!(r["profiles"].as_array().unwrap().len(), 56);
        assert_eq!(r["parameters"].as_object().unwrap().len(), 7);
        assert_eq!(r["setup12_10"].as_array().unwrap().len(), 2);
        assert!(
            r["setup12_10"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["matches_exact_formula"] == true)
        );
        assert!(
            r["profiles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["table"] == "3D" && p["samples"].as_array().unwrap().len() == 3)
        );
        assert!(Catalog::from_bytes(b"not a zip").is_err());
    }
}
