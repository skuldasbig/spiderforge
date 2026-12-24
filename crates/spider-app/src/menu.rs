//! Das Menü und die Tasten.

use crate::language::{Language, Texts};
use crate::platform::Place;
use eframe::egui::{self, Button, Key, Modifiers, Ui};
use spider_engine::{Command, Engine};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    Command(Command),
    Language(Language),
    /// den Spielstand als Datei herausgeben und annehmen
    Download,
    Upload,
}

/// `free`: Kein Dialog ist offen.
pub fn show(ui: &mut Ui, language: Language, engine: &Engine, place: Place, free: bool) -> Option<Chosen> {
    let texts: &'static Texts = language.texts();
    let mut chosen = None;
    let mut chosen_language = None;
    egui::MenuBar::new().ui(ui, |ui| {
        if !free {
            ui.disable();
        }
        let browser = place == Place::Browser;
        let mut entry = |ui: &mut Ui, name: &str, keys: &str, meaning: Chosen| {
            let enabled = match meaning {
                Chosen::Command(command) => engine.is_enabled(command),
                Chosen::Download => engine.is_enabled(Command::Open),
                _ => true,
            };
            let button = if keys.is_empty() { Button::new(name) } else { Button::new(name).shortcut_text(keys) };
            if ui.add_enabled(enabled, button).clicked() {
                chosen = Some(meaning);
                ui.close();
            }
        };
        ui.menu_button(texts.game_menu, |ui| {
            entry(ui, texts.new_game, "F2", Chosen::Command(Command::New));
            entry(ui, texts.restart, "", Chosen::Command(Command::Restart));
            ui.separator();
            entry(ui, texts.undo, texts.ctrl_z, Chosen::Command(Command::Undo));
            entry(ui, texts.deal, "D", Chosen::Command(Command::Deal));
            entry(ui, texts.hint, "M", Chosen::Command(Command::Hint));
            ui.separator();
            entry(ui, texts.difficulty, "F3", Chosen::Command(Command::Difficulty));
            entry(ui, texts.statistics, "F4", Chosen::Command(Command::Statistics));
            entry(ui, texts.options, if browser { "" } else { "F5" }, Chosen::Command(Command::Options));
            ui.separator();
            entry(ui, texts.save, texts.ctrl_s, Chosen::Command(Command::Save));
            entry(ui, texts.open, texts.ctrl_o, Chosen::Command(Command::Open));
            if browser {
                entry(ui, texts.download, "", Chosen::Download);
                entry(ui, texts.upload, "", Chosen::Upload);
            } else {
                ui.separator();
                entry(ui, texts.exit, "", Chosen::Command(Command::Exit));
            }
        });
        entry(ui, texts.deal_in_bar, "", Chosen::Command(Command::Deal));
        ui.menu_button(texts.language_menu, |ui| {
            for other in Language::ALL {
                if ui.radio(other == language, other.name()).clicked() {
                    chosen_language = Some(Chosen::Language(other));
                    ui.close();
                }
            }
        });
        ui.menu_button(texts.help_menu, |ui| {
            entry(ui, texts.help, "F1", Chosen::Command(Command::Help));
            entry(ui, texts.about, "", Chosen::Command(Command::About));
        });
    });
    chosen.or(chosen_language)
}

/// Der Befehl zu einer Taste. Im Browser gehören F5 und Strg+N ihm; dort geht beides über das Menü.
pub fn shortcut(ui: &Ui, place: Place) -> Option<Command> {
    let own = |key: Key, command: Command| (Modifiers::NONE, key, command);
    let with_ctrl = |key: Key, command: Command| (Modifiers::COMMAND, key, command);
    let keys = [
        own(Key::F1, Command::Help),
        own(Key::F2, Command::New),
        own(Key::F3, Command::Difficulty),
        own(Key::F4, Command::Statistics),
        own(Key::D, Command::Deal),
        own(Key::M, Command::Hint),
        with_ctrl(Key::Z, Command::Undo),
        with_ctrl(Key::S, Command::Save),
        with_ctrl(Key::O, Command::Open),
        own(Key::F5, Command::Options),
        with_ctrl(Key::N, Command::New),
    ];
    let available = if place == Place::Browser { &keys[..9] } else { &keys };
    ui.input_mut(|input| {
        available.iter().find(|(modifiers, key, _)| input.consume_key(*modifiers, *key)).map(|(_, _, command)| *command)
    })
}
