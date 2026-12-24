//! Alles, was sich zwischen Windows, Linux und Browser unterscheidet. Nur in diesem Ordner darf Code
//! vom Betriebssystem abhängen; `tests/platform_rules.rs` passt darauf auf.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use eframe::egui::{Context, DroppedFile};
use spider_assets::Sound;
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
mod audio;
#[cfg(not(target_arch = "wasm32"))]
pub mod native;
#[cfg(target_arch = "wasm32")]
pub mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use native::run;
#[cfg(target_arch = "wasm32")]
pub use web::run;

/// Eine Web-Seite kann sich nicht schließen und nicht verkleinern, und manche Tasten gehören dem Browser.
/// Schließt der Spieler den Tab, erfährt es das Spiel nicht: Dort wird es ständig gesichert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Window,
    Browser,
}

pub trait Platform {
    fn place(&self) -> Place;

    /// Dieses Fenster wird neu gezeichnet, sobald eine Datei gelesen ist.
    fn wake(&mut self, ctx: Context);

    /// Sekunden seit 1970, die Startzahl des nächsten Spiels
    fn unix_seconds(&self) -> u32;

    /// Die Sprache des Systems, etwa `de-DE`; leer, wenn sie nicht zu erfahren ist.
    fn locale(&self) -> String;

    // ---- aufheben ----

    /// Bleibt etwas über das Ende hinaus erhalten? Ein Browser kann es verbieten.
    fn can_store(&self) -> bool;
    fn load(&self, item: Item) -> Option<Vec<u8>>;
    /// `false`, wenn es misslingt
    fn store(&mut self, item: Item, bytes: &[u8]) -> bool;
    fn forget(&mut self, item: Item);

    /// Die `spider.exe` oder ein Archiv mit ihr, wenn sie ohne Zutun des Spielers zu finden ist.
    fn find_original(&mut self) -> Option<Vec<u8>>;

    // ---- Dateien des Spielers ----

    /// Lässt den Spieler eine Datei wählen; sie kommt später bei [`Platform::arrived_files`] an.
    fn pick_file(&mut self);
    fn read_dropped(&mut self, file: Arc<dyn DroppedFile + Send + Sync>);
    /// Dateien, die der Spieler gebracht hat und die inzwischen gelesen sind.
    fn arrived_files(&mut self) -> Vec<Vec<u8>>;
    /// Gibt dem Spieler eine Datei.
    fn offer_file(&mut self, name: &str, bytes: &[u8]);

    // ---- Ton ----

    fn set_sounds(&mut self, sounds: &[Sound]);
    /// Der Spieler hat geklickt oder getippt; erst danach erlauben Browser Töne.
    fn touched(&mut self);
    /// Spielt einen Ton und bricht den laufenden ab. Fehlt ein Tongerät, geschieht nichts.
    fn play(&mut self, number: usize);
}

/// Was dauerhaft aufgehoben wird
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Settings,
    /// der Spielstand, wie ihn auch das Original schreibt
    SavedGame,
    /// das laufende Spiel im Browser
    RunningGame,
    /// die `spider.exe`
    Original,
}

impl Item {
    pub const ALL: [Self; 4] = [Self::Settings, Self::SavedGame, Self::RunningGame, Self::Original];

    fn file_name(self) -> &'static str {
        match self {
            Self::Settings => "settings.ini",
            Self::SavedGame => "spider.sav",
            Self::RunningGame => "running.sav",
            // heißt anders, damit sie niemand versehentlich startet
            Self::Original => "original.bin",
        }
    }
}
