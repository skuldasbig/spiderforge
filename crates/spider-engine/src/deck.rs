//! Die 104 Karten und ihre Reihenfolge.

use crate::rng::Rng;

pub const SUITS: usize = 4;
pub const RANKS: usize = 13;
pub const CARDS: usize = 104;

const DIAMONDS: u8 = 1;
const HEARTS: u8 = 2;
const SPADES: u8 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Card {
    /// Kreuz, Karo, Herz, Pik
    pub suit: u8,
    /// 0 Ass bis 12 König
    pub rank: u8,
}

impl Card {
    /// Farbe × 13 + Rang, zugleich die Nummer des Kartenbildes
    pub fn number(self) -> usize {
        usize::from(self.suit) * RANKS + usize::from(self.rank)
    }

    /// Diese Karte passt auf `below`: gleiche Farbe, einen Rang niedriger.
    pub fn follows(self, below: Self) -> bool {
        self.suit == below.suit && self.rank + 1 == below.rank
    }
}

#[derive(Debug, Clone)]
pub struct Deck {
    /// Schwierigkeit: 1, 2 oder 4 Farben
    pub suits: u8,
    /// die nächste Karte zum Austeilen
    pub next: usize,
    pub cards: [Card; CARDS],
}

impl Deck {
    pub fn new(suits: u8) -> Self {
        Self { suits, next: 0, cards: [Card::default(); CARDS] }
    }

    /// Mit einer Farbe ist jede Karte Pik, mit zweien sind schwarze Pik und rote Herz.
    fn suit_in_game(&self, suit: u8) -> u8 {
        match (self.suits, suit) {
            (1, _) => SPADES,
            (2, 0) => SPADES,
            (2, DIAMONDS) => HEARTS,
            _ => suit,
        }
    }

    /// Die Reihenfolge der Aufrufe entscheidet, welches Spiel zu einer Startzahl gehört.
    pub fn shuffle(&mut self, rng: &mut Rng) {
        let mut taken = [false; CARDS];
        for number in 0..CARDS {
            let place = loop {
                let place = rng.roll() as usize % CARDS;
                if !taken[place] {
                    break place;
                }
            };
            taken[place] = true;
            let suit = self.suit_in_game((number / RANKS % SUITS) as u8);
            self.cards[place] = Card { suit, rank: (number % RANKS) as u8 };
        }
        self.next = 0;
    }
}
