//! Abschlusstests zu Schritt 3: die Spiellogik ohne Bild.

mod common;

use common::{hints, list, number, pictures, set_table, statistics};
use serde_json::{Value, json};
use spider_engine::{COLUMNS, Card, Engine, Game, Labels, Move, Options, Rng, Settings};
use spider_testkit::{golden, recordings};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn game(suits: u8) -> Game {
    Game::new(suits, Options::default(), Default::default())
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })
    })
}

/// 3.1
#[test]
fn every_seed_gives_the_same_cards() {
    let mut rng = Rng::new(0);
    let mut deck = |suits: &Value, seed: &Value| -> Vec<u8> {
        let mut game = game(number(suits) as u8);
        game.shuffle(number(seed) as u32, &mut rng);
        game.deck.cards.iter().map(|card| card.number() as u8).collect()
    };
    let mut decks = 0;
    for line in golden("logic") {
        if line.get("cards").is_some() {
            assert_eq!(json!(deck(&line["deck"], &line["seed"])), line["cards"]);
        }
        for (seed, crc) in
            line["seeds"].as_array().into_iter().flatten().zip(line["crc"].as_array().into_iter().flatten())
        {
            assert_eq!(i64::from(crc32(&deck(&line["decks"], seed))), number(crc), "{seed}");
            decks += 1;
        }
    }
    assert_eq!(decks, 6000);
}

/// 3.1: die ausgeteilten Tische der 11 Spiele
#[test]
fn the_recorded_games_begin_the_same() {
    let games = recordings("games/");
    for recording in &games {
        let mut game = game(number(&recording.header["suits"]) as u8);
        game.shuffle(number(&recording.header["seed"]) as u32, &mut Rng::new(1));
        (0..54).for_each(|i| game.lay_next_card(if i < 44 { i % COLUMNS } else { i - 44 }, i >= 44));
        for (c, want) in recording.steps[0]["state"]["columns"].as_object().unwrap() {
            let column = &game.columns[c.parse::<usize>().unwrap()];
            assert_eq!(column.face_down as i64, number(&want[0]));
            assert_eq!(json!(column.cards), Value::from(&list(want)[1..]), "{}", recording.name);
        }
    }
    assert_eq!(games.len(), 11);
}

/// 3.2: jede Karte auf jede, offen und verdeckt
#[test]
fn cards_go_where_they_went() {
    let mut allowed = 0;
    for line in golden("logic").iter().filter(|line| line.get("drops").is_some()) {
        let bits: Vec<bool> = line["bits"]
            .as_str()
            .unwrap()
            .chars()
            .flat_map(|digit| {
                let digit = digit.to_digit(16).unwrap();
                (0..4).rev().map(move |bit| digit >> bit & 1 == 1)
            })
            .collect();
        assert_eq!(bits.len(), 52 * 52);
        for (i, &want) in bits.iter().enumerate() {
            let mut game = game(4);
            for (c, card) in [i / 52, i % 52].into_iter().enumerate() {
                game.deck.cards[c] = Card { suit: (card / 13) as u8, rank: (card % 13) as u8 };
                game.columns[c].cards.push(c as u8);
                game.columns[c].face_down = usize::from(line["drops"][c] == 0);
            }
            assert_eq!(game.can_drop(0, 0, 1), want, "{} auf {}, {}", i / 52, i % 52, line["drops"]);
            assert!(game.can_drop(0, 0, 2), "auf eine leere Spalte immer");
            assert!(!game.can_drop(0, 0, 0) && !game.can_drop(3, 0, 1));
            allowed += usize::from(want);
        }
    }
    assert_eq!(allowed, 12 * 4 * 4);
}

/// 3.2 und 3.4: Aufnehmen, volle Farben und Tipps auf 120 Tischen
#[test]
fn rules_and_hints_on_random_tables() {
    let mut engine = Engine::new(pictures(), Labels::default(), Settings::default());
    let mut full = 0;
    for (n, line) in golden("tables").iter().enumerate() {
        set_table(&mut engine, list(&line["table"]));
        let game = engine.game_mut();
        for column in 0..COLUMNS {
            let pick: String =
                (0..game.count(column)).map(|index| if game.can_pick_up(column, index) { '1' } else { '0' }).collect();
            assert_eq!(line["pick"][column], pick, "Tisch {n}, Spalte {column}");
            assert_eq!(
                line["complete"][column],
                i32::from(game.is_complete_suit(column)),
                "Tisch {n}, Spalte {column}"
            );
        }
        game.update_hints();
        assert_eq!(hints(game), line["hints"], "Tisch {n}");
        full += usize::from(game.hints.len() == 31);
        let all: Vec<_> = game.hints.clone();
        let shown: Vec<_> = (0..all.len()).map(|_| game.next_hint().unwrap()).collect();
        assert_eq!(shown, all);
        assert_eq!(game.next_hint().unwrap(), all[0], "nach dem letzten von vorn");
    }
    assert!(full > 10);
}

/// 3.3
#[test]
fn scores_and_statistics() {
    let mut events = 0;
    let logic = golden("logic");
    // die Aufzeichnung ist ein einziger langer Lauf
    let mut game = game(1);
    for line in logic.iter().filter_map(|line| line.get("statistics")) {
        for entry in list(line) {
            let event = list(&entry["do"]);
            let n = |i: usize| number(&event[i]) as i32;
            let mut saved = false;
            match event[0].as_str().unwrap() {
                "score" => game.add_score(n(1)),
                "result" => saved = game.record_result(n(1) != 0),
                "set" => {
                    (game.deck.suits, game.moves, game.rows_dealt, game.over) =
                        (n(1) as u8, n(2), n(3) as usize, n(4) != 0);
                    game.completed = [5, 6, 7, 8].map(|i| n(i) as u8);
                }
                other => panic!("{other}"),
            }
            assert_eq!(json!(game.score), entry["score"], "{events} {event:?}");
            assert_eq!(statistics(&game), entry["statistics"], "{events} {event:?}");
            assert_eq!(json!(saved), entry["saved"], "{events} {event:?}");
            assert!(game.score >= 0);
            events += 1;
        }
    }
    assert_eq!(events, 720);

    let s = spider_engine::Statistics { wins: 29, losses: 71, ..Default::default() };
    assert_eq!(s.win_rate(), 28, "wie im Original abgeschnitten");
    assert_eq!(spider_engine::Statistics::default().win_rate(), 0);
}

/// 3.5: die Liste
#[test]
fn undo_remembers_150_moves() {
    let logic = golden("logic");
    let line = logic.iter().find(|line| line.get("pushes").is_some()).unwrap();
    let mut game = game(1);
    for push in list(&line["pushes"]) {
        let n = |i: usize| number(&push[i]) as usize;
        game.push_undo(Move { turned: n(0) != 0, from: n(1), to: n(2), index: n(3) });
    }
    let undo: Value = game.undo.iter().map(|m| json!([i32::from(m.turned), m.from, m.to, m.index])).collect();
    assert_eq!(undo, line["undo"]);
}

/// 3.5: 200 Züge spielen und alles zurücknehmen
#[test]
fn undoing_leads_back() {
    let mut game = game(1);
    game.shuffle(4711, &mut Rng::new(1));
    (0..54).for_each(|i| game.lay_next_card(if i < 44 { i % COLUMNS } else { i - 44 }, i >= 44));
    let mut states = vec![];
    let mut rng = Rng::new(5);
    while states.len() < 200 {
        let moves: Vec<_> = (0..COLUMNS)
            .flat_map(|from| (0..game.count(from)).map(move |index| (from, index)))
            .filter(|&(from, index)| game.can_pick_up(from, index))
            .flat_map(|(from, index)| (0..COLUMNS).map(move |to| (from, index, to)))
            .filter(|&(from, index, to)| game.can_drop(from, index, to))
            .collect();
        let (from, index, to) = moves[rng.roll() as usize % moves.len()];
        states.push(format!("{:?}", game.columns));
        game.move_cards(from, index, to);
    }
    assert_eq!((game.moves, game.score), (200, 300));
    let mut undone = 0;
    while let Some(entry) = game.undo.pop_back() {
        game.move_back(entry);
        assert_eq!(format!("{:?}", game.columns), states.pop().unwrap());
        undone += 1;
    }
    assert_eq!((undone, game.moves, game.score), (150, 350, 150), "auch Zurücknehmen kostet einen Punkt");
}

/// 3.6 und 3.7: Spielstände schreiben und lesen, auch die drei alten Formen und beschädigte. Die Aufzeichnung vergleicht
/// jede geschriebene Zahl und den Zustand nach jedem Laden mit dem C-Programm.
#[test]
fn saved_games_can_be_exchanged() {
    let mut counts = [0; 3];
    for recording in recordings("commands/saved_games") {
        common::replay(pictures(), &recording, false);
        for step in &recording.steps {
            let log = step["log"].as_array().into_iter().flatten();
            let opened = list(&step["do"]).iter().any(|event| event[0] == "file");
            counts[0] += log.clone().filter(|entry| entry[0] == "write").count();
            let failed = log.clone().any(|entry| entry[0] == "ask" && entry[1] == 18);
            counts[if failed { 1 } else { 2 }] += usize::from(opened);
        }
    }
    let [written, refused, loaded] = counts;
    assert!(written >= 10 && refused > 100 && loaded > 50, "{counts:?}");
}
