//! Holt Bilder und Töne aus der `spider.exe` von Windows XP, auch wenn sie in einem ZIP-Archiv steckt. Sie wird nur
//! gelesen, nie ausgeführt. Texte, Menü und Dialoge darin braucht das Spiel nicht.

mod bytes;
mod dib;
mod label;
mod pe;
mod wave;
mod zip_archive;

use pe::{Name, Resources};
use spider_engine::{Image, PICTURE_BACK, PICTURE_COUNT, PICTURE_FELT, Pictures};
use std::borrow::Cow;

pub use label::labels;
pub use wave::Sound;

/// So heißt die Datei.
pub const FILE_NAME: &str = "spider.exe";
/// Hier gibt es sie in einem Archiv.
pub const ARCHIVE_PAGE: &str = "https://archive.org/details/ms_solitaire_windows_xp";
pub const ARCHIVE_DOWNLOAD: &str = "https://archive.org/download/ms_solitaire_windows_xp/ms_solitaire_windows_xp.zip";
pub const ARCHIVE_NAME: &str = "ms_solitaire_windows_xp.zip";

/// Die Töne haben die Nummern ab hier: Karte, Ablegen, Tipp, kein Tipp, Aufnehmen, gewonnen.
const FIRST_SOUND: u32 = 124;
pub const SOUND_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetError {
    /// keine Windows-Programmdatei
    NotAProgram,
    /// zu kurz, oder etwas darin passt nicht zusammen
    Damaged,
    /// Ein Bild oder Ton hat eine Form, die es im Original nicht gibt.
    UnknownFormat,
    /// Die Datei ist lesbar, aber es ist nicht die `spider.exe` von Windows XP.
    WrongProgram,
    /// Das ZIP-Archiv lässt sich nicht entpacken.
    BadArchive,
    /// Im ZIP-Archiv ist keine `spider.exe`.
    NotInArchive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assets {
    pub pictures: Pictures,
    /// das Bild im Info-Fenster
    pub about: Image,
    pub sounds: [Sound; SOUND_COUNT],
}

/// Eine Datei des Spielers, die `spider.exe` oder ein ZIP-Archiv, in dem sie liegt. Zurück kommen ihr Inhalt und die
/// `spider.exe` selbst, zum Aufheben.
pub fn open(file: &[u8]) -> Result<(Assets, Cow<'_, [u8]>), AssetError> {
    let program = if zip_archive::is_zip(file) { zip_archive::unpack(file)?.into() } else { Cow::Borrowed(file) };
    Ok((read(&program)?, program))
}

fn read(program: &[u8]) -> Result<Assets, AssetError> {
    let resources = Resources::parse(program)?;
    let find = |kind: Name, name: Name| resources.get(&kind, &name).ok_or(AssetError::WrongProgram);
    let bitmap = |name: Name| dib::bitmap(find(pe::BITMAP, name)?);

    let picture = |number: usize| {
        bitmap(match number {
            0..PICTURE_BACK => Name::Text(format!("CARD{}", number + 1)),
            PICTURE_BACK => Name::Text("CARDBACK".into()),
            PICTURE_FELT => Name::Text("FELT".into()),
            _ => Name::Number(108),
        })
    };
    let pictures = (0..PICTURE_COUNT).map(picture).collect::<Result<_, _>>()?;
    let sound =
        |number: usize| wave::sound(find(Name::Text("WAVE".into()), Name::Number(FIRST_SOUND + number as u32))?);
    let sounds: Vec<Sound> = (0..SOUND_COUNT).map(sound).collect::<Result<_, _>>()?;
    Ok(Assets {
        pictures: Pictures::new(pictures).ok_or(AssetError::WrongProgram)?,
        about: bitmap(Name::Number(106))?,
        sounds: sounds.try_into().map_err(|_| AssetError::WrongProgram)?,
    })
}
