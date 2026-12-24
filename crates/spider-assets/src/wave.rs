//! Unkomprimierte Töne (RIFF/WAVE, PCM), wie sie in der `spider.exe` liegen.

use crate::AssetError;
use crate::bytes::{slice, u16_at, u32_at};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    /// 1 oder 2
    pub channels: u16,
    /// Werte je Sekunde und Kanal
    pub rate: u32,
    /// bei zwei Kanälen abwechselnd links und rechts
    pub samples: Vec<i16>,
}

const PCM: u16 = 1;

pub fn sound(data: &[u8]) -> Result<Sound, AssetError> {
    if slice(data, 0, 4)? != b"RIFF" || slice(data, 8, 4)? != b"WAVE" {
        return Err(AssetError::UnknownFormat);
    }
    let (mut format, mut pcm) = (None, None);
    let mut at = 12;
    while at + 8 <= data.len() && pcm.is_none() {
        let size = u32_at(data, at + 4)? as usize;
        let part = slice(data, at + 8, size)?;
        match &data[at..at + 4] {
            b"fmt " => format = Some((u16_at(part, 0)?, u16_at(part, 2)?, u32_at(part, 4)?, u16_at(part, 14)?)),
            b"data" => pcm = Some(part),
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    let (Some((PCM, channels @ 1..=2, rate @ 8000..=48000, bits)), Some(pcm)) = (format, pcm) else {
        return Err(AssetError::UnknownFormat);
    };
    let samples = match bits {
        8 => pcm.iter().map(|&value| (i16::from(value) - 128) << 8).collect(),
        16 => pcm.as_chunks::<2>().0.iter().map(|&bytes| i16::from_le_bytes(bytes)).collect(),
        _ => return Err(AssetError::UnknownFormat),
    };
    Ok(Sound { channels, rate, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(kind: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let mut data = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
        data.extend([kind.to_le_bytes(), channels.to_le_bytes()].concat());
        data.extend([rate.to_le_bytes(), [0; 4]].concat());
        data.extend([[0; 2], bits.to_le_bytes()].concat());
        data.extend(b"LIST\x01\0\0\0??data\x04\0\0\0\x00\x80\xFF\x7F");
        data
    }

    #[test]
    fn only_the_forms_of_the_original_are_read() {
        assert_eq!(sound(&wave(1, 1, 22050, 8)).unwrap().samples, [-32768, 0, 32512, -256]);
        assert_eq!(sound(&wave(1, 2, 22050, 16)).unwrap().samples, [-32768, 32767]);
        for (kind, channels, rate, bits) in
            [(2, 1, 22050, 8), (1, 0, 22050, 8), (1, 3, 22050, 8), (1, 1, 7999, 8), (1, 1, 48001, 8), (1, 1, 22050, 24)]
        {
            assert_eq!(sound(&wave(kind, channels, rate, bits)), Err(AssetError::UnknownFormat));
        }
    }
}
