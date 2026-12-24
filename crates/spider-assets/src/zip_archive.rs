//! Sucht die `spider.exe` in einem ZIP-Archiv, vollständig im Speicher.

use crate::{AssetError, FILE_NAME};
use std::io::{Cursor, Read as _};

/// Die echte Datei hat 526 KB. Ein Archiv, das viel mehr auspackt, soll den Speicher nicht füllen.
const LARGEST: u64 = 8 * 1024 * 1024;

pub fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

pub fn unpack(bytes: &[u8]) -> Result<Vec<u8>, AssetError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| AssetError::BadArchive)?;
    // im Archiv darf sie in einem Unterordner liegen
    let is_wanted =
        |path: &str| path.rsplit(['/', '\\']).next().is_some_and(|name| name.eq_ignore_ascii_case(FILE_NAME));
    let named = |i: usize| archive.name_for_index(i).and_then(Result::ok).is_some_and(|path| is_wanted(&path));
    let index = (0..archive.len()).find(|&i| named(i));
    let file = archive.by_index(index.ok_or(AssetError::NotInArchive)?).map_err(|_| AssetError::BadArchive)?;
    let mut out = Vec::new();
    file.take(LARGEST).read_to_end(&mut out).map_err(|_| AssetError::BadArchive)?;
    Ok(out)
}
