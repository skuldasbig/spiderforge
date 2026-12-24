//! 2.1 mit der echten `spider.exe`: jedes Bild so, wie Windows es liest. Braucht `SPIDER_ASSETS`, den Ordner mit der
//! Datei; ohne sie melden die Tests, dass sie ausgelassen wurden.
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::disallowed_methods)]

use spider_assets::{AssetError, open};
use spider_testkit::{PICTURES, golden, picture_name, picture_sum};
use std::path::PathBuf;

fn original(name: &str) -> Option<Vec<u8>> {
    let Some(folder) = std::env::var_os("SPIDER_ASSETS") else {
        eprintln!("AUSGELASSEN: SPIDER_ASSETS ist nicht gesetzt");
        return None;
    };
    let path = PathBuf::from(folder).join(name);
    Some(std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())))
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })
    })
}

#[test]
fn pictures_and_sounds_are_those_windows_reads() {
    let Some(program) = original("spider.exe") else { return };
    let (assets, _) = open(&program).unwrap();
    let lines = golden("assets");
    let mut pictures = 0;
    for line in lines.iter().filter(|line| line["program"] == "original") {
        let number = (0..PICTURES).find(|&n| line["bitmap"] == picture_name(n).as_str()).unwrap();
        let image = if number == 55 { &assets.about } else { assets.pictures.get(number) };
        let sum = picture_sum(image.width as usize, image.height as usize, &image.pixels);
        assert_eq!(line["found"], serde_json::json!([image.width, image.height, sum]), "{}", picture_name(number));
        pictures += 1;
    }
    assert_eq!(pictures, 56);

    let mut sounds = 0;
    for line in lines.iter().filter(|line| line.get("sound").is_some()) {
        let sound = &assets.sounds[line["sound"].as_u64().unwrap() as usize - 124];
        let bytes: Vec<u8> = match line["bits"].as_u64() {
            Some(8) => sound.samples.iter().map(|&s| ((s >> 8) + 128) as u8).collect(),
            _ => sound.samples.iter().flat_map(|s| s.to_le_bytes()).collect(),
        };
        let found = (sound.channels.into(), sound.rate.into(), bytes.len() as u64, crc32(&bytes).into());
        let number = |key: &str| line[key].as_u64().unwrap();
        assert_eq!(found, (number("channels"), number("rate"), number("bytes"), number("crc")), "{line}");
        sounds += 1;
    }
    assert_eq!(sounds, 6);
}

/// 2.3
#[test]
fn the_other_solitaire_is_the_wrong_program() {
    let Some(program) = original("sol.exe") else { return };
    assert_eq!(open(&program).unwrap_err(), AssetError::WrongProgram);
}
