//! Der Zustand eines Spiels und seine Regeln, ohne Bild.

use crate::deck::{CARDS, Card, Deck, RANKS, SUITS};
use crate::rng::Rng;
use crate::statistics::Statistics;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

pub const COLUMNS: usize = 10;
pub const ROWS_MAX: usize = 5;
/// So viele Farben sind fertig zu machen.
pub const SUIT_TOTAL: usize = 8;
pub const FACE_DOWN_DEALT: usize = 44;
pub const LEVELS: usize = 3;

pub(crate) const SCORE_START: i32 = 500;
const SCORE_SUIT: i32 = 100;
const SCORE_MOVE: i32 = -1;
const UNDO_MAX: usize = 150;
const HINT_MAX: usize = 31;

#[derive(Debug, Clone, Default)]
pub struct Column {
    /// Kartennummern, die unterste zuerst
    pub cards: Vec<u8>,
    /// So viele davon sind verdeckt; sie kommen zuerst.
    pub face_down: usize,
    /// Abstand der offenen Karten
    pub spacing: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub from: usize,
    /// die unterste Karte, die mitgeht
    pub from_index: usize,
    pub to: usize,
    /// die Karte, auf die es geht; `None` auf einer leeren Spalte
    pub to_index: Option<usize>,
    /// 3 gleiche Farbe, 2 andere Farbe, 1 leere Spalte
    pub quality: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    /// Der Zug hat eine Karte aufgedeckt.
    pub turned: bool,
    pub from: usize,
    pub to: usize,
    /// Dort beginnen die bewegten Karten in `to`.
    pub index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub animate: bool,
    pub save_on_exit: bool,
    pub load_at_start: bool,
    pub ask_before_saving: bool,
    pub ask_before_opening: bool,
    pub sound: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            animate: true,
            save_on_exit: false,
            load_at_start: false,
            ask_before_saving: true,
            ask_before_opening: true,
            sound: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Game {
    pub deck: Deck,
    pub columns: [Column; COLUMNS],
    pub seed: u32,
    pub cards_left: i32,
    pub rows_dealt: usize,
    pub moves: i32,
    pub score: i32,
    /// Es läuft kein Spiel: gewonnen oder noch nicht ausgeteilt.
    pub over: bool,
    /// fertige Farben, nach Farbe gezählt
    pub completed: [u8; SUITS],
    /// ihre Farben in der Reihenfolge, in der sie fertig wurden
    pub completed_order: [u8; SUIT_TOTAL],
    pub undo: VecDeque<Move>,
    pub hints: Vec<Hint>,
    pub hints_valid: bool,
    pub hint_next: usize,
    pub options: Options,
    pub statistics: [Statistics; LEVELS],

    // die Lage auf dem Tisch, siehe layout.rs
    pub width: i32,
    pub height: i32,
    /// zwischen zwei Spalten, in schmalen Fenstern negativ
    pub gap: i32,
    /// links der ersten Spalte
    pub margin: i32,
}

impl Game {
    pub fn new(suits: u8, options: Options, statistics: [Statistics; LEVELS]) -> Self {
        Self {
            deck: Deck::new(suits),
            columns: core::array::from_fn(|_| Column { spacing: crate::layout::SPACING, ..Column::default() }),
            seed: 0,
            cards_left: -1,
            rows_dealt: 0,
            moves: 0,
            score: 0,
            over: true,
            completed: [0; SUITS],
            completed_order: [0; SUIT_TOTAL],
            undo: VecDeque::new(),
            hints: Vec::new(),
            hints_valid: false,
            hint_next: 0,
            options,
            statistics,
            width: 0,
            height: 0,
            gap: 0,
            margin: 0,
        }
    }

    // ---- Karten ----

    pub fn count(&self, column: usize) -> usize {
        self.columns[column].cards.len()
    }

    pub fn is_empty(&self, column: usize) -> bool {
        self.columns[column].cards.is_empty()
    }

    pub fn any_empty(&self) -> bool {
        (0..COLUMNS).any(|column| self.is_empty(column))
    }

    pub fn card(&self, column: usize, index: usize) -> Card {
        self.deck.cards[usize::from(self.columns[column].cards[index])]
    }

    pub fn is_face_up(&self, column: usize, index: usize) -> bool {
        index >= self.columns[column].face_down
    }

    pub fn completed_count(&self) -> usize {
        self.completed.iter().map(|&count| usize::from(count)).sum()
    }

    // ---- Regeln ----

    /// Offen, und alles darauf ist eine Farbe in fallender Reihe.
    pub fn can_pick_up(&self, column: usize, index: usize) -> bool {
        let count = self.count(column);
        index < count
            && self.is_face_up(column, index)
            && (index + 1..count).all(|i| self.card(column, i).follows(self.card(column, i - 1)))
    }

    /// Auf eine leere Spalte immer, sonst auf eine offene Karte, die einen Rang höher ist, gleich welcher Farbe.
    pub fn can_drop(&self, from: usize, index: usize, to: usize) -> bool {
        if from == to || self.is_empty(from) {
            return false;
        }
        let Some(last) = self.count(to).checked_sub(1) else { return true };
        self.is_face_up(to, last)
            && self.is_face_up(from, index)
            && self.card(to, last).rank == self.card(from, index).rank + 1
    }

    /// Die obersten 13 Karten sind eine Farbe vom König bis zum Ass.
    pub fn is_complete_suit(&self, column: usize) -> bool {
        self.count(column).checked_sub(RANKS).is_some_and(|first| self.can_pick_up(column, first))
    }

    // ---- Punkte ----

    pub fn level(&self) -> usize {
        match self.deck.suits {
            1 => 0,
            2 => 1,
            _ => 2,
        }
    }

    /// Der Rekord steigt sofort mit und bleibt, auch wenn Züge zurückgenommen werden.
    pub fn add_score(&mut self, points: i32) {
        self.score = self.score.saturating_add(points).max(0);
        let record = &mut self.statistics[self.level()].high_score;
        *record = (*record).max(self.score);
    }

    /// `true`, wenn gezählt wurde: Ein Spiel ohne Zug und ohne neue Reihe ist nicht verloren.
    pub fn record_result(&mut self, won: bool) -> bool {
        let finished = self.completed.iter().all(|&count| count >= 2);
        if !won && ((self.moves == 0 && self.rows_dealt == 0) || finished) {
            return false;
        }
        self.statistics[self.level()].count(won);
        true
    }

    pub fn reset_statistics(&mut self) {
        self.statistics = Default::default();
        if !self.over {
            self.statistics[self.level()].high_score = self.score;
        }
    }

    // ---- Austeilen ----

    /// Mischt für ein neues Spiel und räumt den Tisch. Die Abstände der Spalten bleiben, wie im Original.
    pub fn shuffle(&mut self, seed: u32, rng: &mut Rng) {
        *rng = Rng::new(seed);
        self.over = false;
        self.seed = seed;
        self.deck.shuffle(rng);
        self.clear_columns();
        self.rows_dealt = 0;
        self.forget_hints();
        self.undo.clear();
        self.moves = 0;
        self.score = 0;
        self.add_score(SCORE_START);
        self.completed = [0; SUITS];
    }

    pub(crate) fn clear_columns(&mut self) {
        for column in &mut self.columns {
            column.cards.clear();
            column.face_down = 0;
        }
    }

    /// Legt die nächste Karte auf eine Spalte.
    pub fn lay_next_card(&mut self, column: usize, face_up: bool) {
        self.columns[column].cards.push(self.deck.next as u8);
        self.columns[column].face_down += usize::from(!face_up);
        self.deck.next += 1;
    }

    pub fn forget_hints(&mut self) {
        self.hints_valid = false;
        self.hints.clear();
        self.hint_next = 0;
    }

    // ---- Züge ----

    fn move_tail(&mut self, from: usize, index: usize, to: usize) {
        let moved = self.columns[from].cards.split_off(index);
        self.columns[to].cards.extend(moved);
    }

    fn count_move(&mut self) {
        self.moves = self.moves.saturating_add(1);
        self.hints_valid = false;
        self.add_score(SCORE_MOVE);
    }

    /// Deckt die letzte Karte auf, wenn sie verdeckt ist.
    pub fn turn_last_card(&mut self, column: usize) -> bool {
        let column = &mut self.columns[column];
        let covered = !column.cards.is_empty() && column.face_down == column.cards.len();
        column.face_down -= usize::from(covered);
        covered
    }

    /// Bewegt Karten und merkt sich den Zug. `true`, wenn dabei eine aufgedeckt wurde.
    pub fn move_cards(&mut self, from: usize, index: usize, to: usize) -> bool {
        let target = self.count(to);
        self.move_tail(from, index, to);
        let turned = self.turn_last_card(from);
        self.push_undo(Move { turned, from, to, index: target });
        self.count_move();
        turned
    }

    /// Mehr als 150 Züge merkt sich das Spiel nicht; der älteste fällt weg.
    pub fn push_undo(&mut self, entry: Move) {
        if self.undo.len() == UNDO_MAX {
            self.undo.pop_front();
        }
        self.undo.push_back(entry);
    }

    /// Nimmt `entry` zurück. Auch das ist ein Zug und kostet einen Punkt.
    pub fn move_back(&mut self, entry: Move) {
        self.move_tail(entry.to, entry.index, entry.from);
        if entry.turned {
            self.columns[entry.from].face_down += 1;
        }
        self.count_move();
    }

    /// Bucht eine fertige Farbe; ihre Karten nimmt der Aufrufer weg.
    pub fn complete_suit(&mut self, suit: u8) {
        self.completed_order[self.completed_count().min(SUIT_TOTAL - 1)] = suit;
        self.completed[usize::from(suit)] += 1;
    }

    pub fn score_suit(&mut self) {
        self.cards_left -= RANKS as i32;
        self.undo.clear();
        self.add_score(SCORE_SUIT);
    }

    // ---- Tipps ----

    /// Jede längste bewegliche Reihe auf jede andere Spalte, die besten zuerst.
    pub fn update_hints(&mut self) {
        if self.hints_valid {
            return;
        }
        let mut hints = Vec::new();
        for from in 0..COLUMNS {
            let Some(last) = self.count(from).checked_sub(1) else { continue };
            let index = (0..last).rev().take_while(|&index| self.can_pick_up(from, index)).last().unwrap_or(last);
            for to in (0..COLUMNS).filter(|&to| self.can_drop(from, index, to)) {
                let to_index = self.count(to).checked_sub(1);
                let quality = match to_index {
                    None => 1,
                    Some(last) if self.card(to, last).suit == self.card(from, index).suit => 3,
                    Some(_) => 2,
                };
                if hints.len() < HINT_MAX {
                    hints.push(Hint { from, from_index: index, to, to_index, quality });
                }
            }
        }
        hints.sort_by_key(|hint| core::cmp::Reverse(hint.quality)); // gleiche behalten ihre Reihenfolge
        self.hints = hints;
        self.hint_next = 0;
        self.hints_valid = true;
    }

    /// Der nächste Tipp; nach dem letzten geht es von vorn los.
    pub fn next_hint(&mut self) -> Option<Hint> {
        self.update_hints();
        let hint = *self.hints.get(self.hint_next)?;
        self.hint_next = (self.hint_next + 1) % self.hints.len();
        Some(hint)
    }

    /// Alle Karten auf dem Tisch, im Stapel und in fertigen Farben; immer 104.
    pub fn total_cards(&self) -> usize {
        let table: usize = self.columns.iter().map(|column| column.cards.len()).sum();
        table + CARDS - self.deck.next + RANKS * self.completed_count()
    }
}
