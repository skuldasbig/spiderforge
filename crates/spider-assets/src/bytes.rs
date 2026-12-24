//! Zahlen aus Bytes lesen, ohne über das Ende hinaus zu greifen.

use crate::AssetError;

pub(crate) fn slice(data: &[u8], at: usize, len: usize) -> Result<&[u8], AssetError> {
    at.checked_add(len).and_then(|end| data.get(at..end)).ok_or(AssetError::Damaged)
}

pub(crate) fn u16_at(data: &[u8], at: usize) -> Result<u16, AssetError> {
    let b = slice(data, at, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

pub(crate) fn u32_at(data: &[u8], at: usize) -> Result<u32, AssetError> {
    let b = slice(data, at, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
