//! External firmware archive verified against the build-pinned manifest.
use serde::Deserialize;
use sha2::{Digest, Sha256};

const MAX_ARCHIVE: u64 = 64 * 1024 * 1024;
fn archive_path() -> anyhow::Result<std::path::PathBuf> {
    #[cfg(test)]
    {
        Ok(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/firmware/firmware.zip"))
    }
    #[cfg(not(test))]
    {
        let exe = std::env::current_exe()?;
        Ok(exe
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Executable directory unavailable"))?
            .join("firmware")
            .join("firmware.zip"))
    }
}
pub fn available() -> bool {
    archive_path()
        .ok()
        .and_then(|p| std::fs::metadata(p).ok())
        .is_some_and(|m| m.is_file() && m.len() > 0 && m.len() <= MAX_ARCHIVE)
}
pub fn verified_zip() -> anyhow::Result<Vec<u8>> {
    use anyhow::{Context, ensure};
    use std::io::Read;
    let path = archive_path()?;
    let file = std::fs::File::open(&path)
        .with_context(|| format!("Firmware package missing or unreadable: {}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(MAX_ARCHIVE + 1).read_to_end(&mut bytes)?;
    ensure!(
        (bytes.len() as u64) <= MAX_ARCHIVE,
        "Firmware archive too large"
    );
    verify_bytes(&bytes)?;
    Ok(bytes)
}
const MANIFEST: &str = include_str!("../assets/firmware/manifest.json");
#[derive(Deserialize)]
pub struct Entry {
    pub model: String,
    pub variant: String,
    pub version: String,
    pub path: String,
    pub bytes: usize,
    pub sha256: String,
    pub flash_supported: bool,
}
#[derive(Deserialize)]
pub struct Catalog {
    pub schema_version: u32,
    pub flash_supported: bool,
    pub files: Vec<Entry>,
}
pub fn catalog() -> &'static Catalog {
    static CATALOG: std::sync::OnceLock<Catalog> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(MANIFEST).expect("embedded firmware manifest"))
}
pub fn metadata() -> serde_json::Value {
    let mut value: serde_json::Value =
        serde_json::from_str(MANIFEST).expect("embedded firmware manifest");
    value["available"] = serde_json::json!(available());
    value
}
/// Integrity against the pinned manifest, not authenticity.
fn verify_bytes(bytes: &[u8]) -> anyhow::Result<()> {
    use anyhow::ensure;
    use std::{
        collections::BTreeSet,
        io::{Cursor, Read},
    };
    let c = catalog();
    ensure!(
        c.schema_version == 1 && !c.flash_supported,
        "Unsupported firmware manifest"
    );
    let mut z = zip::ZipArchive::new(Cursor::new(bytes))?;
    ensure!(z.len() == c.files.len() + 1, "Unexpected ZIP entries");
    let mut manifest = String::new();
    let f = z.by_name("manifest.json")?;
    ensure!(f.size() == MANIFEST.len() as u64, "Manifest size mismatch");
    f.take(MANIFEST.len() as u64 + 1)
        .read_to_string(&mut manifest)?;
    ensure!(manifest == MANIFEST, "Manifest mismatch");
    let mut paths = BTreeSet::new();
    for e in &c.files {
        ensure!(
            !e.flash_supported && paths.insert(&e.path),
            "Unexpected duplicate or flash capability"
        );
        let f = z.by_name(&e.path)?;
        ensure!(
            f.size() == e.bytes as u64 && e.bytes <= 32 * 1024 * 1024,
            "Firmware size mismatch"
        );
        let mut bytes = Vec::new();
        f.take(e.bytes as u64 + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() == e.bytes, "Firmware decoded size mismatch");
        ensure!(
            format!("{:x}", Sha256::digest(&bytes)) == e.sha256,
            "Firmware hash mismatch: {}",
            e.path
        );
    }
    Ok(())
}
/// Inspect the exact bundled SHARE asset using the existing offline parser.
/// No device connection, write, or version inference is involved.
pub(crate) fn load_share(model: &str) -> anyhow::Result<(crate::firmware::Report, Vec<u8>)> {
    use anyhow::{Context, ensure};
    use std::io::{Cursor, Read};
    let (path, expected) = match model {
        "SP-2" => (
            "SP-2/SHARE/unknown/fwupdate.zip",
            "ce4489ad4b70feab0a69c49b1d85b84b13dbe91b45bde26779bf7e69c1b5b8ac",
        ),
        "SP-3" => (
            "SP-3/SHARE/unknown/fwupdate_sp3.zip",
            "f1f106cd4945330e849b23077117fd9c6c0412abd46dc317f5e44efd7e4ba3b6",
        ),
        _ => anyhow::bail!("Unsupported SHARE model"),
    };
    let bytes = verified_zip()?;
    let entry = catalog()
        .files
        .iter()
        .find(|e| e.path == path && e.model == model && e.variant == "SHARE")
        .context("SHARE asset missing")?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut data = Vec::new();
    archive
        .by_name(path)?
        .take(entry.bytes as u64 + 1)
        .read_to_end(&mut data)?;
    ensure!(
        data.len() == entry.bytes && format!("{:x}", Sha256::digest(&data)) == entry.sha256,
        "SHARE container mismatch"
    );
    let (report, image) = crate::firmware::decode_bundled_share(&data)?;
    ensure!(
        report.sha_image == expected,
        "SHARE reference image mismatch"
    );
    Ok((report, image))
}
pub fn inspect_share(model: &str) -> anyhow::Result<Vec<crate::firmware::Report>> {
    let (mut report, image) = load_share(model)?;
    report.simulation = Some(crate::share_update::simulate(model, &image)?);
    Ok(vec![report])
}

#[cfg(test)]
#[test]
fn external_bundle_integrity() {
    assert!(available());
    let bytes = verified_zip().unwrap();
    assert!(verify_bytes(&[]).is_err());
    assert!(verify_bytes(&bytes[..100]).is_err());
    assert!(!catalog().files.is_empty());
}

#[cfg(test)]
#[test]
fn external_share_reference_images() {
    for model in ["SP-2", "SP-3"] {
        let reports = inspect_share(model).unwrap();
        assert_eq!(reports[0].bytes, 917_504);
        assert_eq!(reports[0].records, 57_363);
        assert_eq!(reports[0].first, 0x08020000);
        assert_eq!(reports[0].end, 0x08100000);
        assert!(reports[0].known_model.unwrap().starts_with(model));
    }
    assert!(inspect_share("Mini Link 3").is_err());
}
