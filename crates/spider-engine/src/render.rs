//! Zeichnet Filz, Karten, die unterste Reihe und den ganzen Tisch.

use crate::deck::{Card, RANKS};
use crate::game::{COLUMNS, Game};
use crate::geometry::Rect;
use crate::layout::{FAN, TOP};
use crate::pictures::{CARD_HEIGHT, CARD_WIDTH, FELT_SIZE, PICTURE_BACK, PICTURE_EMPTY, PICTURE_FELT, Pictures};
use crate::surface::{BLACK, Canvas, Labels, Surface, TABLE_COLOR, Text};

const RIGHT: i32 = CARD_WIDTH - 1;
const BOTTOM: i32 = CARD_HEIGHT - 1;

/// Je drei Punkte an den runden Ecken gehören nicht zur Karte.
const TOP_CORNERS: [(i32, i32); 6] = [(0, 0), (1, 0), (0, 1), (RIGHT, 0), (RIGHT - 1, 0), (RIGHT, 1)];
const BOTTOM_CORNERS: [(i32, i32); 6] =
    [(0, BOTTOM), (1, BOTTOM), (0, BOTTOM - 1), (RIGHT, BOTTOM), (RIGHT - 1, BOTTOM), (RIGHT, BOTTOM - 1)];

const SCORE_GREEN: u32 = 0x00_7F_00;
const WHITE: u32 = 0xFF_FFFF;

/// Rote Zahlenkarten haben im Bild keinen schwarzen Rand; das Spiel malt ihn dazu.
fn has_no_border(picture: usize) -> bool {
    picture < PICTURE_BACK && matches!(picture / RANKS, 1 | 2) && picture % RANKS < 10
}

fn draw_border_if_missing(canvas: &mut Canvas<'_>, x: i32, y: i32, picture: usize) {
    const BORDER: [(i32, i32); 9] = [
        (0, 2),
        (0, BOTTOM - 2),
        (2, BOTTOM),
        (RIGHT - 2, BOTTOM),
        (RIGHT, BOTTOM - 2),
        (RIGHT, 2),
        (RIGHT - 2, 0),
        (2, 0),
        (0, 2),
    ];
    if has_no_border(picture) {
        for line in BORDER.windows(2) {
            let at = |point: (i32, i32)| (x + point.0, y + point.1);
            canvas.line(at(line[0]), at(line[1]), BLACK);
        }
    }
}

pub(crate) struct Painter<'a> {
    pub pictures: &'a Pictures,
    pub labels: &'a Labels,
    pub game: &'a Game,
}

impl Painter<'_> {
    /// Das Bild einer Karte auf dem Tisch
    pub fn picture(&self, column: usize, index: usize) -> usize {
        if self.game.is_face_up(column, index) { self.game.card(column, index).number() } else { PICTURE_BACK }
    }

    /// Mit grünen Ecken, wie sie das Spiel überall verwendet, wo es eine Karte allein zeichnet.
    pub fn card(&self, canvas: &mut Canvas<'_>, x: i32, y: i32, picture: usize, green_top: bool, green_bottom: bool) {
        canvas.draw(x, y, self.pictures.get(picture), CARD_HEIGHT);
        let corners = |on: bool, corners: [(i32, i32); 6]| on.then_some(corners).into_iter().flatten();
        for (dx, dy) in corners(green_top, TOP_CORNERS).chain(corners(green_bottom, BOTTOM_CORNERS)) {
            canvas.set(x + dx, y + dy, TABLE_COLOR);
        }
        draw_border_if_missing(canvas, x, y, picture);
    }

    pub fn card_in_place(&self, canvas: &mut Canvas<'_>, column: usize, index: usize) {
        let (x, y) = (self.game.column_x(column), self.game.card_y(column, index));
        self.card(canvas, x, y, self.picture(column, index), true, true);
    }

    /// Das Muster beginnt links oben im Fenster und wiederholt sich waagerecht schon nach 63 Punkten. `area` ist der
    /// Teil des Tisches, der auf der Zeichenfläche links oben liegt.
    pub fn felt(&self, canvas: &mut Canvas<'_>, area: Rect) {
        let felt = self.pictures.get(PICTURE_FELT);
        canvas.paint(Rect::sized(0, 0, area.width(), area.height()), |x, y, _| {
            let (x, y) = ((area.left + x) % (FELT_SIZE - 1), (area.top + y) % FELT_SIZE);
            felt.pixels[(y * FELT_SIZE + x) as usize]
        });
    }

    // ---- die unterste Reihe; dx und dy verschieben sie ----

    pub fn stock(&self, canvas: &mut Canvas<'_>, dx: i32, dy: i32) {
        if self.game.deck.next == 0 {
            return; // vor dem ersten Spiel
        }
        for stack in 0..self.game.stock_stacks() {
            let (x, y) = (self.game.stock_stack_x(stack) + dx, self.game.bottom_row_y() + dy);
            self.card(canvas, x, y, PICTURE_BACK, true, true);
        }
    }

    pub fn foundation(&self, canvas: &mut Canvas<'_>, place: usize, dx: i32, dy: i32) {
        let king = Card { suit: self.game.completed_order[place], rank: RANKS as u8 - 1 };
        let (x, y) = (self.game.foundation_x(place) + dx, self.game.bottom_row_y() + dy);
        self.card(canvas, x, y, king.number(), true, true);
    }

    pub fn foundations(&self, canvas: &mut Canvas<'_>, dx: i32, dy: i32) {
        for place in 0..self.game.completed_count() {
            self.foundation(canvas, place, dx, dy);
        }
    }

    /// Der Name endet links der Mitte, die Zahl beginnt rechts davon.
    fn score_line(&self, canvas: &mut Canvas<'_>, left: i32, top: i32, name: &Text, number: i32) {
        const NAME_RIGHT: i32 = 100;
        const NUMBER_LEFT: i32 = 110;
        canvas.write(left + NAME_RIGHT - name.width, top, name, WHITE);
        let mut x = left + NUMBER_LEFT;
        for digit in alloc::format!("{number}").bytes().filter(u8::is_ascii_digit) {
            let digit = &self.labels.digits[usize::from(digit - b'0')];
            canvas.write(x, top, digit, WHITE);
            x += digit.width;
        }
    }

    pub fn score_box(&self, canvas: &mut Canvas<'_>, dx: i32, dy: i32) {
        let place = self.game.score_box_rect();
        let area = Rect::sized(place.left + dx, place.top + dy, place.width(), place.height());
        canvas.fill(area, SCORE_GREEN);
        canvas.frame(area, BLACK);
        self.score_line(canvas, area.left, area.top + 30, &self.labels.score, self.game.score);
        self.score_line(canvas, area.left, area.top + 50, &self.labels.moves, self.game.moves);
    }

    // ---- der ganze Tisch ----

    /// In den Ecken bleibt stehen, was vorher da war: der Filz oder die Karte darunter.
    fn card_with_round_corners(&self, canvas: &mut Canvas<'_>, x: i32, y: i32, picture: usize, last: bool) {
        /// So viel ist von einer Rückseite unter einer anderen Karte zu sehen.
        const COVERED_VISIBLE: i32 = 9;
        let corners = TOP_CORNERS.iter().chain(if last { &BOTTOM_CORNERS[..] } else { &[] });
        let before: alloc::vec::Vec<_> =
            corners.map(|&(dx, dy)| (x + dx, y + dy, canvas.get(x + dx, y + dy))).collect();
        let height = if picture == PICTURE_BACK && !last { COVERED_VISIBLE } else { CARD_HEIGHT };
        canvas.draw(x, y, self.pictures.get(picture), height);
        for (x, y, color) in before {
            if let Some(color) = color {
                canvas.set(x, y, color);
            }
        }
        draw_border_if_missing(canvas, x, y, picture);
    }

    pub fn table(&self, canvas: &mut Canvas<'_>) {
        let game = self.game;
        self.felt(canvas, Rect::new(0, 0, game.width, game.height));
        for column in 0..COLUMNS {
            let count = game.count(column);
            if count == 0 {
                if game.gap < 0 && column > 0 {
                    // die Spalte links liegt darüber; dort malt danach auch sonst nichts mehr
                    let left = game.column_x(column - 1);
                    canvas.exclude(Rect::new(left, 0, left + CARD_WIDTH, game.bottom_row_y()));
                }
                self.card(canvas, game.column_x(column), TOP, PICTURE_EMPTY, true, true);
            }
            for index in 0..count {
                let (x, y) = (game.column_x(column), game.card_y(column, index));
                self.card_with_round_corners(canvas, x, y, self.picture(column, index), index + 1 == count);
            }
        }
        self.score_box(canvas, 0, 0);
        self.stock(canvas, 0, 0);
        self.foundations(canvas, 0, 0);
    }

    // ---- was sichtbar wird, wenn Karten weggehen ----

    fn neighbour(&self, canvas: &mut Canvas<'_>, column: usize, dx: i32, dy: i32) {
        for index in 0..self.game.count(column) {
            let (x, y) = (self.game.column_x(column) + dx, self.game.card_y(column, index) + dy);
            self.card(canvas, x, y, self.picture(column, index), true, true);
        }
    }

    /// Der Tisch hinter den Karten ab `index`, so groß wie sie.
    pub fn behind_cards(&self, column: usize, index: usize) -> Surface {
        let lifted = self.game.tail_rect(column, index);
        Surface::drawn(lifted.width(), lifted.height(), |canvas| self.draw_behind(canvas, column, index, lifted))
    }

    fn draw_behind(&self, canvas: &mut Canvas<'_>, column: usize, index: usize, lifted: Rect) {
        let game = self.game;
        let (dx, dy) = (-lifted.left, -lifted.top);
        let overlap = game.gap < 0;
        self.felt(canvas, lifted);

        if overlap && column > 0 {
            if game.is_empty(column - 1) {
                self.card(canvas, game.column_x(column - 1) + dx, TOP + dy, PICTURE_EMPTY, true, true);
            }
            self.neighbour(canvas, column - 1, dx, dy);
        }
        if index > 0 {
            // die Karte darunter; ihre oberen Ecken sind nicht im Bild
            let y = game.card_y(column, index - 1) + dy;
            self.card(canvas, 0, y, self.picture(column, index - 1), false, true);
        } else if overlap && column > 0 {
            canvas.with_hole(Rect::new(0, 0, -game.gap, CARD_HEIGHT), |canvas| {
                self.card(canvas, 0, 0, PICTURE_EMPTY, true, true);
            });
        } else {
            self.card(canvas, 0, 0, PICTURE_EMPTY, true, true);
        }
        if overlap && column + 1 < COLUMNS {
            let x = game.column_x(column + 1) + dx;
            if game.is_empty(column + 1) {
                canvas.with_hole(Rect::new(x, 0, CARD_WIDTH, CARD_HEIGHT), |canvas| {
                    self.card(canvas, x, TOP + dy, PICTURE_EMPTY, true, true);
                });
            }
            self.neighbour(canvas, column + 1, dx, dy);
        }
        self.score_box(canvas, dx, dy);
        self.stock(canvas, dx, dy);
        self.foundations(canvas, dx, dy);
    }

    /// Was zu sehen ist, wenn die oberste Karte den Stapel verlässt. `before`: Karten im Stapel mit ihr
    pub fn behind_stock_card(&self, before: usize) -> Surface {
        Surface::drawn(CARD_WIDTH, CARD_HEIGHT, |canvas| {
            if before % COLUMNS != 1 {
                self.card(canvas, 0, 0, PICTURE_BACK, true, true);
                return;
            }
            // Das Muster beginnt hier an der Karte statt am Fenster. Der Flug zeigt es kurz, danach wird neu gezeichnet.
            self.felt(canvas, Rect::sized(0, 0, CARD_WIDTH, CARD_HEIGHT));
            if before.div_ceil(COLUMNS) > 1 {
                self.card(canvas, FAN, 0, PICTURE_BACK, true, true);
            }
        })
    }

    /// Die Karten ab `index`, wie sie der Zeiger mitnimmt
    pub fn lifted_cards(&self, column: usize, index: usize) -> Surface {
        let area = self.game.tail_rect(column, index);
        let last = self.game.count(column) - 1;
        Surface::drawn(area.width(), area.height(), |canvas| {
            for i in index..=last {
                let y = (i - index) as i32 * self.game.columns[column].spacing;
                self.card(canvas, 0, y, self.picture(column, i), true, i == last);
            }
        })
    }

    pub fn single_card(&self, column: usize, index: usize) -> Surface {
        Surface::drawn(CARD_WIDTH, CARD_HEIGHT, |canvas| {
            self.card(canvas, 0, 0, self.picture(column, index), true, true);
        })
    }
}
