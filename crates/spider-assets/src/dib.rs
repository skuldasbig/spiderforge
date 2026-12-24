//! Unkomprimierte Windows-Bitmaps, wie sie in Ressourcen liegen (ohne Dateikopf).

use crate::AssetError;
use crate::bytes::{slice, u16_at, u32_at};
use spider_engine::Image;

struct Header {
    width: usize,
    height: usize,
    bits: usize,
    palette: Vec<u32>,
    /// wo die Bildpunkte beginnen
    pixels: usize,
}

const BI_RGB: u32 = 0;

fn header(data: &[u8]) -> Result<Header, AssetError> {
    let size = u32_at(data, 0)? as usize;
    let old = size == 12; // BITMAPCOREHEADER
    let (width, height, bits) = if old {
        (u16_at(data, 4)? as usize, u16_at(data, 6)? as usize, u16_at(data, 10)? as usize)
    } else {
        if u32_at(data, 16)? != BI_RGB {
            return Err(AssetError::UnknownFormat);
        }
        (u32_at(data, 4)? as usize, u32_at(data, 8)? as usize, u16_at(data, 14)? as usize)
    };
    if !matches!(bits, 1 | 4 | 8 | 24) || width == 0 || width > 1024 || height == 0 || height > 1024 {
        return Err(AssetError::UnknownFormat);
    }
    let colors = match (bits, if old { 0 } else { u32_at(data, 32)? as usize }) {
        (24, _) => 0,
        (_, 0) => 1 << bits,
        (_, used) => used.min(1 << bits),
    };
    let entry = if old { 3 } else { 4 };
    let palette = slice(data, size, colors * entry)?
        .chunks_exact(entry)
        .map(|c| u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]))
        .collect();
    Ok(Header { width, height, bits, palette, pixels: size + colors * entry })
}

/// Zeilen sind auf vier Bytes aufgefüllt.
fn stride(width: usize, bits: usize) -> usize {
    (width * bits).div_ceil(32) * 4
}

/// Zeilen stehen von unten nach oben in der Datei.
fn pixels(data: &[u8], h: &Header) -> Result<Vec<u32>, AssetError> {
    let stride = stride(h.width, h.bits);
    let all = slice(data, h.pixels, stride * h.height)?;
    let mut out = Vec::with_capacity(h.width * h.height);
    for row in all.chunks_exact(stride).rev() {
        for x in 0..h.width {
            out.push(if h.bits == 24 {
                u32::from(row[x * 3 + 2]) << 16 | u32::from(row[x * 3 + 1]) << 8 | u32::from(row[x * 3])
            } else {
                let shift = 8 - h.bits - x * h.bits % 8;
                let index = row[x * h.bits / 8] >> shift & ((1u16 << h.bits) - 1) as u8;
                h.palette.get(index as usize).copied().unwrap_or(0)
            });
        }
    }
    Ok(out)
}

pub fn bitmap(data: &[u8]) -> Result<Image, AssetError> {
    let h = header(data)?;
    Ok(Image { width: h.width as i32, height: h.height as i32, pixels: pixels(data, &h)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core_header(width: u16, height: u16, bits: u16) -> Vec<u8> {
        [
            &12u32.to_le_bytes()[..],
            &width.to_le_bytes(),
            &height.to_le_bytes(),
            &1u16.to_le_bytes(),
            &bits.to_le_bytes(),
        ]
        .concat()
    }

    #[test]
    fn one_bit_rows_run_from_bottom_to_top() {
        let mut data = core_header(9, 2, 1);
        data.extend([0, 0, 0, 0x30, 0x20, 0x10]); // schwarz, 0x102030
        data.extend([0b1000_0000, 0b1000_0000, 0, 0]); // untere Zeile: erster und letzter Punkt
        data.extend([0b0100_0000, 0, 0, 0]);
        let image = bitmap(&data).unwrap();
        let set: Vec<usize> = (0..18).filter(|&i| image.pixels[i] == 0x10_20_30).collect();
        assert_eq!(set, [1, 9, 17]);
        assert_eq!(bitmap(&data[..data.len() - 1]), Err(AssetError::Damaged));
    }

    #[test]
    fn four_and_twenty_four_bits() {
        let mut data = core_header(3, 1, 4);
        data.extend((0..16u8).flat_map(|i| [i, 0, 0]));
        data.extend([0x1F, 0x70, 0, 0]);
        assert_eq!(bitmap(&data).unwrap().pixels, [1, 15, 7]);
        let mut data = core_header(1, 1, 24);
        data.extend([3, 2, 1, 0]);
        assert_eq!(bitmap(&data).unwrap().pixels, [0x01_02_03]);
    }

    #[test]
    fn impossible_sizes_are_refused() {
        let with_size = |width, height| {
            let mut data = core_header(width, height, 1);
            data.resize(1 << 20, 0);
            bitmap(&data)
        };
        assert!(with_size(1024, 1024).is_ok() && with_size(1, 1).is_ok());
        for (width, height) in [(0, 5), (5, 0), (1025, 5), (5, 1025)] {
            assert_eq!(with_size(width, height), Err(AssetError::UnknownFormat), "{width} x {height}");
        }
        assert_eq!(bitmap(&core_header(5, 5, 2)), Err(AssetError::UnknownFormat));
    }
}
