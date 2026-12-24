//! Abschlusstests zu Schritt 1: Taugen die Vergleichsdaten?

use serde_json::Value;
use spider_testkit::{FILES, PICTURES, golden, picture_name, picture_sum, recordings, table_sum, test_picture};
use std::collections::BTreeMap;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// 1.4
#[test]
fn only_the_text_of_the_score_box_does_not_count() {
    for (width, height) in [(784usize, 581usize), (604, 401)] {
        let blank = vec![0x00_80_00; width * height];
        let sum = |x: usize, y: usize| {
            let mut pixels = blank.clone();
            pixels[y * width + x] ^= 1;
            table_sum(width, height, &pixels)
        };
        let (left, top) = ((width - 200) / 2, height - 106);
        let same = table_sum(width, height, &blank);
        for (x, y) in [(10, 30), (199, 30), (10, 79), (199, 79), (100, 50)] {
            assert_eq!(sum(left + x, top + y), same, "in der Schrift: {x}, {y}");
        }
        for (x, y) in [(9, 30), (200, 30), (10, 29), (10, 80), (199, 80)] {
            assert_ne!(sum(left + x, top + y), same, "daneben: {x}, {y}");
        }
        assert_ne!(sum(0, 0), same);
        assert_ne!(sum(width - 1, height - 1), same);
    }
}

/// Rust berechnet dieselben Testbilder, die Windows aus der Testfassung der `spider.exe` gelesen hat.
#[test]
fn the_test_pictures_are_those_of_the_recordings() {
    let mut compared = 0;
    for line in golden("assets").iter().filter(|line| line["program"] == "test") {
        let number = (0..PICTURES).find(|&n| line["bitmap"] == picture_name(n).as_str()).expect("unbekanntes Bild");
        let picture = test_picture(number);
        let sum = picture_sum(picture.width, picture.height, &picture.pixels);
        assert_eq!(line["found"], serde_json::json!([picture.width, picture.height, sum]), "{}", picture_name(number));
        compared += 1;
    }
    assert_eq!(compared, PICTURES);
}

/// 1.5: Was nie aufgezeichnet wurde, prüft später auch niemand.
#[test]
fn everything_that_matters_was_recorded() {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut count = |what: String| *seen.entry(what).or_default() += 1;
    let mut steps_of_games = 0;
    for recording in recordings("") {
        let folder = recording.name.split('/').next().unwrap();
        count(format!("{folder}: {} Farben", recording.header["suits"]));
        let (mut dragging, mut before) = (false, 0);
        for step in &recording.steps {
            steps_of_games += usize::from(folder == "games");
            for event in step["do"].as_array().unwrap() {
                let kind = event[0].as_str().unwrap();
                match kind {
                    "down" => dragging = true,
                    "up" => dragging = false,
                    "move"
                        if folder == "mouse"
                            && dragging
                            && (event[1].as_i64() < Some(0) || event[2].as_i64() < Some(0)) =>
                    {
                        count("mouse: über den Rand".into());
                    }
                    _ => {}
                }
                count(format!("{folder}: {kind}"));
            }
            for entry in step["log"].as_array().into_iter().flatten() {
                match entry[0].as_str().unwrap() {
                    "ask" => count(format!("Frage {} {}", entry[1], entry[3].as_str().unwrap())),
                    "dialog" => {
                        count(format!("Dialog {} {}", entry[1], entry[2].as_str().unwrap().split(' ').next().unwrap()))
                    }
                    "wait" => count(format!("{folder}: Bild bei {} ms", entry[1])),
                    kind => count(format!("{kind} {}", if entry[1].is_array() { &Value::Null } else { &entry[1] })),
                }
            }
            if step.get("closed").is_some() {
                count("geschlossen".into());
            }
            if let Some(completed) = step["state"]["completed_order"].as_array() {
                if completed.len() > before + 1 {
                    count("mehrere Farben auf einmal".into());
                }
                before = completed.len();
            }
            if step["state"]["over"] == 1 {
                count("gewonnen".into());
            }
        }
    }
    assert!(steps_of_games >= 1836, "{steps_of_games}");

    let mut wanted: Vec<String> = [
        "mouse: down",
        "mouse: move",
        "mouse: up",
        "mouse: rdown",
        "mouse: rup",
        "mouse: über den Rand",
        "resize: size",
        "commands: file",
        "commands: nofile",
        "commands: readonly",
        "commands: close",
        "games: Bild bei 5 ms",
        "games: Bild bei 250 ms",
        "commands: Bild bei 5 ms",
        "geschlossen",
        "gewonnen",
        "mehrere Farben auf einmal",
        "write true",
        "write false",
        "settings null",
        "help null",
        "games: 1 Farben",
        "games: 2 Farben",
        "games: 4 Farben",
        "Dialog 107 ok",
        "Dialog 117 options",
        "Dialog 117 cancel",
        "Dialog 118 ok",
        "Dialog 118 reset",
        "Dialog 119 suits",
        "Dialog 119 cancel",
        "Dialog 130 ok",
        "Dialog 130 cancel",
        "Frage 5 ok",
        "Frage 18 ok",
        "Frage 50 cancel",
    ]
    .map(String::from)
    .to_vec();
    wanted.extend([3, 4, 16, 17, 50, 52].iter().flat_map(|n| [format!("Frage {n} yes"), format!("Frage {n} no")]));
    wanted.extend((124..130).map(|n| format!("sound {n}")));
    let missing: Vec<_> = wanted.iter().filter(|what| !seen.contains_key(*what)).collect();
    assert!(missing.is_empty(), "nie aufgezeichnet: {missing:?}\n{seen:#?}");
}

/// 1.5, zweiter Teil: Tische, Regeln und Feuerwerk
#[test]
fn the_single_functions_were_recorded() {
    let tables = golden("tables");
    let any = |test: &dyn Fn(&Value) -> bool| tables.iter().filter(|table| test(table)).count();
    let list = |value: &Value| value.as_array().unwrap().clone();
    assert_eq!(tables.len(), 120);
    assert!(any(&|t| list(&t["hints"]).len() == 31) > 10, "volle Liste von Tipps");
    assert!(any(&|t| list(&t["complete"]).contains(&1.into())) > 5, "volle Farben");
    assert!(any(&|t| list(&t["spacing"]).iter().any(|s| s.as_i64() < Some(16))) > 5, "zusammengeschobene Spalten");
    assert!(any(&|t| t["size"][0].as_i64() < Some(710)) > 30, "überlappende Spalten");
    assert!(tables.iter().all(|t| t["partial"] != t["picture"]));

    let logic = golden("logic");
    let decks: usize = logic.iter().filter_map(|line| line.get("seeds")).map(|seeds| list(seeds).len()).sum();
    assert_eq!(decks, 3 * 2000);
    assert_eq!(logic.iter().filter(|line| line.get("drops").is_some()).count(), 4);
    assert_eq!(logic.iter().filter(|line| line.get("statistics").is_some()).count(), 12);
    let pushes = logic.iter().find(|line| line.get("pushes").is_some()).unwrap();
    assert_eq!((list(&pushes["pushes"]).len(), list(&pushes["undo"]).len()), (200, 150));

    let fireworks = golden("fireworks");
    assert_eq!(fireworks.iter().filter(|line| line.get("frame").is_some()).count(), 2 * 60);
    assert_eq!(fireworks.iter().filter(|line| line.get("ellipse").is_some()).count(), 7);
    assert_eq!(golden("real_pictures").len(), 3);
}

/// 1.6, erster Teil: Die Aufzeichnungen sind reiner Text, Bilder kommen nur als Prüfsumme vor.
#[test]
fn the_recordings_contain_no_pictures() {
    for (name, text) in FILES {
        assert!(text.is_ascii() && !text.contains('\r'), "{name}");
        // Pixel oder Töne wären lange Zeichenketten; die längsten erlaubten sind die 2.704 Bits von `drops` als Hexzahl
        let words = text.split(['"', ',', '[', ']', '{', '}', ':']).map(str::len).filter(|&len| len != 676).max();
        assert!(words <= Some(32), "{name}: {words:?}");
    }
}
