//! Offline analysis only. Does not open a printer or enqueue a job.
use anyhow::{Result, ensure};
use image::RgbImage;

pub(crate) struct Measurement {
    pub bytes: usize,
    pub quality: u8,
    pub mean_absolute_error: f64,
    pub payload: Option<[u8; 8]>,
}

/// Static Mini Link+ serializer example; never passed to a transport.
fn example_payload(len: usize, rich: bool, double: bool) -> Result<[u8; 8]> {
    ensure!(len > 0, "Prázdný JPEG");
    let mut payload = [2, if rich { 8 } else { 0 }, u8::from(double), 0, 0, 0, 0, 0];
    payload[4..].copy_from_slice(&u32::try_from(len)?.to_be_bytes());
    Ok(payload)
}

pub(crate) fn measure(img: &RgbImage, limit: usize, rich: bool) -> Result<Measurement> {
    ensure!(img.width() > 0 && img.height() > 0, "Prázdný obraz");
    // Use the current desktop encoder, not Android's encoder or guessed firmware limits.
    let (jpeg, quality) = crate::ble::jpeg_encode_with_quality(img, limit)?;
    let decoded = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg)?.to_rgb8();
    ensure!(
        decoded.dimensions() == img.dimensions(),
        "JPEG: nesouhlasí rozměry"
    );
    let sum: u64 = decoded
        .as_raw()
        .iter()
        .zip(img.as_raw())
        .map(|(&a, &b)| u64::from(a.abs_diff(b)))
        .sum();
    let payload = match img.dimensions() {
        (600, 800) => Some(example_payload(jpeg.len(), rich, false)?),
        (1200, 1600) => Some(example_payload(jpeg.len(), rich, true)?),
        _ => None,
    };
    Ok(Measurement {
        bytes: jpeg.len(),
        quality,
        mean_absolute_error: sum as f64 / img.as_raw().len() as f64,
        payload,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_flags_and_length() {
        for (rich, double, expected) in [
            (false, false, [2, 0, 0, 0]),
            (true, false, [2, 8, 0, 0]),
            (false, true, [2, 0, 1, 0]),
            (true, true, [2, 8, 1, 0]),
        ] {
            let p = example_payload(65536, rich, double).unwrap();
            assert_eq!(p[..4], expected);
            assert_eq!(p[4..], [0, 1, 0, 0]);
        }
        assert!(example_payload(0, false, false).is_err());
    }
    #[test]
    fn actual_jpeg_measurement() {
        let img = RgbImage::from_pixel(600, 800, image::Rgb([120, 60, 30]));
        let m = measure(&img, 55000, false).unwrap();
        assert!(m.bytes <= 55000 && (1..=100).contains(&m.quality));
        assert!(m.mean_absolute_error.is_finite());
        let p = m.payload.unwrap();
        assert_eq!(p[..4], [2, 0, 0, 0]);
        assert_eq!(
            u32::from_be_bytes(p[4..].try_into().unwrap()) as usize,
            m.bytes
        );
        assert!(measure(&img, 1, false).is_err());
        let m = measure(
            &RgbImage::from_pixel(16, 16, image::Rgb([50, 60, 70])),
            4000,
            true,
        )
        .unwrap();
        assert!(m.payload.is_none());
        assert!(measure(&RgbImage::new(0, 0), 4000, false).is_err());
    }
}
