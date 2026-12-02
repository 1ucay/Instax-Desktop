//! Offline RGB lookup for the user-supplied Mini Link 7.1.1 research asset.
//! No vendor SDK execution, license emulation, printer command or automatic print use.
use anyhow::{Context, Result, ensure};
use image::RgbImage;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

pub const LENGTH: usize = 256 * 256 * 256 * 4;
pub const ENTRY: &str = "assets/20210701_3DLUT.bin";
pub const SHA256: &str = "9bc33b49082d9359f677094d8fa10343da54b3c07654c24d88a6f5a039f82092";

pub struct Lut(Vec<u8>);
fn offset([r, g, b]: [u8; 3]) -> usize {
    ((usize::from(r) << 16) | (usize::from(g) << 8) | usize::from(b)) * 4
}
fn lookup(table: &[u8], rgb: [u8; 3]) -> [u8; 3] {
    let i = offset(rgb);
    [table[i + 1], table[i + 2], table[i + 3]]
}
fn read_exact_asset(mut input: impl Read) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(LENGTH);
    (&mut input)
        .take(LENGTH as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() == LENGTH, "LUT musí mít přesně 64 MiB");
    Ok(bytes)
}
impl Lut {
    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path).context("Otevření LUT")?;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        let bytes = if ext.eq_ignore_ascii_case("zip") {
            ensure!(
                file.metadata()?.len() <= 128 * 1024 * 1024,
                "ZIP je příliš velký"
            );
            let mut zip = zip::ZipArchive::new(file).context("Neplatný ZIP")?;
            ensure!(zip.len() <= 16, "ZIP obsahuje neočekávaný počet položek");
            let mut count = 0;
            for i in 0..zip.len() {
                if zip.by_index(i)?.name() == ENTRY {
                    count += 1;
                }
            }
            ensure!(count == 1, "ZIP musí obsahovat právě jednu položku {ENTRY}");
            let asset = zip.by_name(ENTRY)?;
            ensure!(asset.size() == LENGTH as u64, "Neplatná velikost LUT v ZIP");
            read_exact_asset(asset)?
        } else {
            ensure!(
                ext.eq_ignore_ascii_case("bin"),
                "Vyberte soubor BIN nebo ZIP"
            );
            ensure!(
                file.metadata()?.len() == LENGTH as u64,
                "BIN musí mít přesně 64 MiB"
            );
            read_exact_asset(file)?
        };
        ensure!(
            format!("{:x}", Sha256::digest(&bytes)) == SHA256,
            "SHA-256 neodpovídá ověřené LUT Mini Link 7.1.1"
        );
        Ok(Self(bytes))
    }
    pub fn apply(&self, image: &RgbImage) -> RgbImage {
        let mut out = image.clone();
        for p in out.pixels_mut() {
            p.0 = lookup(&self.0, p.0);
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_rgb_order() {
        assert_eq!(offset([0, 0, 0]), 0);
        assert_eq!(offset([1, 0, 0]), 262144);
        assert_eq!(offset([0, 1, 0]), 1024);
        assert_eq!(offset([0, 0, 1]), 4);
        assert_eq!(offset([255, 255, 255]), LENGTH - 4);
        assert_eq!(
            lookup(&[0, 12, 34, 56, 0, 78, 90, 123], [0, 0, 1]),
            [78, 90, 123]
        );
    }
    #[test]
    fn rejects_short_data() {
        assert!(read_exact_asset(&[0u8; 8][..]).is_err());
    }
    // Optional real-data test: set INSTAX_TEST_LUT to the supplied ZIP or BIN.
    #[test]
    fn supplied_asset_vectors() {
        let Some(path) = std::env::var_os("INSTAX_TEST_LUT") else {
            return;
        };
        let lut = Lut::load(Path::new(&path)).unwrap();
        let input =
            RgbImage::from_raw(4, 1, vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 128, 128, 128]).unwrap();
        assert_eq!(
            lut.apply(&input).into_raw(),
            vec![255, 32, 1, 65, 255, 46, 1, 38, 241, 117, 118, 115]
        );
    }
}
