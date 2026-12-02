//! Bounded offline inventory for unknown APK/ZIP/XAPK/DAT. Candidate names are not proof of firmware.
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read, path::Path};
// Exact file hashes from NEW-MODELS-EVIDENCE.json, not signature or flash validation.
const NEW_MODELS: &[(&str, &str)] = &[
    (
        "8503723303489b28763f417194db6dd9e780378f41321e356719d615f856ed79",
        "Link WIDE · STM · 01.01",
    ),
    (
        "4bd399c6a4477fff83bca961724033a7bb594a178f6d6bff816fd4c5ee9bb63f",
        "Mini Link+ · STM · 01.00",
    ),
    (
        "9dd80bb78106df3b5e247b1597a07735c99d322bb054280267dfbb4ba580675b",
        "Mini Link 3 · STM · 01.02",
    ),
    (
        "81de808fe0a0fa58f6b3426365848fda68de8a5e6792da4ec758fca36ad7e724",
        "Mini Link 3 · RX · 01.02",
    ),
    (
        "16187d3f6434e3157b7ca42e919ddb505dc4bdba3527d21ad408f43291519bb4",
        "Link WIDE 2 · SUNP BURN FILE",
    ),
    (
        "9f6e1315e7d822bb8810e34ae691ffa93138043d8d6240ce378bd20d43ddac94",
        "Square Link · SUNP BURN FILE",
    ),
];
fn reference_note(hash: &str) -> Option<&'static str> {
    NEW_MODELS
        .iter()
        .find(|(h, _)| *h == hash)
        .map(|(_, label)| *label)
}
fn format_reference(hash: &str) -> String {
    reference_note(hash).map_or_else(String::new, |label| {
        format!(" · referenční shoda: {label} (podpis neověřen)")
    })
}
const MAX_FILE: u64 = 1024 * 1024 * 1024;
const MAX_ENTRY: u64 = 64 * 1024 * 1024;
fn hash_reader(mut r: impl Read, limit: u64) -> Result<(u64, String)> {
    let mut h = Sha256::new();
    let mut buf = [0; 65536];
    let mut n = 0;
    loop {
        let k = r.read(&mut buf)?;
        if k == 0 {
            break;
        }
        n += k as u64;
        ensure!(n <= limit, "Překročen limit analýzy");
        h.update(&buf[..k]);
    }
    Ok((n, format!("{:x}", h.finalize())))
}
fn candidate(name: &str) -> bool {
    let s = name.to_ascii_lowercase();
    !s.ends_with('/')
        && (s.contains("firmware")
            || s.contains("fwupdate")
            || s.contains("fpupdate")
            || s.contains("fw_update")
            || s.ends_with(".hex")
            || s.ends_with(".dfu")
            || ((s.starts_with("assets/fw/") || s.contains("/assets/fw/"))
                && (s.ends_with(".bin") || s.ends_with(".cfg") || s.ends_with(".rcfg"))))
}
fn url_hints(b: &[u8]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for raw in b.split(|c| !(0x21..=0x7e).contains(c)) {
        if raw.len() > 4096 {
            continue;
        }
        let Ok(s) = std::str::from_utf8(raw) else {
            continue;
        };
        for (start, _) in s.match_indices("https://") {
            let url = s[start..]
                .split(['"', '\'', '<', '>', '\\', '?', '#'])
                .next()
                .unwrap_or_default();
            let lower = url.to_ascii_lowercase();
            if lower.contains("firmware")
                || lower.contains("fwupdate")
                || lower.contains("fpupdate")
                || lower.starts_with("https://api-minilink.instax.com/")
                || lower.starts_with("https://api-minilink.instax.cn/")
            {
                if url.len() <= 512 && out.len() < 100 {
                    out.insert(url.into());
                }
            }
        }
    }
    out
}
// Read the actual manifest package attribute, not a filename or arbitrary DEX string.
fn u16at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize)
}
fn u32at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize)
}
fn len8(b: &[u8], p: &mut usize) -> Option<usize> {
    let a = *b.get(*p)? as usize;
    *p += 1;
    if a & 128 == 0 {
        Some(a)
    } else {
        let c = *b.get(*p)? as usize;
        *p += 1;
        Some(((a & 127) << 8) | c)
    }
}
fn pool_string(b: &[u8], i: usize) -> Option<String> {
    let count = u32at(b, 8)?;
    if i >= count {
        return None;
    }
    let header = u16at(b, 2)?;
    let start = u32at(b, 20)?;
    let pos = start.checked_add(u32at(b, header.checked_add(i.checked_mul(4)?)?)?)?;
    let mut p = pos;
    if u32at(b, 16)? & 256 != 0 {
        len8(b, &mut p)?;
        let n = len8(b, &mut p)?;
        Some(
            std::str::from_utf8(b.get(p..p.checked_add(n)?)?)
                .ok()?
                .to_owned(),
        )
    } else {
        let a = u16at(b, p)?;
        p += 2;
        let n = if a & 0x8000 != 0 {
            let c = u16at(b, p)?;
            p += 2;
            ((a & 0x7fff) << 16) | c
        } else {
            a
        };
        let raw = b.get(p..p.checked_add(n.checked_mul(2)?)?)?;
        String::from_utf16(
            &raw.chunks_exact(2)
                .map(|v| u16::from_le_bytes([v[0], v[1]]))
                .collect::<Vec<_>>(),
        )
        .ok()
    }
}
fn manifest_package(b: &[u8]) -> Option<String> {
    if u16at(b, 0)? != 3 {
        return None;
    }
    let end = u32at(b, 4)?;
    if end > b.len() {
        return None;
    }
    let mut at = u16at(b, 2)?;
    if at < 8 {
        return None;
    }
    let mut pool = None;
    while at < end {
        let kind = u16at(b, at)?;
        let header = u16at(b, at + 2)?;
        let size = u32at(b, at + 4)?;
        if size < 8 || header < 8 || header > size || at.checked_add(size)? > end {
            return None;
        }
        let c = b.get(at..at + size)?;
        if kind == 1 {
            pool = Some(c);
        } else if kind == 0x102 {
            let p = pool?;
            if pool_string(p, u32at(c, 20)?)?.as_str() == "manifest" {
                let base = 16usize.checked_add(u16at(c, 24)?)?;
                let stride = u16at(c, 26)?;
                let count = u16at(c, 28)?;
                if stride < 20 {
                    return None;
                }
                for i in 0..count {
                    let a = base.checked_add(i.checked_mul(stride)?)?;
                    if pool_string(p, u32at(c, a + 4)?)?.as_str() == "package" {
                        let raw = u32at(c, a + 8)?;
                        let index = if raw == 0xffffffff {
                            if *c.get(a + 15)? != 3 {
                                return None;
                            }
                            u32at(c, a + 16)?
                        } else {
                            raw
                        };
                        return pool_string(p, index);
                    }
                }
                return None;
            }
        }
        at += size;
    }
    None
}
fn manifest_note(package: &str) -> String {
    let lower = package.to_ascii_lowercase();
    if lower.starts_with("com.fujifilm.") {
        format!("Android package: {package} (název odpovídá Fujifilm; podpis nebyl ověřen)\n")
    } else {
        format!(
            "Android package: {package} — POZOR: nejde o očekávaný balíček Fujifilm. Může jít o instalátor obchodu.\n"
        )
    }
}
pub fn inspect(path: &Path) -> Result<String> {
    let f = std::fs::File::open(path)?;
    ensure!(f.metadata()?.len() <= MAX_FILE, "Soubor přesahuje 1 GiB");
    let (n, hash) = hash_reader(&f, MAX_FILE)?;
    let mut out = format!("{}\n{} B\nSHA-256: {}\n", path.display(), n, hash);
    if let Some(label) = reference_note(&hash) {
        out.push_str(&format!("Referenční shoda: {label} (podpis neověřen)\n"));
    }
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "apk" | "zip" | "xapk" | "apks" | "apkm") {
        let mut f = std::fs::File::open(path)?;
        let mut b = [0; 64];
        let n = f.read(&mut b)?;
        if b[..n].starts_with(b"\xf0\x11SUNP BURN FILE") {
            out.push_str(
                "Kontejner: SUNP BURN FILE (identifikace hlavičky, nikoli validace obsahu).\n",
            );
        }
        out.push_str(&format!("Prvních {n} bajtů: {:02X?}\nPouze statický inventář; podpis, kompatibilita a instalovaná verze nejsou ověřeny.",&b[..n]));
        return Ok(out);
    }
    let mut z = zip::ZipArchive::new(std::fs::File::open(path)?)?;
    ensure!(z.len() <= 100000, "Příliš mnoho položek");
    out.push_str(&format!("ZIP položek: {}\n", z.len()));
    if let Ok(mut manifest) = z.by_name("AndroidManifest.xml") {
        let mut b = Vec::new();
        if manifest.size() <= 4 * 1024 * 1024 {
            (&mut manifest)
                .take(4 * 1024 * 1024 + 1)
                .read_to_end(&mut b)?;
            if b.len() <= 4 * 1024 * 1024 {
                if let Some(package) = manifest_package(&b) {
                    out.push_str(&manifest_note(&package));
                } else {
                    out.push_str("Android package: nelze přečíst binární manifest.\n");
                }
            }
        }
    }
    let mut found = 0;
    let mut budget = 128 * 1024 * 1024u64;
    let mut urls = BTreeSet::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let name = f.name().to_owned();
        let size = f.size();
        if candidate(&name) || name.to_ascii_lowercase().ends_with(".apk") {
            if found < 200 {
                out.push_str(&format!("Kandidát: {name:?} · {size} B"));
                if size <= MAX_ENTRY && size <= budget {
                    let (n, h) = hash_reader((&mut f).take(MAX_ENTRY + 1), MAX_ENTRY)?;
                    budget = budget.saturating_sub(n);
                    out.push_str(&format!(" · SHA-256 {h}"));
                    out.push_str(&format_reference(&h));
                }
                out.push('\n');
            }
            found += 1;
            continue;
        }
        if name
            .rsplit('/')
            .next()
            .is_some_and(|n| n.starts_with("classes") && n.ends_with(".dex"))
            && size <= MAX_ENTRY
            && size <= budget
        {
            let mut b = Vec::new();
            (&mut f).take(MAX_ENTRY + 1).read_to_end(&mut b)?;
            ensure!(b.len() as u64 <= MAX_ENTRY, "DEX limit");
            budget = budget.saturating_sub(b.len() as u64);
            urls.extend(url_hints(&b));
        }
    }
    out.push_str(&format!("Kandidátů podle názvu: {found} (max. 200 zobrazeno)\nURL řetězce z DEX (neověřené; bez query/fragmentu; neotevírají se automaticky):\n"));
    for u in urls.iter().take(100) {
        out.push_str(u);
        out.push('\n');
    }
    out.push_str("Vnořené APK nejsou automaticky rozbaleny. Absence kandidátů neznamená absenci firmware. Žádné soubory nebyly spuštěny ani zapsány do zařízení.");
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hints() {
        let h = url_hints(
            b"\0https://www.instax.com/firmware/a?token=secret\0https://example.com/image\0",
        );
        assert_eq!(
            h.into_iter().collect::<Vec<_>>(),
            ["https://www.instax.com/firmware/a"]
        );
        assert!(candidate("assets/fwupdate.zip"));
        assert!(!candidate("assets/photo.jpg"));
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;
    #[test]
    fn malformed_manifest() {
        for n in 0..128 {
            assert!(manifest_package(&vec![0; n]).is_none());
        }
        assert!(manifest_note("com.uptodown").contains("POZOR"));
        assert!(manifest_note("com.fujifilm.instaxminiLink").contains("podpis nebyl ověřen"));
    }
    #[test]
    fn utf8_pool() {
        let mut b = vec![0u8; 40];
        b[2..4].copy_from_slice(&28u16.to_le_bytes());
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        b[16..20].copy_from_slice(&256u32.to_le_bytes());
        b[20..24].copy_from_slice(&32u32.to_le_bytes());
        b[32..38].copy_from_slice(&[3, 3, b'a', b'b', b'c', 0]);
        assert_eq!(pool_string(&b, 0).as_deref(), Some("abc"));
        assert!(pool_string(&b, 1).is_none());
    }
}

#[cfg(test)]
mod mini_link_assets_tests {
    use super::*;
    #[test]
    fn firmware_paths() {
        assert!(candidate("assets/fw/LINK3/BTFW/V100D/APP.bin"));
        assert!(candidate("assets/fw/LINK3/BTFW/V100D/cfg.cfg"));
        assert!(!candidate("assets/art/texture.bin"));
        assert!(
            url_hints(b"\0https://api-minilink.instax.com/api/\0")
                .contains("https://api-minilink.instax.com/api/")
        );
    }
}

#[cfg(test)]
mod new_model_tests {
    use super::*;
    #[test]
    fn exact_references() {
        assert_eq!(NEW_MODELS.len(), 6);
        for &(hash, label) in NEW_MODELS {
            assert_eq!(hash.len(), 64);
            assert_eq!(reference_note(hash), Some(label));
            assert!(format_reference(hash).contains("podpis neověřen"));
        }
        assert!(reference_note("unknown").is_none());
    }
    #[test]
    fn collector_paths() {
        assert!(candidate(
            "MINILINK-7.1.1/SharedAssets.apk/assets/fw/LINK3/BTFW/V1012/a.rcfg"
        ));
        assert!(candidate(
            "WIDE-2.0.0/split_SharedAssets.apk/assets/Firmware/BO49/F100.DAT"
        ));
        assert!(!candidate("assets/art/a.bin"));
    }
}
