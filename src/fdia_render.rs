//! Independent experimental profile renderer. No printer or job integration.
//! RGB axis ordering and normalized scaling are explicit assumptions; raw
//! samples are observed, not a reconstruction of the complete vendor pipeline.
use crate::fdia_auto::{self, Analysis, AutoRecipe};
use crate::{
    engine_profiles::Catalog,
    fdia_profile::{Grid, Table},
};
use anyhow::{Context, Result, ensure};
use image::RgbImage;

pub const PROFILES: [&str; 9] = [
    "data/Param/Profiles/Output/FS3D_Srgb2PD.prf",
    "data/Param/Profiles/Output/FS3D_PD2Srgb.prf",
    "data/Param/Profiles/Output/FS3D_ExtSrgb2EZ2PD.prf",
    "data/Param/Profiles/Output/FS3D_ExtSrgb2NonPrinterPD.prf",
    "data/Param/Profiles/Output/FS3D_PD2Crt.prf",
    "data/Param/Profiles/Output/FS3D_PD2Lcd.prf",
    "data/Param/Profiles/Output/FS3D_Srgb2NonePrinter.prf",
    "data/Param/Profiles/Output/FS3D_Srgb2RD3Printer.prf",
    "data/ParamEx/Profiles/Output/Srgb2Im2PD_8to8.prf",
];
pub const MAX_EDGE: u32 = 1600;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub first: usize,
    pub second: Option<usize>,
    pub strength: u8,
    pub profiles: bool,
    pub auto: AutoRecipe,
}
impl Default for Recipe {
    fn default() -> Self {
        Self {
            first: 0,
            second: None,
            strength: 100,
            profiles: true,
            auto: AutoRecipe::default(),
        }
    }
}
impl Recipe {
    pub fn parse(query: &str) -> Result<Self> {
        let mut r = Self::default();
        let mut seen = std::collections::BTreeSet::new();
        for pair in query.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = pair.split_once('=').context("Invalid recipe")?;
            ensure!(seen.insert(k), "Duplicate recipe field");
            match k {
                "first" => r.first = v.parse()?,
                "second" => r.second = if v == "none" { None } else { Some(v.parse()?) },
                "strength" => r.strength = v.parse()?,
                "profiles" => {
                    r.profiles = match v {
                        "1" => true,
                        "0" => false,
                        _ => anyhow::bail!("Invalid profiles flag"),
                    }
                }
                "exposure" => r.auto.exposure = v.parse()?,
                "wb" => r.auto.white_balance = v.parse()?,
                "detail" => r.auto.detail = v.parse()?,
                "softness" => r.auto.softness = v.parse()?,
                "noise" => r.auto.noise = v.parse()?,
                _ => anyhow::bail!("Unknown recipe field"),
            }
        }
        r.validate()?;
        Ok(r)
    }
    fn validate(self) -> Result<()> {
        ensure!(
            self.first < PROFILES.len()
                && self.second.is_none_or(|i| i < PROFILES.len())
                && self.strength <= 100,
            "Invalid profile or strength"
        );
        self.auto.validate()
    }
}
#[derive(Clone, Copy, Default)]
struct Bracket {
    lo: usize,
    hi: usize,
    t: f64,
}
struct Prepared<'a> {
    grid: &'a Grid,
    brackets: [[Bracket; 256]; 3],
}
impl<'a> Prepared<'a> {
    fn new(grid: &'a Grid) -> Result<Self> {
        ensure!(
            grid.axes
                .iter()
                .all(|a| a.len() >= 2 && a[0] == 0 && a.windows(2).all(|p| p[0] < p[1])),
            "Invalid output grid axes"
        );
        ensure!(
            grid.values.len() == grid.axes.iter().map(Vec::len).product::<usize>()
                && grid.values.iter().flatten().all(|&v| v <= 255),
            "Invalid output grid values"
        );
        let brackets = std::array::from_fn(|i| {
            std::array::from_fn(|v| {
                let a = &grid.axes[i];
                let x = v as f64 * f64::from(*a.last().unwrap()) / 255.;
                let hi = a
                    .partition_point(|&p| f64::from(p) <= x)
                    .clamp(1, a.len() - 1);
                let lo = hi - 1;
                Bracket {
                    lo,
                    hi,
                    t: (x - f64::from(a[lo])) / f64::from(a[hi] - a[lo]),
                }
            })
        });
        Ok(Self { grid, brackets })
    }
    fn map(&self, p: [u8; 3]) -> [u8; 3] {
        let [x, y, z] = std::array::from_fn(|i| self.brackets[i][p[i] as usize]);
        let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
        let point = |i, j, k| self.grid.at(i, j, k).unwrap().map(f64::from);
        let a = point(x.lo, y.lo, z.lo);
        let b = point(x.lo, y.lo, z.hi);
        let c = point(x.lo, y.hi, z.lo);
        let d = point(x.lo, y.hi, z.hi);
        let e = point(x.hi, y.lo, z.lo);
        let f = point(x.hi, y.lo, z.hi);
        let g = point(x.hi, y.hi, z.lo);
        let h = point(x.hi, y.hi, z.hi);
        std::array::from_fn(|i| {
            mix(
                mix(mix(a[i], b[i], z.t), mix(c[i], d[i], z.t), y.t),
                mix(mix(e[i], f[i], z.t), mix(g[i], h[i], z.t), y.t),
                x.t,
            )
            .round()
            .clamp(0., 255.) as u8
        })
    }
}
#[derive(Debug, Default, serde::Serialize)]
pub struct Metrics {
    pub pixels: u64,
    pub changed: u64,
    pub mean_abs_rgb: f64,
    pub max_channel_delta: u8,
}
pub struct Output {
    pub image: RgbImage,
    pub metrics: Metrics,
    pub analysis: Analysis,
}
fn grid(c: &Catalog, index: usize) -> Result<&Grid> {
    let p = c
        .profiles
        .get(*PROFILES.get(index).context("Invalid profile index")?)
        .context("Missing profile")?;
    ensure!(p.data_name == "OUTPUT_3DLUT", "Not an output grid");
    match &p.table {
        Table::Grid(g) => Ok(g),
        _ => anyhow::bail!("Not a 3D profile"),
    }
}
pub fn bound(img: RgbImage) -> RgbImage {
    let (w, h) = img.dimensions();
    let max = w.max(h);
    if max <= MAX_EDGE {
        return img;
    }
    let s = f64::from(MAX_EDGE) / f64::from(max);
    image::imageops::resize(
        &img,
        (f64::from(w) * s).round().max(1.) as u32,
        (f64::from(h) * s).round().max(1.) as u32,
        image::imageops::FilterType::Lanczos3,
    )
}
pub fn render(c: &Catalog, source: &RgbImage, recipe: Recipe) -> Result<Output> {
    recipe.validate()?;
    let (mut image, analysis) = fdia_auto::apply(source, recipe.auto)?;
    let a = if recipe.profiles && recipe.strength > 0 {
        Some(Prepared::new(grid(c, recipe.first)?)?)
    } else {
        None
    };
    let b = if a.is_some() {
        recipe
            .second
            .map(|i| grid(c, i).and_then(Prepared::new))
            .transpose()?
    } else {
        None
    };
    let mut metrics = Metrics::default();
    let mut sum = 0u64;
    let s = u32::from(recipe.strength);
    for (px, src) in image.pixels_mut().zip(source.pixels()) {
        if let Some(a) = &a {
            let input = px.0;
            let mut result = a.map(input);
            if let Some(b) = &b {
                result = b.map(result);
            }
            px.0 = std::array::from_fn(|i| {
                ((u32::from(input[i]) * (100 - s) + u32::from(result[i]) * s + 50) / 100) as u8
            });
        }
        metrics.pixels += 1;
        if px.0 != src.0 {
            metrics.changed += 1;
        }
        for (x, y) in src.0.into_iter().zip(px.0) {
            let d = x.abs_diff(y);
            sum += u64::from(d);
            metrics.max_channel_delta = metrics.max_channel_delta.max(d);
        }
    }
    metrics.mean_abs_rgb = sum as f64 / (metrics.pixels * 3) as f64;
    Ok(Output {
        image,
        metrics,
        analysis,
    })
}

/// Verified raw 10-bit to 8-bit mappings, independent of pipeline placement.
pub fn output10_to_8(value: u16, srgb: bool) -> Option<u8> {
    if value > 1023 {
        return None;
    }
    Some(if srgb {
        (value.saturating_sub(384) / 2).min(255) as u8
    } else {
        (value / 4) as u8
    })
}
const CURVE_PROFILES: [&str; 5] = [
    "PD10_8.prf",
    "PD10_EZ2Prtr.prf",
    "PD10_Prtr.prf",
    "PD10_RD3Prtr.prf",
    "sRGB10_8.prf",
];
pub fn curve_audit(c: &Catalog) -> Vec<serde_json::Value> {
    CURVE_PROFILES.iter().map(|name|{
        let path=format!("data/Param/Profiles/Output/{name}");let srgb=*name=="sRGB10_8.prf";
        let (entries,mismatches)=match c.profiles.get(&path).map(|p|&p.table){
            Some(Table::Curves(blocks)) if blocks.iter().all(|b|b.len()==1024)=>(3072,blocks.iter().map(|b|b.iter().enumerate().filter(|(i,v)|output10_to_8(*i as u16,srgb).map(u16::from)!=Some(**v)).count()).sum::<usize>()),
            _=>(0,0),
        };
        serde_json::json!({"profile":name,"entries":entries,"mismatches":mismatches,"verified":entries==3072&&mismatches==0,"formula":if srgb{"min(255, floor(max(0, v - 384) / 2))"}else{"floor(v / 4)"}})
    }).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recipe_validation() {
        assert!(Recipe::parse("first=8&second=0&strength=100").is_ok());
        for q in [
            "first=9",
            "second=9",
            "strength=101",
            "strength=-1",
            "first=1&first=2",
            "oops=1",
            "exposure=101",
            "wb=-1",
            "profiles=2",
            "noise=101",
        ] {
            assert!(Recipe::parse(q).is_err(), "{q}");
        }
    }
    #[test]
    fn raw_output_mapping() {
        assert_eq!(output10_to_8(1024, false), None);
        assert_eq!(output10_to_8(1023, false), Some(255));
        assert_eq!(output10_to_8(384, true), Some(0));
        assert_eq!(output10_to_8(386, true), Some(1));
        assert_eq!(output10_to_8(1023, true), Some(255));
    }
    #[test]
    fn interpolation() {
        let g = Grid {
            axes: [vec![0, 255], vec![0, 255], vec![0, 255]],
            values: (0..8)
                .map(|i| {
                    [
                        if i & 4 != 0 { 255 } else { 0 },
                        if i & 2 != 0 { 255 } else { 0 },
                        if i & 1 != 0 { 255 } else { 0 },
                    ]
                })
                .collect(),
        };
        let a = Prepared::new(&g).unwrap();
        for r in 0..=255u8 {
            assert_eq!(a.map([r, 255 - r, 127]), [r, 255 - r, 127]);
        }
    }
    #[test]
    fn real_profiles() {
        let Some(path) = std::env::var_os("INSTAX_TEST_PROFILES") else {
            return;
        };
        let c = Catalog::load(std::path::Path::new(&path)).unwrap();
        assert!(curve_audit(&c).iter().all(|v| v["verified"] == true));
        let src = RgbImage::from_raw(3, 1, vec![255, 0, 0, 0, 255, 0, 0, 0, 255]).unwrap();
        for first in 0..PROFILES.len() {
            let out = render(
                &c,
                &src,
                Recipe {
                    first,
                    second: None,
                    strength: 0,
                    ..Recipe::default()
                },
            )
            .unwrap();
            assert_eq!(out.image, src);
            assert_eq!(out.metrics.changed, 0);
            let out = render(
                &c,
                &src,
                Recipe {
                    first,
                    second: Some(1),
                    strength: 100,
                    ..Recipe::default()
                },
            )
            .unwrap();
            assert_eq!(out.metrics.pixels, 3);
        }
        let out = render(
            &c,
            &src,
            Recipe {
                first: 1,
                second: None,
                strength: 100,
                ..Recipe::default()
            },
        )
        .unwrap();
        assert_eq!(
            out.image.into_raw(),
            vec![232, 31, 0, 1, 175, 62, 66, 0, 160]
        );
        let source =
            RgbImage::from_raw(3, 1, vec![128, 128, 128, 200, 140, 100, 30, 100, 200]).unwrap();
        let out = render(
            &c,
            &source,
            Recipe {
                first: 1,
                second: None,
                strength: 100,
                ..Recipe::default()
            },
        )
        .unwrap();
        assert_eq!(
            out.image.into_raw(),
            vec![121, 120, 120, 202, 143, 90, 0, 91, 179]
        );
    }
}
