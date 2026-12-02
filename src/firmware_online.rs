//! Download public camera packages for offline research; never sends printer commands.
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};
pub const MAX: u64 = 256 * 1024 * 1024;
#[derive(Clone, Copy)]
pub struct Package {
    pub model: &'static str,
    pub version: &'static str,
    pub variant: &'static str,
    pub url: &'static str,
}
pub const PACKAGES: &[Package] = &[
    Package {
        model: "Mini Evo 2",
        version: "1.00",
        variant: "standard",
        url: "https://www.instax.com/mini_evo_2/assets/firmware/FPUPDATE.DAT",
    },
    Package {
        model: "Mini Evo",
        version: "1.09",
        variant: "standard",
        url: "https://www.instax.com/mini_evo/en/support/firmware/firmware.html",
    },
    Package {
        model: "Mini LiPlay",
        version: "3.09",
        variant: "standard",
        url: "https://www.instax.com/mini_liplay/en/support/firmware/firmware.html",
    },
    Package {
        model: "Mini Evo Cinema",
        version: "1.02",
        variant: "standard",
        url: "https://www.instax.com/mini_evo_cinema/assets/firmware/FPUPDATE.DAT",
    },
    Package {
        model: "WIDE Evo",
        version: "1.03",
        variant: "z 1.00",
        url: "https://www.instax.com/wide_evo/assets/firmware/Ver100/FPUPDATE.DAT",
    },
    Package {
        model: "WIDE Evo",
        version: "1.03",
        variant: "z 1.01 nebo novější",
        url: "https://www.instax.com/wide_evo/assets/firmware/Ver101/FPUPDATE.DAT",
    },
];
#[derive(Default)]
pub struct Progress {
    pub bytes: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}
fn allowed(u: &reqwest::Url) -> bool {
    u.scheme() == "https"
        && matches!(u.host_str(), Some("www.instax.com" | "instax.com"))
        && u.username().is_empty()
        && u.password().is_none()
        && u.port_or_known_default() == Some(443)
}
fn check_prefix(b: &[u8]) -> Result<()> {
    ensure!(!b.is_empty(), "Prázdný soubor");
    let prefix = String::from_utf8_lossy(&b[..b.len().min(512)])
        .trim_start_matches('\u{feff}')
        .trim_start()
        .to_ascii_lowercase();
    ensure!(
        !prefix.starts_with('<') && !prefix.starts_with('{') && !prefix.starts_with('['),
        "Server vrátil HTML/XML/JSON namísto binárního balíčku"
    );
    Ok(())
}
pub fn download(package: Package, dest: &Path, progress: &Progress) -> Result<String> {
    ensure!(
        PACKAGES.iter().any(|p| p.url == package.url),
        "Neznámý zdroj"
    );
    ensure!(!dest.exists(), "Cílový soubor již existuje");
    ensure!(
        !progress.cancel.load(Ordering::Relaxed),
        "Stahování zrušeno"
    );
    let url = reqwest::Url::parse(package.url)?;
    ensure!(allowed(&url), "Nepovolený zdroj");
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(300))
        .redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() >= 5 || !allowed(a.url()) {
                a.error("Nepovolené přesměrování firmware")
            } else {
                a.follow()
            }
        }))
        .user_agent("Instax-Desktop/0.2.5 (offline firmware research)")
        .build()?;
    let mut r = client
        .get(url)
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .send()?
        .error_for_status()?;
    ensure!(
        r.status() == reqwest::StatusCode::OK,
        "Neúplná HTTP odpověď"
    );
    if let Some(t) = r.headers().get(reqwest::header::CONTENT_TYPE) {
        let t = t.to_str()?.to_ascii_lowercase();
        ensure!(
            !t.contains("text/html") && !t.contains("json") && !t.contains("xml"),
            "Server nevrátil binární firmware: {t}"
        );
    }
    let expected = r.content_length();
    if let Some(n) = expected {
        ensure!((1..=MAX).contains(&n), "Nepovolená velikost: {n}");
        progress.total.store(n, Ordering::Relaxed);
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    let mut hash = Sha256::new();
    let mut count = 0u64;
    let mut buf = [0u8; 65536];
    let mut prefix = Vec::new();
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            bail!("Stahování zrušeno");
        }
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        ensure!(count <= MAX, "Překročen limit 256 MiB");
        if prefix.len() < 512 {
            prefix.extend_from_slice(&buf[..n.min(512 - prefix.len())]);
        }
        tmp.write_all(&buf[..n])?;
        hash.update(&buf[..n]);
        progress.bytes.store(count, Ordering::Relaxed);
    }
    check_prefix(&prefix)?;
    ensure!(
        expected.is_none_or(|n| n == count),
        "Nesouhlasí Content-Length"
    );
    ensure!(
        !progress.cancel.load(Ordering::Relaxed),
        "Stahování zrušeno"
    );
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(dest)
        .context("Nelze bezpečně uložit soubor")?;
    Ok(format!(
        "{} · katalogová verze {} · {}\n{}\n{} B\nSHA-256: {:x}\nZdroj: {}\nStaženo pro analýzu; podpis, obsah a kompatibilita nejsou ověřeny.",
        package.model,
        package.version,
        package.variant,
        dest.display(),
        count,
        hash.finalize(),
        package.url
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policy() {
        assert!(allowed(&reqwest::Url::parse(PACKAGES[0].url).unwrap()));
        for s in [
            "http://www.instax.com/",
            "https://www.instax.com.evil.test/",
            "https://www.instax.com:444/",
            "https://user@www.instax.com/",
        ] {
            assert!(!allowed(&reqwest::Url::parse(s).unwrap()));
        }
    }
    #[test]
    fn response() {
        assert!(check_prefix(b"  <!DOCTYPE html>").is_err());
        assert!(check_prefix(b"{error}").is_err());
        assert!(check_prefix(b"\x00\x01FPUPDATE").is_ok());
    }
}
