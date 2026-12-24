//! Hält alles zusammen: erst die Originaldatei, dann das Spiel mit Menü und Dialogen.

use crate::dialogs::{self, Open};
use crate::language::Language;
use crate::loader::Loader;
use crate::menu::{self, Chosen};
use crate::platform::{Item, Place, Platform};
use crate::settings::{Stored, Window};
use crate::style;
use crate::table::{Table, load_image};
use eframe::egui::{self, Context, Key, Modifiers, TextureHandle, ViewportCommand};
use spider_assets::Assets;
use spider_engine::{Answer, Command, Engine, Host, Input, Labels, Settings, Sound};

pub const MENU_HEIGHT: f32 = 20.0;
/// Ist seit dem letzten Bild mehr Zeit vergangen, war das Spiel im Hintergrund; Töne von damals spielt es nicht nach.
const LATE_SECONDS: f64 = 1.0;

struct Playing {
    engine: Engine,
    table: Table,
    about: TextureHandle,
    dialog: Option<Open>,
}

enum State {
    Loading(Loader),
    Playing(Box<Playing>),
}

pub struct SpiderApp {
    platform: Box<dyn Platform>,
    state: State,
    stored: Stored,
    language: Language,
    /// feste Startzahl für Tests: das nächste Spiel hat diese, das übernächste eine mehr
    next_seed: Option<u32>,
    /// was vom laufenden Spiel zuletzt gesichert wurde
    running: Option<Vec<u8>>,
    last_frame: f64,
}

/// Was die Engine von außen braucht
struct Outside<'a> {
    platform: &'a mut dyn Platform,
    next_seed: &'a mut Option<u32>,
    sound: Option<Sound>,
}

impl Host for Outside<'_> {
    /// Fallen in ein Bild mehrere Töne, ist nur der letzte zu hören.
    fn play(&mut self, sound: Sound) {
        self.sound = Some(sound);
    }

    fn seed(&mut self) -> u32 {
        match self.next_seed {
            Some(seed) => {
                let now = *seed;
                *seed = seed.wrapping_add(1);
                now
            }
            None => self.platform.unix_seconds(),
        }
    }

    /// Die App sichert ohnehin jede Änderung.
    fn save_settings(&mut self, _: &Settings) {}

    fn has_saved_game(&self) -> bool {
        self.platform.load(Item::SavedGame).is_some()
    }

    fn read_saved_game(&mut self) -> Option<Vec<u8>> {
        self.platform.load(Item::SavedGame)
    }

    fn write_saved_game(&mut self, bytes: &[u8]) -> bool {
        self.platform.store(Item::SavedGame, bytes)
    }
}

fn labels(language: Language) -> Labels {
    let texts = language.texts();
    spider_assets::labels(texts.score, texts.moves, texts.won)
}

impl SpiderApp {
    pub fn new(ctx: &Context, mut platform: Box<dyn Platform>, seed: Option<u32>) -> Self {
        style::install(ctx);
        platform.wake(ctx.clone());
        let text = platform.load(Item::Settings).unwrap_or_default();
        let stored = Stored::from_text(&String::from_utf8_lossy(&text));
        let language = stored.language.unwrap_or_else(|| Language::of_system(&platform.locale()));
        let found =
            platform.find_original().and_then(|bytes| spider_assets::open(&bytes).ok().map(|(assets, _)| assets));
        let state = State::Loading(Loader::default());
        let mut app = Self { platform, state, stored, language, next_seed: seed, running: None, last_frame: 0.0 };
        app.show_title(ctx);
        if let Some(assets) = found {
            app.start(ctx, assets);
        }
        app
    }

    /// Das laufende Spiel, für Tests; `None`, solange Bilder und Töne fehlen.
    #[doc(hidden)]
    pub fn engine(&mut self) -> Option<&mut Engine> {
        match &mut self.state {
            State::Loading(_) => None,
            State::Playing(playing) => Some(&mut playing.engine),
        }
    }

    fn show_title(&self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Title(self.language.texts().title.to_owned()));
    }

    fn store_settings(&mut self) {
        self.platform.store(Item::Settings, self.stored.to_text().as_bytes());
    }

    fn choose_language(&mut self, ctx: &Context, language: Language) {
        self.language = language;
        self.stored.language = Some(language);
        self.store_settings();
        self.show_title(ctx);
        if let Some(engine) = self.engine() {
            engine.set_labels(labels(language));
        }
    }

    fn start(&mut self, ctx: &Context, assets: Assets) {
        self.platform.set_sounds(&assets.sounds);
        let about = load_image(ctx, "about", &assets.about);
        let mut engine = Engine::new(assets.pictures, labels(self.language), self.stored.game);
        // im Browser: das Spiel, das beim Schließen lief
        self.running = self.platform.load(Item::RunningGame);
        if self.running.as_ref().is_some_and(|bytes| engine.resume(bytes)) {
            engine.look_for_saved_game(&Outside {
                platform: self.platform.as_mut(),
                next_seed: &mut self.next_seed,
                sound: None,
            });
        } else {
            engine.input(Input::Start);
        }
        self.state = State::Playing(Box::new(Playing { engine, table: Table::default(), about, dialog: None }));
    }

    // ---- die Startseite ----

    fn load(&mut self, ui: &mut egui::Ui) {
        let State::Loading(loader) = &mut self.state else { return };
        for bytes in self.platform.arrived_files() {
            if let Some(assets) = loader.add(&bytes, self.platform.as_mut()) {
                self.start(ui.ctx(), assets);
                return;
            }
        }
        let (language, platform) = (self.language, self.platform.as_mut());
        let page = egui::CentralPanel::default().show(ui, |ui| loader.show(ui, language, platform));
        if let Some(language) = page.inner {
            self.choose_language(ui.ctx(), language);
        }
    }

    // ---- das Spiel ----

    fn play(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let State::Playing(playing) = &mut self.state else { return };
        let Playing { engine, table, about, dialog } = &mut **playing;
        let mut outside = Outside { platform: self.platform.as_mut(), next_seed: &mut self.next_seed, sound: None };
        let place = outside.platform.place();

        for bytes in outside.platform.arrived_files() {
            if engine.is_saved_game(&bytes) && outside.platform.store(Item::SavedGame, &bytes) {
                engine.look_for_saved_game(&outside);
                engine.input(Input::Command(Command::Open));
            } else {
                engine.refuse_file();
            }
        }

        // Was beim Beginn des Bildes offen war, bekommt die Eingaben dieses Bildes.
        let free = engine.question().is_none();
        let menu_open = egui::Popup::is_any_open(&ctx);
        let bar = egui::Frame::new().fill(style::FACE).inner_margin(egui::Margin::symmetric(2, 0));
        let chosen = egui::Panel::top("menu")
            .exact_size(MENU_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(bar)
            .show(ui, |ui| menu::show(ui, self.language, engine, place, free))
            .inner;
        if free && !menu_open {
            if let Some(command) = menu::shortcut(ui, place) {
                engine.input(Input::Command(command));
            }
            // Esc verkleinert das Fenster, wie im Original
            if place == Place::Window && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        }
        let mut language = None;
        match chosen {
            Some(Chosen::Command(command)) => engine.input(Input::Command(command)),
            Some(Chosen::Language(chosen)) => language = Some(chosen),
            Some(Chosen::Upload) => outside.platform.pick_file(),
            Some(Chosen::Download) => {
                if let Some(bytes) = outside.platform.load(Item::SavedGame) {
                    outside.platform.offer_file("spider.sav", &bytes);
                }
            }
            None => {}
        }

        if ctx.input(|input| input.viewport().close_requested()) && !engine.is_closed() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            while engine.question().is_some() {
                engine.answer(Answer::Cancel, &mut outside);
            }
            engine.input(Input::Close);
        }

        let now = ctx.input(|input| input.time);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            table.input(ui, engine, free && !menu_open);
            engine.advance((now * 1000.0) as u64, &mut outside);

            let question = engine.question();
            if question != dialog.as_ref().map(|open| open.question) {
                *dialog = question.map(|question| Open::new(question, engine.game()));
            }
            if let Some(open) = dialog
                && let Some(answer) = dialogs::show(&ctx, open, self.language.texts(), engine.game(), about)
            {
                *dialog = None;
                engine.answer(answer, &mut outside);
                engine.advance((now * 1000.0) as u64, &mut outside);
                ctx.request_repaint();
            }
            table.paint(ui, engine);
        });
        if engine.is_moving() || engine.question().is_some() != dialog.is_some() {
            ctx.request_repaint();
        }
        if engine.is_closed() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if let Some(sound) = outside.sound.filter(|_| now - self.last_frame < LATE_SECONDS) {
            outside.platform.play(sound as usize);
        }
        self.last_frame = now;
        if let Some(language) = language {
            self.choose_language(&ctx, language);
            ctx.request_repaint();
        }
        self.keep(&ctx);
    }

    /// Hebt auf, was sich geändert hat.
    fn keep(&mut self, ctx: &Context) {
        let State::Playing(playing) = &self.state else { return };
        let mut changed = self.stored.game != playing.engine.settings();
        self.stored.game = playing.engine.settings();
        // Solange Karten fliegen, gilt noch der Stand davor. Ein Feuerwerk zählt nicht: Da ist das Spiel schon vorbei.
        if self.platform.place() == Place::Browser && playing.engine.motion().is_none() {
            let running = playing.engine.running_game();
            if running != self.running {
                match &running {
                    Some(bytes) => {
                        self.platform.store(Item::RunningGame, bytes);
                    }
                    None => self.platform.forget(Item::RunningGame),
                }
                self.running = running;
            }
        }
        if playing.engine.is_closed() {
            changed |= self.remember_window(ctx);
        }
        if changed {
            self.store_settings();
        }
    }

    /// Lage und Größe des Fensters. Von einem maximierten bleibt die Größe davor.
    fn remember_window(&mut self, ctx: &Context) -> bool {
        let (maximized, inner, outer) = ctx.input(|input| {
            let viewport = input.viewport();
            (viewport.maximized == Some(true), viewport.inner_rect, viewport.outer_rect)
        });
        let Some(inner) = inner else { return false };
        let before = self.stored.window;
        self.stored.window = Some(match before {
            Some(window) if maximized => Window { maximized, ..window },
            None if maximized => Window { maximized, position: None, size: [800.0, 600.0] },
            _ => Window { maximized, position: outer.map(|rect| rect.min.into()), size: inner.size().into() },
        });
        self.stored.window != before
    }
}

impl eframe::App for SpiderApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let touched = ui.input(|input| {
            input.events.iter().any(|event| {
                matches!(event, egui::Event::PointerButton { .. } | egui::Event::Key { .. } | egui::Event::Touch { .. })
            })
        });
        if touched {
            self.platform.touched();
        }
        for file in ui.input(|input| input.raw.dropped_files.clone()) {
            self.platform.read_dropped(file);
        }
        self.load(ui);
        self.play(ui); // sind die Bilder da, zeigt schon das erste Bild das Spiel
    }
}
