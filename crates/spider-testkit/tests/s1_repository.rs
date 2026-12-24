//! 1.6, zweiter Teil: Im Projektordner liegen keine Originaldateien.
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::disallowed_methods)]

use std::fs;
use std::path::Path;

/// Bauergebnisse; sie stehen in .gitignore
const OUTPUT: [&str; 3] = ["target", "dist", ".git"];
/// das Symbol und die Bildschirmfotos der README
const PICTURES: [&str; 5] = ["icon.png", "icon.ico", "menu.png", "game.png", "won.png"];

fn search(folder: &Path, wrong: &mut Vec<String>) -> usize {
    let mut files = 0;
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if !OUTPUT.contains(&name.as_str()) {
                files += search(&path, wrong);
            }
            continue;
        }
        files += 1;
        let bytes = fs::read(&path).unwrap();
        let known = PICTURES.contains(&name.as_str()) || name.ends_with(".ttf");
        if !known && (std::str::from_utf8(&bytes).is_err() || bytes.contains(&0)) {
            wrong.push(path.display().to_string());
        }
    }
    files
}

#[test]
fn the_repository_contains_no_original_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut wrong = Vec::new();
    let files = search(&root, &mut wrong);
    assert!(files > 50, "die Suche findet nur {files} Dateien");
    assert!(wrong.is_empty(), "keine Textdateien: {wrong:#?}");
}
