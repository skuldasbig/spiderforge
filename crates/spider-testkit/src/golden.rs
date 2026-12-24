//! Die Aufzeichnungen, fest eingebaut, damit es sie auch im Browser gibt. Aufbau: `tests/golden/README.md`.

use serde_json::Value;

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        /// Name und Inhalt jeder Datei
        pub const FILES: &[(&str, &str)] =
            &[$(($name, include_str!(concat!("../../../tests/golden/", $name, ".jsonl")))),*];
    };
}

files![
    "games/four_suits",
    "games/four_suits_animated",
    "games/large",
    "games/one_suit",
    "games/one_suit_animated",
    "games/one_suit_long",
    "games/overlapping",
    "games/overlapping_animated",
    "games/two_suits",
    "games/won",
    "games/won_large",
    "mouse/four_suits",
    "mouse/long_columns",
    "mouse/narrow",
    "mouse/normal",
    "mouse/overlap",
    "resize/plain",
    "resize/two_suits",
    "commands/closing",
    "commands/ending",
    "commands/one",
    "commands/saved_games",
    "commands/two",
    "commands/two_at_once",
    "assets",
    "fireworks",
    "logic",
    "real_pictures",
    "tables",
];

/// Ein gespieltes Spiel: Kopfzeile und Schritte.
pub struct Recording {
    /// Datei und laufende Nummer darin
    pub name: String,
    pub header: Value,
    pub steps: Vec<Value>,
}

/// Alle Zeilen einer Datei.
pub fn golden(name: &str) -> Vec<Value> {
    let (_, text) = FILES.iter().find(|(file, _)| *file == name).unwrap_or_else(|| panic!("keine Aufzeichnung {name}"));
    text.lines().map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{name}: {error}"))).collect()
}

/// Die Spiele aus allen Dateien, deren Name so beginnt, etwa `games/` oder `commands/closing`.
pub fn recordings(prefix: &str) -> Vec<Recording> {
    let mut found: Vec<Recording> = Vec::new();
    for (file, _) in FILES.iter().filter(|(file, _)| file.starts_with(prefix) && file.contains('/')) {
        let before = found.len();
        for line in golden(file) {
            if line.get("name").is_some() {
                let name = format!("{file}#{}", found.len() - before);
                found.push(Recording { name, header: line, steps: Vec::new() });
            } else {
                found.last_mut().expect("die erste Zeile ist ein Kopf").steps.push(line);
            }
        }
    }
    assert!(!found.is_empty(), "keine Aufzeichnung beginnt mit {prefix}");
    found
}
