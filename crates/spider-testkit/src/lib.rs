//! Nur für Tests: die Aufzeichnungen aus `tests/golden`, die berechneten Testbilder und die Prüfsumme der Bilder.
//! Alles funktioniert auf jeder Plattform und ohne Originaldateien.

mod golden;
mod pictures;
mod program;

pub use golden::{FILES, Recording, golden, recordings};
pub use pictures::{Bitmap, PICTURES, picture_name, picture_sum, table_sum, test_picture};
pub use program::test_program;
