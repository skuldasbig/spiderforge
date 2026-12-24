//! Spider Solitaire ohne Fenster: Eingaben und Zeit hinein, Bild und Rückfragen heraus.
//!
//! `no_std`: Dateien, Uhr, Threads und Betriebssystem gibt es hier nicht. Dadurch verhält sich das
//! Spiel auf jeder Plattform gleich.
#![no_std]

extern crate alloc;

mod deck;
mod engine;
mod fireworks;
mod flow;
mod game;
mod geometry;
mod layout;
mod motion;
mod mouse;
mod pictures;
mod render;
mod rng;
mod saved_game;
mod statistics;
mod surface;

pub use deck::{CARDS, Card, Deck, RANKS, SUITS};
pub use engine::{Engine, Host, Input, Settings, Sound};
pub use flow::{Answer, Command, Question};
pub use game::{COLUMNS, Column, Game, Hint, LEVELS, Move, Options, ROWS_MAX};
pub use geometry::Rect;
pub use pictures::{
    CARD_HEIGHT, CARD_WIDTH, FELT_SIZE, Image, PICTURE_BACK, PICTURE_COUNT, PICTURE_EMPTY, PICTURE_FELT, Pictures,
};
pub use rng::Rng;
pub use statistics::Statistics;
pub use surface::{Labels, Surface, TABLE_COLOR, Text};
