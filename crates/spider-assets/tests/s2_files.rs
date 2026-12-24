//! Abschlusstests zu Schritt 2, ohne Originaldatei: mit der nachgebauten `spider.exe`.

use spider_assets::{AssetError, Assets, open};
use spider_testkit::{PICTURES, picture_name, test_picture, test_program};
use std::io::{Cursor, Write as _};
use std::panic::catch_unwind;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn error(file: &[u8]) -> AssetError {
    open(file).expect_err("müsste ein Fehler sein")
}

/// Alle 56 Bilder: die 55 des Tisches und das aus dem Info-Fenster
fn check_pictures(assets: &Assets) {
    for number in 0..PICTURES {
        let image = if number == 55 { &assets.about } else { assets.pictures.get(number) };
        let want = test_picture(number);
        assert_eq!((image.width as usize, image.height as usize), (want.width, want.height));
        assert!(image.pixels == want.pixels, "{}", picture_name(number));
        assert_eq!(image.pixels.len(), want.width * want.height);
    }
}

/// 2.1 und 2.2: Die nachgebaute Datei enthält weder Texte noch Menü noch Dialoge.
#[test]
fn a_file_with_pictures_and_sounds_is_enough() {
    let program = test_program(&[]);
    let (assets, kept) = open(&program).unwrap();
    check_pictures(&assets);
    assert_eq!(*kept, *program);
    let forms: Vec<_> = assets.sounds.iter().map(|s| (s.channels, s.rate, s.samples.len())).collect();
    assert_eq!(
        forms,
        [(1, 22050, 500), (1, 22050, 300), (1, 22050, 2000), (1, 22050, 800), (1, 22050, 250), (2, 22050, 8000)]
    );
    // 8 Bit sind um 128 verschoben, 16 Bit stehen als Little Endian da
    assert_eq!(assets.sounds[0].samples[..3], [-128 << 8, (37 - 128) << 8, (74 - 128) << 8]);
    assert_eq!(assets.sounds[1].samples[0], i16::from_le_bytes([11, 48]));
}

/// 2.2
#[test]
fn the_file_may_be_in_an_archive() {
    let program = test_program(&[]);
    for name in ["spider.exe", "Ordner/SPIDER.EXE", "a/b/Spider.exe"] {
        let archive = zip(&[("liesmich.txt", b"?"), ("sol.exe", b"MZ"), (name, &program)]);
        let (assets, kept) = open(&archive).unwrap();
        check_pictures(&assets);
        assert_eq!(*kept, *program, "aufgehoben wird die Datei, nicht das Archiv");
    }
    assert_eq!(error(&zip(&[("cards.dll", b"MZ"), ("spider.exe.txt", b"")])), AssetError::NotInArchive);
    let archive = zip(&[("spider.exe", &program)]);
    assert_eq!(error(&archive[..archive.len() / 2]), AssetError::BadArchive);
}

/// 2.3
#[test]
fn wrong_files_are_named_for_what_they_are() {
    for file in [&b""[..], b"M", b"Hallo", b"\x89PNG\r\n", &[0; 5000]] {
        assert_eq!(error(file), AssetError::NotAProgram, "{file:?}");
    }
    assert_eq!(error(b"MZ"), AssetError::Damaged);
    for missing in ["CARD1", "CARD52", "CARDBACK", "FELT", "#108", "#106", "#124", "#129"] {
        assert_eq!(error(&test_program(&[missing])), AssetError::WrongProgram, "{missing}");
    }
    let program = test_program(&[]);
    assert_eq!(error(&program[..program.len() - 1000]), AssetError::Damaged);
}

/// Eine beschädigte Datei kann Verzeichnisse behaupten, die sich gegenseitig und tausendfach enthalten.
#[test]
fn endless_folders_end() {
    let mut program = test_program(&[]);
    let root = 0x200;
    program[root + 12..root + 16].copy_from_slice(&[0xFF, 0x3F, 0, 0]);
    for entry in 0..0x3FFF {
        let at = root + 16 + entry * 8;
        program[at..at + 8].copy_from_slice(&[2, 0, 0, 0, 0, 0, 0, 0x80]); // jeder Eintrag ist wieder die Wurzel
    }
    assert_eq!(error(&program), AssetError::Damaged);
}

/// 2.4: je 2.500 veränderte Dateien
fn damage(seed: u32, archive: bool) {
    let program = test_program(&[]);
    let mut state = seed;
    let mut random = move |below: usize| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as usize % below
    };
    let whole = if archive { zip(&[("spider.exe", &program)]) } else { program };
    let (mut good, mut bad) = (0, 0);
    for round in 0..2500 {
        let mut file = whole.clone();
        // meist vorn, wo Kopf und Verzeichnisse stehen, sonst irgendwo
        for _ in 0..=random(4) {
            let at = if random(4) == 0 { random(file.len()) } else { random(0x1400.min(file.len())) };
            file[at] = [0, 1, 0x7F, 0x80, 0xFF, random(256) as u8][random(6)];
        }
        if random(5) == 0 {
            file.truncate(random(file.len()));
        }
        // nativ fängt der Test den Absturz selbst und nennt die Runde, als WASM bricht er ab
        let result = catch_unwind(|| open(&file).is_ok()).unwrap_or_else(|_| panic!("Absturz in Runde {round}"));
        if result { good += 1 } else { bad += 1 }
    }
    // ein Archiv prüft sich selbst und lehnt fast alles ab
    let least = if archive { 3 } else { 100 };
    assert!(good > least && bad > 100, "{good} gelesen, {bad} abgelehnt: So prüft der Test nichts");
}

#[test]
fn damaged_files_never_crash_1() {
    damage(1, false);
}

#[test]
fn damaged_files_never_crash_2() {
    damage(2, false);
}

#[test]
fn damaged_files_never_crash_3() {
    damage(3, false);
}

#[test]
fn damaged_files_never_crash_4() {
    damage(4, true);
}
