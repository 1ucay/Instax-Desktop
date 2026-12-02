//! Observed numeric layouts; the meaning of individual coefficients is unresolved.
use crate::fdia_profile::Result;
use serde::Serialize;
#[derive(Debug, Clone, Serialize)]
pub enum Parameters {
    Awb {
        rows: Vec<[f64; 31]>,
        curve_entries: usize,
        curve_formula: String,
        formula_matches: bool,
        curve_first: f64,
        curve_last: f64,
        opaque_bytes: usize,
    },
    Exposure {
        triples: Vec<[f64; 3]>,
        tail: Vec<f64>,
    },
    SoftFocus {
        knots: Vec<i32>,
        rows: Vec<[f64; 4]>,
    },
    HyperTone {
        words: Vec<u16>,
        coefficients: Vec<f64>,
    },
    WordCurves {
        blocks: Vec<Vec<u16>>,
    },
}
/// Exact function fitted and exhaustively verified against both supplied
/// Setup12_10.dat files (three identical 4096-word blocks per file).
/// This is a raw code-value mapping; the pipeline location is not established.
pub fn setup12_to_10(value: u16) -> Option<u16> {
    if value > 4095 {
        return None;
    }
    Some((value.saturating_sub(256) / 2).min(1023))
}
/// Verify table identity, all three blocks, before reporting equivalence.
pub fn verify_setup12_to_10(parameters: &Parameters) -> bool {
    let Parameters::WordCurves { blocks } = parameters else {
        return false;
    };
    blocks.len() == 3
        && blocks.iter().all(|block| {
            block.len() == 4096
                && block
                    .iter()
                    .enumerate()
                    .all(|(i, &v)| setup12_to_10(i as u16) == Some(v))
        })
}
/// Exact observed LUT threshold lists; no claim about the meaning of the weight.
const WEIGHT10: [u16; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 13, 15, 17, 21, 29];
const WEIGHT12: [u16; 31] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 22, 24, 26, 28, 30, 32,
    34, 38, 42, 50, 58,
];
pub fn lut_weight(value: u16, twelve_bit: bool) -> Option<u16> {
    let (thresholds, max): (&[u16], u16) = if twelve_bit {
        (&WEIGHT12, 4095)
    } else {
        (&WEIGHT10, 1023)
    };
    if value > max {
        return None;
    }
    Some((thresholds.partition_point(|&threshold| threshold <= value) - 1) as u16)
}
pub fn verify_lut_weights(ten: &Parameters, twelve: &Parameters) -> bool {
    let (Parameters::WordCurves { blocks: a }, Parameters::WordCurves { blocks: b }) =
        (ten, twelve)
    else {
        return false;
    };
    if a.len() != 1 || b.len() != 1 || a[0].len() != 1024 || b[0].len() != 4096 {
        return false;
    }
    a[0].iter().enumerate().all(|(i, &v)| {
        lut_weight(i as u16, false) == Some(v) && b[0][2 * i] / 2 == v && b[0][2 * i + 1] / 2 == v
    }) && b[0]
        .iter()
        .enumerate()
        .all(|(i, &v)| lut_weight(i as u16, true) == Some(v))
}
/// Exact observed segment at byte offset 744, rounded to f32 then stored as f64.
/// No claim about its role in the vendor AWB algorithm.
pub fn awb_curve_value(index: usize) -> Option<f64> {
    if index >= 4096 {
        return None;
    }
    Some(f64::from(10f64.powf(1.5 - index as f64 / 512.) as f32))
}
fn doubles(b: &[u8]) -> Result<Vec<f64>> {
    if b.len() % 8 != 0 {
        return Err("Invalid f64 length".into());
    }
    let v: Vec<_> = b
        .chunks_exact(8)
        .map(|p| f64::from_le_bytes(p.try_into().unwrap()))
        .collect();
    if v.iter().any(|x| !x.is_finite()) {
        return Err("Non-finite coefficient".into());
    }
    Ok(v)
}
fn words(b: &[u8]) -> Vec<u16> {
    b.chunks_exact(2)
        .map(|p| u16::from_le_bytes(p.try_into().unwrap()))
        .collect()
}
impl Parameters {
    pub fn parse(path: &str, b: &[u8]) -> Result<Option<Self>> {
        let prefix = "data/Param/Setup/";
        let Some(name) = path.strip_prefix(prefix) else {
            return Ok(None);
        };
        let size = match name {
            "Dsc/Awb.dat" => 117010,
            "Dsc/AeCorrectCoef.dat" => 288,
            "Dsc/SoftFocusPrm.dat" => 184,
            "Dsc/ProHytPrm.dat" => 40,
            "Dsc/lutw.dat" => 2048,
            "Dsc/lutw12.dat" => 8192,
            "Dsc/Setup12_10.dat" | "Scnrref/Setup12_10.dat" => 24576,
            _ => return Ok(None),
        };
        if b.len() != size {
            return Err(format!("Unexpected parameter size: {name}"));
        }
        Ok(Some(match name {
            "Dsc/Awb.dat" => {
                let rows = doubles(&b[..744])?
                    .chunks_exact(31)
                    .map(|p| p.try_into().unwrap())
                    .collect();
                let curve = doubles(&b[744..33512])?;
                let formula_matches = curve
                    .iter()
                    .enumerate()
                    .all(|(i, &v)| awb_curve_value(i) == Some(v));
                Self::Awb {
                    rows,
                    curve_entries: curve.len(),
                    curve_formula: "f64(f32(10^(1.5 - i/512))), i=0..4095".into(),
                    formula_matches,
                    curve_first: curve[0],
                    curve_last: curve[curve.len() - 1],
                    opaque_bytes: b.len() - 33512,
                }
            }
            "Dsc/AeCorrectCoef.dat" => {
                let v = doubles(b)?;
                Self::Exposure {
                    triples: v[..27]
                        .chunks_exact(3)
                        .map(|p| p.try_into().unwrap())
                        .collect(),
                    tail: v[27..].to_vec(),
                }
            }
            "Dsc/SoftFocusPrm.dat" => {
                let knots = b[..24]
                    .chunks_exact(4)
                    .map(|p| i32::from_le_bytes(p.try_into().unwrap()))
                    .collect();
                let v = doubles(&b[24..])?;
                Self::SoftFocus {
                    knots,
                    rows: v.chunks_exact(4).map(|p| p.try_into().unwrap()).collect(),
                }
            }
            "Dsc/ProHytPrm.dat" => Self::HyperTone {
                words: words(&b[..8]),
                coefficients: doubles(&b[8..])?,
            },
            _ => {
                let values = words(b);
                let block_size = if size == 24576 { 4096 } else { values.len() };
                let blocks = values
                    .chunks_exact(block_size)
                    .map(<[u16]>::to_vec)
                    .collect();
                Self::WordCurves { blocks }
            }
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_wrong_size_and_nonfinite() {
        let path = "data/Param/Setup/Dsc/AeCorrectCoef.dat";
        assert!(Parameters::parse(path, &[0; 1]).is_err());
        let mut b = vec![0; 288];
        b[..8].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(Parameters::parse(path, &b).is_err());
    }
    #[test]
    fn exact_setup12_mapping() {
        for (i, v) in [
            (0, 0),
            (256, 0),
            (257, 0),
            (258, 1),
            (512, 128),
            (1024, 384),
            (2048, 896),
            (2301, 1022),
            (2302, 1023),
            (4095, 1023),
        ] {
            assert_eq!(setup12_to_10(i), Some(v));
        }
        assert_eq!(setup12_to_10(4096), None);
        let block: Vec<_> = (0..4096u16).map(|i| setup12_to_10(i).unwrap()).collect();
        let mut blocks = vec![block; 3];
        assert!(verify_setup12_to_10(&Parameters::WordCurves {
            blocks: blocks.clone()
        }));
        blocks[1][512] = 127;
        assert!(!verify_setup12_to_10(&Parameters::WordCurves { blocks }));
    }
    #[test]
    fn weight_thresholds() {
        let a = Parameters::WordCurves {
            blocks: vec![(0..1024).map(|i| lut_weight(i, false).unwrap()).collect()],
        };
        let mut b = Parameters::WordCurves {
            blocks: vec![(0..4096).map(|i| lut_weight(i, true).unwrap()).collect()],
        };
        assert!(verify_lut_weights(&a, &b));
        assert_eq!(lut_weight(28, false), Some(14));
        assert_eq!(lut_weight(29, false), Some(15));
        assert_eq!(lut_weight(58, true), Some(30));
        assert_eq!(lut_weight(4096, true), None);
        if let Parameters::WordCurves { blocks } = &mut b {
            blocks[0][58] = 29;
        }
        assert!(!verify_lut_weights(&a, &b));
    }
    #[test]
    fn awb_curve() {
        assert_eq!(awb_curve_value(768), Some(1.));
        assert_eq!(awb_curve_value(1280), Some(f64::from(0.1f32)));
        assert!(awb_curve_value(4096).is_none());
        let mut b = vec![0; 117010];
        for i in 0..4096 {
            b[744 + i * 8..752 + i * 8].copy_from_slice(&awb_curve_value(i).unwrap().to_le_bytes());
        }
        let path = "data/Param/Setup/Dsc/Awb.dat";
        assert!(matches!(
            Parameters::parse(path, &b).unwrap(),
            Some(Parameters::Awb {
                formula_matches: true,
                curve_entries: 4096,
                ..
            })
        ));
        b[744] = 1;
        assert!(matches!(
            Parameters::parse(path, &b).unwrap(),
            Some(Parameters::Awb {
                formula_matches: false,
                ..
            })
        ));
    }
    #[test]
    fn word_tables() {
        let v: Vec<u8> = (0..1024u16).flat_map(u16::to_le_bytes).collect();
        let Some(Parameters::WordCurves { blocks }) =
            Parameters::parse("data/Param/Setup/Dsc/lutw.dat", &v).unwrap()
        else {
            panic!()
        };
        assert_eq!(blocks[0][1023], 1023);
    }
}
