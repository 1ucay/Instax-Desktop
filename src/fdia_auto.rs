//! Independent, opt-in research corrections; NOT the vendor FDIA algorithms.
//! Work in linear sRGB for gain, use a bounded spatial filter in byte RGB.
use anyhow::{Result, ensure};
use image::RgbImage;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AutoRecipe {
    pub exposure: u8,
    pub white_balance: u8,
    pub detail: u8,
    pub softness: u8,
    pub noise: u8,
}
impl AutoRecipe {
    pub fn validate(self) -> Result<()> {
        ensure!(
            [
                self.exposure,
                self.white_balance,
                self.detail,
                self.softness,
                self.noise
            ]
            .iter()
            .all(|&v| v <= 100),
            "Invalid correction strength"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Analysis {
    pub samples: u64,
    pub neutral_samples: u64,
    pub wb_gain: [f64; 3],
    pub exposure_ev: f64,
    pub median_luma: f64,
    pub highlight_luma: f64,
}
fn linear(v: u8) -> f64 {
    let x = f64::from(v) / 255.;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
fn encode(v: f64) -> u8 {
    let x = v.clamp(0., 1.);
    let s = if x <= 0.0031308 {
        12.92 * x
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    };
    (s * 255.).round().clamp(0., 255.) as u8
}
fn quantile(hist: &[u64; 1024], n: u64, num: u64, den: u64) -> f64 {
    let target = (n * num).div_ceil(den).max(1);
    let mut sum = 0;
    for (i, &count) in hist.iter().enumerate() {
        sum += count;
        if sum >= target {
            return i as f64 / 1023.;
        }
    }
    0.
}
/// Sample at most 128*128 positions. Restrict AWB to moderately bright,
/// near-neutral pixels. Abstain on insufficient samples; no face detection.
pub fn analyze(src: &RgbImage) -> Analysis {
    let lut: [f64; 256] = std::array::from_fn(|i| linear(i as u8));
    let stride = src.width().max(src.height()).div_ceil(128).max(1) as usize;
    let mut hist = [0u64; 1024];
    let (mut n, mut neutral) = (0u64, 0u64);
    let mut sum = [0.; 3];
    for y in (0..src.height()).step_by(stride) {
        for x in (0..src.width()).step_by(stride) {
            let p = src.get_pixel(x, y).0;
            let v = p.map(|c| lut[c as usize]);
            let l = 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
            hist[(l * 1023.).round() as usize] += 1;
            n += 1;
            let lo = *p.iter().min().unwrap();
            let hi = *p.iter().max().unwrap();
            if lo >= 48 && hi <= 230 && hi - lo <= 32 {
                for i in 0..3 {
                    sum[i] += v[i];
                }
                neutral += 1;
            }
        }
    }
    let median = quantile(&hist, n, 1, 2);
    let high = quantile(&hist, n, 99, 100);
    let mut gain = [1.; 3];
    if neutral >= 8 && neutral * 20 >= n {
        let gray = sum.iter().sum::<f64>() / 3.;
        for i in 0..3 {
            gain[i] = (gray / sum[i]).clamp(0.8, 1.25);
        }
    }
    // Aim at a moderate middle gray; do not brighten if highlights are
    // already near clipping. Bounds intentionally conservative (±0.75 EV).
    let mut ev = 0.;
    if median >= 0.005 {
        ev = (0.18 / median).log2().clamp(-0.75, 0.75);
        if ev > 0. {
            ev = ev.min((0.95 / high.max(0.005)).log2().max(0.));
        }
    }
    Analysis {
        samples: n,
        neutral_samples: neutral,
        wb_gain: gain,
        exposure_ev: ev,
        median_luma: median,
        highlight_luma: high,
    }
}
fn gains(src: &RgbImage, a: &Analysis, r: AutoRecipe) -> RgbImage {
    if r.exposure == 0 && r.white_balance == 0 {
        return src.clone();
    }
    let e = 2f64.powf(a.exposure_ev * f64::from(r.exposure) / 100.);
    let tables: [[u8; 256]; 3] = std::array::from_fn(|c| {
        let g = e * (1. + (a.wb_gain[c] - 1.) * f64::from(r.white_balance) / 100.);
        std::array::from_fn(|i| encode(linear(i as u8) * g))
    });
    RgbImage::from_fn(src.width(), src.height(), |x, y| {
        image::Rgb(std::array::from_fn(|i| {
            tables[i][src.get_pixel(x, y)[i] as usize]
        }))
    })
}
fn luma(p: [u8; 3]) -> i32 {
    (54 * i32::from(p[0]) + 183 * i32::from(p[1]) + 19 * i32::from(p[2]) + 128) / 256
}
/// Separable box filter. Radius <= 3, clamped border, bounded RAM.
fn blur(src: &RgbImage, radius: u32) -> RgbImage {
    let (w, h) = src.dimensions();
    let n = 2 * radius + 1;
    let mut horizontal = RgbImage::new(w, h);
    let mut result = RgbImage::new(w, h);
    // Sliding window: each next sample costs one subtraction and addition,
    // independent of radius. Preserve the previous clamped-border rounding.
    for y in 0..h {
        let mut sums = [0u32; 3];
        for i in 0..n {
            let p = src.get_pixel(i.saturating_sub(radius).min(w - 1), y);
            for c in 0..3 {
                sums[c] += u32::from(p[c]);
            }
        }
        for x in 0..w {
            horizontal.put_pixel(x, y, image::Rgb(sums.map(|v| ((v + n / 2) / n) as u8)));
            let a = src.get_pixel(x.saturating_sub(radius), y);
            let b = src.get_pixel((x + radius + 1).min(w - 1), y);
            for c in 0..3 {
                sums[c] = sums[c] - u32::from(a[c]) + u32::from(b[c]);
            }
        }
    }
    for x in 0..w {
        let mut sums = [0u32; 3];
        for i in 0..n {
            let p = horizontal.get_pixel(x, i.saturating_sub(radius).min(h - 1));
            for c in 0..3 {
                sums[c] += u32::from(p[c]);
            }
        }
        for y in 0..h {
            result.put_pixel(x, y, image::Rgb(sums.map(|v| ((v + n / 2) / n) as u8)));
            let a = horizontal.get_pixel(x, y.saturating_sub(radius));
            let b = horizontal.get_pixel(x, (y + radius + 1).min(h - 1));
            for c in 0..3 {
                sums[c] = sums[c] - u32::from(a[c]) + u32::from(b[c]);
            }
        }
    }
    result
}
fn mix(a: u8, b: u8, amount: f64) -> u8 {
    (f64::from(a) + (f64::from(b) - f64::from(a)) * amount)
        .round()
        .clamp(0., 255.) as u8
}
pub fn apply(src: &RgbImage, r: AutoRecipe) -> Result<(RgbImage, Analysis)> {
    r.validate()?;
    ensure!(
        src.width() > 0 && src.height() > 0 && src.width().max(src.height()) <= 1600,
        "Preview dimensions outside limit"
    );
    let a = analyze(src);
    let mut out = gains(src, &a, r);
    if r.noise > 0 {
        let smooth = blur(&out, 1);
        for (p, b) in out.pixels_mut().zip(smooth.pixels()) {
            // Avoid smoothing high-contrast boundaries, including chromatic edges.
            let delta =
                p.0.iter()
                    .zip(b.0)
                    .map(|(&x, y)| x.abs_diff(y))
                    .max()
                    .unwrap_or(0);
            let weight = (1. - f64::from(delta) / 24.).max(0.) * f64::from(r.noise) / 100.;
            p.0 = std::array::from_fn(|i| mix(p[i], b[i], weight));
        }
    }
    if r.detail > 0 {
        let smooth = blur(&out, 1);
        for (p, b) in out.pixels_mut().zip(smooth.pixels()) {
            let edge = luma(p.0) - luma(b.0);
            let amount = (edge.signum() * (edge.abs() - 3).max(0)).clamp(-18, 18) as f64
                * f64::from(r.detail)
                / 100.;
            p.0 =
                p.0.map(|x| (f64::from(x) + amount).round().clamp(0., 255.) as u8);
        }
    }
    if r.softness > 0 {
        let smooth = blur(&out, 3);
        let amount = 0.65 * f64::from(r.softness) / 100.;
        for (p, b) in out.pixels_mut().zip(smooth.pixels()) {
            p.0 = std::array::from_fn(|i| mix(p[i], b[i], amount));
        }
    }
    Ok((out, a))
}
#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    #[test]
    fn sliding_filter_matches_reference() {
        for (w, h) in [(1, 1), (1, 9), (9, 1), (2, 2), (5, 7), (17, 19), (32, 13)] {
            let src = RgbImage::from_fn(w, h, |x, y| {
                Rgb([
                    ((x * 31 + y * 11) % 256) as u8,
                    ((x * 7 + y * 41) % 256) as u8,
                    ((x * 19 + y * 23) % 256) as u8,
                ])
            });
            for radius in 1u32..=3 {
                let n = 2 * radius + 1;
                let horizontal = RgbImage::from_fn(w, h, |x, y| {
                    Rgb(std::array::from_fn(|c| {
                        let sum: u32 = (0..n)
                            .map(|i| {
                                u32::from(
                                    src.get_pixel((x + i).saturating_sub(radius).min(w - 1), y)[c],
                                )
                            })
                            .sum();
                        ((sum + n / 2) / n) as u8
                    }))
                });
                let reference = RgbImage::from_fn(w, h, |x, y| {
                    Rgb(std::array::from_fn(|c| {
                        let sum: u32 = (0..n)
                            .map(|i| {
                                u32::from(
                                    horizontal
                                        .get_pixel(x, (y + i).saturating_sub(radius).min(h - 1))[c],
                                )
                            })
                            .sum();
                        ((sum + n / 2) / n) as u8
                    }))
                });
                assert_eq!(blur(&src, radius), reference, "{w}x{h} r={radius}");
            }
        }
    }
    #[test]
    fn identity_and_flat() {
        let s = RgbImage::from_pixel(19, 19, Rgb([100, 100, 100]));
        assert_eq!(apply(&s, AutoRecipe::default()).unwrap().0, s);
        assert_eq!(
            apply(
                &s,
                AutoRecipe {
                    detail: 100,
                    noise: 100,
                    softness: 100,
                    ..Default::default()
                }
            )
            .unwrap()
            .0,
            s
        );
    }
    #[test]
    fn neutral_and_cast() {
        let s = RgbImage::from_pixel(16, 16, Rgb([130, 116, 105]));
        let (out, a) = apply(
            &s,
            AutoRecipe {
                white_balance: 100,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(a.neutral_samples, 256);
        let p = out.get_pixel(0, 0).0;
        assert!(p[0].abs_diff(p[2]) < 25);
        let red = RgbImage::from_pixel(16, 16, Rgb([200, 40, 40]));
        assert_eq!(analyze(&red).wb_gain, [1.; 3]);
    }
    #[test]
    fn exposure_and_bounds() {
        let s = RgbImage::from_pixel(16, 16, Rgb([80; 3]));
        let (out, a) = apply(
            &s,
            AutoRecipe {
                exposure: 100,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(a.exposure_ev > 0.);
        assert!(out.get_pixel(0, 0)[0] > 80);
        assert!(
            apply(
                &s,
                AutoRecipe {
                    exposure: 101,
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert!(apply(&RgbImage::new(0, 0), AutoRecipe::default()).is_err());
        let black = RgbImage::from_pixel(1, 1, Rgb([0; 3]));
        assert_eq!(
            apply(
                &black,
                AutoRecipe {
                    exposure: 100,
                    detail: 100,
                    softness: 100,
                    noise: 100,
                    white_balance: 100
                }
            )
            .unwrap()
            .0,
            black
        );
    }
    #[test]
    fn highlight_guard() {
        let mut s = RgbImage::from_pixel(16, 16, Rgb([80; 3]));
        for x in 0..16 {
            s.put_pixel(x, 0, Rgb([255; 3]));
        }
        assert_eq!(analyze(&s).exposure_ev, 0.);
    }
    #[test]
    fn spatial_filter() {
        let s = RgbImage::from_fn(11, 11, |x, _| Rgb([if x < 5 { 40 } else { 200 }; 3]));
        let soft = apply(
            &s,
            AutoRecipe {
                softness: 100,
                ..Default::default()
            },
        )
        .unwrap()
        .0;
        assert!(soft.get_pixel(4, 5)[0] > 40 && soft.get_pixel(5, 5)[0] < 200);
        let sharp = apply(
            &s,
            AutoRecipe {
                detail: 100,
                ..Default::default()
            },
        )
        .unwrap()
        .0;
        assert!(sharp.get_pixel(4, 5)[0] < 40 && sharp.get_pixel(5, 5)[0] > 200);
    }
}
