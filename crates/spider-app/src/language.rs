//! Alles, was im Spiel zu lesen ist, auf Deutsch und Englisch.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    German,
    English,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::German, Self::English];

    /// Wie sie gespeichert wird; so beginnen auch die Sprachangaben von Systemen und Browsern (`de-AT`).
    pub fn code(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.code() == code)
    }

    /// Die Sprache des Systems; Englisch, wenn es keine der beiden ist.
    pub fn of_system(locale: &str) -> Self {
        let code = locale.split(['-', '_', '.']).next().unwrap_or_default().to_lowercase();
        Self::from_code(&code).unwrap_or(Self::English)
    }

    /// In der Sprache selbst, damit man sie immer findet.
    pub fn name(self) -> &'static str {
        match self {
            Self::German => "Deutsch",
            Self::English => "English",
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Self::German => &GERMAN,
            Self::English => &ENGLISH,
        }
    }
}

/// Alles auf einmal: Fehlt in einer Sprache etwas, übersetzt das Programm nicht.
pub struct Texts {
    pub title: &'static str,

    // ---- Menü ----
    pub game_menu: &'static str,
    pub language_menu: &'static str,
    pub help_menu: &'static str,
    pub new_game: &'static str,
    pub restart: &'static str,
    pub undo: &'static str,
    pub deal: &'static str,
    /// dasselbe, gleich in der Menüleiste
    pub deal_in_bar: &'static str,
    pub hint: &'static str,
    pub difficulty: &'static str,
    pub statistics: &'static str,
    pub options: &'static str,
    pub save: &'static str,
    pub open: &'static str,
    pub download: &'static str,
    pub upload: &'static str,
    pub exit: &'static str,
    pub help: &'static str,
    pub about: &'static str,
    pub ctrl_z: &'static str,
    pub ctrl_s: &'static str,
    pub ctrl_o: &'static str,

    // ---- im Bild des Tisches ----
    pub score: &'static str,
    pub moves: &'static str,
    pub won: &'static str,

    // ---- Rückfragen ----
    pub ok: &'static str,
    pub cancel: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    pub ask_new_game: &'static str,
    pub ask_restart: &'static str,
    pub ask_overwrite: &'static str,
    pub ask_open: &'static str,
    pub ask_reset: &'static str,
    pub ask_save: &'static str,
    pub empty_column: &'static str,
    pub save_failed: &'static str,
    pub open_failed: &'static str,

    // ---- Dialoge ----
    pub difficulty_title: &'static str,
    pub difficulty_prompt: &'static str,
    /// eine, zwei, vier Farben
    pub difficulty_choices: [&'static str; 3],
    pub options_title: &'static str,
    /// in der Reihenfolge von `Options`
    pub option_names: [&'static str; 6],
    pub statistics_title: &'static str,
    pub levels: [&'static str; 3],
    pub high_score: &'static str,
    pub percentage: &'static str,
    pub wins: &'static str,
    pub losses: &'static str,
    pub win_rate: &'static str,
    pub streaks: &'static str,
    pub most_wins: &'static str,
    pub most_losses: &'static str,
    pub current: &'static str,
    /// hinter der laufenden Serie
    pub current_wins: &'static str,
    pub current_losses: &'static str,
    pub reset: &'static str,
    pub game_over_title: &'static str,
    pub game_over: [&'static str; 2],
    pub about_title: &'static str,
    pub about_lines: [&'static str; 3],
    pub help_title: &'static str,
    /// Absätze
    pub help_lines: &'static [&'static str],

    // ---- Startseite ----
    pub file_needed: [&'static str; 3],
    pub archive_page: &'static str,
    pub archive_download: &'static str,
    pub drop_here: &'static str,
    pub drop_prompt: &'static str,
    pub pick_file: &'static str,
    /// keine Windows-Programmdatei und kein Archiv
    pub other_file: &'static str,
    /// ein anderes Programm als die `spider.exe` von Windows XP
    pub wrong_program: &'static str,
    pub not_in_archive: &'static str,
    pub damaged_file: &'static str,
    pub nothing_stored: &'static str,
}

static GERMAN: Texts = Texts {
    title: "Spider Solitär",

    game_menu: "Spiel",
    language_menu: "Sprache",
    help_menu: "Hilfe",
    new_game: "Neues Spiel",
    restart: "Dieses Spiel neu beginnen",
    undo: "Rückgängig",
    deal: "Neue Reihe geben",
    deal_in_bar: "Karten geben!",
    hint: "Möglichen Zug zeigen",
    difficulty: "Schwierigkeit...",
    statistics: "Statistik...",
    options: "Optionen...",
    save: "Spiel speichern",
    open: "Gespeichertes Spiel öffnen",
    download: "Spielstand herunterladen",
    upload: "Spielstand hochladen...",
    exit: "Beenden",
    help: "Regeln und Tasten",
    about: "Info...",
    ctrl_z: "Strg+Z",
    ctrl_s: "Strg+S",
    ctrl_o: "Strg+O",

    score: "Punkte:",
    moves: "Züge:",
    won: "Gewonnen!",

    ok: "OK",
    cancel: "Abbrechen",
    yes: "Ja",
    no: "Nein",
    ask_new_game: "Möchtest du wirklich ein neues Spiel beginnen?",
    ask_restart: "Möchtest du dieses Spiel wirklich noch einmal von vorn beginnen?",
    ask_overwrite: "Es gibt schon einen Spielstand. Soll ihn das laufende Spiel ersetzen?",
    ask_open: "Möchtest du das laufende Spiel wirklich aufgeben und das gespeicherte öffnen?",
    ask_reset: "Möchtest du wirklich die ganze Statistik zurücksetzen?",
    ask_save: "Möchtest du dieses Spiel speichern, bevor es beendet wird?",
    empty_column: "Solange eine Spalte leer ist, kannst du keine neue Reihe geben.",
    save_failed: "Das Spiel kann nicht gespeichert werden.",
    open_failed: "Der Spielstand kann nicht geöffnet werden.",

    difficulty_title: "Schwierigkeit",
    difficulty_prompt: "Wie schwer soll das Spiel sein?",
    difficulty_choices: ["Leicht: eine Farbe", "Mittel: zwei Farben", "Schwer: vier Farben"],
    options_title: "Optionen",
    option_names: [
        "Karten beim Geben fliegen lassen",
        "Beim Beenden automatisch speichern",
        "Beim Start das letzte Spiel öffnen",
        "Vor dem Speichern fragen",
        "Vor dem Öffnen fragen",
        "Töne",
    ],
    statistics_title: "Statistik",
    levels: ["Leicht", "Mittel", "Schwer"],
    high_score: "Rekord",
    percentage: "Anteil",
    wins: "Siege:",
    losses: "Niederlagen:",
    win_rate: "Gewonnen:",
    streaks: "Serien",
    most_wins: "Meiste Siege:",
    most_losses: "Meiste Niederlagen:",
    current: "Zurzeit:",
    current_wins: "Siege",
    current_losses: "Niederlagen",
    reset: "Zurücksetzen",
    game_over_title: "Spiel zu Ende",
    game_over: ["Glückwunsch, du hast gewonnen!", "Möchtest du noch ein Spiel beginnen?"],
    about_title: "Info",
    about_lines: [
        "Nach dem Spider Solitaire aus Windows XP.",
        "Bilder und Töne: © 1998-2000 Microsoft",
        "Neu geschrieben in Rust.",
    ],
    help_title: "Regeln und Tasten",
    help_lines: &[
        "Lege jede Farbe vom König bis zum Ass auf einer Spalte zusammen. Eine volle Farbe verschwindet. Gewonnen ist das Spiel, wenn alle acht weg sind.",
        "Eine Karte passt auf jede, die einen Rang höher ist, gleich welcher Farbe. Mehrere Karten gehen nur zusammen, wenn sie eine Farbe sind. Auf eine leere Spalte passt alles.",
        "Geht nichts mehr, gib eine neue Reihe: Klicke auf den Stapel unten rechts. Dafür darf keine Spalte leer sein.",
        "Jeder Zug kostet einen Punkt, jede volle Farbe bringt 100.",
        "D: neue Reihe · M: möglicher Zug · Strg+Z: rückgängig · F2: neues Spiel · F3: Schwierigkeit · F4: Statistik · F5: Optionen · Strg+S: speichern · Strg+O: öffnen",
        "Rechte Maustaste oder langer Druck: verdeckte Karte ganz zeigen",
    ],

    file_needed: [
        "Das Spiel braucht die Kartenbilder und Töne aus Windows XP.",
        "Lade das ZIP-Archiv herunter, oder nimm die spider.exe aus C:\\WINDOWS\\system32.",
        "Die Datei wird nur gelesen, nicht ausgeführt, und verlässt dieses Gerät nicht.",
    ],
    archive_page: "Seite auf archive.org",
    archive_download: "ZIP-Archiv herunterladen",
    drop_here: "Hier loslassen",
    drop_prompt: "Ziehe das ZIP-Archiv oder die spider.exe in dieses Fenster",
    pick_file: "Datei auswählen ...",
    other_file: "Das ist weder die spider.exe noch ein ZIP-Archiv.",
    wrong_program: "Das ist nicht die spider.exe aus Windows XP: Es fehlen Kartenbilder oder Töne.",
    not_in_archive: "In diesem ZIP-Archiv ist keine spider.exe.",
    damaged_file: "Die Datei ist beschädigt oder unvollständig.",
    nothing_stored: "Hier lässt sich nichts speichern: Spiel, Statistik und Datei sind nach dem Schließen weg.",
};

static ENGLISH: Texts = Texts {
    title: "Spider Solitaire",

    game_menu: "Game",
    language_menu: "Language",
    help_menu: "Help",
    new_game: "New Game",
    restart: "Restart This Game",
    undo: "Undo",
    deal: "Deal Next Row",
    deal_in_bar: "Deal!",
    hint: "Show An Available Move",
    difficulty: "Difficulty...",
    statistics: "Statistics...",
    options: "Options...",
    save: "Save This Game",
    open: "Open Last Saved Game",
    download: "Download Saved Game",
    upload: "Upload Saved Game...",
    exit: "Exit",
    help: "Rules And Keys",
    about: "About Spider...",
    ctrl_z: "Ctrl+Z",
    ctrl_s: "Ctrl+S",
    ctrl_o: "Ctrl+O",

    score: "Score:",
    moves: "Moves:",
    won: "You Won!",

    ok: "OK",
    cancel: "Cancel",
    yes: "Yes",
    no: "No",
    ask_new_game: "Are you sure you want to start a new game?",
    ask_restart: "Are you sure you want to restart this game from the beginning?",
    ask_overwrite: "A saved game already exists. Are you sure you want to replace your previously saved game with your current game?",
    ask_open: "Are you sure you want to discard the game you are currently playing, and load your previously saved game?",
    ask_reset: "Are you sure you want to reset all game statistics?",
    ask_save: "Do you want to save this game before closing it?",
    empty_column: "You are not allowed to deal a new row while there are any empty slots.",
    save_failed: "Unable to save game.",
    open_failed: "Unable to load game.",

    difficulty_title: "Difficulty",
    difficulty_prompt: "Select the game difficulty level that you want:",
    difficulty_choices: ["Easy: One Suit", "Medium: Two Suits", "Difficult: Four Suits"],
    options_title: "Spider Options",
    option_names: [
        "Animate when dealing cards",
        "Automatically save game on exit",
        "Automatically open previous game at startup",
        "Prompt before saving a game",
        "Prompt before opening a saved game",
        "Use sound effects",
    ],
    statistics_title: "Spider Statistics",
    levels: ["Easy", "Medium", "Difficult"],
    high_score: "High Score",
    percentage: "Percentage",
    wins: "Wins:",
    losses: "Losses:",
    win_rate: "Win Rate:",
    streaks: "Streaks",
    most_wins: "Most Wins:",
    most_losses: "Most Losses:",
    current: "Current:",
    current_wins: "Wins",
    current_losses: "Losses",
    reset: "Reset",
    game_over_title: "Game Over",
    game_over: ["Congratulations, you won!", "Do you want to start another game?"],
    about_title: "About Spider",
    about_lines: [
        "After the Spider Solitaire of Windows XP.",
        "Pictures and sounds: © 1998-2000 Microsoft",
        "Written anew in Rust.",
    ],
    help_title: "Rules And Keys",
    help_lines: &[
        "Bring each suit together on one column, from king down to ace. A complete suit disappears. You win when all eight are gone.",
        "A card fits on any card that is one rank higher, whatever its suit. Several cards move together only if they are of one suit. Everything fits on an empty column.",
        "When you are stuck, deal a new row: click on the stock at the lower right. No column may be empty then.",
        "Every move costs one point, every complete suit gives 100.",
        "D: deal a row · M: show a move · Ctrl+Z: undo · F2: new game · F3: difficulty · F4: statistics · F5: options · Ctrl+S: save · Ctrl+O: open",
        "Right mouse button or long press: show a covered card completely",
    ],

    file_needed: [
        "The game needs the card pictures and sounds of Windows XP.",
        "Download the ZIP archive, or take spider.exe from C:\\WINDOWS\\system32.",
        "The file is only read, not executed, and does not leave this device.",
    ],
    archive_page: "Page on archive.org",
    archive_download: "Download the ZIP archive",
    drop_here: "Drop it here",
    drop_prompt: "Drag the ZIP archive or spider.exe into this window",
    pick_file: "Choose file ...",
    other_file: "This is neither spider.exe nor a ZIP archive.",
    wrong_program: "This is not the spider.exe of Windows XP: card pictures or sounds are missing.",
    not_in_archive: "There is no spider.exe in this ZIP archive.",
    damaged_file: "The file is damaged or incomplete.",
    nothing_stored: "Nothing can be stored here: game, statistics and file are gone after closing.",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_chooses_the_language() {
        for (locale, language) in [
            ("de", Language::German),
            ("de-AT", Language::German),
            ("DE_de.UTF-8", Language::German),
            ("en-US", Language::English),
            ("fr", Language::English),
            ("", Language::English),
        ] {
            assert_eq!(Language::of_system(locale), language, "{locale}");
        }
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
    }
}
