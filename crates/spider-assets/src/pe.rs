//! Findet die Ressourcen in einer Windows-Programmdatei, ohne sie auszuführen.

use crate::AssetError;
use crate::bytes::{slice, u16_at, u32_at};

/// Ressourcen haben eine Nummer oder einen Namen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Name {
    Number(u32),
    Text(String),
}

pub const BITMAP: Name = Name::Number(2);

/// Die `spider.exe` hat rund 100. Eine beschädigte Datei kann Millionen behaupten und dieselben immer wieder nennen.
const MOST_ENTRIES: usize = 4096;

struct Section {
    address: u32,
    size: u32,
    file_offset: u32,
}

pub struct Resources<'a> {
    found: Vec<(Name, Name, &'a [u8])>,
}

impl<'a> Resources<'a> {
    pub fn parse(file: &'a [u8]) -> Result<Self, AssetError> {
        if !file.starts_with(b"MZ") {
            return Err(AssetError::NotAProgram);
        }
        let header = u32_at(file, 0x3C)? as usize;
        if slice(file, header, 4)? != b"PE\0\0" {
            return Err(AssetError::NotAProgram);
        }
        let section_count = u16_at(file, header + 6)? as usize;
        let optional = header + 24;
        let optional_size = u16_at(file, header + 20)? as usize;
        let directories = match u16_at(file, optional)? {
            0x010B => optional + 96,
            0x020B => optional + 112,
            _ => return Err(AssetError::NotAProgram),
        };
        let root_address = u32_at(file, directories + 2 * 8)?;
        let sections = (0..section_count)
            .map(|i| {
                let at = optional + optional_size + i * 40;
                Ok(Section {
                    address: u32_at(file, at + 12)?,
                    size: u32_at(file, at + 16)?,
                    file_offset: u32_at(file, at + 20)?,
                })
            })
            .collect::<Result<Vec<_>, AssetError>>()?;
        let offset_of = |address: u32| {
            let section = sections.iter().find(|s| address >= s.address && address - s.address < s.size);
            let offset = section.and_then(|s| s.file_offset.checked_add(address - s.address));
            offset.map(|offset| offset as usize).ok_or(AssetError::Damaged)
        };
        if root_address == 0 {
            return Ok(Self { found: Vec::new() });
        }

        // drei Ebenen: Art, Name, Sprache; von mehreren Sprachen die erste
        let mut folders = Folders { file, root: offset_of(root_address)?, entries_left: MOST_ENTRIES };
        let mut found = Vec::new();
        for (kind, by_name) in folders.entries(0)? {
            let Entry::Folder(by_name) = by_name else { continue };
            for (name, by_language) in folders.entries(by_name)? {
                let Entry::Folder(by_language) = by_language else { continue };
                let Some((_, Entry::Data(data))) = folders.entries(by_language)?.into_iter().next() else { continue };
                let place = folders.root + data;
                let bytes = slice(file, offset_of(u32_at(file, place)?)?, u32_at(file, place + 4)? as usize)?;
                found.push((kind.clone(), name, bytes));
            }
        }
        Ok(Self { found })
    }

    pub fn get(&self, kind: &Name, name: &Name) -> Option<&'a [u8]> {
        self.found.iter().find(|(k, n, _)| (k, n) == (kind, name)).map(|&(_, _, bytes)| bytes)
    }
}

/// Wo etwas liegt, vom Anfang der Ressourcen gezählt
enum Entry {
    Folder(usize),
    Data(usize),
}

struct Folders<'a> {
    file: &'a [u8],
    root: usize,
    entries_left: usize,
}

impl Folders<'_> {
    fn entries(&mut self, folder: usize) -> Result<Vec<(Name, Entry)>, AssetError> {
        const HIGH: u32 = 0x8000_0000;
        let at = self.root + folder;
        let count = u16_at(self.file, at + 12)? as usize + u16_at(self.file, at + 14)? as usize;
        self.entries_left = self.entries_left.checked_sub(count).ok_or(AssetError::Damaged)?;
        (0..count)
            .map(|i| {
                let (name, target) = (u32_at(self.file, at + 16 + i * 8)?, u32_at(self.file, at + 20 + i * 8)?);
                let place = (target & !HIGH) as usize;
                let entry = if target & HIGH != 0 { Entry::Folder(place) } else { Entry::Data(place) };
                let name =
                    if name & HIGH == 0 { Name::Number(name) } else { Name::Text(self.text((name & !HIGH) as usize)?) };
                Ok((name, entry))
            })
            .collect()
    }

    fn text(&self, place: usize) -> Result<String, AssetError> {
        let length = u16_at(self.file, self.root + place)? as usize;
        let bytes = slice(self.file, self.root + place + 2, length * 2)?;
        let letters = bytes.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair));
        Ok(char::decode_utf16(letters).map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER)).collect())
    }
}
