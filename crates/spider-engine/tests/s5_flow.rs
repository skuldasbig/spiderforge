//! Abschlusstests zu Schritt 5 und 7, die keine Aufzeichnung brauchen: Reihenfolge, Zeit und Robustheit.

mod common;

use common::{Log, pictures};
use serde_json::json;
use spider_engine::{Answer, Command, Engine, Host as _, Input, Labels, Options, Question, Rng, Settings};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn new_engine(animate: bool) -> Engine {
    let options = Options { animate, ..Options::default() };
    let mut engine = Engine::new(pictures(), Labels::default(), Settings { options, ..Settings::default() });
    engine.resize(784, 581);
    engine
}

/// Startet ein Spiel; die Karten fliegen noch.
fn begin(engine: &mut Engine, log: &mut Log, now: u64) {
    engine.input(Input::Start);
    engine.advance(now, log);
    assert_eq!(engine.question(), Some(Question::Difficulty));
    engine.answer(Answer::Suits(1), log);
    engine.advance(now, log);
}

fn sounds(log: &mut Log) -> Vec<i64> {
    let entries = std::mem::take(&mut log.entries);
    entries.iter().filter(|entry| entry[0] == "sound").map(|entry| entry[1].as_i64().unwrap()).collect()
}

/// 5.4: Was während einer Bewegung ankommt, geschieht danach und in seiner Reihenfolge.
#[test]
fn inputs_wait_for_the_cards() {
    let (mut engine, mut log) = (new_engine(true), Log { seed: 11, ..Log::default() });
    begin(&mut engine, &mut log, 1000);
    let (width, height) = (784, 581);
    // in den Flug hinein: Tipp, neue Reihe über den Stapel, noch ein Tipp
    for (x, y) in [(width / 2, height - 50), (width - 50, height - 60), (width / 2, height - 50)] {
        engine.input(Input::LeftDown(x, y));
        engine.input(Input::LeftUp(x, y));
    }
    engine.advance(1050, &mut log);
    assert_eq!((engine.game().rows_dealt, engine.game().hints_valid), (0, false));
    assert!(sounds(&mut log).is_empty());

    engine.advance(2000, &mut log); // zehn Karten sind da, der erste Tipp blinkt
    assert_eq!(sounds(&mut log), [[124; 10].as_slice(), &[126]].concat());
    engine.advance(2499, &mut log);
    assert_eq!(engine.game().rows_dealt, 0);
    engine.advance(2500, &mut log); // jetzt fliegt die Reihe
    assert_eq!(engine.game().deck.next, 55);
    engine.advance(3499, &mut log);
    assert_eq!((engine.game().rows_dealt, sounds(&mut log)), (0, vec![124; 9]));
    engine.advance(3500, &mut log);
    assert_eq!((engine.game().rows_dealt, sounds(&mut log)), (1, vec![124, 126]));
}

/// 7.4: Austeilen dauert überall eine Sekunde, gleich wie oft die Anzeige neu zeichnet.
#[test]
fn speed_does_not_depend_on_the_display() {
    for rate in [30, 60, 144, 1000] {
        let (mut engine, mut log) = (new_engine(true), Log::default());
        begin(&mut engine, &mut log, 5000);
        let mut frame = 0;
        let mut now = 5000;
        while engine.is_moving() {
            frame += 1;
            now = 5000 + frame * 1000 / rate;
            engine.advance(now, &mut log);
        }
        assert!((6000..=6000 + 1000 / rate + 1).contains(&now), "{rate} Hz: {now}");
        assert_eq!(engine.game().cards_left, 54);
    }
}

/// 8.3: Nach einer langen Pause, etwa im Hintergrund, ist sofort alles da.
#[test]
fn a_long_pause_finishes_everything() {
    let (mut engine, mut log) = (new_engine(true), Log::default());
    begin(&mut engine, &mut log, 0);
    engine.advance(500, &mut log);
    engine.input(Input::Command(Command::Deal));
    engine.advance(3_600_000, &mut log);
    assert!(engine.is_moving(), "die neue Reihe beginnt erst jetzt");
    engine.advance(3_600_000 + 1000, &mut log);
    assert_eq!((engine.is_moving(), engine.game().rows_dealt), (false, 1));
}

/// Eine andere Fenstergröße wirkt auch mitten im Flug und bei offener Rückfrage.
#[test]
fn resizing_never_waits() {
    let (mut engine, mut log) = (new_engine(true), Log::default());
    begin(&mut engine, &mut log, 0);
    engine.advance(250, &mut log);
    engine.resize(900, 700);
    engine.advance(260, &mut log);
    assert_eq!((engine.screen().width, engine.screen().height), (900, 700));
    assert_eq!((engine.is_moving(), engine.game().cards_left), (false, 54));
    engine.input(Input::Command(Command::About));
    engine.advance(300, &mut log);
    engine.resize(620, 410);
    engine.advance(310, &mut log);
    assert_eq!((engine.question(), engine.screen().width), (Some(Question::About), 620));
    // Ziehen endet dabei: die Karten liegen wieder an ihrem Platz
    engine.answer(Answer::Yes, &mut log);
    let before = engine.game().columns.iter().map(|c| c.cards.clone()).collect::<Vec<_>>();
    let y = 10 + 7 * 5 + 20;
    engine.input(Input::LeftDown(20, y));
    engine.input(Input::Drag(200, 200));
    engine.advance(320, &mut log);
    engine.resize(784, 581);
    engine.input(Input::LeftUp(200, 200));
    engine.advance(330, &mut log);
    assert_eq!(before, engine.game().columns.iter().map(|c| c.cards.clone()).collect::<Vec<_>>());
}

/// 5.5: je 25.000 zufällige Eingaben. Nichts stürzt ab, keine Karte verschwindet.
fn random_inputs(seed: u32) {
    let mut rng = Rng::new(seed);
    let mut random = move |below: i32| (rng.roll() * 32768 + rng.roll()) % below;
    let (mut engine, mut log) = (new_engine(seed.is_multiple_of(2)), Log::default());
    let (mut width, mut height) = (620, 420);
    engine.resize(width, height);
    engine.input(Input::Start);
    let mut now = 0;
    let (mut moves, mut rows, mut questions, mut loads) = (0, 0, 0, 0);
    // als WASM weniger, dort läuft es viel langsamer
    for step in 0..if cfg!(target_arch = "wasm32") { 4_000 } else { 25_000 } {
        let point = (random(width + 40) - 20, random(height + 40) - 20);
        // meistens dort, wo Karten liegen
        let column = random(10) as usize;
        let count = engine.game().count(column) as i32;
        let near = (6 + column as i32 * (71 + engine.game().gap) + random(60), 12 + random(count * 10 + 90));
        let at = if random(4) == 0 { point } else { near };
        match random(100) {
            0..15 => engine.input(Input::LeftDown(at.0, at.1)),
            15..30 => {
                // ein Zug, der geht
                let mut game = engine.game().clone();
                game.update_hints();
                if !game.hints.is_empty() {
                    let hint = game.hints[random(game.hints.len() as i32) as usize];
                    let x = |column: usize| game.margin + column as i32 * (71 + game.gap) + 5;
                    let y = |column: usize, index: usize| {
                        let (index, down) = (index as i32, game.columns[column].face_down as i32);
                        11 + 7 * down.min(index) + game.columns[column].spacing * (index - down).max(0)
                    };
                    let to = (x(hint.to), y(hint.to, hint.to_index.unwrap_or(0)));
                    engine.input(Input::LeftDown(x(hint.from), y(hint.from, hint.from_index)));
                    engine.input(Input::Drag(to.0, to.1));
                    engine.input(Input::LeftUp(to.0, to.1));
                }
            }
            30..45 => engine.input(Input::Drag(at.0, at.1)),
            45..75 => {
                engine.input(Input::Drag(at.0, at.1));
                engine.input(Input::LeftUp(at.0, at.1));
            }
            75..79 => engine.input(Input::RightDown(at.0, at.1)),
            79..83 => engine.input(Input::RightUp),
            83..94 => {
                use Command::*;
                let often = [Undo, Undo, Undo, Deal, Hint, Statistics, Options, Save, About, Help];
                let seldom = [New, Restart, Difficulty, Open];
                let all = if random(40) == 0 { &seldom[..] } else { &often };
                engine.input(Input::Command(all[random(all.len() as i32) as usize]));
            }
            94..96 if random(4) == 0 => {
                (width, height) = (300 + random(700), 200 + random(500));
                engine.resize(width, height);
            }
            98 => log.read_only = random(3) == 0,
            _ if random(20) == 0 => engine.input(Input::Close),
            _ => log.file = log.file.take().filter(|_| random(4) > 0),
        }
        log.seed = step;
        now += [0, 3, 16, 40, 2000][random(5) as usize];
        engine.advance(now, &mut log);
        while let Some(question) = engine.question() {
            questions += 1;
            loads += i32::from(question == Question::Open);
            let answer = match question {
                Question::Difficulty => Answer::Suits([1, 2, 4][random(3) as usize]),
                Question::Options => Answer::Options(Options {
                    animate: random(4) == 0,
                    save_on_exit: random(2) == 0,
                    load_at_start: false,
                    ask_before_saving: random(2) == 0,
                    ask_before_opening: random(2) == 0,
                    sound: random(2) == 0,
                }),
                Question::Statistics if random(3) == 0 => Answer::Reset,
                _ => [Answer::Yes, Answer::No, Answer::Cancel][random(3) as usize],
            };
            engine.answer(answer, &mut log);
            engine.advance(now, &mut log);
        }
        let game = engine.game();
        (moves, rows) = (moves.max(game.moves), rows.max(game.rows_dealt));
        if game.deck.next > 0 && !engine.is_moving() {
            assert_eq!(game.total_cards(), 104, "Schritt {step}");
            let on_table: usize = (0..10).map(|c| game.count(c)).sum();
            assert_eq!(game.cards_left as usize, on_table, "Schritt {step}");
            assert!((0..10).all(|c| game.columns[c].face_down <= game.count(c)));
        }
        log.entries.clear();
    }
    assert!(moves > 50 && rows == 5 && questions > 100 && loads > 0, "{moves} {rows} {questions} {loads}");
}

#[test]
fn random_inputs_1() {
    random_inputs(1);
}

#[test]
fn random_inputs_2() {
    random_inputs(2);
}

#[test]
fn random_inputs_3() {
    random_inputs(3);
}

#[test]
fn random_inputs_4() {
    random_inputs(4);
}

/// Der Spielstand übersteht Schreiben und Lesen auch mitten im Spiel.
#[test]
fn saving_and_opening_gives_the_same_game() {
    let (mut engine, mut log) = (new_engine(false), Log { seed: 4711, ..Log::default() });
    begin(&mut engine, &mut log, 0);
    engine.input(Input::Command(Command::Deal));
    engine.input(Input::Command(Command::Save));
    engine.advance(10, &mut log);
    assert!(log.has_saved_game());
    let before = json!([engine.game().score, format!("{:?}", engine.game().columns)]);
    let picture = engine.screen().clone();
    engine.input(Input::Command(Command::Restart));
    engine.advance(20, &mut log);
    engine.answer(Answer::Yes, &mut log);
    engine.advance(20, &mut log);
    assert_eq!(engine.game().rows_dealt, 0);
    engine.input(Input::Command(Command::Open));
    engine.advance(30, &mut log);
    engine.answer(Answer::Yes, &mut log);
    engine.advance(30, &mut log);
    assert_eq!(before, json!([engine.game().score, format!("{:?}", engine.game().columns)]));
    assert_ne!(picture.pixels.len(), 0);
}

/// 8.1: Ein laufendes Spiel lässt sich später fortsetzen, samt Undo. Beschädigte Daten stören nicht.
#[test]
fn a_running_game_can_be_resumed() {
    let (mut engine, mut log) = (new_engine(false), Log { seed: 11, ..Log::default() });
    assert_eq!(engine.running_game(), None);
    begin(&mut engine, &mut log, 0);
    for _ in 0..12 {
        let game = engine.game_mut();
        let hint = game.next_hint().unwrap();
        game.move_cards(hint.from, hint.from_index, hint.to);
    }
    let bytes = engine.running_game().unwrap();
    assert!(engine.is_saved_game(&bytes), "vorn steht ein gewöhnlicher Spielstand");
    let mut other = new_engine(false);
    assert!(other.resume(&bytes));
    let all = |engine: &Engine| {
        let game = engine.game();
        format!(
            "{:?}{:?}{}{}",
            game.columns.iter().map(|c| (&c.cards, c.face_down)).collect::<Vec<_>>(),
            game.undo,
            game.score,
            game.moves
        )
    };
    assert_eq!(all(&engine), all(&other));
    assert_eq!(other.game().undo.len(), 12);
    for _ in 0..12 {
        engine.input(Input::Command(Command::Undo));
        other.input(Input::Command(Command::Undo));
    }
    engine.advance(10, &mut log);
    other.advance(10, &mut log);
    assert_eq!(all(&engine), all(&other));

    let mut rng = Rng::new(3);
    let mut resumed = 0;
    for _ in 0..500 {
        let mut damaged = bytes.clone();
        let at = damaged.len() - 1 - rng.roll() as usize % 200;
        damaged[at] = rng.roll() as u8;
        let mut engine = new_engine(false);
        if engine.resume(&damaged) {
            resumed += 1;
            (0..12).for_each(|_| engine.input(Input::Command(Command::Undo)));
            engine.advance(10, &mut log);
            assert_eq!(engine.game().total_cards(), 104);
        }
    }
    assert!(resumed > 100);
}

/// Der Rand des Stapels gehört nicht dazu, der des Punktefelds links und oben schon.
#[test]
fn stock_and_score_box_have_exact_edges() {
    // 784 breit: Spalte 9 beginnt bei 6 + 9 * 77 = 699; fünf Stapel zu je 12 Punkten versetzt
    let (stock, score) = ((651, 475, 770, 571), (292, 475, 492, 571));
    let clicked = |x: i32, y: i32| {
        let (mut engine, mut log) = (new_engine(false), Log { seed: 11, ..Log::default() });
        begin(&mut engine, &mut log, 0);
        engine.input(Input::LeftUp(x, y));
        engine.advance(1, &mut log);
        (engine.game().rows_dealt == 1, engine.game().hints_valid)
    };
    for (x, y, dealt) in [
        (stock.0 + 1, stock.1 + 1, true),
        (stock.2 - 1, stock.3 - 1, true),
        (stock.0, 500, false),
        (stock.2, 500, false),
        (700, stock.1, false),
        (700, stock.3, false),
    ] {
        assert_eq!(clicked(x, y), (dealt, false), "Stapel {x}, {y}");
    }
    for (x, y, hint) in [
        (score.0, score.1, true),
        (score.2 - 1, score.3 - 1, true),
        (score.0 - 1, 500, false),
        (score.2, 500, false),
        (400, score.1 - 1, false),
        (400, score.3, false),
    ] {
        assert_eq!(clicked(x, y), (false, hint), "Punktefeld {x}, {y}");
    }
}

/// Gefragt wird nur, wenn etwas verloren ginge.
#[test]
fn questions_come_only_when_something_is_lost() {
    for (command, moved, dealt, question) in [
        (Command::Difficulty, false, false, Some(Question::Difficulty)),
        (Command::Difficulty, false, true, Some(Question::Difficulty)), // so ist es im Original
        (Command::Difficulty, true, false, Some(Question::SaveFirst)),
        (Command::New, false, false, None),
        (Command::New, false, true, Some(Question::NewGame)),
        (Command::New, true, false, Some(Question::NewGame)),
        (Command::Restart, false, false, None),
        (Command::Restart, false, true, Some(Question::Restart)),
        (Command::Restart, true, false, Some(Question::Restart)),
    ] {
        let (mut engine, mut log) = (new_engine(false), Log { seed: 11, ..Log::default() });
        begin(&mut engine, &mut log, 0);
        if moved {
            let game = engine.game_mut();
            let hint = game.next_hint().unwrap();
            game.move_cards(hint.from, hint.from_index, hint.to);
        }
        if dealt {
            engine.input(Input::Command(Command::Deal));
        }
        engine.input(Input::Command(command));
        engine.advance(1, &mut log);
        assert_eq!(engine.question(), question, "{command:?} {moved} {dealt}");
    }
}

#[test]
fn small_things() {
    let settings = Settings::default();
    let o = settings.options;
    assert_eq!(settings.suits, 1);
    let on = [o.animate, o.save_on_exit, o.load_at_start, o.ask_before_saving, o.ask_before_opening, o.sound];
    assert_eq!(on, [true, false, false, true, true, true]);

    let rect = spider_engine::Rect::new;
    assert!(!rect(0, 0, 10, 10).overlaps(&rect(10, 0, 20, 10)), "sich berühren ist nicht überdecken");
    assert!(!rect(0, 0, 10, 10).overlaps(&rect(0, 10, 10, 20)));
    assert!(rect(0, 0, 10, 10).overlaps(&rect(9, 9, 20, 20)));
}

/// Ändert sich ein Punkt des Bildes, meldet die Engine es; sonst bliebe im Fenster das alte stehen.
#[test]
fn every_change_of_the_picture_is_announced() {
    let (mut engine, mut log) = (new_engine(true), Log { seed: 11, ..Log::default() });
    engine.set_labels(Labels::default());
    let mut shown = engine.screen().clone();
    let mut announced = 0;
    let mut now = 0;
    let mut look = |engine: &mut Engine, log: &mut Log, step: u64, times: u64| {
        for _ in 0..times {
            now += step;
            engine.advance(now, log);
            if engine.take_changed() {
                shown = engine.screen().clone();
                announced += 1;
            }
            assert!(shown == *engine.screen(), "bei {now} ms");
        }
    };
    engine.input(Input::Start);
    look(&mut engine, &mut log, 1, 2);
    engine.answer(Answer::Suits(1), &mut log);
    look(&mut engine, &mut log, 17, 70);
    // die Züge des aufgezeichneten Spiels: aufnehmen, ziehen, ablegen; einmal daneben
    for (from, to) in [((428, 41), (505, 61)), ((428, 41), (300, 300))] {
        engine.input(Input::LeftDown(from.0, from.1));
        look(&mut engine, &mut log, 1, 1);
        for part in 1..=4 {
            engine.input(Input::Drag(from.0 + (to.0 - from.0) * part / 4, from.1 + (to.1 - from.1) * part / 4));
            look(&mut engine, &mut log, 1, 1);
        }
        engine.input(Input::LeftUp(to.0, to.1));
        look(&mut engine, &mut log, 1, 2);
    }
    assert_eq!(engine.game().moves, 1);
    engine.input(Input::RightDown(20, 60));
    look(&mut engine, &mut log, 1, 1);
    engine.input(Input::RightUp);
    look(&mut engine, &mut log, 1, 1);
    for command in [Command::Undo, Command::Hint, Command::Deal, Command::Restart] {
        engine.input(Input::Command(command));
        look(&mut engine, &mut log, 50, 30);
    }
    engine.answer(Answer::Yes, &mut log);
    look(&mut engine, &mut log, 50, 30);
    engine.resize(900, 600);
    look(&mut engine, &mut log, 1, 1);
    assert!(announced > 100, "{announced}");
    engine.advance(100_000, &mut log);
    engine.take_changed();
    engine.advance(200_000, &mut log);
    assert!(!engine.take_changed(), "ohne Änderung wird auch nichts gemeldet");
}
