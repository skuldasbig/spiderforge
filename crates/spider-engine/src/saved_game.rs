//! Der Spielstand im Format von `spider.sav`: lauter 32-Bit-Zahlen, Little Endian. Die Karten selbst stehen nicht darin,
//! sie folgen aus der Startzahl.

use crate::deck::{CARDS, RANKS, SUITS};
use crate::game::{COLUMNS, FACE_DOWN_DEALT, Game, Move, ROWS_MAX, SCORE_START, SUIT_TOTAL};
use crate::rng::Rng;
use alloc::vec::Vec;

/// Ab hier ist die erste Zahl eine Startzahl und keine Schwierigkeit, und statt der Reihenfolge kommt eine Spalte.
const OLD_FORM: i32 = 5;
const MANY: i32 = 1 << 30;

pub(crate) fn write(game: &Game) -> Vec<u8> {
    let mut numbers = alloc::vec![
        i32::from(game.deck.suits),
        game.seed as i32,
        game.deck.next as i32,
        game.cards_left,
        game.moves,
        game.rows_dealt as i32,
    ];
    numbers.extend(game.completed.iter().chain(&game.completed_order).map(|&n| i32::from(n)));
    for column in &game.columns {
        numbers.extend([column.cards.len() as i32, column.face_down as i32]);
        numbers.extend(column.cards.iter().map(|&number| i32::from(number)));
    }
    numbers.push(game.score);
    numbers.iter().flat_map(|number| number.to_le_bytes()).collect()
}

/// Die Züge, die sich zurücknehmen lassen. Im Spielstand des Originals fehlen sie; angehängt stören sie ihn nicht.
pub(crate) fn write_undo(game: &Game) -> Vec<u8> {
    let numbers = |entry: &Move| [i32::from(entry.turned), entry.from as i32, entry.to as i32, entry.index as i32];
    game.undo.iter().flat_map(numbers).flat_map(i32::to_le_bytes).collect()
}

/// Liest, was hinter dem Spielstand steht. Passt etwas nicht zusammen, gibt es nichts zurückzunehmen.
pub(crate) fn read_undo(game: &mut Game, bytes: &[u8]) {
    let numbers: Vec<usize> =
        bytes[write(game).len()..].as_chunks().0.iter().map(|b| u32::from_le_bytes(*b) as usize).collect();
    let entries: Vec<Move> = (numbers.as_chunks::<4>().0.iter())
        .map(|&[turned, from, to, index]| Move { turned: turned != 0, from, to, index })
        .collect();
    let mut trial = game.clone();
    let fits = entries.iter().rev().all(|&entry| {
        let possible = entry.from < COLUMNS
            && entry.to < COLUMNS
            && entry.from != entry.to
            && entry.index < trial.count(entry.to)
            && (!entry.turned || !trial.is_empty(entry.from));
        if possible {
            trial.move_back(entry);
        }
        possible
    });
    if fits {
        entries.into_iter().for_each(|entry| game.push_undo(entry));
    }
}

struct Position {
    suits: u8,
    seed: u32,
    next: usize,
    cards_left: i32,
    moves: i32,
    rows_dealt: usize,
    completed: [u8; SUITS],
    order: Option<[u8; SUIT_TOTAL]>,
    /// verdeckte Karten und Kartennummern
    columns: Vec<(usize, Vec<u8>)>,
    score: i32,
}

struct Reader<'a>(&'a [[u8; 4]]);

impl Reader<'_> {
    fn peek(&self) -> Option<i32> {
        self.0.first().map(|bytes| i32::from_le_bytes(*bytes))
    }

    fn any(&mut self) -> Option<i32> {
        let number = self.peek()?;
        self.0 = &self.0[1..];
        Some(number)
    }

    /// Die nächste Zahl, von `low` bis `high`
    fn take(&mut self, low: i32, high: i32) -> Option<i32> {
        self.any().filter(|number| (low..=high).contains(number))
    }

    fn position(&mut self) -> Option<Position> {
        let suits = if (0..OLD_FORM).contains(&self.peek()?) { self.take(1, 4)? as u8 } else { 4 };
        let seed = self.any()? as u32;
        let next = self.take(0, CARDS as i32)? as usize;
        let cards_left = self.take(0, CARDS as i32)?;
        let moves = self.take(0, MANY)?;
        let rows_dealt = self.take(0, ROWS_MAX as i32)? as usize;
        let mut completed = [0; SUITS];
        for count in &mut completed {
            *count = self.take(0, SUIT_TOTAL as i32)? as u8;
        }
        let mut order = None;
        if self.peek().unwrap_or(0) < OLD_FORM {
            let mut suits = [0; SUIT_TOTAL];
            for suit in &mut suits {
                *suit = self.take(0, SUITS as i32 - 1)? as u8;
            }
            order = Some(suits);
        }
        let mut columns = Vec::new();
        for _ in 0..COLUMNS {
            let count = self.take(0, CARDS as i32)?;
            let face_down = self.take(0, count)? as usize;
            let cards = (0..count).map(|_| Some(self.take(0, CARDS as i32 - 1)? as u8)).collect::<Option<_>>()?;
            columns.push((face_down, cards));
        }
        let score = if self.peek().is_some() { self.take(0, MANY)? } else { SCORE_START };
        Some(Position { suits, seed, next, cards_left, moves, rows_dealt, completed, order, columns, score })
    }
}

impl Position {
    /// Jede Karte höchstens einmal und nur ausgeteilte; keine ist verschwunden.
    fn is_possible(&self) -> bool {
        let mut seen = [false; CARDS];
        let cards = || self.columns.iter().flat_map(|(_, cards)| cards).map(|&number| usize::from(number));
        let each_once = cards().all(|number| number < self.next && !core::mem::replace(&mut seen[number], true));
        let completed: usize = self.completed.iter().map(|&count| usize::from(count)).sum();
        each_once
            && self.suits != 3
            && completed <= SUIT_TOTAL
            && self.next == FACE_DOWN_DEALT + COLUMNS * (1 + self.rows_dealt)
            && self.cards_left == cards().count() as i32
            && cards().count() + RANKS * completed == self.next
    }
}

/// `false`, wenn die Daten beschädigt sind; das Spiel bleibt dann, wie es ist.
#[must_use]
pub(crate) fn read(game: &mut Game, bytes: &[u8], rng: &mut Rng) -> bool {
    let Some(position) = Reader(bytes.as_chunks().0).position().filter(Position::is_possible) else { return false };
    game.deck.suits = position.suits;
    game.seed = position.seed;
    *rng = Rng::new(position.seed);
    game.deck.shuffle(rng);
    game.deck.next = position.next;
    game.cards_left = position.cards_left;
    game.moves = position.moves;
    game.rows_dealt = position.rows_dealt;
    game.completed = position.completed;
    game.completed_order = position.order.unwrap_or(game.completed_order);
    for (column, (face_down, cards)) in game.columns.iter_mut().zip(position.columns) {
        (column.face_down, column.cards) = (face_down, cards);
    }
    game.score = position.score;
    true
}
