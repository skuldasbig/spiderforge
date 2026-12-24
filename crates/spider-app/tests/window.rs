//! Bedient die App wie ein Spieler, ohne ein Fenster zu öffnen. Die Plattform ist gespielt: Sie merkt sich alles im
//! Speicher und kann auch ein Browser sein oder einer, der nichts speichern darf.
#![allow(clippy::disallowed_methods)]

use eframe::egui::accesskit::{Role, Toggled};
use eframe::egui::{
    Context, DroppedFile, Event, Key, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2,
    ViewportCommand, ViewportEvent, ViewportId,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use spider_app::platform::native::Native;
use spider_app::platform::{Item, Place, Platform};
use spider_app::{MENU_HEIGHT, SpiderApp};
use spider_assets::Sound;
use spider_engine::{Command, Engine, Input, Question};
use spider_testkit::{recordings, test_program};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Default)]
struct Memory {
    items: HashMap<String, Vec<u8>>,
    /// Speichern ist verboten.
    blocked: bool,
    arrived: Vec<Vec<u8>>,
    offered: Vec<(String, Vec<u8>)>,
    played: Vec<usize>,
    picked: usize,
}

struct Pretended {
    place: Place,
    memory: Rc<RefCell<Memory>>,
}

impl Platform for Pretended {
    fn place(&self) -> Place {
        self.place
    }

    fn wake(&mut self, _: Context) {}

    fn unix_seconds(&self) -> u32 {
        4711
    }

    fn locale(&self) -> String {
        "de-AT".into()
    }

    fn can_store(&self) -> bool {
        !self.memory.borrow().blocked
    }

    fn load(&self, item: Item) -> Option<Vec<u8>> {
        self.memory.borrow().items.get(&format!("{item:?}")).cloned()
    }

    fn store(&mut self, item: Item, bytes: &[u8]) -> bool {
        let mut memory = self.memory.borrow_mut();
        if !memory.blocked {
            memory.items.insert(format!("{item:?}"), bytes.to_vec());
        }
        !memory.blocked
    }

    fn forget(&mut self, item: Item) {
        self.memory.borrow_mut().items.remove(&format!("{item:?}"));
    }

    fn find_original(&mut self) -> Option<Vec<u8>> {
        self.load(Item::Original)
    }

    fn pick_file(&mut self) {
        self.memory.borrow_mut().picked += 1;
    }

    fn read_dropped(&mut self, file: Arc<dyn DroppedFile + Send + Sync>) {
        self.memory.borrow_mut().arrived.push(file.bytes().unwrap());
    }

    fn arrived_files(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.memory.borrow_mut().arrived)
    }

    fn offer_file(&mut self, name: &str, bytes: &[u8]) {
        self.memory.borrow_mut().offered.push((name.into(), bytes.to_vec()));
    }

    fn set_sounds(&mut self, sounds: &[Sound]) {
        assert_eq!(sounds.len(), 6);
    }

    fn touched(&mut self) {}

    fn play(&mut self, number: usize) {
        self.memory.borrow_mut().played.push(number);
    }
}

#[derive(Debug)]
struct Dropped(Vec<u8>);

impl DroppedFile for Dropped {
    fn path(&self) -> &Path {
        Path::new("datei")
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(self.0.clone())
    }
}

struct Player {
    harness: Harness<'static, SpiderApp>,
    memory: Rc<RefCell<Memory>>,
    place: Place,
}

fn open(memory: &Rc<RefCell<Memory>>, place: Place) -> Harness<'static, SpiderApp> {
    let platform = Pretended { place, memory: memory.clone() };
    let mut harness = Harness::builder()
        .with_size([784.0, 581.0 + MENU_HEIGHT])
        .with_step_dt(1.0 / 60.0)
        .build_eframe(move |cc| SpiderApp::new(&cc.egui_ctx, Box::new(platform), Some(11)));
    harness.run_steps(3);
    harness
}

impl Player {
    /// Der erste Start, ohne Originaldatei
    fn first_start(place: Place) -> Self {
        let memory = Rc::<RefCell<Memory>>::default();
        Self { harness: open(&memory, place), memory, place }
    }

    /// Die Datei ist da, ohne Animation; der Dialog für die Schwierigkeit ist offen.
    fn start(place: Place) -> Self {
        let mut player = Self::first_start(place);
        player.store(Item::Original, &test_program(&[]));
        player.store(Item::Settings, b"Language=de\nAnimDeal=0\n");
        player.restart();
        assert_eq!(player.question(), Some(Question::Difficulty));
        player
    }

    /// Startzahl 11, eine Farbe
    fn start_game(place: Place) -> Self {
        let mut player = Self::start(place);
        player.press("OK");
        assert_eq!((player.question(), player.engine().game().cards_left), (None, 54));
        player
    }

    fn restart(&mut self) {
        self.harness = open(&self.memory, self.place);
    }

    fn store(&mut self, item: Item, bytes: &[u8]) {
        self.memory.borrow_mut().items.insert(format!("{item:?}"), bytes.to_vec());
    }

    fn stored(&self, item: Item) -> Option<Vec<u8>> {
        self.memory.borrow().items.get(&format!("{item:?}")).cloned()
    }

    fn settings(&self) -> String {
        String::from_utf8(self.stored(Item::Settings).unwrap()).unwrap()
    }

    fn drop_file(&mut self, bytes: Vec<u8>) {
        self.harness.input_mut().dropped_files.push(Arc::new(Dropped(bytes)));
        self.harness.run_steps(4);
    }

    fn engine(&mut self) -> &mut Engine {
        self.harness.state_mut().engine().expect("kein Spiel")
    }

    fn is_playing(&mut self) -> bool {
        self.harness.state_mut().engine().is_some()
    }

    fn question(&mut self) -> Option<Question> {
        self.engine().question()
    }

    fn press(&mut self, label: &str) {
        self.harness.get_by_label(label).click();
        self.harness.run_steps(4);
    }

    fn choose(&mut self, menu: &str, item: &str) {
        self.press(menu);
        // im Menü steht hinter dem Namen die Taste
        self.harness
            .get_by(|node| node.label().is_some_and(|label| label == item || label.starts_with(&format!("{item} "))))
            .click();
        self.harness.run_steps(4);
    }

    fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.harness.run_steps(3);
    }

    fn is_shown(&self, label: &str) -> bool {
        self.harness.query_all_by_label_contains(label).next().is_some()
    }

    /// Alles, was zu lesen ist, und wo es steht; ohne die Dialoge als Ganzes
    fn texts(&self) -> Vec<(String, Rect)> {
        let all = self.harness.query_all_by(|node| node.role() != Role::Dialog);
        let texts = all.filter_map(|node| {
            let inner = node.accesskit_node();
            // ein Knopf hat eine Beschriftung, ein bloßer Text einen Wert
            Some((inner.label().or(inner.value()).filter(|text| !text.is_empty())?, node.rect()))
        });
        texts.collect()
    }

    fn event(&mut self, event: Event) {
        self.harness.event(event);
        self.harness.step();
    }

    fn button(&mut self, (x, y): (i32, i32), button: PointerButton, pressed: bool) {
        let pos = Pos2::new(x as f32 + 0.5, y as f32 + 0.5 + MENU_HEIGHT);
        self.event(Event::PointerMoved(pos));
        self.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
    }

    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.button(from, PointerButton::Primary, true);
        self.button(to, PointerButton::Primary, false);
        self.harness.run_steps(2);
    }

    fn center(&mut self, column: usize, index: usize) -> (i32, i32) {
        let game = self.engine().game();
        let (index, down) = (index as i32, game.columns[column].face_down as i32);
        let y = 10 + 7 * index.min(down) + game.columns[column].spacing * (index - down).max(0);
        (game.margin + column as i32 * (71 + game.gap) + 20, y + 4)
    }

    /// Der beste Zug, mit der Maus
    fn move_a_card(&mut self) {
        let mut game = self.engine().game().clone();
        let hint = game.next_hint().unwrap();
        let from = self.center(hint.from, hint.from_index);
        let to = self.center(hint.to, hint.to_index.unwrap_or(0));
        let moves = game.moves;
        self.drag(from, to);
        assert_eq!(self.engine().game().moves, moves + 1);
    }

    fn cards(&mut self) -> String {
        let game = self.engine().game();
        format!("{:?} {} {} {}", game.columns, game.score, game.moves, game.undo.len())
    }
}

// ---- Schritt 2: die Startseite ----

/// 2.5: Die Datei ist beim nächsten Start noch da.
#[test]
fn a_dropped_file_starts_the_game_and_is_kept() {
    let mut p = Player::first_start(Place::Window);
    assert!(!p.is_playing() && p.is_shown("Datei auswählen"));
    p.drop_file(test_program(&[]));
    assert!(p.is_playing() && !p.is_shown("Datei auswählen"));
    p.restart();
    assert!(p.is_playing());
    // geht die aufgehobene Datei kaputt, fragt das Spiel wieder nach ihr
    p.store(Item::Original, b"MZ");
    p.restart();
    assert!(!p.is_playing() && p.is_shown("Datei auswählen"));
    p.press("Datei auswählen ...");
    assert_eq!(p.memory.borrow().picked, 1);
}

/// 2.3: für jede Art falscher Datei eine eigene Meldung, in beiden Sprachen
#[test]
fn wrong_files_are_explained() {
    let mut p = Player::first_start(Place::Window);
    let whole = test_program(&[]);
    for (file, german, english) in [
        (Vec::new(), "weder die spider.exe noch", "neither spider.exe nor"),
        (test_program(&["CARD7"]), "nicht die spider.exe aus Windows XP", "not the spider.exe of Windows XP"),
        (whole[..whole.len() / 2].to_vec(), "beschädigt oder unvollständig", "damaged or incomplete"),
        (b"PK\x03\x04".to_vec(), "beschädigt oder unvollständig", "damaged or incomplete"),
    ] {
        p.drop_file(file);
        assert!(!p.is_playing() && p.is_shown(german), "{german}");
        p.press("English");
        assert!(p.is_shown(english), "{english}");
        p.press("Deutsch");
    }
    p.drop_file(whole);
    assert!(p.is_playing(), "nach einer falschen Datei geht auch noch die richtige");
}

/// Die echte Ablage im Ordner des Benutzers
#[test]
fn files_are_kept_in_a_folder() {
    let folder = std::env::temp_dir().join(format!("spider-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut native = Native::in_folder(folder.join("neu"));
    for item in Item::ALL {
        assert_eq!(native.load(item), None);
        assert!(native.store(item, b"eins") && native.store(item, b"zwei"));
        assert_eq!(native.load(item).unwrap(), b"zwei");
        native.forget(item);
        assert_eq!(native.load(item), None);
    }
    assert!(native.can_store() && native.unix_seconds() > 1_700_000_000);
    // wo ein Ordner sein müsste, ist eine Datei: Speichern misslingt, ohne Absturz
    std::fs::write(folder.join("datei"), "").unwrap();
    assert!(!Native::in_folder(folder.join("datei")).store(Item::SavedGame, b"x"));
    std::fs::remove_dir_all(&folder).unwrap();
}

// ---- Schritt 6: Menü, Dialoge, Sprache ----

#[test]
fn the_table_follows_the_window() {
    let mut p = Player::start_game(Place::Window);
    // kleiner als 600 x 400 wird verkleinert gezeigt
    for ((width, height), table) in
        [((800, 600), (800, 600)), ((1200, 700), (1200, 700)), ((600, 400), (600, 400)), ((360, 600), (720, 1200))]
    {
        p.harness.set_size([width as f32, height as f32 + MENU_HEIGHT].into());
        p.harness.run_steps(3);
        let screen = p.engine().screen();
        assert_eq!((screen.width, screen.height), table);
    }
}

/// 6.2 und 6.3: jeder Eintrag des Menüs und seine Taste
#[test]
fn every_command_has_an_entry_and_a_key() {
    let ctrl = Modifiers::COMMAND;
    for (menu, item, key, question) in [
        ("Spiel", "Neues Spiel", Some((Modifiers::NONE, Key::F2)), Some(Question::NewGame)),
        ("Spiel", "Dieses Spiel neu beginnen", None, Some(Question::Restart)),
        ("Spiel", "Schwierigkeit...", Some((Modifiers::NONE, Key::F3)), Some(Question::SaveFirst)),
        ("Spiel", "Statistik...", Some((Modifiers::NONE, Key::F4)), Some(Question::Statistics)),
        ("Spiel", "Optionen...", Some((Modifiers::NONE, Key::F5)), Some(Question::Options)),
        ("Spiel", "Gespeichertes Spiel öffnen", Some((ctrl, Key::O)), Some(Question::Open)),
        ("Spiel", "Spiel speichern", Some((ctrl, Key::S)), Some(Question::Overwrite)),
        ("Spiel", "Beenden", None, Some(Question::SaveFirst)),
        ("Hilfe", "Regeln und Tasten", Some((Modifiers::NONE, Key::F1)), Some(Question::Help)),
        ("Hilfe", "Info...", None, Some(Question::About)),
    ] {
        let mut p = Player::start_game(Place::Window);
        p.move_a_card();
        p.key(ctrl, Key::S); // es gibt schon einen Spielstand
        assert!(p.stored(Item::SavedGame).is_some());
        p.choose(menu, item);
        assert_eq!(p.question(), question, "{item}");
        if let Some((modifiers, key)) = key {
            // bei offenem Dialog wirken Tasten nicht
            let before = p.cards();
            p.key(Modifiers::NONE, Key::D);
            assert_eq!((p.question(), p.cards()), (question, before.clone()), "{item}");
            p.key(Modifiers::NONE, Key::Escape);
            assert_eq!((p.question(), p.cards()), (None, before), "{item}: Esc ändert nichts");
            p.key(modifiers, key);
            assert_eq!(p.question(), question, "Taste für {item}");
        }
    }
    let mut p = Player::start_game(Place::Window);
    p.move_a_card();
    p.key(ctrl, Key::Z);
    assert_eq!(p.engine().game().undo.len(), 0);
    p.key(Modifiers::NONE, Key::D);
    p.press("Karten geben!");
    p.choose("Spiel", "Neue Reihe geben");
    assert_eq!(p.engine().game().rows_dealt, 3);
    p.key(Modifiers::NONE, Key::M);
    assert!(p.engine().game().hints_valid);
}

#[test]
fn disabled_entries_do_nothing() {
    let mut p = Player::start(Place::Window);
    p.key(Modifiers::NONE, Key::Escape);
    assert_eq!(p.question(), None);
    for command in [Command::Undo, Command::Deal, Command::Hint, Command::Save, Command::Open, Command::Restart] {
        assert!(!p.engine().is_enabled(command), "{command:?}");
    }
    let before = p.cards();
    p.press("Karten geben!");
    p.key(Modifiers::NONE, Key::M);
    p.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(p.cards(), before);
}

/// 6.1: die Dialoge tun, was sie sagen
#[test]
fn dialogs_have_an_effect() {
    let mut p = Player::start(Place::Window);
    p.press("Schwer: vier Farben");
    p.key(Modifiers::NONE, Key::Enter);
    assert_eq!(p.engine().game().deck.suits, 4);
    assert!(p.settings().contains("NumSuits=4\n"));

    p.choose("Spiel", "Optionen...");
    p.press("Töne");
    p.press("Beim Beenden automatisch speichern");
    p.press("Abbrechen");
    assert!(p.engine().game().options.sound);
    p.choose("Spiel", "Optionen...");
    p.press("Töne");
    p.press("Beim Beenden automatisch speichern");
    p.press("OK");
    let options = p.engine().game().options;
    assert_eq!((options.sound, options.save_on_exit, options.animate), (false, true, false));
    assert!(p.settings().contains("SaveOnExit=1\n") && p.settings().contains("Sound=0\n"));

    // ein verlorenes Spiel steht in der Statistik
    p.move_a_card();
    p.key(Modifiers::NONE, Key::F2);
    p.press("Ja");
    assert_eq!(p.engine().game().statistics[2].losses, 1);
    p.choose("Spiel", "Statistik...");
    assert!(p.is_shown("1 Niederlagen") && p.is_shown("500"));
    p.press("Leicht");
    assert!(p.is_shown("0 Niederlagen"));
    p.press("Zurücksetzen");
    assert_eq!(p.question(), Some(Question::ResetStatistics));
    p.press("Nein");
    assert_eq!((p.question(), p.engine().game().statistics[2].losses), (Some(Question::Statistics), 1));
    p.press("Zurücksetzen");
    p.press("Ja");
    assert_eq!((p.question(), p.engine().game().statistics[2].losses), (Some(Question::Statistics), 0));
    p.press("OK");
    assert_eq!(p.question(), None);

    // 6.5: alles übersteht einen Neustart
    let settings = p.engine().settings();
    p.restart();
    assert_eq!(p.engine().settings(), settings);
}

/// 6.4: Die Sprache wechselt mitten im Spiel, auch im Punktefeld; am Spiel ändert sich nichts.
#[test]
fn the_language_changes_at_once_and_is_remembered() {
    let mut p = Player::start_game(Place::Window);
    p.move_a_card();
    let (cards, picture) = (p.cards(), p.engine().screen().clone());
    p.choose("Sprache", "English");
    assert!(p.is_shown("Game") && p.is_shown("Deal!") && !p.is_shown("Karten geben!"));
    assert_eq!(p.cards(), cards);
    let english = p.engine().screen().clone();
    let changed: Vec<_> = (0..picture.pixels.len()).filter(|&i| picture.pixels[i] != english.pixels[i]).collect();
    assert!(changed.len() > 50, "das Punktefeld bleibt gleich");
    for i in changed {
        let (x, y) = (i as i32 % picture.width, i as i32 / picture.width);
        assert!((302..392).contains(&x) && (505..555).contains(&y), "{x}, {y}: nicht im Punktefeld");
    }
    assert!(p.settings().contains("Language=en\n"));
    p.key(Modifiers::NONE, Key::F1);
    assert!(p.is_shown("Every move costs one point"));
    p.restart();
    assert!(p.is_shown("Select the game difficulty"));
    p.key(Modifiers::NONE, Key::Escape);
    p.choose("Language", "Deutsch");
    assert!(p.is_shown("Karten geben!"));
}

/// 6.6: speichern, weiterspielen, öffnen; auch wenn nichts gespeichert werden darf
#[test]
fn saving_and_opening() {
    let mut p = Player::start_game(Place::Window);
    p.move_a_card();
    p.choose("Spiel", "Spiel speichern");
    let saved = p.cards();
    p.key(Modifiers::NONE, Key::D);
    assert_ne!(p.cards(), saved);
    p.choose("Spiel", "Gespeichertes Spiel öffnen");
    p.press("Ja");
    assert_eq!(p.cards(), saved.trim_end_matches(char::is_numeric).to_owned() + "0", "nur Undo gibt es nicht mehr");

    p.memory.borrow_mut().blocked = true;
    p.choose("Spiel", "Spiel speichern");
    p.press("Ja");
    assert!(p.is_shown("Das Spiel kann nicht gespeichert werden."));
    p.press("OK");
    p.store(Item::SavedGame, b"kaputt");
    p.choose("Spiel", "Gespeichertes Spiel öffnen");
    p.press("Ja");
    assert!(p.is_shown("Der Spielstand kann nicht geöffnet werden."));
}

/// Eine Spielstand-Datei aus dem Original lässt sich einfach ins Fenster ziehen.
#[test]
fn a_saved_game_can_be_dropped() {
    let mut p = Player::start_game(Place::Window);
    p.move_a_card();
    p.key(Modifiers::COMMAND, Key::S);
    let (cards, file) = (p.cards(), p.stored(Item::SavedGame).unwrap());
    let mut p = Player::start_game(Place::Window);
    p.drop_file(file);
    assert_eq!(p.question(), Some(Question::Open));
    p.press("Ja");
    assert_eq!(p.cards(), cards.trim_end_matches(char::is_numeric).to_owned() + "0");
    p.drop_file(b"kein Spielstand".to_vec());
    assert_eq!(p.question(), Some(Question::OpenFailed));
    p.press("OK");
    assert!(p.stored(Item::SavedGame).is_some_and(|bytes| bytes.len() > 100), "der alte bleibt");
}

/// Das Kreuz des Fensters: erst fragen, dann schließen. Ein offener Dialog hält es nicht auf.
#[test]
fn closing_the_window_asks_first() {
    let close = |p: &mut Player| {
        let mut events = |events: Vec<ViewportEvent>| {
            p.harness.input_mut().viewports.get_mut(&ViewportId::ROOT).unwrap().events = events;
            p.harness.step();
        };
        events(vec![ViewportEvent::Close]);
        events(vec![]);
        p.harness.run_steps(3);
    };
    let mut p = Player::start_game(Place::Window);
    p.move_a_card();
    p.key(Modifiers::NONE, Key::F4);
    close(&mut p);
    assert_eq!((p.question(), p.engine().is_closed()), (Some(Question::SaveFirst), false));
    p.press("Abbrechen");
    assert_eq!((p.question(), p.engine().is_closed()), (None, false));
    close(&mut p);
    p.press("Nein");
    assert!(p.engine().is_closed());
    assert!(p.settings().contains("Losses_Easy=1\n"), "aufgeben zählt als verloren");
}

/// Ein Spielstand einen Zug vor dem Sieg, und dieser Zug
fn almost_won() -> (Vec<u8>, (i32, i32), (i32, i32)) {
    let ending = recordings("commands/ending").remove(0);
    let events: Vec<_> = ending.steps.iter().flat_map(|step| step["do"].as_array().unwrap()).collect();
    let find = |kind: &str| events.iter().find(|event| event[0] == kind).unwrap().as_array().unwrap();
    let point = |event: &[serde_json::Value]| (event[1].as_i64().unwrap() as i32, event[2].as_i64().unwrap() as i32);
    let bytes = find("file")[1..].iter().flat_map(|n| (n.as_i64().unwrap() as i32).to_le_bytes()).collect();
    (bytes, point(find("down")), point(find("up")))
}

/// Öffnet nacheinander jede Rückfrage und jeden Dialog.
fn open_every_dialog(language: &str, mut look: impl FnMut(&mut Player, Question)) {
    let game = |moved: bool| {
        let mut p = Player::start_game(Place::Window);
        p.choose("Sprache", language);
        if moved {
            p.move_a_card();
        }
        p
    };
    let ctrl = Modifiers::COMMAND;
    for (moved, saved, modifiers, key, question) in [
        (true, false, Modifiers::NONE, Key::F2, Question::NewGame),
        (true, false, Modifiers::NONE, Key::F3, Question::SaveFirst),
        (true, true, ctrl, Key::S, Question::Overwrite),
        (true, true, ctrl, Key::O, Question::Open),
        (false, false, Modifiers::NONE, Key::F3, Question::Difficulty),
        (false, false, Modifiers::NONE, Key::F4, Question::Statistics),
        (false, false, Modifiers::NONE, Key::F5, Question::Options),
        (false, false, Modifiers::NONE, Key::F1, Question::Help),
    ] {
        let mut p = game(moved);
        if saved {
            p.key(ctrl, Key::S);
        }
        p.key(modifiers, key);
        assert_eq!(p.question(), Some(question));
        look(&mut p, question);
        if question == Question::Statistics {
            let mut p = game(moved);
            p.key(modifiers, key);
            p.press(if language == "Deutsch" { "Zurücksetzen" } else { "Reset" });
            look(&mut p, Question::ResetStatistics);
        }
    }
    let german = language == "Deutsch";
    let mut p = game(true);
    p.choose(
        if german { "Spiel" } else { "Game" },
        if german { "Dieses Spiel neu beginnen" } else { "Restart This Game" },
    );
    look(&mut p, Question::Restart);
    let mut p = game(false);
    p.choose(if german { "Hilfe" } else { "Help" }, if german { "Info..." } else { "About Spider..." });
    look(&mut p, Question::About);
    let mut p = game(false);
    p.memory.borrow_mut().blocked = true;
    p.key(ctrl, Key::S);
    look(&mut p, Question::SaveFailed);
    let mut p = game(false);
    p.drop_file(b"?".to_vec());
    look(&mut p, Question::OpenFailed);
    let mut p = game(false);
    p.engine().game_mut().columns[3].cards.clear();
    p.engine().game_mut().columns[3].face_down = 0;
    p.key(Modifiers::NONE, Key::D);
    look(&mut p, Question::EmptyColumn);
    let mut p = game(false);
    let (file, from, to) = almost_won();
    p.drop_file(file);
    p.press(if german { "Ja" } else { "Yes" });
    p.drag(from, to);
    look(&mut p, Question::GameOver);
}

/// 6.7, soweit es ohne Augen geht: Nichts ragt hinaus, nichts liegt übereinander, und jeder Dialog hat seinen Platz.
#[test]
fn dialogs_are_laid_out_properly() {
    for language in ["Deutsch", "English"] {
        let mut seen = Vec::new();
        open_every_dialog(language, |p, question| {
            assert_eq!(p.question(), Some(question));
            seen.push(question);
            let dialog = p.harness.get_by(|node| node.role() == Role::Dialog && node.label().is_some()).rect();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(784.0, 581.0 + MENU_HEIGHT));
            assert!(screen.contains_rect(dialog), "{question:?}: {dialog:?}");
            if question == Question::GameOver {
                // unten rechts, damit man das Feuerwerk sieht
                let corner = screen.max - dialog.max;
                assert!((10.0..30.0).contains(&corner.x) && (5.0..20.0).contains(&corner.y), "{corner:?}");
            } else {
                assert!(
                    (dialog.center() - screen.center()).length() < 3.0,
                    "{question:?}: {dialog:?} nicht in der Mitte"
                );
            }
            let parts: Vec<(String, Rect)> =
                p.texts().into_iter().filter(|(_, rect)| dialog.contains(rect.center())).collect();
            assert!(parts.len() >= 3, "{question:?}: {parts:?}");
            for (i, (label, rect)) in parts.iter().enumerate() {
                assert!(rect.width() > 4.0 && rect.height() > 4.0, "{question:?}: {label} ist {rect:?}");
                assert!(
                    dialog.expand(0.5).contains_rect(*rect),
                    "{question:?}: {label} ragt hinaus, {rect:?}, {dialog:?}"
                );
                assert!(
                    label == "×" || rect.top() >= dialog.top() + 24.0,
                    "{question:?}: {label} liegt in der Titelleiste"
                );
                for (other, place) in &parts[i + 1..] {
                    let common = rect.shrink(1.0).intersect(place.shrink(1.0));
                    assert!(!common.is_positive(), "{question:?}: {label} und {other} überdecken sich");
                }
            }
            // die Knöpfe stehen nebeneinander, mit gleichem Abstand links und rechts
            let answers = ["OK", "Abbrechen", "Cancel", "Ja", "Nein", "Yes", "No", "Zurücksetzen", "Reset"];
            let buttons: Vec<Rect> =
                parts.iter().filter(|(label, _)| answers.contains(&label.as_str())).map(|(_, rect)| *rect).collect();
            let (left, right) = (buttons[0].left() - dialog.left(), dialog.right() - buttons.last().unwrap().right());
            assert!((left - right).abs() <= 2.0, "{question:?}: Knöpfe nicht in der Mitte, {left} und {right}");
            assert!(buttons.iter().all(|b| b.top() == buttons[0].top()));
            assert!(buttons.windows(2).all(|pair| (4.0..12.0).contains(&(pair[1].left() - pair[0].right()))));
        });
        assert_eq!(seen.len(), 15, "{seen:?}");
    }
}

/// Das Kreuz und Esc geben überall die vorsichtigste Antwort: Am Spiel ändert sich nichts.
#[test]
fn closing_a_dialog_changes_nothing() {
    for by_cross in [true, false] {
        open_every_dialog("Deutsch", |p, question| {
            let before = p.cards();
            let losses = p.engine().game().statistics[0].losses;
            if by_cross {
                p.press("×");
            } else {
                p.key(Modifiers::NONE, Key::Escape);
            }
            let next = (question == Question::ResetStatistics).then_some(Question::Statistics);
            assert_eq!(p.question(), next, "{question:?}");
            assert_eq!((p.cards(), p.engine().game().statistics[0].losses), (before, losses), "{question:?}");
        });
    }
}

/// Was gerade gilt, ist auch als ausgewählt zu sehen, und nur das.
#[test]
fn the_present_choice_is_marked() {
    let chosen = |p: &Player, labels: &[&str]| -> Vec<bool> {
        let is_on = |label: &&str| {
            let node = p.harness.get_by_label(label);
            let node = node.accesskit_node();
            node.toggled() == Some(Toggled::True) || node.is_selected() == Some(true)
        };
        labels.iter().map(is_on).collect()
    };
    let one = |n: usize| (0..3).map(|i| i == n).collect::<Vec<_>>();

    let mut p = Player::first_start(Place::Window);
    assert_eq!(chosen(&p, &["Deutsch", "English"]), [true, false]);
    p.press("English");
    assert_eq!(chosen(&p, &["Deutsch", "English"]), [false, true]);

    let levels = ["Leicht: eine Farbe", "Mittel: zwei Farben", "Schwer: vier Farben"];
    let mut p = Player::start(Place::Window);
    assert_eq!(chosen(&p, &levels), one(0));
    for (n, suits) in [(2, 4), (0, 1), (1, 2)] {
        p.press(levels[n]);
        assert_eq!(chosen(&p, &levels), one(n));
        p.press("OK");
        assert_eq!(p.engine().game().deck.suits, suits);
        p.key(Modifiers::NONE, Key::F3);
        assert_eq!(chosen(&p, &levels), one(n), "beim nächsten Mal wieder");
    }
    p.key(Modifiers::NONE, Key::Escape);
    p.key(Modifiers::NONE, Key::F4);
    let tabs = ["Leicht", "Mittel", "Schwer"];
    assert_eq!(chosen(&p, &tabs), one(1), "zuerst die laufende Schwierigkeit");
    p.press("Schwer");
    assert_eq!(chosen(&p, &tabs), one(2));
    p.press("OK");
    p.press("Sprache");
    assert_eq!(chosen(&p, &["Deutsch", "English"]), [true, false]);
    p.key(Modifiers::NONE, Key::Escape);

    let names = [
        "Karten beim Geben fliegen lassen",
        "Beim Beenden automatisch speichern",
        "Beim Start das letzte Spiel öffnen",
        "Vor dem Speichern fragen",
        "Vor dem Öffnen fragen",
        "Töne",
    ];
    p.key(Modifiers::NONE, Key::F5);
    assert_eq!(chosen(&p, &names), [false, false, false, true, true, true]);
    for (n, name) in names.iter().enumerate() {
        let before = chosen(&p, &names);
        p.press(name);
        let after = chosen(&p, &names);
        assert!((0..6).all(|i| (after[i] != before[i]) == (i == n)), "{name}");
    }
    p.press("OK");
    let o = p.engine().game().options;
    let values = [o.animate, o.save_on_exit, o.load_at_start, o.ask_before_saving, o.ask_before_opening, o.sound];
    assert_eq!(values, [true, true, true, false, false, false]);
}

/// Esc verkleinert das Fenster; im Browser geschieht nichts.
#[test]
fn escape_minimizes_only_a_window() {
    for place in [Place::Window, Place::Browser] {
        let mut p = Player::start_game(place);
        let (key, modifiers) = (Key::Escape, Modifiers::NONE);
        p.harness.input_mut().events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
        p.harness.step();
        let commands = &p.harness.output().viewport_output[&ViewportId::ROOT].commands;
        let minimized = commands.contains(&ViewportCommand::Minimized(true));
        assert_eq!(minimized, place == Place::Window, "{place:?}");
    }
}

/// Solange sich etwas bewegt, verlangt die App das nächste Bild sofort. Danach ruht sie und braucht keine Rechenzeit.
#[test]
fn the_window_redraws_only_when_needed() {
    let delay = |p: &Player| p.harness.output().viewport_output[&ViewportId::ROOT].repaint_delay;
    let mut p = Player::start(Place::Window);
    p.engine().game_mut().options.animate = true;
    p.harness.get_by_label("OK").click();
    p.harness.run_steps(12);
    for _ in 0..30 {
        assert!(p.engine().is_moving() && delay(&p).is_zero(), "die Karten blieben mitten im Flug stehen");
        p.harness.step();
    }
    p.harness.run_steps(120);
    assert!(!p.engine().is_moving() && delay(&p).as_secs() >= 1, "{:?}", delay(&p));
    p.engine().input(Input::Command(Command::Statistics));
    p.harness.run_steps(2);
    assert!(p.is_shown("Rekord"));
}

/// Jedes neue Spiel hat andere Karten.
#[test]
fn every_new_game_has_the_next_seed() {
    let mut p = Player::start_game(Place::Window);
    assert_eq!(p.engine().game().seed, 11);
    for seed in 12..15 {
        p.key(Modifiers::NONE, Key::F2);
        assert_eq!(p.engine().game().seed, seed);
    }
}

/// Die rechte Maustaste zeigt eine verdeckte Karte, solange sie gedrückt ist.
#[test]
fn the_right_button_peeks() {
    let mut p = Player::start_game(Place::Window);
    p.move_a_card();
    let game = p.engine().game();
    let column = (0..10).find(|&c| game.count(c) - game.columns[c].face_down == 2).unwrap();
    let below = game.count(column) - 2;
    let at = p.center(column, below);
    let differing =
        |p: &mut Player, before: &[u32]| p.engine().screen().pixels.iter().zip(before).filter(|(a, b)| a != b).count();
    let before = p.engine().screen().pixels.clone();
    p.button(at, PointerButton::Secondary, true);
    p.harness.run_steps(2);
    assert!(differing(&mut p, &before) > 200, "die Karte kommt nach vorn");
    p.button(at, PointerButton::Secondary, false);
    p.harness.run_steps(2);
    assert!(differing(&mut p, &before) <= 24, "danach ist alles wie vorher, bis auf runde Ecken");
}

/// Lage und Größe des Fensters; von einem maximierten bleibt gespeichert, wie groß es davor war.
#[test]
fn the_window_is_remembered() {
    let close_with = |p: &mut Player, maximized: bool, inner: Option<Rect>| {
        p.key(Modifiers::NONE, Key::Escape); // die Frage nach der Schwierigkeit
        let viewport = p.harness.input_mut().viewports.get_mut(&ViewportId::ROOT).unwrap();
        viewport.maximized = Some(maximized);
        viewport.inner_rect = inner;
        viewport.outer_rect = inner.map(|rect| Rect::from_min_max(rect.min - Vec2::new(8.0, 30.0), rect.max));
        p.engine().input(Input::Close);
        p.harness.run_steps(3);
        if p.question().is_some() {
            p.press("Nein");
        }
        assert!(p.engine().is_closed());
    };
    let rect = Rect::from_min_size(Pos2::new(108.0, 80.0), Vec2::new(900.0, 650.0));
    let mut p = Player::start_game(Place::Window);
    close_with(&mut p, false, Some(rect));
    let window = "WndX=100\nWndY=50\nWndWidth=900\nWndHeight=650\n";
    assert!(p.settings().contains(&format!("WndState=1\n{window}")), "{}", p.settings());
    p.restart();
    close_with(&mut p, true, Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1000.0))));
    assert!(p.settings().contains(&format!("WndState=3\n{window}")), "{}", p.settings());

    let mut p = Player::start_game(Place::Window);
    close_with(&mut p, true, Some(rect));
    assert!(p.settings().contains("WndState=3\nWndWidth=800\nWndHeight=600\n"), "{}", p.settings());
    let mut p = Player::start_game(Place::Window);
    close_with(&mut p, false, None);
    assert!(!p.settings().contains("Wnd"), "unbekannt bleibt unbekannt");
}

/// 7.5 in der App: gewinnen, das Feuerwerk läuft weiter, Ja beginnt ein neues Spiel.
#[test]
fn winning_shows_fireworks_until_the_next_game() {
    for again in [true, false] {
        let mut p = Player::start_game(Place::Browser);
        let (file, from, to) = almost_won();
        p.drop_file(file);
        p.press("Ja");
        assert!(p.stored(Item::RunningGame).is_some());
        p.drag(from, to);
        assert_eq!(p.question(), Some(Question::GameOver));
        assert_eq!(p.memory.borrow().played.last(), Some(&5));
        p.harness.run_steps(90);
        let picture = p.engine().screen().pixels.clone();
        p.harness.run_steps(5);
        assert_ne!(p.engine().screen().pixels, picture);
        assert_eq!(p.stored(Item::RunningGame), None, "ein gewonnenes Spiel wird nicht fortgesetzt");
        p.press(if again { "Ja" } else { "Nein" });
        assert_eq!(p.engine().is_moving(), !again, "nach Nein läuft es weiter");
        assert_eq!(p.engine().game().cards_left, if again { 54 } else { 0 });
        p.key(Modifiers::NONE, Key::F4);
        assert!(!p.engine().is_moving() && p.is_shown("1 Siege"), "der nächste Befehl beendet es");
    }
}

// ---- Schritt 7: Ton und Animation ----

/// 7.6
#[test]
fn sounds_come_when_they_should() {
    let mut p = Player::start_game(Place::Window);
    let played = |p: &Player| std::mem::take(&mut p.memory.borrow_mut().played);
    assert_eq!(played(&p), Vec::<usize>::new(), "ohne Animation wird lautlos ausgeteilt");
    p.move_a_card();
    assert_eq!(played(&p), [4, 1], "aufnehmen, ablegen");
    p.key(Modifiers::NONE, Key::D);
    assert_eq!(played(&p), [0]);
    p.key(Modifiers::NONE, Key::M);
    assert_eq!(played(&p), [2]);
    p.harness.run_steps(40);
    p.choose("Spiel", "Optionen...");
    p.press("Töne");
    p.press("OK");
    p.key(Modifiers::NONE, Key::D);
    assert_eq!(played(&p), Vec::<usize>::new());
}

#[test]
fn cards_fly_one_by_one() {
    let mut p = Player::start(Place::Window);
    p.engine().game_mut().options.animate = true;
    p.harness.get_by_label("OK").click();
    p.harness.run_steps(12);
    assert!(p.engine().is_moving() && p.engine().game().cards_left != 54);
    p.harness.run_steps(60);
    assert!(!p.engine().is_moving() && p.engine().game().cards_left == 54);
    let sounds = p.memory.borrow().played.clone();
    assert_eq!(sounds, [0; 10]);
}

// ---- Schritt 8: Browser und Finger ----

/// 8.1: Der Tab geht mitten im Spiel zu. Danach geht es genau dort weiter, und nichts zählt als verloren.
#[test]
fn a_closed_tab_loses_nothing() {
    let mut p = Player::start_game(Place::Browser);
    for _ in 0..3 {
        p.move_a_card();
    }
    let cards = p.cards();
    p.restart();
    assert_eq!((p.question(), p.cards()), (None, cards.clone()));
    assert_eq!(p.engine().game().statistics[0].losses, 0);
    p.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(p.engine().game().undo.len(), 2, "auch Undo geht weiter");
    // beschädigt: dann eben ein neues Spiel
    p.store(Item::RunningGame, b"kaputt");
    p.restart();
    assert_eq!(p.question(), Some(Question::Difficulty));

    // ein Fenster fragt dagegen beim Schließen und hebt das laufende Spiel nicht von selbst auf
    let mut p = Player::start_game(Place::Window);
    p.move_a_card();
    assert_eq!(p.stored(Item::RunningGame), None);
}

/// 8.2
#[test]
fn a_browser_that_stores_nothing_still_plays() {
    let mut p = Player::first_start(Place::Browser);
    p.memory.borrow_mut().blocked = true;
    p.harness.run_steps(2);
    assert!(p.is_shown("Hier lässt sich nichts speichern"));
    p.drop_file(test_program(&[]));
    p.engine().game_mut().options.animate = false;
    p.press("OK");
    p.move_a_card();
    p.key(Modifiers::COMMAND, Key::S);
    assert_eq!(p.question(), Some(Question::SaveFailed));
}

/// 8.5, und was es nur im Browser gibt
#[test]
fn the_browser_menu_exchanges_saved_games() {
    let mut p = Player::start_game(Place::Browser);
    p.move_a_card();
    p.press("Spiel");
    assert!(!p.is_shown("Beenden"), "eine Seite kann sich nicht schließen");
    p.key(Modifiers::NONE, Key::Escape);
    p.key(Modifiers::NONE, Key::F5);
    assert_eq!(p.question(), None, "F5 gehört dem Browser");
    p.choose("Spiel", "Spiel speichern");
    p.choose("Spiel", "Spielstand herunterladen");
    let offered = p.memory.borrow().offered.clone();
    assert_eq!(offered, [("spider.sav".to_owned(), p.stored(Item::SavedGame).unwrap())]);
    let cards = p.cards();
    p.key(Modifiers::NONE, Key::D);
    p.choose("Spiel", "Spielstand hochladen...");
    assert_eq!(p.memory.borrow().picked, 1);
    p.memory.borrow_mut().arrived.push(offered[0].1.clone());
    p.harness.run_steps(4);
    p.press("Ja");
    assert_eq!(p.cards(), cards.trim_end_matches(char::is_numeric).to_owned() + "0");
}

/// 8.4: Ein Finger zieht wie die linke Taste; ruht er, zeigt er die Karte darunter wie die rechte.
#[test]
fn fingers_drag_and_peek() {
    let mut p = Player::start_game(Place::Browser);
    let touch = |p: &mut Player, phase: TouchPhase, (x, y): (i32, i32)| {
        let pos = Pos2::new(x as f32, y as f32 + MENU_HEIGHT);
        p.harness.event(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(0), phase, pos, force: None });
        let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
        p.event(match phase {
            TouchPhase::Start => Event::PointerButton { pos, button, pressed: true, modifiers },
            TouchPhase::Move => Event::PointerMoved(pos),
            _ => Event::PointerButton { pos, button, pressed: false, modifiers },
        });
    };
    // ziehen, auch langsam
    let mut game = p.engine().game().clone();
    let hint = game.next_hint().unwrap();
    let (from, to) = (p.center(hint.from, hint.from_index), p.center(hint.to, hint.to_index.unwrap()));
    touch(&mut p, TouchPhase::Start, from);
    touch(&mut p, TouchPhase::Move, (from.0 + 30, from.1 + 30));
    p.harness.run_steps(60);
    touch(&mut p, TouchPhase::Move, to);
    touch(&mut p, TouchPhase::End, to);
    assert_eq!(p.engine().game().moves, 1);

    // ruhen: die untere von zwei Karten kommt nach vorn, danach ist alles wie vorher
    let column = hint.to;
    let below = p.engine().game().count(column) - 2;
    let at = p.center(column, below);
    let (before, cards) = (p.engine().screen().clone(), p.cards());
    touch(&mut p, TouchPhase::Start, at);
    p.harness.run_steps(20);
    assert_eq!(p.engine().screen(), &before, "nach einer Drittelsekunde noch nicht");
    p.harness.run_steps(20);
    assert_ne!(p.engine().screen(), &before);
    touch(&mut p, TouchPhase::End, at);
    p.harness.run_steps(2);
    assert_eq!(p.cards(), cards);
    let differing = |p: &mut Player| {
        let screen = p.engine().screen().clone();
        screen.pixels.iter().zip(&before.pixels).filter(|(a, b)| a != b).count()
    };
    assert!(differing(&mut p) <= 24, "bis auf runde Ecken, wie im Original: {}", differing(&mut p));
}

/// 8.6: ein Handy, hoch und quer
#[test]
fn small_screens_show_everything() {
    let mut p = Player::start_game(Place::Browser);
    for (width, height) in [(390.0, 844.0), (844.0, 390.0)] {
        p.harness.set_size([width, height].into());
        p.harness.run_steps(3);
        let screen = p.engine().screen();
        let scale = f64::from(screen.width) / width as f64;
        assert!(screen.width >= 600 && screen.height >= 400, "{} x {}", screen.width, screen.height);
        assert!((f64::from(screen.height) / (height as f64 - MENU_HEIGHT as f64) - scale).abs() < 0.01);
        // jeder Dialog passt auf den Bildschirm
        for key in [Key::F1, Key::F3, Key::F4] {
            p.key(Modifiers::NONE, key);
            assert!(p.question().is_some());
            let texts = p.texts();
            assert!(texts.len() > 8, "{key:?}: {texts:?}");
            for (text, rect) in texts {
                assert!(rect.left() >= -1.0 && rect.right() <= width + 1.0, "{key:?}: {text} {rect:?}");
                assert!(rect.bottom() <= height + 1.0, "{key:?}: {text} {rect:?}");
            }
            p.key(Modifiers::NONE, Key::Escape);
        }
    }
}
