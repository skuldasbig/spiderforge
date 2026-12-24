//! Was sich von selbst bewegt oder mit dem Zeiger: Karten vor dem Tisch, und das Blinken eines Tipps.

use crate::geometry::Rect;
use crate::surface::Surface;

pub(crate) const FLIGHT_MS: u64 = 100;
pub(crate) const FLASH_MS: u64 = 250;

/// Ein Bild vor dem Tisch, und was es verdeckt
pub(crate) struct Moving {
    picture: Surface,
    behind: Surface,
    /// wo es gerade liegt
    pub at: Rect,
}

impl Moving {
    pub fn new(picture: Surface, behind: Surface, at: Rect) -> Self {
        Self { picture, behind, at }
    }

    /// Stellt den Tisch wieder her.
    pub fn remove(&self, screen: &mut Surface) {
        screen.canvas().copy(self.at.left, self.at.top, &self.behind);
    }

    pub fn move_to(&mut self, screen: &mut Surface, left: i32, top: i32) {
        self.remove(screen);
        self.at = Rect::sized(left, top, self.at.width(), self.at.height());
        self.behind.canvas().copy(-left, -top, screen); // außerhalb des Tisches gibt es nichts zu merken
        screen.canvas().copy(left, top, &self.picture);
    }
}

pub(crate) enum Kind {
    Flight { moving: Moving, from: Rect, to: Rect, dealt: bool },
    Flash(Rect),
}

pub(crate) struct Motion {
    pub kind: Kind,
    pub start: u64,
}

impl Motion {
    pub fn end(&self) -> u64 {
        self.start
            + match self.kind {
                Kind::Flight { .. } => FLIGHT_MS,
                Kind::Flash(_) => FLASH_MS,
            }
    }
}

/// Wo ein Flug nach so vielen Millisekunden ist, gerechnet wie im Original.
pub(crate) fn flight_position(from: &Rect, to: &Rect, elapsed: u64) -> (i32, i32) {
    let part = elapsed as f64 * f64::from(0.01f32);
    let step = |distance: i32| (f64::from(distance) * part) as i32;
    (from.left + step(to.left - from.left), from.top + step(to.top - from.top))
}
