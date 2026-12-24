//! Wo was auf dem Tisch liegt, und was unter einem Punkt liegt.

use crate::deck::CARDS;
use crate::game::{COLUMNS, Game};
use crate::geometry::Rect;
use crate::pictures::{CARD_HEIGHT, CARD_WIDTH};
use alloc::vec::Vec;

/// über den Spalten, unter der untersten Reihe
pub(crate) const TOP: i32 = 10;
/// zwischen verdeckten Karten
const COVERED_SPACING: i32 = 7;
/// zwischen offenen, solange Platz ist
pub(crate) const SPACING: i32 = 28;
const SPACING_SMALL: i32 = 16;
/// zwischen den Stapeln unten rechts und den fertigen Farben unten links
pub(crate) const FAN: i32 = 12;
const SCORE_BOX_WIDTH: i32 = 200;
const BOTTOM_ROW_HEIGHT: i32 = CARD_HEIGHT + TOP;

/// Was unter einem Punkt einer Spalte liegt
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Nowhere,
    Empty,
    Card(usize),
}

impl Game {
    pub fn set_size(&mut self, width: i32, height: i32) {
        (self.width, self.height) = (width, height);
        self.gap = (width - COLUMNS as i32 * CARD_WIDTH) / (COLUMNS as i32 + 1);
        self.margin = self.gap.max(0);
    }

    pub(crate) fn column_x(&self, column: usize) -> i32 {
        self.margin + column as i32 * (CARD_WIDTH + self.gap)
    }

    /// `index` 0 ist auch der Platz einer leeren Spalte.
    pub(crate) fn card_y(&self, column: usize, index: usize) -> i32 {
        let (index, face_down) = (index as i32, self.columns[column].face_down as i32);
        TOP + COVERED_SPACING * index.min(face_down) + self.columns[column].spacing * (index - face_down).max(0)
    }

    pub(crate) fn bottom_row_y(&self) -> i32 {
        self.height - BOTTOM_ROW_HEIGHT
    }

    /// Von dieser Karte bis zum Ende der Spalte
    pub(crate) fn tail_rect(&self, column: usize, first: usize) -> Rect {
        let (x, y) = (self.column_x(column), self.card_y(column, first));
        let last = self.count(column).checked_sub(1).map_or(y, |last| self.card_y(column, last));
        Rect::new(x, y, x + CARD_WIDTH, last + CARD_HEIGHT)
    }

    pub(crate) fn card_rect(&self, column: usize, index: usize) -> Rect {
        Rect::sized(self.column_x(column), self.card_y(column, index), CARD_WIDTH, CARD_HEIGHT)
    }

    pub(crate) fn stock_stacks(&self) -> i32 {
        (CARDS - self.deck.next).div_ceil(COLUMNS) as i32
    }

    pub(crate) fn stock_stack_x(&self, stack: i32) -> i32 {
        self.column_x(COLUMNS - 1) - FAN * stack
    }

    pub(crate) fn stock_rect(&self) -> Rect {
        let (left, y) = (self.stock_stack_x(self.stock_stacks() - 1), self.bottom_row_y());
        Rect::new(left, y, self.stock_stack_x(0) + CARD_WIDTH, y + CARD_HEIGHT)
    }

    pub(crate) fn foundation_x(&self, place: usize) -> i32 {
        self.margin + FAN * place as i32
    }

    /// Breiter als das, was dort gezeichnet wird. Es entscheidet, wann die Reihe neu gezeichnet wird.
    pub(crate) fn foundation_rect(&self) -> Rect {
        let width = self.completed_count() as i32 * (CARD_WIDTH + FAN);
        Rect::sized(self.margin, self.bottom_row_y(), width, CARD_HEIGHT)
    }

    pub(crate) fn score_box_rect(&self) -> Rect {
        let (left, right) = ((self.width - SCORE_BOX_WIDTH) / 2, (self.width + SCORE_BOX_WIDTH) / 2);
        Rect::new(left, self.bottom_row_y(), right, self.height - TOP)
    }

    /// Schiebt lange Spalten zusammen, damit die unterste Reihe frei bleibt. Zurück kommen die geänderten Spalten.
    pub fn fit_columns(&mut self) -> Vec<usize> {
        let limit = self.bottom_row_y();
        if limit <= 0 {
            return Vec::new();
        }
        (0..COLUMNS).filter(|&column| self.fit_column(column, limit)).collect()
    }

    fn fit_column(&mut self, column: usize, limit: i32) -> bool {
        let Some(last) = self.count(column).checked_sub(1) else { return false };
        let before = self.columns[column].spacing;
        let mut spacing = SPACING;
        loop {
            self.columns[column].spacing = spacing;
            let y = self.card_y(column, last);
            // unter 16 geht es nur, bis von der letzten Karte genug zu sehen ist
            let enough = spacing < SPACING_SMALL && y < limit - SPACING_SMALL;
            if y + CARD_HEIGHT < limit || enough || spacing <= 0 {
                return spacing != before;
            }
            spacing -= 1;
        }
    }

    // ---- was unter einem Punkt liegt ----

    pub(crate) fn column_at(&self, x: i32) -> Option<usize> {
        let (pitch, inside) = (CARD_WIDTH + self.gap, x - self.margin);
        if inside < 0 || inside % pitch > CARD_WIDTH {
            return None;
        }
        Some((inside / pitch) as usize).filter(|&column| column < COLUMNS)
    }

    pub(crate) fn place_at(&self, column: usize, y: i32) -> Place {
        let y = y - TOP;
        let Some(last) = self.count(column).checked_sub(1) else {
            return if (0..CARD_HEIGHT).contains(&y) { Place::Empty } else { Place::Nowhere };
        };
        let face_down = self.columns[column].face_down;
        let covered = face_down as i32 * COVERED_SPACING;
        let spacing = self.columns[column].spacing;
        let last_y = covered + (last as i32 - face_down as i32) * spacing;
        if y < 0 {
            Place::Nowhere
        } else if y < covered {
            Place::Card((y / COVERED_SPACING) as usize)
        } else if y < last_y {
            Place::Card(face_down + ((y - covered) / spacing) as usize)
        } else if y < last_y + CARD_HEIGHT {
            Place::Card(last)
        } else {
            Place::Nowhere
        }
    }

    /// Die erste Spalte von links unter den Kanten der gezogenen Karten, die sie berühren und die sie annimmt.
    pub(crate) fn drop_target(&self, from: usize, index: usize, cards: &Rect) -> Option<usize> {
        let first = self.column_at(cards.left).map_or(-2, |column| column as i32);
        let last = self.column_at(cards.right).map_or(first + 1, |column| column as i32);
        (first.max(0)..=last).map(|column| column as usize).take_while(|&column| column < COLUMNS).find(|&column| {
            let place = self.tail_rect(column, self.count(column).saturating_sub(1));
            place.overlaps(cards) && self.can_drop(from, index, column)
        })
    }
}
