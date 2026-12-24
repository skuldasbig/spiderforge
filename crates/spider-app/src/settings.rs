//! Die gespeicherten Einstellungen, eine je Zeile. Die Namen sind die aus der Registry des Originals.

use crate::language::Language;
use spider_engine::{LEVELS, Settings, Statistics};

/// Lage und Größe des Fensters, in Punkten; nur unter Windows und Linux
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub maximized: bool,
    pub position: Option<[f32; 2]>,
    pub size: [f32; 2],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stored {
    pub game: Settings,
    /// Bis der Spieler eine wählt, gilt die Sprache des Systems.
    pub language: Option<Language>,
    pub window: Option<Window>,
}

const LEVEL_NAMES: [&str; LEVELS] = ["Easy", "Medium", "Difficult"];

fn statistics(s: &mut Statistics) -> [(&'static str, &mut i32); 6] {
    [
        ("HighScore", &mut s.high_score),
        ("Wins", &mut s.wins),
        ("Losses", &mut s.losses),
        ("StreakWins", &mut s.most_wins),
        ("StreakLosses", &mut s.most_losses),
        ("StreakCurrent", &mut s.streak),
    ]
}

fn options(o: &mut spider_engine::Options) -> [(&'static str, &mut bool); 6] {
    [
        ("AnimDeal", &mut o.animate),
        ("SaveOnExit", &mut o.save_on_exit),
        ("LoadAtStart", &mut o.load_at_start),
        ("PromptSave", &mut o.ask_before_saving),
        ("PromptLoad", &mut o.ask_before_opening),
        ("Sound", &mut o.sound),
    ]
}

impl Stored {
    /// Fehlende und unlesbare Werte sind die Voreinstellungen des Originals.
    pub fn from_text(text: &str) -> Self {
        let value = |name: &str| {
            let mut lines = text.lines().filter_map(|line| line.split_once('='));
            lines.find(|(key, _)| key.trim() == name).map(|(_, value)| value.trim())
        };
        let number = |name: &str| value(name)?.parse::<i32>().ok();
        let mut stored = Self { language: value("Language").and_then(Language::from_code), ..Self::default() };
        for (name, on) in options(&mut stored.game.options) {
            *on = number(name).map_or(*on, |number| number != 0);
        }
        if let Some(suits @ (1 | 2 | 4)) = number("NumSuits") {
            stored.game.suits = suits as u8;
        }
        for (level, s) in LEVEL_NAMES.iter().zip(&mut stored.game.statistics) {
            for (name, count) in statistics(s) {
                *count = number(&format!("{name}_{level}")).unwrap_or(0).max(0);
            }
            // Das Original schreibt die laufende Serie, liest sie aber nie: Mit jedem Start beginnt sie neu.
            s.streak = 0;
            s.winning = number(&format!("FWinStreak_{level}")).is_some_and(|number| number != 0);
        }
        let size = |name: &str| number(name).filter(|size| (100..=20_000).contains(size)).map(|size| size as f32);
        if let (Some(width), Some(height)) = (size("WndWidth"), size("WndHeight")) {
            let position = number("WndX").zip(number("WndY")).map(|(x, y)| [x as f32, y as f32]);
            stored.window = Some(Window { maximized: number("WndState") != Some(1), position, size: [width, height] });
        }
        stored
    }

    pub fn to_text(&self) -> String {
        let mut stored = self.clone();
        let mut lines = Vec::new();
        if let Some(language) = self.language {
            lines.push(format!("Language={}", language.code()));
        }
        if let Some(window) = self.window {
            lines.push(format!("WndState={}", if window.maximized { 3 } else { 1 }));
            if let Some([x, y]) = window.position {
                lines.push(format!("WndX={}\nWndY={}", x as i32, y as i32));
            }
            lines.push(format!("WndWidth={}\nWndHeight={}", window.size[0] as i32, window.size[1] as i32));
        }
        lines.extend(options(&mut stored.game.options).map(|(name, on)| format!("{name}={}", i32::from(*on))));
        lines.push(format!("NumSuits={}", self.game.suits));
        for (level, s) in LEVEL_NAMES.iter().zip(&mut stored.game.statistics) {
            let winning = i32::from(s.winning);
            lines.extend(statistics(s).map(|(name, count)| format!("{name}_{level}={count}")));
            lines.push(format!("FWinStreak_{level}={winning}"));
        }
        lines.join("\n") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() {
        let mut stored = Stored::default();
        assert_eq!(Stored::from_text(&stored.to_text()), stored);
        stored.language = Some(Language::German);
        stored.window = Some(Window { maximized: false, position: Some([-8.0, 20.0]), size: [800.0, 640.0] });
        stored.game.suits = 4;
        let on = [false, true, true, false, false, false];
        options(&mut stored.game.options).into_iter().zip(on).for_each(|((_, value), on)| *value = on);
        for (level, s) in stored.game.statistics.iter_mut().enumerate() {
            statistics(s).into_iter().enumerate().for_each(|(i, (_, count))| *count = (10 * level + i + 1) as i32);
            s.winning = level == 1;
        }
        let text = stored.to_text();
        assert!(text.contains("HighScore_Difficult=21\n") && text.contains("StreakCurrent_Easy=6\n"));
        stored.game.statistics.iter_mut().for_each(|s| s.streak = 0); // wie im Original
        assert_eq!(Stored::from_text(&text), stored);

        assert!(text.contains("WndState=1\nWndX=-8\nWndY=20\nWndWidth=800\nWndHeight=640\n"));
        stored.window = Some(Window { maximized: true, position: None, size: [100.0, 20_000.0] });
        let text = stored.to_text();
        assert!(text.contains("WndState=3\nWndWidth=100\nWndHeight=20000\n"), "Zahlen wie bei Windows");
        assert_eq!(Stored::from_text(&text), stored);
        for (suits, read) in [(1, 1), (2, 2), (4, 4), (0, 1), (3, 1), (5, 1), (257, 1)] {
            assert_eq!(Stored::from_text(&format!("NumSuits={suits}\n")).game.suits, read);
        }
        for size in ["WndWidth=99\nWndHeight=500", "WndWidth=500\nWndHeight=20001", "WndWidth=500"] {
            assert_eq!(Stored::from_text(size).window, None, "{size}");
        }

        for broken in
            ["", "Unsinn", "Language=\nNumSuits=3\nWins_Easy=x\nLosses_Easy=-4\nWndWidth=1\nWndHeight=99999999"]
        {
            assert_eq!(Stored::from_text(broken), Stored::default(), "{broken}");
        }
    }
}
