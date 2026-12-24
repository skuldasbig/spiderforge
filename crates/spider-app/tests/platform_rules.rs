//! Code, der vom Betriebssystem abhängt, steht nur in `spider-app/src/platform`.
#![allow(clippy::disallowed_methods)]

use std::fs;
use std::path::{Path, PathBuf};

const FORBIDDEN: [&str; 21] = [
    "unsafe",
    "target_arch",
    "target_os",
    "target_family",
    "target_env",
    "cfg(windows",
    "cfg(unix",
    "cfg!(windows",
    "cfg!(unix",
    "std::fs",
    "std::env",
    "std::os",
    "std::net",
    "std::process",
    "std::thread",
    "std::time",
    "web_sys",
    "js_sys",
    "wasm_bindgen",
    "cpal",
    "rfd",
];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// Ganze Wörter, ohne Kommentare und Leerzeichen: `std :: fs` zählt, `unsafely` nicht.
fn violations(text: &str) -> Vec<(usize, &'static str)> {
    let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut found = Vec::new();
    // Tests am Ende einer Datei dürfen wissen, wo sie laufen
    let text = text.split("#[cfg(test)]").next().unwrap_or_default();
    for (number, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        let dense: String = code.replace(" ::", "::").replace(":: ", "::");
        for word in FORBIDDEN {
            let hit = dense.match_indices(word).any(|(at, _)| {
                !is_word(dense[..at].chars().next_back()) && !is_word(dense[at + word.len()..].chars().next())
            });
            if hit {
                found.push((number + 1, word));
            }
        }
        // use std::{fs, ...} umgeht die Liste
        if dense.contains("std::{") {
            found.push((number + 1, "std::{ }: bitte einzeln einbinden"));
        }
    }
    found
}

#[test]
fn only_the_platform_folder_depends_on_the_system() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let platform = crates.join("spider-app/src/platform");
    let mut files = Vec::new();
    for name in ["spider-engine", "spider-assets", "spider-app", "spider-testkit"] {
        sources(&crates.join(name).join("src"), &mut files);
    }
    let checked: Vec<_> = files.iter().filter(|file| !file.starts_with(&platform)).collect();
    assert!(checked.len() >= 7 && checked.len() < files.len(), "die Suche findet den Code nicht: {files:?}");

    let mut wrong = Vec::new();
    for file in checked {
        for (line, word) in violations(&fs::read_to_string(file).unwrap()) {
            wrong.push(format!("{}:{line}: {word}", file.strip_prefix(crates).unwrap().display()));
        }
    }
    assert!(wrong.is_empty(), "gehört nach spider-app/src/platform:\n{}", wrong.join("\n"));
}

#[test]
fn the_search_notices_violations() {
    for bad in [
        "#[cfg(target_arch = \"wasm32\")]",
        "if cfg!(windows) {",
        "use std::fs;",
        "std :: env::var",
        "use std::{fs, env};",
    ] {
        assert!(!violations(bad).is_empty(), "{bad}");
    }
    for good in ["// use std::fs;", "use std::fmt;", "let unsafely = 1;", "use std::rc::Rc;"] {
        assert!(violations(good).is_empty(), "{good}");
    }
}
