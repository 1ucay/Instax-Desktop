//! Independent, read-only decoding of observed FFPF profile containers.
//! Raw axes/channels deliberately do not assert vendor color-space semantics.
use std::collections::BTreeSet;

pub type Result<T> = std::result::Result<T, String>;
fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned())
    }
}
fn bytes_at(data: &[u8], offset: usize, len: usize) -> Result<&[u8]> {
    let end = offset.checked_add(len).ok_or("Offset overflow")?;
    data.get(offset..end)
        .ok_or_else(|| "Truncated profile".into())
}
fn u32_at(data: &[u8], offset: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        bytes_at(data, offset, 4)?.try_into().unwrap(),
    ))
}
fn words(data: &[u8]) -> Result<Vec<u16>> {
    require(data.len() % 2 == 0, "Odd word count")?;
    Ok(data
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect())
}
#[derive(Debug, Clone, serde::Serialize)]
pub struct Section {
    pub tag: String,
    pub offset: usize,
    pub length: usize,
}
#[derive(Debug, Clone)]
pub enum Table {
    Curves([Vec<u16>; 3]),
    Grid(Grid),
    Opaque,
}
impl Table {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Curves(_) => "1D",
            Self::Grid(_) => "3D",
            Self::Opaque => "metadata",
        }
    }
}
#[derive(Debug, Clone)]
pub struct Grid {
    pub axes: [Vec<u16>; 3],
    pub values: Vec<[u16; 3]>,
}
impl Grid {
    pub fn at(&self, x: usize, y: usize, z: usize) -> Option<[u16; 3]> {
        let [a, b, c] = self.axes.each_ref().map(Vec::len);
        if x >= a || y >= b || z >= c {
            return None;
        }
        self.values.get((x * b + y) * c + z).copied()
    }
    // Coordinates in stored axis units; clamp outside domain. This is our interpolation,
    // not a claim about the original engine's tetrahedral/trilinear choice or RGB ordering.
    pub fn sample(&self, coordinates: [f64; 3]) -> Option<[f64; 3]> {
        if coordinates.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let mut brackets = [(0usize, 0usize, 0.0); 3];
        for (i, axis) in self.axes.iter().enumerate() {
            if axis.len() < 2 {
                return None;
            }
            let x = coordinates[i].clamp(f64::from(axis[0]), f64::from(*axis.last()?));
            let hi = axis
                .partition_point(|&a| f64::from(a) <= x)
                .clamp(1, axis.len() - 1);
            let lo = hi - 1;
            let width = f64::from(axis[hi]) - f64::from(axis[lo]);
            if width <= 0.0 {
                return None;
            }
            brackets[i] = (lo, hi, (x - f64::from(axis[lo])) / width);
        }
        let mut out = [0.0; 3];
        for mask in 0..8 {
            let mut indices = [0; 3];
            let mut weight = 1.0;
            for i in 0..3 {
                let (lo, hi, t) = brackets[i];
                if mask & (1 << i) == 0 {
                    indices[i] = lo;
                    weight *= 1.0 - t;
                } else {
                    indices[i] = hi;
                    weight *= t;
                }
            }
            let value = self.at(indices[0], indices[1], indices[2])?;
            for c in 0..3 {
                out[c] += weight * f64::from(value[c]);
            }
        }
        Some(out)
    }
}
#[derive(Debug, Clone)]
pub struct Profile {
    pub sections: Vec<Section>,
    pub data_type: u32,
    pub data_name: String,
    pub table: Table,
}
impl Profile {
    pub fn parse(data: &[u8]) -> Result<Self> {
        require(data.len() <= 1024 * 1024, "Profile exceeds 1 MiB")?;
        require(bytes_at(data, 0, 4)? == b"FFPF", "Unknown profile magic")?;
        require(u32_at(data, 4)? == 1, "Unknown FFPF version")?;
        let count = u32_at(data, 12)? as usize;
        require((1..=64).contains(&count), "Invalid section count")?;
        let directory_end = 16 + count * 12;
        bytes_at(data, 0, directory_end)?;
        let mut names = BTreeSet::new();
        let mut sections = Vec::new();
        for i in 0..count {
            let p = 16 + i * 12;
            let raw = bytes_at(data, p, 4)?;
            require(
                raw.iter().all(|b| b.is_ascii_graphic()),
                "Invalid section tag",
            )?;
            let tag = std::str::from_utf8(raw)
                .map_err(|e| e.to_string())?
                .to_owned();
            require(names.insert(tag.clone()), "Duplicate section tag")?;
            let offset = u32_at(data, p + 4)? as usize;
            let length = u32_at(data, p + 8)? as usize;
            require(
                offset >= directory_end && length > 0,
                "Invalid section bounds",
            )?;
            bytes_at(data, offset, length)?;
            sections.push(Section {
                tag,
                offset,
                length,
            });
        }
        let mut ordered: Vec<_> = sections.iter().collect();
        ordered.sort_by_key(|s| s.offset);
        require(
            ordered
                .windows(2)
                .all(|p| p[0].offset + p[0].length <= p[1].offset),
            "Overlapping sections",
        )?;
        let section = sections
            .iter()
            .find(|s| s.tag == "DATA")
            .ok_or("Missing DATA")?;
        let d = bytes_at(data, section.offset, section.length)?;
        let data_type = u32_at(d, 8)?;
        let name_len = u32_at(d, 12)? as usize;
        require((1..=128).contains(&name_len), "Invalid DATA name length")?;
        let name = bytes_at(d, 16, name_len)?;
        let data_name = std::str::from_utf8(name.split(|b| *b == 0).next().unwrap_or(&[]))
            .map_err(|e| e.to_string())?
            .to_owned();
        let table = match (data_type, data_name.as_str()) {
            (1, "OUTPUT_10TO8_1DTBL") | (1, "INPUT_1DTBL1") => {
                let n = if data_name.starts_with("OUTPUT") {
                    1024
                } else {
                    256
                };
                let start = 60 + name_len;
                require(d.len() == start + 6 * n, "Unexpected 1D table length")?;
                let v = words(&d[start..])?;
                let curves = std::array::from_fn(|i| v[i * n..(i + 1) * n].to_vec());
                Table::Curves(curves)
            }
            (3, "OUTPUT_3DLUT") | (3, "INPUT_3DTBL") => {
                let mut pos = 60 + name_len;
                let mut axes: [Vec<u16>; 3] = Default::default();
                for axis in &mut axes {
                    let n = u32_at(d, pos)? as usize;
                    pos += 4;
                    require((2..=64).contains(&n), "Invalid axis length")?;
                    *axis = words(bytes_at(d, pos, n * 2)?)?;
                    pos += n * 2;
                    require(axis.windows(2).all(|p| p[0] < p[1]), "Non-monotonic axis")?;
                }
                let count = axes.iter().map(Vec::len).product::<usize>();
                require(d.len() == pos + count * 6, "Unexpected 3D table length")?;
                let raw = words(&d[pos..])?;
                let values = raw.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
                Table::Grid(Grid { axes, values })
            }
            _ => Table::Opaque,
        };
        Ok(Self {
            sections,
            data_type,
            data_name,
            table,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn synthetic(data: &[u8]) -> Vec<u8> {
        let mut v = b"FFPF".to_vec();
        for x in [1u32, 0, 1] {
            v.extend(x.to_le_bytes());
        }
        v.extend(b"DATA");
        v.extend(28u32.to_le_bytes());
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }
    #[test]
    fn malformed_never_panics() {
        let mut d = vec![0; 16];
        d[12] = 1;
        d.push(b'X');
        let p = synthetic(&d);
        assert!(Profile::parse(&p).is_ok());
        for n in 0..p.len() {
            assert!(Profile::parse(&p[..n]).is_err());
        }
        let mut bad = p.clone();
        bad[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Profile::parse(&bad).is_err());
        let mut bad = p.clone();
        bad[0] = 0;
        assert!(Profile::parse(&bad).is_err());
    }
    #[test]
    fn nonuniform_grid_interpolation() {
        let axes = [vec![0, 10], vec![0, 20], vec![0, 40]];
        let values = (0..8)
            .map(|m| {
                [
                    if m & 4 != 0 { 10 } else { 0 },
                    if m & 2 != 0 { 20 } else { 0 },
                    if m & 1 != 0 { 40 } else { 0 },
                ]
            })
            .collect();
        let g = Grid { axes, values };
        assert_eq!(g.sample([2.5, 10.0, 30.0]), Some([2.5, 10.0, 30.0]));
        assert_eq!(g.sample([-1.0, 99.0, 40.0]), Some([0.0, 20.0, 40.0]));
        assert!(g.sample([f64::NAN, 0., 0.]).is_none());
        assert_eq!(g.at(1, 1, 1), Some([10, 20, 40]));
        assert!(g.at(2, 0, 0).is_none());
    }
}
