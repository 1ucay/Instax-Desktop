//! Offline inspection only. No firmware write opcodes or automatic upgrades.
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    io::{Cursor, Read, Seek},
    path::Path,
};
use zip::ZipArchive;

pub struct Source {
    pub model: &'static str,
    pub url: &'static str,
    pub method: &'static str,
}
pub const SOURCES: &[Source] = &[
    Source {
        model: "SHARE SP-1/2/3",
        url: "https://www.instax.com/share/en/faq/a4_detail-1.html",
        method: "Oficiální aplikace SHARE; v APK 3.4.10 jsou dva obrazy SP-2/3.",
    },
    Source {
        model: "Mini Link",
        url: "https://www.instax.com/mini_link/en/support/faq/",
        method: "Oficiální aplikace Mini Link",
    },
    Source {
        model: "Mini Link 2",
        url: "https://www.instax.com/mini_link_2/en/support/",
        method: "Oficiální aplikace Mini Link",
    },
    Source {
        model: "Mini Link 3",
        url: "https://www.instax.com/mini_link_3/en/support/",
        method: "Oficiální aplikace Mini Link",
    },
    Source {
        model: "Mini Link+",
        url: "https://www.instax.com/mini_link_plus/en/support/",
        method: "Oficiální aplikace Mini Link",
    },
    Source {
        model: "Square Link",
        url: "https://www.instax.com/square_link/en/support/",
        method: "Oficiální aplikace Square Link",
    },
    Source {
        model: "Link WIDE",
        url: "https://www.instax.com/link_wide/en/support/faq/",
        method: "Oficiální aplikace Link WIDE",
    },
    Source {
        model: "Link WIDE 2",
        url: "https://www.instax.com/link_wide_2/en/support/faq/",
        method: "Oficiální aplikace Link WIDE",
    },
    Source {
        model: "Mini Evo",
        url: "https://www.instax.com/mini_evo/en/support/firmware/",
        method: "Veřejný firmware, popis změn; microSD nebo aplikace",
    },
    Source {
        model: "Mini Evo Cinema",
        url: "https://www.instax.com/mini_evo_cinema/en/support/firmware/",
        method: "Veřejný firmware, popis změn; microSD nebo aplikace",
    },
    Source {
        model: "WIDE Evo",
        url: "https://www.instax.com/wide_evo/en/support/firmware/",
        method: "Veřejný firmware, dvě varianty podle instalované verze",
    },
    Source {
        model: "Mini LiPlay+",
        url: "https://www.instax.com/mini_liplay_plus/en/support/firmware/",
        method: "Oficiální firmware a postup aktualizace",
    },
    Source {
        model: "Mini LiPlay",
        url: "https://www.instax.com/mini_liplay/en/support/firmware/",
        method: "Veřejný firmware, popis změn; microSD / dle verze aplikace",
    },
];
const BASE: u32 = 0x08020000;
const END: u32 = 0x08100000;
const MAX_HEX: u64 = 4 * 1024 * 1024;
fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
const SP2: &str = "ce4489ad4b70feab0a69c49b1d85b84b13dbe91b45bde26779bf7e69c1b5b8ac";
const SP3: &str = "f1f106cd4945330e849b23077117fd9c6c0412abd46dc317f5e44efd7e4ba3b6";
#[derive(Debug)]
pub struct Report {
    pub entry: String,
    pub bytes: usize,
    pub records: usize,
    pub sha_hex: String,
    pub sha_image: String,
    pub known_model: Option<&'static str>,
    pub first: u32,
    pub end: u32,
    pub simulation: Option<crate::share_update::Simulation>,
}
impl Report {
    pub fn text(&self) -> String {
        let mut text = format!(
            "{}\nReferenční shoda: {}\n{} datových bajtů · {} záznamů\nRozsah 0x{:08X}..0x{:08X} (konec nezahrnut)\nSHA-256 HEX: {}\nSHA-256 obrazu: {}\nVerze a podpis: neověřeny; pouze analýza, ne oprávnění k flashování.",
            self.entry,
            self.known_model.unwrap_or("neznámý obraz"),
            self.bytes,
            self.records,
            self.first,
            self.end,
            self.sha_hex,
            self.sha_image
        );
        if let Some(sim) = &self.simulation {
            text.push_str("\n\n");
            text.push_str(&sim.text());
        }
        text
    }
}
fn read_entry<R: Read + Seek>(z: &mut ZipArchive<R>, name: &str, limit: u64) -> Result<Vec<u8>> {
    let mut found = 0;
    for i in 0..z.len() {
        if z.by_index(i)?.name() == name {
            found += 1;
        }
    }
    ensure!(
        found == 1,
        "ZIP: očekávána právě jedna položka {name}, nalezeno {found}"
    );
    let f = z.by_name(name)?;
    ensure!(f.size() <= limit, "ZIP položka příliš velká");
    let mut out = Vec::new();
    f.take(limit + 1).read_to_end(&mut out)?;
    ensure!(out.len() as u64 <= limit, "ZIP limit překročen");
    Ok(out)
}
fn hex_byte(x: &[u8]) -> Result<u8> {
    fn digit(b: u8) -> Result<u8> {
        match b {
            b'0'..=b'9' => Ok(b - b'0'),
            b'A'..=b'F' => Ok(b - b'A' + 10),
            b'a'..=b'f' => Ok(b - b'a' + 10),
            _ => bail!("Neplatný HEX znak"),
        }
    }
    Ok(digit(x[0])? * 16 + digit(x[1])?)
}
pub fn inspect_hex(entry: String, raw: &[u8]) -> Result<Report> {
    decode_hex(entry, raw).map(|(report, _)| report)
}
fn decode_hex(entry: String, raw: &[u8]) -> Result<(Report, Vec<u8>)> {
    ensure!(raw.len() as u64 <= MAX_HEX, "HEX příliš velký");
    let mut image = vec![0xff; (END - BASE) as usize];
    let mut used = vec![false; image.len()];
    let mut upper = 0u32;
    let (mut records, mut bytes) = (0usize, 0usize);
    let (mut first, mut end) = (END, BASE);
    let mut eof = false;
    for (i, line) in std::str::from_utf8(raw)?.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        ensure!(!eof, "Data za EOF, řádek {}", i + 1);
        let l = line.as_bytes();
        ensure!(
            l.first() == Some(&b':') && l.len() >= 11 && l.len() <= 521 && l.len() % 2 == 1,
            "HEX formát řádku {}",
            i + 1
        );
        let r = l[1..]
            .chunks_exact(2)
            .map(hex_byte)
            .collect::<Result<Vec<_>>>()?;
        let n = r[0] as usize;
        ensure!(
            r.len() == n + 5 && r.iter().fold(0u8, |a, b| a.wrapping_add(*b)) == 0,
            "HEX délka/checksum řádku {}",
            i + 1
        );
        let addr = u16::from_be_bytes([r[1], r[2]]) as u32;
        let data = &r[4..4 + n];
        records += 1;
        match r[3] {
            0 => {
                ensure!(addr + n as u32 <= 0x10000, "Překročen 64KiB segment");
                let a = upper.checked_add(addr).context("HEX address overflow")?;
                let b = a.checked_add(n as u32).context("HEX end overflow")?;
                ensure!(
                    a >= BASE && b <= END,
                    "Adresa mimo analyzovaný SHARE rozsah"
                );
                let off = (a - BASE) as usize;
                ensure!(
                    !used[off..off + n].iter().any(|v| *v),
                    "Překrývající se HEX záznamy"
                );
                image[off..off + n].copy_from_slice(data);
                used[off..off + n].fill(true);
                if n > 0 {
                    first = first.min(a);
                    end = end.max(b);
                    bytes += n;
                }
            }
            1 => {
                ensure!(n == 0 && addr == 0, "Neplatný EOF");
                eof = true;
            }
            4 => {
                ensure!(n == 2 && addr == 0, "Neplatná extended linear address");
                upper = (u16::from_be_bytes([data[0], data[1]]) as u32) << 16;
            }
            5 => {
                ensure!(n == 4 && addr == 0, "Neplatná start linear address");
            }
            _ => bail!("Nepodporovaný typ HEX záznamu {}", r[3]),
        }
    }
    ensure!(eof && bytes > 0, "Chybí EOF nebo data");
    let sha_image = sha(&image);
    let known_model = match sha_image.as_str() {
        SP2 => Some("SP-2 (referenční APK 3.4.10)"),
        SP3 => Some("SP-3 (referenční APK 3.4.10)"),
        _ => None,
    };
    Ok((
        Report {
            entry,
            bytes,
            records,
            sha_hex: sha(raw),
            sha_image,
            known_model,
            first,
            end,
            simulation: None,
        },
        image,
    ))
}
/// Decode the known dense SHARE image for offline protocol simulation only.
#[cfg(any(windows, test))]
pub(crate) fn decode_bundled_share(raw: &[u8]) -> Result<(Report, Vec<u8>)> {
    let mut z = ZipArchive::new(Cursor::new(raw))?;
    let hex = read_entry(&mut z, "fwupdate/firmware.hex", MAX_HEX)?;
    let (report, image) = decode_hex("fwupdate/firmware.hex".into(), &hex)?;
    ensure!(
        report.first == BASE && report.end == END && report.bytes == image.len(),
        "SHARE image must be dense"
    );
    Ok((report, image))
}
pub fn inspect(path: &Path) -> Result<Vec<Report>> {
    let file = std::fs::File::open(path)?;
    ensure!(
        file.metadata()?.len() <= 128 * 1024 * 1024,
        "Soubor příliš velký"
    );
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ext == "hex" {
        let mut b = Vec::new();
        file.take(MAX_HEX + 1).read_to_end(&mut b)?;
        return Ok(vec![inspect_hex("Lokální HEX".into(), &b)?]);
    }
    inspect_archive(file, &ext)
}
pub fn inspect_bytes(raw: &[u8], ext: &str) -> Result<Vec<Report>> {
    if ext == "hex" {
        return Ok(vec![inspect_hex("HEX".into(), raw)?]);
    }
    inspect_archive(Cursor::new(raw), ext)
}
fn inspect_archive<R: Read + Seek>(file: R, ext: &str) -> Result<Vec<Report>> {
    let mut archive = ZipArchive::new(file)?;
    ensure!(archive.len() <= 100000, "Příliš mnoho ZIP položek");
    if ext == "apk" {
        let mut reports = Vec::new();
        for name in ["assets/fwupdate.zip", "assets/fwupdate_sp3.zip"] {
            if archive.file_names().any(|n| n == name) {
                let b = read_entry(&mut archive, name, MAX_HEX)?;
                let mut z = ZipArchive::new(Cursor::new(b))?;
                let h = read_entry(&mut z, "fwupdate/firmware.hex", MAX_HEX)?;
                reports.push(inspect_hex(name.into(), &h)?);
            }
        }
        ensure!(
            !reports.is_empty(),
            "APK neobsahuje známé SHARE firmware položky"
        );
        Ok(reports)
    } else if ext == "zip" {
        let h = read_entry(&mut archive, "fwupdate/firmware.hex", MAX_HEX)?;
        Ok(vec![inspect_hex("fwupdate/firmware.hex".into(), &h)?])
    } else {
        bail!("Podporované formáty: APK, ZIP, HEX (SHARE)")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checked_hex() {
        let h = b":020000040802F0\n:0100000001FE\n:00000001FF\n";
        let r = inspect_hex("test".into(), h).unwrap();
        assert_eq!(r.bytes, 1);
        assert_eq!(r.first, BASE);
        assert!(r.known_model.is_none());
        assert!(
            inspect_hex(
                "bad".into(),
                b":020000040802F0\n:0100000001FF\n:00000001FF\n"
            )
            .is_err()
        );
        assert!(
            inspect_hex(
                "overlap".into(),
                b":020000040802F0\n:0100000001FE\n:0100000001FE\n:00000001FF\n"
            )
            .is_err()
        );
        assert!(inspect_hex("no eof".into(), b":020000040802F0\n:0100000001FE\n").is_err());
    }
}

#[cfg(test)]
#[test]
fn inspect_memory_hex_and_zip() {
    use std::io::Write;
    let hex = b":020000040802F0\n:0100000001FE\n:00000001FF\n";
    let r = inspect_bytes(hex, "hex").unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].bytes, 1);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "fwupdate/firmware.hex",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(hex).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert_eq!(
        inspect_bytes(&bytes, "zip").unwrap()[0].sha_image,
        r[0].sha_image
    );
    assert!(inspect_bytes(b"not a zip", "zip").is_err());
}
