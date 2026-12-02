//! Experimental SHARE update coordinator. Model/version policy is based on the
//! supplied 3.4.10 APK's XML resources, not a hardware compatibility guarantee.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::PathBuf};

pub const ENABLE_ENV: &str = "INSTAX_EXPERIMENTAL_SHARE_UPDATE";
pub fn enabled() -> bool {
    std::env::var(ENABLE_ENV).as_deref() == Ok("1")
}
pub fn target_version(model: &str) -> Option<u16> {
    match model {
        "SP-2" => Some(0x0121),
        "SP-3" => Some(0x0102),
        _ => None,
    }
}
pub fn version(v: u16) -> String {
    format!("{:02X}.{:02X}", v >> 8, v & 255)
}
/// USB SP-3 uses the same read-only SHARE frames, but USB firmware programming
/// and restart have not been established. Keep the two capabilities independent.
pub fn read_supported(model: &str, connection: &str) -> bool {
    target_version(model).is_some()
        && (connection.starts_with("Wi-Fi") || (model == "SP-3" && connection.starts_with("USB")))
}
pub fn write_supported(model: &str, connection: &str) -> bool {
    target_version(model).is_some() && connection.starts_with("Wi-Fi")
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionState {
    Unknown,
    NoPackage,
    Older,
    Current,
    Newer,
}
pub fn parse_version(s: &str) -> Option<u16> {
    let (a, b) = s.split_once('.')?;
    if a.len() != 2 || b.len() != 2 || !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some((u16::from_str_radix(a, 16).ok()? << 8) | u16::from_str_radix(b, 16).ok()?)
}
pub fn version_state(model: &str, installed: &str) -> VersionState {
    let Some(target) = target_version(model) else {
        return VersionState::NoPackage;
    };
    let Some(installed) = parse_version(installed) else {
        return VersionState::Unknown;
    };
    match installed.cmp(&target) {
        std::cmp::Ordering::Less => VersionState::Older,
        std::cmp::Ordering::Equal => VersionState::Current,
        std::cmp::Ordering::Greater => VersionState::Newer,
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counters {
    pub rewrite_num: u16,
    pub not_write: u8,
    pub retry_num: u8,
    pub program_no: u16,
}
impl Counters {
    pub fn parse(b: &[u8]) -> Result<Self> {
        ensure!(b.len() >= 6, "Incomplete C6 payload");
        Ok(Self {
            rewrite_num: u16::from_be_bytes([b[0], b[1]]),
            not_write: b[2],
            retry_num: b[3],
            program_no: u16::from_be_bytes([b[4], b[5]]),
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub model: String,
    pub connection: String,
    pub installed: u16,
    pub target: u16,
    pub hardware: u16,
    pub battery_level: u8,
    pub charging: bool,
    pub ejecting: bool,
    pub baseline: Counters,
    pub image_sha256: String,
}
impl Plan {
    pub fn check(&self) -> Result<()> {
        ensure!(
            write_supported(&self.model, &self.connection),
            "USB firmware programming is not verified; experimental writes are Wi-Fi only"
        );
        ensure!(
            target_version(&self.model) == Some(self.target),
            "Unsupported model or target"
        );
        ensure!(
            self.installed >= 0x0100 && self.installed < self.target,
            "Only a newer bundled 1.xx release is allowed; no downgrade or reinstall"
        );
        ensure!(
            self.hardware != 0 && self.hardware != 0xffff,
            "Hardware version missing or unknown"
        );
        ensure!(
            self.battery_level == 3 && !self.ejecting,
            "Full battery and idle mechanism required"
        );
        Ok(())
    }
    pub fn matches(&self, fresh: &Self) -> bool {
        self.model == fresh.model
            && self.connection == fresh.connection
            && self.installed == fresh.installed
            && self.target == fresh.target
            && self.hardware == fresh.hardware
            && self.baseline == fresh.baseline
            && self.image_sha256 == fresh.image_sha256
    }
    pub fn text(&self) -> String {
        format!(
            "{} | {}\nFW {} → {} | HW {} | Battery {}/3 | Charging {}\nSHA-256 {}\nC6 before: {:?}\n{}\nExperimental; vendor hardware compatibility and restart behavior are not physically verified.",
            self.model,
            self.connection,
            version(self.installed),
            version(self.target),
            version(self.hardware),
            self.battery_level,
            self.charging,
            self.image_sha256,
            self.baseline,
            self.check().map_or_else(
                |e| format!("Blocked: {e}"),
                |_| "Preflight conditions passed".into()
            )
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub plan: Plan,
    pub program_no: Option<u16>,
}
fn path() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA unavailable")?)
            .join("Instax Desktop")
            .join("share-update-pending.json"),
    )
}
/// Fail closed on an unreadable marker; no periodic disk writes.
pub fn pending() -> bool {
    path().map_or(true, |p| match std::fs::metadata(p) {
        Ok(_) => true,
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    })
}
pub fn load() -> Result<Pending> {
    let p = path()?;
    ensure!(
        std::fs::metadata(&p)?.len() <= 16384,
        "Invalid pending firmware journal"
    );
    Ok(serde_json::from_slice(&std::fs::read(p)?)?)
}
fn start_at(path: &std::path::Path, value: &Pending) -> Result<()> {
    std::fs::create_dir_all(path.parent().context("Journal directory")?)?;
    // create_new is the exclusive update reservation, before any mutation.
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    serde_json::to_writer(&mut f, value)?;
    f.flush()?;
    f.sync_all()?;
    Ok(())
}
pub fn start(plan: Plan) -> Result<()> {
    start_at(
        &path()?,
        &Pending {
            plan,
            program_no: None,
        },
    )
}
pub fn record_program(number: u16) -> Result<()> {
    let p = path()?;
    let mut pending = load()?;
    pending.program_no = Some(number);
    let mut f = tempfile::NamedTempFile::new_in(p.parent().context("Journal directory")?)?;
    serde_json::to_writer(f.as_file_mut(), &pending)?;
    f.as_file_mut().flush()?;
    f.as_file().sync_all()?;
    f.persist(p).map_err(|e| e.error)?;
    Ok(())
}
pub fn confirm_result(p: &Pending, fresh: &Plan) -> Result<()> {
    ensure!(
        fresh.model == p.plan.model
            && fresh.connection == p.plan.connection
            && fresh.hardware == p.plan.hardware,
        "Printer identity changed"
    );
    ensure!(
        fresh.installed == p.plan.target,
        "Target firmware version not confirmed"
    );
    let n = p
        .program_no
        .context("No confirmed A7 program number; manual manufacturer recovery required")?;
    ensure!(
        n != p.plan.baseline.program_no && fresh.baseline.program_no == n,
        "New program number not confirmed"
    );
    ensure!(
        fresh.baseline.not_write == 0,
        "C6 NotWrite is nonzero; manual review required"
    );
    Ok(())
}
pub fn clear_verified(fresh: &Plan) -> Result<()> {
    let p = load()?;
    confirm_result(&p, fresh)?;
    std::fs::remove_file(path()?)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Plan {
        Plan {
            model: "SP-3".into(),
            connection: "Wi-Fi · 192.168.0.251:8080".into(),
            installed: 0x0100,
            target: 0x0102,
            hardware: 1,
            battery_level: 3,
            charging: false,
            ejecting: false,
            baseline: Counters {
                rewrite_num: 1,
                not_write: 0,
                retry_num: 0,
                program_no: 7,
            },
            image_sha256: "fixture".into(),
        }
    }
    #[test]
    fn usb_read_is_not_write() {
        let mut p = plan();
        p.connection = "USB · COM5".into();
        assert!(read_supported(&p.model, &p.connection));
        assert!(!write_supported(&p.model, &p.connection));
        assert!(p.check().is_err());
        assert!(!read_supported("SP-2", &p.connection));
        assert!(!read_supported("SP-3", "Bluetooth LE"));
    }
    #[test]
    fn local_version_comparison() {
        use VersionState::*;
        assert_eq!(version_state("SP-3", "01.00"), Older);
        assert_eq!(version_state("SP-3", "01.02"), Current);
        assert_eq!(version_state("SP-3", "01.03"), Newer);
        assert_eq!(version_state("SP-2", "01.0F"), Older);
        assert_eq!(version_state("SP-3", "?"), Unknown);
        assert_eq!(version_state("Mini Link 3", "01.02"), NoPackage);
        assert_eq!(parse_version("01.0A"), Some(0x010a));
        assert_eq!(parse_version("01.002"), None);
    }
    #[test]
    fn preflight_policy() {
        let p = plan();
        assert!(p.check().is_ok());
        let mut q = p.clone();
        q.installed = 0x0102;
        assert!(q.check().is_err());
        q.installed = 0x0103;
        assert!(q.check().is_err());
        q = p.clone();
        q.battery_level = 2;
        assert!(q.check().is_err());
        q = p.clone();
        q.hardware = 0;
        assert!(q.check().is_err());
        q = p.clone();
        q.model = "SP-2".into();
        assert!(q.check().is_err());
    }
    #[test]
    fn journal_never_overwrites_pending() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("pending.json");
        let p = Pending {
            plan: plan(),
            program_no: None,
        };
        start_at(&f, &p).unwrap();
        assert!(start_at(&f, &p).is_err());
        assert!(serde_json::from_slice::<Pending>(&std::fs::read(f).unwrap()).is_ok());
    }
    #[test]
    fn verification_requires_fresh_program_and_version() {
        let p = Pending {
            plan: plan(),
            program_no: Some(8),
        };
        let mut q = p.plan.clone();
        assert!(confirm_result(&p, &q).is_err());
        q.installed = q.target;
        assert!(confirm_result(&p, &q).is_err());
        q.baseline.program_no = 8;
        assert!(confirm_result(&p, &q).is_ok());
        q.hardware = 2;
        assert!(confirm_result(&p, &q).is_err());
        q.hardware = 1;
        q.baseline.not_write = 1;
        assert!(confirm_result(&p, &q).is_err());
    }
}
