//! Befehle, Rückfragen und was danach kommt. Auf eine Rückfrage wartet die Engine, ohne zu blockieren: Sie merkt sich, was
//! nach der Antwort geschieht.

use crate::engine::{Engine, Host, Input};
use crate::game::{Options, ROWS_MAX};
use crate::saved_game;
use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    New,
    Restart,
    Undo,
    Deal,
    Hint,
    Difficulty,
    Statistics,
    Options,
    Save,
    Open,
    About,
    Help,
    Exit,
}

/// Eine Rückfrage oder ein Dialog. Solange er offen ist, ruht das Spiel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    // Ja oder Nein
    NewGame,
    Restart,
    Overwrite,
    Open,
    ResetStatistics,
    /// Vorher speichern? Ja, Nein oder Abbrechen
    SaveFirst,
    // nur OK
    EmptyColumn,
    SaveFailed,
    /// Das Original sagt auch hier, es könne nicht speichern.
    OpenFailed,
    // Dialoge
    Difficulty,
    Options,
    Statistics,
    About,
    Help,
    /// Noch ein Spiel?
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Ja oder OK
    Yes,
    No,
    Cancel,
    /// aus dem Dialog für die Schwierigkeit: 1, 2 oder 4 Farben
    Suits(u8),
    Options(Options),
    /// aus der Statistik: alles auf null
    Reset,
}

/// Was nach dem Speichern kommt
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum After {
    Nothing,
    /// der Dialog für die Schwierigkeit, auch wenn nicht gespeichert wurde
    Difficulty,
    /// Schließen; ohne gespeicherten Stand ist das Spiel verloren.
    CloseAlways,
    /// Schließen, aber nur mit gespeichertem Stand
    CloseIfSaved,
}

impl Engine {
    /// Ist der Eintrag im Menü frei?
    pub fn is_enabled(&self, command: Command) -> bool {
        let started = self.game.deck.next > 0;
        match command {
            Command::Restart => started,
            Command::Undo => !self.game.undo.is_empty(),
            Command::Deal => started && self.game.rows_dealt < ROWS_MAX,
            Command::Hint | Command::Save => started && !self.game.over,
            Command::Open => self.saved_game_exists,
            _ => true,
        }
    }

    pub fn question(&self) -> Option<Question> {
        self.question.map(|(question, _)| question)
    }

    pub(crate) fn ask(&mut self, question: Question, after: After) {
        self.question = Some((question, after));
    }

    pub(crate) fn command(&mut self, command: Command, host: &mut dyn Host) {
        self.stop_fireworks();
        self.cancel_drag();
        if !self.is_enabled(command) {
            return;
        }
        let begun = self.game.moves > 0 || self.game.rows_dealt > 0;
        match command {
            Command::New if begun && !self.game.over => self.ask(Question::NewGame, After::Nothing),
            Command::New => self.new_game(host),
            Command::Restart if begun => self.ask(Question::Restart, After::Nothing),
            Command::Restart => {}
            Command::Undo => self.undo(),
            Command::Deal => self.deal_row(host),
            Command::Hint => self.show_hint(host),
            Command::Difficulty if self.game.moves > 0 && self.game.cards_left > 0 && !self.game.over => {
                self.ask(Question::SaveFirst, After::Difficulty);
            }
            Command::Difficulty => self.ask(Question::Difficulty, After::Nothing),
            Command::Statistics => self.ask(Question::Statistics, After::Nothing),
            Command::Options => self.ask(Question::Options, After::Nothing),
            Command::Save => self.save(After::Nothing, host),
            Command::Open if !self.game.over && self.game.options.ask_before_opening => {
                self.ask(Question::Open, After::Nothing);
            }
            Command::Open => self.open(host),
            Command::About => self.ask(Question::About, After::Nothing),
            Command::Help => self.ask(Question::Help, After::Nothing),
            Command::Exit => self.close(host),
        }
    }

    /// Die Antwort des Spielers auf [`Engine::question`]
    pub fn answer(&mut self, answer: Answer, host: &mut dyn Host) {
        let Some((question, after)) = self.question.take() else { return };
        match (question, answer) {
            (Question::NewGame, Answer::Yes) => self.new_game(host),
            (Question::Restart, Answer::Yes) => self.start_game(self.game.seed, host),
            (Question::Open, Answer::Yes) => self.open(host),
            (Question::Overwrite, Answer::Yes) => self.write(after, host),
            (Question::Overwrite, _) | (Question::SaveFailed, _) => self.after_saving(false, after, host),
            (Question::SaveFirst, Answer::Yes) => self.save(after, host),
            (Question::SaveFirst, Answer::No) if after == After::Difficulty => {
                self.ask(Question::Difficulty, After::Nothing);
            }
            (Question::SaveFirst, Answer::No) => self.lose_and_close(host),
            (Question::Difficulty, Answer::Suits(suits @ (1 | 2 | 4))) => {
                self.game.deck.suits = suits;
                self.new_game(host);
            }
            (Question::Options, Answer::Options(options)) => self.game.options = options,
            (Question::Statistics, Answer::Reset) => self.ask(Question::ResetStatistics, After::Nothing),
            (Question::ResetStatistics, answer) => {
                if answer == Answer::Yes {
                    self.game.reset_statistics();
                }
                self.ask(Question::Statistics, After::Nothing);
            }
            // vor allem anderen, was schon wartet; erst dieser Befehl beendet das Feuerwerk
            (Question::GameOver, Answer::Yes) => self.inputs.push_front(Input::Command(Command::New)),
            _ => {}
        }
    }

    pub(crate) fn new_game(&mut self, host: &mut dyn Host) {
        let seed = host.seed();
        self.start_game(seed, host);
    }

    /// Der Spielstand, wenn es so eingestellt ist, sonst die Frage nach der Schwierigkeit
    pub(crate) fn start(&mut self, host: &mut dyn Host) {
        self.look_for_saved_game(host);
        if self.game.options.load_at_start && self.saved_game_exists {
            self.open(host);
        } else {
            self.inputs.push_back(Input::Command(Command::Difficulty));
        }
    }

    // ---- speichern und laden ----

    /// Gibt es einen Spielstand? Danach richtet sich der Eintrag im Menü.
    pub fn look_for_saved_game(&mut self, host: &dyn Host) {
        self.saved_game_exists = host.has_saved_game();
    }

    fn save(&mut self, after: After, host: &mut dyn Host) {
        if self.game.options.ask_before_saving && self.saved_game_exists {
            self.ask(Question::Overwrite, after);
        } else {
            self.write(after, host);
        }
    }

    fn write(&mut self, after: After, host: &mut dyn Host) {
        if host.write_saved_game(&saved_game::write(&self.game)) {
            self.look_for_saved_game(host);
            self.after_saving(true, after, host);
        } else {
            self.ask(Question::SaveFailed, after);
        }
    }

    fn after_saving(&mut self, saved: bool, after: After, host: &mut dyn Host) {
        match after {
            After::Nothing => {}
            After::Difficulty => self.ask(Question::Difficulty, After::Nothing),
            After::CloseAlways | After::CloseIfSaved if saved => self.closed = true,
            After::CloseAlways => self.lose_and_close(host),
            After::CloseIfSaved => {}
        }
    }

    fn open(&mut self, host: &mut dyn Host) {
        let bytes = host.read_saved_game().filter(|_| self.saved_game_exists);
        if !bytes.is_some_and(|bytes| saved_game::read(&mut self.game, &bytes, &mut self.rng)) {
            self.ask(Question::OpenFailed, After::Nothing);
            return;
        }
        self.game_was_read();
    }

    fn game_was_read(&mut self) {
        self.game.hints_valid = false;
        self.game.undo.clear();
        self.fit_columns();
        self.game.over = false;
        self.repaint_all();
    }

    /// Sind das die Daten eines Spielstands?
    pub fn is_saved_game(&self, bytes: &[u8]) -> bool {
        saved_game::read(&mut self.game.clone(), bytes, &mut self.rng.clone())
    }

    /// Sagt dem Spieler, dass eine Datei kein Spielstand ist.
    pub fn refuse_file(&mut self) {
        if self.question.is_none() {
            self.ask(Question::OpenFailed, After::Nothing);
        }
    }

    // ---- ein Spiel später fortsetzen, ohne dass es gespeichert wurde ----

    /// Das laufende Spiel samt den Zügen, die sich zurücknehmen lassen; `None`, wenn keines läuft.
    pub fn running_game(&self) -> Option<Vec<u8>> {
        (self.game.deck.next > 0 && !self.game.over).then(|| {
            let mut bytes = saved_game::write(&self.game);
            bytes.extend(saved_game::write_undo(&self.game));
            bytes
        })
    }

    /// Setzt es fort. `false`, wenn die Daten beschädigt sind.
    #[must_use]
    pub fn resume(&mut self, bytes: &[u8]) -> bool {
        if !saved_game::read(&mut self.game, bytes, &mut self.rng) {
            return false;
        }
        self.game_was_read();
        saved_game::read_undo(&mut self.game, bytes);
        true
    }

    // ---- beenden ----

    pub(crate) fn close(&mut self, host: &mut dyn Host) {
        host.save_settings(&self.settings());
        if self.game.over {
            self.closed = true;
        } else if self.game.options.save_on_exit {
            self.save(After::CloseAlways, host);
        } else {
            self.ask(Question::SaveFirst, After::CloseIfSaved);
        }
    }

    fn lose_and_close(&mut self, host: &mut dyn Host) {
        self.record_result(false, host);
        self.closed = true;
    }
}
