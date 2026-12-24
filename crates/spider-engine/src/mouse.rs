//! Karten ziehen, und mit der rechten Taste eine verdeckte ansehen.

use crate::engine::{Engine, Host, Input, Sound, Step};
use crate::flow::Command;
use crate::game::ROWS_MAX;
use crate::geometry::Rect;
use crate::layout::Place;
use crate::motion::Moving;

pub(crate) struct Drag {
    moving: Moving,
    /// die unterste gezogene Karte
    column: usize,
    index: usize,
    /// wo sie lag
    start: Rect,
    /// der Zeiger auf dem Bild
    grab: (i32, i32),
}

impl Engine {
    fn card_at(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        let column = self.game.column_at(x)?;
        match self.game.place_at(column, y) {
            Place::Card(index) => Some((column, index)),
            Place::Empty | Place::Nowhere => None,
        }
    }

    // ---- ziehen ----

    pub(crate) fn left_down(&mut self, x: i32, y: i32, host: &mut dyn Host) {
        if self.peek.is_some() || self.game.over {
            return;
        }
        self.cancel_drag(); // die Taste kam außerhalb des Fensters hoch
        let Some((column, index)) = self.card_at(x, y).filter(|&(c, i)| self.game.can_pick_up(c, i)) else { return };
        self.play(Sound::PickUp, host);
        let start = self.game.tail_rect(column, index);
        let painter = self.painter();
        let moving = Moving::new(painter.lifted_cards(column, index), painter.behind_cards(column, index), start);
        self.drag = Some(Drag { moving, column, index, start, grab: (x - start.left, y - start.top) });
    }

    pub(crate) fn dragged(&mut self, x: i32, y: i32) {
        if let Some(drag) = &mut self.drag {
            drag.moving.move_to(&mut self.screen, x - drag.grab.0, y - drag.grab.1);
            self.changed = true;
        }
    }

    /// Die Karten gehen zurück, als wäre nichts gewesen.
    pub(crate) fn cancel_drag(&mut self) {
        if let Some(drag) = self.drag.take() {
            drag.moving.remove(&mut self.screen);
            self.repaint(drag.start);
        }
    }

    pub(crate) fn left_up(&mut self, x: i32, y: i32, host: &mut dyn Host) {
        if let Some(drag) = self.drag.take() {
            self.play(Sound::Drop, host);
            drag.moving.remove(&mut self.screen);
            self.changed = true;
            let Some(target) = self.game.drop_target(drag.column, drag.index, &drag.moving.at) else {
                self.repaint(drag.start);
                return;
            };
            self.move_cards(drag.column, drag.index, target);
            if self.game.is_complete_suit(target) {
                self.next_steps([Step::RemoveSuit(target)].into_iter());
            }
            return;
        }
        if self.game.over {
            return;
        }
        // der Rand gehört nicht zum Stapel
        let stock = self.game.stock_rect();
        let on_stock = x > stock.left && x < stock.right && y > stock.top && y < stock.bottom;
        if self.game.rows_dealt < ROWS_MAX && on_stock {
            self.inputs.push_front(Input::Command(Command::Deal));
        } else if self.game.score_box_rect().contains(x, y) {
            self.inputs.push_front(Input::Command(Command::Hint));
        }
    }

    // ---- eine verdeckte Karte ansehen ----

    pub(crate) fn right_down(&mut self, x: i32, y: i32) {
        if self.drag.is_some() {
            return;
        }
        let Some((column, index)) = self.card_at(x, y).filter(|&(c, i)| self.game.is_face_up(c, i)) else { return };
        self.peek = Some((column, index));
        self.draw_now(|painter, canvas| painter.card_in_place(canvas, column, index));
    }

    pub(crate) fn right_up(&mut self) {
        let Some((column, first)) = self.peek.take() else { return };
        let count = self.game.count(column);
        if first >= count {
            self.repaint_all(); // inzwischen liegt dort etwas anderes
            return;
        }
        let cards = self.game.tail_rect(column, first);
        if self.game.gap < 0 {
            self.repaint(cards); // auch die Nachbarn waren verdeckt
            return;
        }
        let (score, stock, foundations) =
            (self.game.score_box_rect(), self.game.stock_rect(), self.game.foundation_rect());
        self.draw_now(|painter, canvas| {
            for index in first..count {
                painter.card_in_place(canvas, column, index);
            }
            if cards.overlaps(&score) {
                painter.score_box(canvas, 0, 0);
            }
            if cards.overlaps(&stock) {
                painter.stock(canvas, 0, 0);
            }
            if cards.overlaps(&foundations) {
                painter.foundations(canvas, 0, 0);
            }
        });
    }
}
