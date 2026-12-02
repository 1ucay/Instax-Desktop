//! Local image decoding and non-destructive model-aware crop. All pixels stay on the PC.
use anyhow::{Context, Result, ensure};
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage, RgbaImage, imageops};
use std::{io::Cursor, path::Path};
const MAX_PIXELS: u64 = 64_000_000;
pub fn load(path: &Path) -> Result<RgbImage> {
    ensure!(
        std::fs::metadata(path)?.len() <= 128 * 1024 * 1024,
        "Soubor je větší než 128 MiB"
    );
    let data = std::fs::read(path)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    load_bytes(&data, &ext)
}
/// Decode an original upload without writing it to disk.
pub fn load_bytes(data: &[u8], ext: &str) -> Result<RgbImage> {
    ensure!(
        data.len() <= 128 * 1024 * 1024,
        "Soubor je větší než 128 MiB"
    );
    let ftyp = data.get(4..8) == Some(b"ftyp");
    let avif_brand = ftyp
        && data
            .get(..4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize)
            .is_some_and(|size| {
                size >= 16
                    && size <= data.len()
                    && (data
                        .get(8..12)
                        .is_some_and(|b| b == b"avif" || b == b"avis")
                        || data[16..size]
                            .chunks_exact(4)
                            .any(|b| b == b"avif" || b == b"avis"))
            });
    let is_avif = ext == "avif" || avif_brand;
    let rgba = if is_avif {
        avif(data)?
    } else if matches!(ext, "heic" | "heif" | "hif") || data.get(4..8) == Some(b"ftyp") {
        let options = heic_rs::DecodeOptions::default()
            .with_layout(heic_rs::PixelLayout::Rgba8)
            .with_max_pixels(Some(MAX_PIXELS));
        let decoded = heic_rs::decode(data, &options).context("Dekódování HEIC/HEIF")?;
        RgbaImage::from_raw(decoded.width as u32, decoded.height as u32, decoded.data)
            .context("Neplatný HEIC buffer")?
    } else {
        let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16_384);
        limits.max_image_height = Some(16_384);
        limits.max_alloc = Some(512 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let (w, h) = decoder.dimensions();
        ensure!(
            u64::from(w) * u64::from(h) <= MAX_PIXELS,
            "Fotografie je příliš velká"
        );
        let orientation = decoder.orientation()?;
        let mut image = DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);
        image.to_rgba8()
    };
    ensure!(
        rgba.width() > 0
            && rgba.height() > 0
            && u64::from(rgba.width()) * u64::from(rgba.height()) <= MAX_PIXELS,
        "Neplatné rozměry fotografie"
    );
    // Flatten transparency onto white, not black.
    Ok(RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y);
        let a = u32::from(p[3]);
        Rgb(std::array::from_fn(|i| {
            ((u32::from(p[i]) * a + 255 * (255 - a) + 127) / 255) as u8
        }))
    }))
}
fn avif(data: &[u8]) -> Result<RgbaImage> {
    use avif_decode::Image;
    let im = avif_decode::Decoder::from_avif(data)
        .map_err(|e| anyhow::anyhow!("AVIF: {e:?}"))?
        .to_image()
        .map_err(|e| anyhow::anyhow!("AVIF: {e:?}"))?;
    macro_rules! convert {
        ($im:expr,$map:expr) => {{
            let im = $im;
            let w = im.width() as u32;
            let h = im.height() as u32;
            ensure!(
                u64::from(w) * u64::from(h) <= MAX_PIXELS,
                "AVIF je příliš velký"
            );
            let bytes: Vec<u8> = im.pixels().flat_map($map).collect();
            RgbaImage::from_raw(w, h, bytes).context("Neplatný AVIF buffer")
        }};
    }
    match im {
        Image::Rgb8(i) => convert!(i, |p| [p.r, p.g, p.b, 255]),
        Image::Rgba8(i) => convert!(i, |p| [p.r, p.g, p.b, p.a]),
        Image::Rgb16(i) => convert!(i, |p| [
            (p.r >> 8) as u8,
            (p.g >> 8) as u8,
            (p.b >> 8) as u8,
            255
        ]),
        Image::Rgba16(i) => convert!(i, |p| [
            (p.r >> 8) as u8,
            (p.g >> 8) as u8,
            (p.b >> 8) as u8,
            (p.a >> 8) as u8
        ]),
        Image::Gray8(i) => convert!(i, |p| {
            let v = p.value();
            [v, v, v, 255]
        }),
        Image::Gray16(i) => convert!(i, |p| {
            let v = (p.value() >> 8) as u8;
            [v, v, v, 255]
        }),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Crop {
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for Crop {
    fn default() -> Self {
        Self {
            zoom: 1.,
            x: 0.5,
            y: 0.5,
        }
    }
}
impl Crop {
    #[cfg_attr(not(test), allow(dead_code))] // Used by geometry/wire regression tests.
    pub fn rect(self, w: u32, h: u32) -> (u32, u32, u32) {
        let size = ((w.min(h) as f32 / self.zoom.clamp(1., 8.)).round() as u32).clamp(1, w.min(h));
        let x = ((w - size) as f32 * self.x.clamp(0., 1.)).round() as u32;
        let y = ((h - size) as f32 * self.y.clamp(0., 1.)).round() as u32;
        (x, y, size)
    }
    pub fn rect_for(self, w: u32, h: u32, tw: u32, th: u32) -> (u32, u32, u32, u32) {
        let scale =
            (w as f64 / tw as f64).min(h as f64 / th as f64) / self.zoom.clamp(1., 8.) as f64;
        let cw = (tw as f64 * scale).round().clamp(1., w as f64) as u32;
        let ch = (th as f64 * scale).round().clamp(1., h as f64) as u32;
        let x = ((w - cw) as f32 * self.x.clamp(0., 1.)).round() as u32;
        let y = ((h - ch) as f32 * self.y.clamp(0., 1.)).round() as u32;
        (x, y, cw, ch)
    }
    pub fn render_for(self, image: &RgbImage, tw: u32, th: u32) -> RgbImage {
        let (x, y, w, h) = self.rect_for(image.width(), image.height(), tw, th);
        let cut = imageops::crop_imm(image, x, y, w, h).to_image();
        imageops::resize(&cut, tw, th, imageops::FilterType::Lanczos3)
    }
    // Legacy square-render convenience wrapper; main pipeline uses render_for.
    #[allow(dead_code)]
    pub fn render(self, image: &RgbImage) -> RgbImage {
        self.render_for(image, 800, 800)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Adjustments {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub tint: f32,
    pub sharpness: f32,
    pub shadows: f32,
    pub highlights: f32,
    pub midtones: f32,
}
/// Independent endpoint-preserving tonal curve, not a measured Fujifilm profile.
/// Each control is [-100,100]. The sum of Bernstein basis terms remains monotone
/// across the supported ranges (including simultaneous extreme settings).
fn tone_curve(v: f32, shadows: f32, highlights: f32, midtones: f32) -> f32 {
    if shadows == 0. && highlights == 0. && midtones == 0. {
        return v;
    }
    let t = (v / 255.).clamp(0., 1.);
    let u = 1. - t;
    let delta = t
        * u
        * (0.6 * (shadows / 100.) * u * u
            + 0.6 * (highlights / 100.) * t * t
            + 0.8 * (midtones / 100.) * t * u);
    (t + delta).clamp(0., 1.) * 255.
}
impl Adjustments {
    pub fn apply(self, mut image: RgbImage) -> RgbImage {
        if self == Self::default() {
            return image;
        }
        let contrast = 1.0 + self.contrast / 100.0;
        let sat = 1.0 + self.saturation / 100.0;
        let use_tone = self.shadows != 0. || self.highlights != 0. || self.midtones != 0.;
        for pixel in image.pixels_mut() {
            let [r, g, b] = pixel.0.map(|v| v as f32);
            let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let offsets = [
                self.warmth * 0.45 + self.tint * 0.12,
                -self.tint * 0.35,
                -self.warmth * 0.45 + self.tint * 0.12,
            ];
            pixel.0 = std::array::from_fn(|i| {
                let v = ((l + ([r, g, b][i] - l) * sat - 127.5) * contrast + 127.5)
                    + self.brightness * 1.1
                    + offsets[i];
                let v = if use_tone {
                    tone_curve(v, self.shadows, self.highlights, self.midtones)
                } else {
                    v
                };
                v.round().clamp(0., 255.) as u8
            });
        }
        if self.sharpness > 0. {
            let blurred = imageops::blur(&image, 1.1);
            let strength = self.sharpness / 50.;
            for (p, b) in image.pixels_mut().zip(blurred.pixels()) {
                for i in 0..3 {
                    p[i] = (p[i] as f32 + (p[i] as f32 - b[i] as f32) * strength)
                        .round()
                        .clamp(0., 255.) as u8;
                }
            }
        }
        image
    }
}
/// Digital tonal statistics on the exact prepared RGB image, not a film simulation.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, PartialEq)]
pub struct PrintStats {
    pub pixels: u64,
    pub near_black: u64,
    pub near_white: u64,
    pub channel_endpoints: u64,
}
impl PrintStats {
    pub fn from_image(image: &RgbImage) -> Self {
        let mut result = Self::default();
        for p in image.pixels() {
            result.pixels += 1;
            if p.0.iter().all(|v| *v <= 5) {
                result.near_black += 1;
            }
            if p.0.iter().all(|v| *v >= 250) {
                result.near_white += 1;
            }
            if p.0.iter().any(|v| *v == 0 || *v == 255) {
                result.channel_endpoints += 1;
            }
        }
        result
    }
    pub fn percent(self, count: u64) -> f64 {
        if self.pixels == 0 {
            0.
        } else {
            100. * count as f64 / self.pixels as f64
        }
    }
}
/// Sample a bounded preview instead of scanning the full-resolution original on every GUI frame.
pub fn histogram(image: &RgbImage) -> [[u32; 256]; 3] {
    let mut bins = [[0u32; 256]; 3];
    let step = (image.width().max(image.height()) / 256).max(1) as usize;
    for y in (0..image.height()).step_by(step) {
        for x in (0..image.width()).step_by(step) {
            let p = image.get_pixel(x, y);
            for c in 0..3 {
                bins[c][p[c] as usize] += 1;
            }
        }
    }
    bins
}
/// Histogram of the selected print area on a bounded preview, not the final print raster.
pub fn histogram_for(
    image: &RgbImage,
    crop: Crop,
    tw: u32,
    th: u32,
    adjustments: Adjustments,
) -> [[u32; 256]; 3] {
    let (x, y, w, h) = crop.rect_for(image.width(), image.height(), tw, th);
    let cut = imageops::crop_imm(image, x, y, w, h).to_image();
    histogram(&adjustments.apply(imageops::thumbnail(&cut, 256, 256)))
}
/// Same percentile-based tone heuristic as the web editor; deliberately conservative.
pub fn auto_tone(image: &RgbImage) -> (f32, f32) {
    let sample = imageops::thumbnail(image, 96, 96);
    let mut bins = [0u32; 256];
    let mut sum = 0u64;
    let mut n = 0u64;
    for p in sample.pixels() {
        let l = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32)
            .round()
            .clamp(0., 255.) as usize;
        bins[l] += 1;
        sum += l as u64;
        n += 1;
    }
    if n == 0 {
        return (0., 0.);
    }
    let mut low = 0;
    let mut high = 255;
    let mut count = 0;
    while low < 255 {
        count += bins[low];
        if count as f64 >= n as f64 * 0.05 {
            break;
        }
        low += 1;
    }
    count = 0;
    while high > 0 {
        count += bins[high];
        if count as f64 >= n as f64 * 0.05 {
            break;
        }
        high -= 1;
    }
    (
        ((128. - sum as f32 / n as f32) / 1.1)
            .round()
            .clamp(-35., 35.),
        ((205. / (high.saturating_sub(low).max(1) as f32) - 1.) * 100.)
            .round()
            .clamp(-15., 35.),
    )
}
/// Analyze only the selected print area on the bounded, already rotated preview.
pub fn auto_tone_for(image: &RgbImage, crop: Crop, tw: u32, th: u32) -> (f32, f32) {
    let (x, y, w, h) = crop.rect_for(image.width(), image.height(), tw, th);
    auto_tone(&imageops::crop_imm(image, x, y, w, h).to_image())
}
/// Conservative near-neutral white-balance suggestion, independent of Fujifilm.
/// Samples moderately bright, weakly chromatic pixels only. Abstains when
/// fewer than 8 pixels or 5% of the sample qualify. The result is expressed
/// in the existing warmth/tint sliders; no new persistent parameter.
fn white_balance_sample(image: &RgbImage) -> Option<(f32, f32)> {
    let (mut rb, mut gm, mut count) = (0.0f64, 0.0f64, 0u64);
    let total = u64::from(image.width()) * u64::from(image.height());
    for p in image.pixels() {
        let [r, g, b] = p.0.map(f64::from);
        let l = (r + g + b) / 3.;
        let spread = r.max(g).max(b) - r.min(g).min(b);
        if !(40. ..=235.).contains(&l) || spread > 42f64.min(l * 0.30) {
            continue;
        }
        rb += r - b;
        gm += g - (r + b) / 2.;
        count += 1;
    }
    if count < 8 || count * 20 < total {
        return None;
    }
    // Existing slider offsets: R-B = .9*warmth; G-(R+B)/2 = -.47*tint.
    // Correct only 70% of the estimated cast, bounded to +/-30.
    let n = count as f64;
    let round = |v: f64| v.clamp(-30., 30.).round() as f32;
    Some((round(-0.7 * rb / n / 0.9), round(0.7 * gm / n / 0.47)))
}
pub fn auto_white_balance_for(
    image: &RgbImage,
    crop: Crop,
    tw: u32,
    th: u32,
) -> Option<(f32, f32)> {
    if image.width() == 0 || image.height() == 0 || tw == 0 || th == 0 {
        return None;
    }
    let (x, y, w, h) = crop.rect_for(image.width(), image.height(), tw, th);
    // Sample actual pixels, not averaged colors across contrasting objects.
    let step = ((w.max(h) + 95) / 96).max(1) as usize;
    let mut sample = RgbImage::new(
        (w + step as u32 - 1) / step as u32,
        (h + step as u32 - 1) / step as u32,
    );
    for (sx, sy, p) in sample.enumerate_pixels_mut() {
        *p = *image.get_pixel(x + sx * step as u32, y + sy * step as u32);
    }
    white_balance_sample(&sample)
}
/// Render exactly the logical square sent to the printer (before wire rotation).
// Legacy square-render entry point; kept for compatibility.
#[allow(dead_code)]
pub fn render_print(image: &RgbImage, crop: Crop, adjustments: Adjustments) -> RgbImage {
    adjustments.apply(crop.render(image))
}
pub fn render_for(
    image: &RgbImage,
    crop: Crop,
    adjustments: Adjustments,
    profile: crate::protocol::ModelProfile,
) -> RgbImage {
    let (w, h) = profile.dimensions();
    adjustments.apply(crop.render_for(image, w, h))
}
/// Exact final raster shared by desktop, REST jobs and offline proof.
/// The independent corrections run *after* manual edits, on the selected
/// final-size crop. Vendor LUTs and undocumented printer flags are excluded.
pub struct PreparedPhoto {
    pub image: RgbImage,
    pub analysis: Option<crate::fdia_auto::Analysis>,
}
pub fn prepare_photo(
    image: &RgbImage,
    crop: Crop,
    adjustments: Adjustments,
    profile: crate::protocol::ModelProfile,
    finish: crate::fdia_auto::AutoRecipe,
) -> Result<PreparedPhoto> {
    finish.validate()?;
    ensure!(image.width() > 0 && image.height() > 0, "Empty image");
    let base = render_for(image, crop, adjustments, profile);
    if finish == crate::fdia_auto::AutoRecipe::default() {
        return Ok(PreparedPhoto {
            image: base,
            analysis: None,
        });
    }
    let (image, analysis) = crate::fdia_auto::apply(&base, finish)?;
    Ok(PreparedPhoto {
        image,
        analysis: Some(analysis),
    })
}
/// Shared continuous inverse map for Studio and native film preview. All coordinates
/// are logical raster pixels; no intermediate rotated full-resolution allocation.
pub(crate) struct StudioGeometry {
    sw: f64,
    sh: f64,
    cx: f64,
    cy: f64,
    scale: f64,
    u: [f64; 2],
    v: [f64; 2],
    sign: f64,
    axes: [[f64; 2]; 2],
    limits: [f64; 2],
}
impl StudioGeometry {
    pub(crate) fn source_at(&self, x: f64, y: f64) -> (f64, f64) {
        let dx = x - self.cx;
        let dy = y - self.cy;
        (
            (dx * self.u[0] + dy * self.u[1]) * self.sign / self.scale + self.sw / 2.,
            (dx * self.v[0] + dy * self.v[1]) / self.scale + self.sh / 2.,
        )
    }
    pub(crate) fn uv(&self, x: f64, y: f64) -> egui::Pos2 {
        let (sx, sy) = self.source_at(x, y);
        egui::pos2(
            (sx / self.sw).clamp(0., 1.) as f32,
            (sy / self.sh).clamp(0., 1.) as f32,
        )
    }
    /// Drag in output coordinates, project onto the same crop axes as the renderer.
    pub(crate) fn pan(&self, crop: &mut Crop, dx: f64, dy: f64) {
        for (i, p) in [&mut crop.x, &mut crop.y].into_iter().enumerate() {
            if self.limits[i] > 1e-8 {
                *p = (*p
                    - ((dx * self.axes[i][0] + dy * self.axes[i][1]) / (2. * self.limits[i]))
                        as f32)
                    .clamp(0., 1.);
            }
        }
    }
}
pub(crate) fn studio_geometry(
    source: (u32, u32),
    crop: Crop,
    w: u32,
    h: u32,
    angle: f32,
    mirror: bool,
    fit: bool,
) -> StudioGeometry {
    let (sw, sh) = (f64::from(source.0), f64::from(source.1));
    let (wf, hf) = (f64::from(w), f64::from(h));
    let (sin, cos) = f64::from(angle).to_radians().sin_cos();
    let c = if cos.abs() < 1e-12 { 0. } else { cos };
    let t = if sin.abs() < 1e-12 { 0. } else { sin };
    let sign = if mirror { -1. } else { 1. };
    let u = [c, sign * t];
    let v = [-sign * t, c];
    let bw = c.abs() * sw + t.abs() * sh;
    let bh = t.abs() * sw + c.abs() * sh;
    let pu = c.abs() * wf + t.abs() * hf;
    let pv = t.abs() * wf + c.abs() * hf;
    let scale = if fit {
        (wf / bw).min(hf / bh)
    } else {
        (pu / sw).max(pv / sh)
    } * f64::from(crop.zoom);
    let (mut axes, limits) = if fit {
        (
            [[1., 0.], [0., 1.]],
            [
                ((bw * scale - wf) / 2.).max(0.),
                ((bh * scale - hf) / 2.).max(0.),
            ],
        )
    } else {
        let lu = ((sw * scale - pu) / 2.).max(0.);
        let lv = ((sh * scale - pv) / 2.).max(0.);
        if u[0].abs() < v[0].abs() {
            ([v, u], [lv, lu])
        } else {
            ([u, v], [lu, lv])
        }
    };
    if axes[0][0] < 0. {
        axes[0] = axes[0].map(|x| -x);
    }
    if axes[1][1] < 0. {
        axes[1] = axes[1].map(|x| -x);
    }
    let px = (1. - 2. * f64::from(crop.x)) * limits[0];
    let py = (1. - 2. * f64::from(crop.y)) * limits[1];
    let cx = wf / 2. + px * axes[0][0] + py * axes[1][0];
    let cy = hf / 2. + px * axes[0][1] + py * axes[1][1];
    StudioGeometry {
        sw,
        sh,
        cx,
        cy,
        scale,
        u,
        v,
        sign,
        axes,
        limits,
    }
}
pub(crate) fn studio_crop(
    img: &RgbImage,
    crop: Crop,
    w: u32,
    h: u32,
    angle: f32,
    mirror: bool,
    fit: bool,
) -> RgbImage {
    let g = studio_geometry(img.dimensions(), crop, w, h, angle, mirror, fit);
    let (sw, sh) = (g.sw, g.sh);
    RgbImage::from_fn(w, h, |x, y| {
        let (sx, sy) = g.source_at(f64::from(x) + 0.5, f64::from(y) + 0.5);
        if fit && (sx < 0. || sy < 0. || sx >= sw || sy >= sh) {
            return image::Rgb([255; 3]);
        }
        let sx = (sx - 0.5).clamp(0., sw - 1.);
        let sy = (sy - 0.5).clamp(0., sh - 1.);
        let (ix, iy) = (sx.floor() as u32, sy.floor() as u32);
        let (nx, ny) = (
            (ix + 1).min(img.width() - 1),
            (iy + 1).min(img.height() - 1),
        );
        let (fx, fy) = (sx.fract(), sy.fract());
        let a = img.get_pixel(ix, iy);
        let b = img.get_pixel(nx, iy);
        let d = img.get_pixel(ix, ny);
        let e = img.get_pixel(nx, ny);
        image::Rgb(std::array::from_fn(|k| {
            ((f64::from(a[k]) * (1. - fx) + f64::from(b[k]) * fx) * (1. - fy)
                + (f64::from(d[k]) * (1. - fx) + f64::from(e[k]) * fx) * fy)
                .round() as u8
        }))
    })
}

/// Native rotation uses the same sampling and corrections as Web Studio.
/// The established zero-angle preparation path remains unchanged.
pub(crate) fn prepare_rotated(
    image: &RgbImage,
    crop: Crop,
    adjustments: Adjustments,
    profile: crate::protocol::ModelProfile,
    finish: crate::fdia_auto::AutoRecipe,
    angle: f32,
) -> Result<PreparedPhoto> {
    if angle == 0. {
        return prepare_photo(image, crop, adjustments, profile, finish);
    }
    finish.validate()?;
    ensure!(
        angle.is_finite()
            && (-180.0..=180.0).contains(&angle)
            && image.width() > 0
            && image.height() > 0,
        "Invalid rotation or image"
    );
    let (w, h) = profile.dimensions();
    let base = adjustments.apply(studio_crop(image, crop, w, h, angle, false, false));
    if finish == crate::fdia_auto::AutoRecipe::default() {
        return Ok(PreparedPhoto {
            image: base,
            analysis: None,
        });
    }
    let (image, analysis) = crate::fdia_auto::apply(&base, finish)?;
    Ok(PreparedPhoto {
        image,
        analysis: Some(analysis),
    })
}
/// Inverse of the wire layout. Useful for verifying orientation without film.
#[cfg_attr(not(test), allow(dead_code))] // Used by geometry/wire regression tests.
pub fn decode_print(data: &[u8]) -> Result<RgbImage> {
    ensure!(
        data.len() == crate::protocol::IMAGE_BYTES,
        "Neplatná délka tiskových dat"
    );
    let rotated = RgbImage::from_fn(800, 800, |x, y| {
        let i = x as usize * 2400 + y as usize;
        Rgb([data[i], data[i + 800], data[i + 1600]])
    });
    Ok(imageops::rotate270(&rotated))
}
/// Logical portrait RGB: bottom-up rows, per-row R plane, G plane, B plane.
pub fn encode(image: &RgbImage) -> Result<Vec<u8>> {
    let (w, h) = image.dimensions();
    ensure!(
        matches!((w, h), (800, 800) | (600, 800)),
        "Nepodporovaný tiskový formát {w} × {h}"
    );
    // Equivalent to upstream InstaxImage.encodeImage: rotate clockwise, then column-planar.
    let mut out = vec![0; w as usize * h as usize * 3];
    let w = w as usize;
    for row in 0..h as usize {
        for x in 0..w {
            let p = image.get_pixel(x as u32, h - 1 - row as u32);
            for ch in 0..3 {
                out[(row * 3 + ch) * w + x] = p[ch];
            }
        }
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_finish_is_opt_in_and_model_aware() {
        use crate::{fdia_auto::AutoRecipe, protocol::ModelProfile};
        let source = RgbImage::from_pixel(19, 31, Rgb([80, 85, 90]));
        for profile in [ModelProfile::Sp2, ModelProfile::Sp3, ModelProfile::LinkWide] {
            let base = render_for(&source, Crop::default(), Adjustments::default(), profile);
            let p = prepare_photo(
                &source,
                Crop::default(),
                Adjustments::default(),
                profile,
                AutoRecipe::default(),
            )
            .unwrap();
            assert_eq!(p.image, base);
            assert!(p.analysis.is_none());
            let p = prepare_photo(
                &source,
                Crop::default(),
                Adjustments::default(),
                profile,
                AutoRecipe {
                    exposure: 100,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(p.image.dimensions(), profile.dimensions());
            assert!(p.analysis.is_some());
            assert!(p.image.get_pixel(0, 0)[0] > 80);
        }
        assert!(
            prepare_photo(
                &source,
                Crop::default(),
                Adjustments::default(),
                ModelProfile::Sp3,
                AutoRecipe {
                    noise: 101,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
    #[test]
    fn white_balance_neutral_and_cast() {
        let gray = RgbImage::from_pixel(16, 16, Rgb([120, 120, 120]));
        assert_eq!(white_balance_sample(&gray), Some((0., 0.)));
        let warm = RgbImage::from_pixel(16, 16, Rgb([135, 120, 105]));
        assert_eq!(white_balance_sample(&warm), Some((-23., 0.)));
        let green = RgbImage::from_pixel(16, 16, Rgb([120, 140, 120]));
        assert_eq!(white_balance_sample(&green), Some((0., 30.)));
    }
    #[test]
    fn white_balance_abstains() {
        for p in [[250, 10, 10], [0, 0, 0], [255, 255, 255]] {
            assert_eq!(
                white_balance_sample(&RgbImage::from_pixel(16, 16, Rgb(p))),
                None
            );
        }
        assert_eq!(
            white_balance_sample(&RgbImage::from_pixel(2, 2, Rgb([120, 120, 120]))),
            None
        );
        let sparse = RgbImage::from_fn(20, 20, |x, y| {
            if y == 0 && x < 8 {
                Rgb([120, 120, 120])
            } else {
                Rgb([0, 200, 0])
            }
        });
        assert_eq!(white_balance_sample(&sparse), None);
    }
    #[test]
    fn histogram_uses_crop() {
        let im = RgbImage::from_fn(200, 100, |x, _| {
            if x < 100 {
                Rgb([0, 0, 0])
            } else {
                Rgb([255, 255, 255])
            }
        });
        let bins = histogram_for(
            &im,
            Crop {
                zoom: 1.,
                x: 0.,
                y: 0.5,
            },
            100,
            100,
            Adjustments::default(),
        );
        assert!(bins[0][0] > 0);
        assert_eq!(bins[0][255], 0);
    }
    #[test]
    fn white_balance_uses_crop() {
        let im = RgbImage::from_fn(200, 100, |x, _| {
            if x < 100 {
                Rgb([135, 120, 105])
            } else {
                Rgb([105, 120, 135])
            }
        });
        assert_eq!(
            auto_white_balance_for(
                &im,
                Crop {
                    zoom: 1.,
                    x: 0.,
                    y: 0.5
                },
                100,
                100
            ),
            Some((-23., 0.))
        );
        assert_eq!(
            auto_white_balance_for(
                &im,
                Crop {
                    zoom: 1.,
                    x: 1.,
                    y: 0.5
                },
                100,
                100
            ),
            Some((23., 0.))
        );
    }
    #[test]
    fn auto_tone_uses_selected_area() {
        let im = RgbImage::from_fn(200, 100, |x, _| {
            if x < 100 {
                Rgb([0, 0, 0])
            } else {
                Rgb([255, 255, 255])
            }
        });
        assert_eq!(
            auto_tone_for(
                &im,
                Crop {
                    zoom: 1.,
                    x: 0.,
                    y: 0.5
                },
                100,
                100
            )
            .0,
            35.
        );
        assert_eq!(
            auto_tone_for(
                &im,
                Crop {
                    zoom: 1.,
                    x: 1.,
                    y: 0.5
                },
                100,
                100
            )
            .0,
            -35.
        );
    }
    #[test]
    fn print_stats_counts_pixels_not_channels() {
        let im = RgbImage::from_raw(4, 1, vec![0, 0, 0, 255, 255, 255, 0, 100, 255, 15, 20, 25])
            .unwrap();
        let s = PrintStats::from_image(&im);
        assert_eq!(
            (s.pixels, s.near_black, s.near_white, s.channel_endpoints),
            (4, 1, 1, 3)
        );
        assert_eq!(s.percent(s.near_black), 25.);
        assert_eq!(PrintStats::default().percent(1), 0.);
    }
    #[test]
    fn tonal_curve_bounds_and_monotonicity() {
        for s in [-100., 0., 100.] {
            for h in [-100., 0., 100.] {
                for m in [-100., 0., 100.] {
                    let mut prev = 0.;
                    for x in 0..=255 {
                        let v = tone_curve(x as f32, s, h, m);
                        assert!(v >= prev - 0.0001 && (0. ..=255.).contains(&v));
                        prev = v;
                    }
                    assert_eq!(tone_curve(0., s, h, m), 0.);
                    assert_eq!(tone_curve(255., s, h, m), 255.);
                }
            }
        }
        assert_eq!(tone_curve(100., 0., 0., 0.), 100.);
        assert!(tone_curve(64., 100., 0., 0.) > 64.);
        assert!(tone_curve(192., 0., -100., 0.) < 192.);
    }
    #[test]
    fn soft_tone_keeps_neutral_gray() {
        let im = RgbImage::from_pixel(1, 1, Rgb([100, 100, 100]));
        let out = Adjustments {
            shadows: 30.,
            highlights: -20.,
            midtones: 12.,
            ..Default::default()
        }
        .apply(im);
        let p = out.get_pixel(0, 0);
        assert_eq!(p[0], p[1]);
        assert_eq!(p[1], p[2]);
    }
    #[test]
    fn tone_and_histogram() {
        let black = RgbImage::new(4, 4);
        assert_eq!(histogram(&black)[0][0], 16);
        assert_eq!(auto_tone(&black).0, 35.);
        let white = RgbImage::from_pixel(4, 4, Rgb([255, 255, 255]));
        assert_eq!(auto_tone(&white).0, -35.);
    }
    #[test]
    fn mini_geometry_and_encoding() {
        let c = Crop::default();
        assert_eq!(c.rect_for(4000, 3000, 600, 800), (875, 0, 2250, 3000));
        let mut im = RgbImage::new(600, 800);
        im.put_pixel(0, 0, Rgb([21, 42, 63]));
        let raw = encode(&im).unwrap();
        assert_eq!(raw.len(), 1_440_000);
        assert_eq!(
            [
                raw[799 * 1800],
                raw[799 * 1800 + 600],
                raw[799 * 1800 + 1200]
            ],
            [21, 42, 63]
        );
    }
    #[test]
    fn planar_and_rotation() {
        let mut img = RgbImage::new(800, 800);
        img.put_pixel(0, 0, Rgb([21, 42, 63]));
        let raw = encode(&img).unwrap();
        assert_eq!(raw.len(), 1_920_000);
        assert_eq!(
            [
                raw[799 * 2400],
                raw[799 * 2400 + 800],
                raw[799 * 2400 + 1600]
            ],
            [21, 42, 63]
        );
    }
    #[test]
    fn wire_matches_bottom_up_rows() {
        let img = RgbImage::from_fn(800, 800, |x, y| {
            Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8])
        });
        let raw = encode(&img).unwrap();
        for row in [0usize, 1, 399, 799] {
            for x in [0usize, 1, 401, 799] {
                let pixel = img.get_pixel(x as u32, (799 - row) as u32);
                for ch in 0..3 {
                    assert_eq!(raw[row * 2400 + ch * 800 + x], pixel[ch]);
                }
            }
        }
    }
    #[test]
    fn corrections_and_wire_roundtrip() {
        let mut img = RgbImage::from_pixel(800, 800, Rgb([100, 120, 140]));
        img.put_pixel(799, 0, Rgb([1, 2, 3]));
        assert_eq!(Adjustments::default().apply(img.clone()), img);
        let gray = Adjustments {
            saturation: -100.,
            ..Default::default()
        }
        .apply(img.clone());
        assert_eq!(gray.get_pixel(10, 10)[0], gray.get_pixel(10, 10)[2]);
        assert_eq!(decode_print(&encode(&img).unwrap()).unwrap(), img);
    }
    #[test]
    fn crop_geometry() {
        let c = Crop::default();
        assert_eq!(c.rect(4000, 3000), (500, 0, 3000));
        assert_eq!(
            Crop {
                zoom: 2.,
                x: 1.,
                y: 0.
            }
            .rect(4000, 3000),
            (2500, 0, 1500)
        );
    }
}

#[cfg(test)]
mod studio_geometry_tests {
    use super::*;
    #[test]
    fn rotated_cover_keeps_all_four_corners_inside_source() {
        for (w, h) in [(600, 800), (800, 800), (1260, 840)] {
            for angle in [
                -180., -135.5, -90., -45., -0.1, 0., 0.1, 45., 90., 135.5, 180.,
            ] {
                for zoom in [1., 2., 8.] {
                    for x in [0., 0.5, 1.] {
                        for y in [0., 0.5, 1.] {
                            let g = studio_geometry(
                                (640, 480),
                                Crop { zoom, x, y },
                                w,
                                h,
                                angle,
                                false,
                                false,
                            );
                            for (px, py) in [
                                (0., 0.),
                                (f64::from(w), 0.),
                                (f64::from(w), f64::from(h)),
                                (0., f64::from(h)),
                            ] {
                                let (sx, sy) = g.source_at(px, py);
                                assert!(
                                    (-1e-6..=640.000001).contains(&sx)
                                        && (-1e-6..=480.000001).contains(&sy),
                                    "{angle} {zoom} {x} {y} {sx} {sy}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn quarter_turn_matches_imageops_and_preserves_source() {
        let source = RgbImage::from_fn(11, 7, |x, y| Rgb([x as u8, y as u8, (x + y) as u8]));
        let cropped = studio_crop(&source, Crop::default(), 7, 11, 90., false, false);
        assert_eq!(cropped, imageops::rotate90(&source));
        let cropped = studio_crop(&source, Crop::default(), 7, 11, -90., false, false);
        assert_eq!(cropped, imageops::rotate270(&source));
        assert_eq!(source.dimensions(), (11, 7));
    }
    #[test]
    fn rotated_prepare_preserves_output_format() {
        use crate::{fdia_auto::AutoRecipe, protocol::ModelProfile};
        let source = RgbImage::from_pixel(19, 31, Rgb([100, 120, 150]));
        for profile in [ModelProfile::Sp2, ModelProfile::Sp3, ModelProfile::LinkWide] {
            let prepared = prepare_rotated(
                &source,
                Crop::default(),
                Adjustments::default(),
                profile,
                AutoRecipe::default(),
                37.2,
            )
            .unwrap();
            assert_eq!(prepared.image.dimensions(), profile.dimensions());
            assert!(prepared.image.pixels().all(|p| p.0 == [100, 120, 150]));
        }
    }
}
