//! Die Startseite, solange Bilder und Töne fehlen.

use crate::language::{Language, Texts};
use crate::platform::{Item, Platform};
use eframe::egui::{self, Color32, RichText};
use spider_assets::{ARCHIVE_DOWNLOAD, ARCHIVE_PAGE, AssetError, Assets};

#[derive(Default)]
pub struct Loader {
    error: Option<AssetError>,
}

fn explain(error: AssetError, texts: &Texts) -> &'static str {
    match error {
        AssetError::NotAProgram => texts.other_file,
        AssetError::WrongProgram | AssetError::UnknownFormat => texts.wrong_program,
        AssetError::NotInArchive => texts.not_in_archive,
        AssetError::Damaged | AssetError::BadArchive => texts.damaged_file,
    }
}

impl Loader {
    /// Nimmt eine Datei des Spielers an und hebt sie für den nächsten Start auf.
    pub fn add(&mut self, bytes: &[u8], platform: &mut dyn Platform) -> Option<Assets> {
        match spider_assets::open(bytes) {
            Ok((assets, program)) => {
                platform.store(Item::Original, &program);
                Some(assets)
            }
            Err(error) => {
                self.error = Some(error);
                None
            }
        }
    }

    /// Gibt die Sprache zurück, wenn der Spieler eine andere wählt.
    pub fn show(&self, ui: &mut egui::Ui, language: Language, platform: &mut dyn Platform) -> Option<Language> {
        let texts = language.texts();
        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        let mut chosen = None;
        ui.horizontal(|ui| {
            for other in Language::ALL {
                if ui.radio(other == language, other.name()).clicked() {
                    chosen = Some(other);
                }
            }
        });
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(RichText::new(texts.title).size(28.0));
            ui.add_space(12.0);
            for line in texts.file_needed {
                ui.label(line);
            }
            ui.add_space(12.0);
            ui.hyperlink_to(texts.archive_download, ARCHIVE_DOWNLOAD);
            ui.hyperlink_to(texts.archive_page, ARCHIVE_PAGE);
            ui.add_space(24.0);
            ui.label(RichText::new(if hovering { texts.drop_here } else { texts.drop_prompt }).size(15.0));
            ui.add_space(8.0);
            if ui.button(texts.pick_file).clicked() {
                platform.pick_file();
            }
            if !platform.can_store() {
                ui.add_space(12.0);
                ui.label(texts.nothing_stored);
            }
            if let Some(error) = self.error {
                ui.add_space(12.0);
                ui.label(RichText::new(explain(error, texts)).color(Color32::RED));
            }
        });
        chosen
    }
}
