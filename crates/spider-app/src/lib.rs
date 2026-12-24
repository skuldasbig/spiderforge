//! Spider Solitaire als Fenster oder Webseite, rund um `spider_engine`.

mod app;
mod dialogs;
mod language;
mod loader;
mod menu;
pub mod platform;
mod settings;
mod style;
mod table;

pub use app::{MENU_HEIGHT, SpiderApp};
pub use language::Language;
