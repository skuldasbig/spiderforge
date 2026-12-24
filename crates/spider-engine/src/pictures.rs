//! Die Bilder, die das Spiel braucht. Woher sie kommen, weiß die Engine nicht.

use alloc::vec::Vec;

pub const CARD_WIDTH: i32 = 71;
pub const CARD_HEIGHT: i32 = 96;
/// So groß ist das Filzmuster.
pub const FELT_SIZE: i32 = 64;

/// Plätze in [`Pictures`]; davor liegen die Karten, Farbe × 13 + Rang.
pub const PICTURE_BACK: usize = 52;
pub const PICTURE_FELT: usize = 53;
/// eine leere Spalte
pub const PICTURE_EMPTY: usize = 54;
pub const PICTURE_COUNT: usize = 55;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    /// zeilenweise von oben, je Punkt `0xRRGGBB`
    pub pixels: Vec<u32>,
}

/// Alle Bilder des Tisches, jedes mit der richtigen Größe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pictures(Vec<Image>);

impl Pictures {
    /// `None`, wenn eines fehlt oder nicht passt.
    pub fn new(images: Vec<Image>) -> Option<Self> {
        let fits = |(number, image): (usize, &Image)| {
            let (width, height) =
                if number == PICTURE_FELT { (FELT_SIZE, FELT_SIZE) } else { (CARD_WIDTH, CARD_HEIGHT) };
            (image.width, image.height, image.pixels.len()) == (width, height, (width * height) as usize)
        };
        (images.len() == PICTURE_COUNT && images.iter().enumerate().all(fits)).then_some(Self(images))
    }

    pub fn get(&self, number: usize) -> &Image {
        &self.0[number]
    }
}
