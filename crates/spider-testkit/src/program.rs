//! Eine nachgebaute `spider.exe`: nur Testbilder und berechnete Töne, sonst nichts. Kein Byte stammt vom Original, und
//! es fehlt alles, was das Spiel nicht braucht: Texte, Menü, Dialoge, Code.

use crate::pictures::{PICTURES, picture_name, test_picture};
use std::collections::BTreeMap;

/// Kanäle, Bits und Werte je Kanal der sechs Töne ab Nummer 124, in den Formen des Originals
const SOUNDS: [(u16, u16, usize); 6] =
    [(1, 8, 500), (1, 16, 300), (1, 8, 2000), (1, 8, 800), (1, 16, 250), (2, 16, 4000)];

fn push(out: &mut Vec<u8>, numbers: &[u32]) {
    numbers.iter().for_each(|n| out.extend(n.to_le_bytes()));
}

fn push16(out: &mut Vec<u8>, numbers: &[u16]) {
    numbers.iter().for_each(|n| out.extend(n.to_le_bytes()));
}

/// Mit alter oder neuer Kopfzeile; beide kommen im Original vor.
fn bitmap(number: usize) -> Vec<u8> {
    let picture = test_picture(number);
    let mut palette = BTreeMap::new();
    for &color in &picture.pixels {
        let next = palette.len();
        palette.entry(color).or_insert(next);
    }
    let bits: usize = match palette.len() {
        0..=2 => 1,
        3..=16 => 4,
        _ => 8,
    };
    let old = number % 2 == 1;
    let (width, height) = (picture.width, picture.height);
    let mut out = Vec::new();
    if old {
        push(&mut out, &[12]);
        push16(&mut out, &[width as u16, height as u16, 1, bits as u16]);
    } else {
        push(&mut out, &[40, width as u32, height as u32]);
        push16(&mut out, &[1, bits as u16]);
        push(&mut out, &[0, 0, 0, 0, 0, 0]);
    }
    let mut colors = vec![0; 1 << bits];
    palette.iter().for_each(|(&color, &index)| colors[index] = color);
    for color in colors {
        out.extend([color as u8, (color >> 8) as u8, (color >> 16) as u8]);
        if !old {
            out.push(0);
        }
    }
    for row in picture.pixels.chunks(width).rev() {
        let mut line = vec![0u8; (width * bits).div_ceil(32) * 4];
        for (x, color) in row.iter().enumerate() {
            line[x * bits / 8] |= (palette[color] << (8 - bits - x * bits % 8)) as u8;
        }
        out.extend(line);
    }
    out
}

/// Der Ton `number` als WAVE-Datei.
fn wave(number: usize) -> Vec<u8> {
    let (channels, bits, length) = SOUNDS[number];
    let frame = channels * bits / 8;
    let pcm: Vec<u8> = (0..length * usize::from(frame)).map(|i| (i * 37 + number * 11) as u8).collect();
    let mut out = b"RIFF".to_vec();
    push(&mut out, &[36 + pcm.len() as u32]);
    out.extend(b"WAVEfmt ");
    push(&mut out, &[16]);
    push16(&mut out, &[1, channels]);
    push(&mut out, &[22050, 22050 * u32::from(frame)]);
    push16(&mut out, &[frame, bits]);
    out.extend(b"data");
    push(&mut out, &[pcm.len() as u32]);
    out.extend(pcm);
    out
}

/// Ein Name mit `#` ist eine Nummer.
type Folder = Vec<(String, Vec<u8>)>;

const HIGH: u32 = 0x8000_0000;
const ADDRESS: u32 = 0x1000;
const FILE_OFFSET: usize = 0x200;

/// Die Ressourcen: drei Ebenen Verzeichnisse, dann Namen, Verweise und Daten.
fn resources(kinds: &[(&str, Folder)]) -> Vec<u8> {
    let count: usize = kinds.iter().map(|(_, folder)| folder.len()).sum();
    let folder_size = |entries: usize| 16 + 8 * entries;
    let second = folder_size(kinds.len());
    let third = second + kinds.iter().map(|(_, folder)| folder_size(folder.len())).sum::<usize>();
    let references = third + count * folder_size(1);
    let mut rest = Vec::new(); // Namen und Daten, hinter den Verweisen
    let rest_at = references + count * 16;

    let name_of = |name: &str, rest: &mut Vec<u8>| match name.strip_prefix('#') {
        Some(number) => number.parse().unwrap(),
        None => {
            let at = rest_at + rest.len();
            push16(rest, &[name.len() as u16]);
            push16(rest, &name.encode_utf16().collect::<Vec<_>>());
            rest.resize(rest.len().next_multiple_of(4), 0);
            at as u32 | HIGH
        }
    };
    let head = |names: &[String]| {
        let texts = names.iter().filter(|name| !name.starts_with('#')).count();
        let mut out = vec![0; 12];
        push16(&mut out, &[texts as u16, (names.len() - texts) as u16]);
        out
    };
    let (mut first, mut middle, mut last, mut links) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    first.extend(head(&kinds.iter().map(|(kind, _)| (*kind).to_owned()).collect::<Vec<_>>()));
    for (kind, folder) in kinds {
        let name = name_of(kind, &mut rest);
        push(&mut first, &[name, (second + middle.len()) as u32 | HIGH]);
        middle.extend(head(&folder.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>()));
        for (name, data) in folder {
            let name = name_of(name, &mut rest);
            push(&mut middle, &[name, (third + last.len()) as u32 | HIGH]);
            last.extend(head(&["#1033".to_owned()]));
            push(&mut last, &[1033, (references + links.len()) as u32]);
            push(&mut links, &[ADDRESS + (rest_at + rest.len()) as u32, data.len() as u32, 0, 0]);
            rest.extend(data);
            rest.resize(rest.len().next_multiple_of(4), 0);
        }
    }
    [first, middle, last, links, rest].concat()
}

/// Die Testfassung der `spider.exe`, ohne die Bilder und Töne aus `skip` (`CARD7`, `#108`, `#124`).
pub fn test_program(skip: &[&str]) -> Vec<u8> {
    let keep = |(name, _): &(String, Vec<u8>)| !skip.contains(&name.as_str());
    let waves = (0..SOUNDS.len()).map(|n| (format!("#{}", 124 + n), wave(n))).filter(keep).collect();
    let bitmaps = (0..PICTURES).map(|n| (picture_name(n), bitmap(n))).filter(keep).collect();
    let content = resources(&[("WAVE", waves), ("#2", bitmaps)]);

    let mut out = b"MZ".to_vec();
    out.resize(0x3C, 0);
    push(&mut out, &[0x40]);
    out.extend(b"PE\0\0");
    push16(&mut out, &[0x014C, 1]);
    push(&mut out, &[0, 0, 0]);
    push16(&mut out, &[224, 0x0102, 0x010B]);
    out.resize(0x40 + 24 + 96 + 2 * 8, 0);
    push(&mut out, &[ADDRESS, content.len() as u32]);
    out.resize(0x40 + 24 + 224, 0);
    out.extend(b".rsrc\0\0\0");
    push(&mut out, &[content.len() as u32, ADDRESS, content.len() as u32, FILE_OFFSET as u32]);
    out.resize(FILE_OFFSET, 0);
    out.extend(content);
    out
}
