//! Das Bild und die wenigen Zeichenbefehle, die das Spiel braucht.

use crate::geometry::Rect;
use crate::pictures::Image;
use alloc::vec;
use alloc::vec::Vec;

/// Das Grün des Tisches, `0xRRGGBB`.
pub const TABLE_COLOR: u32 = 0x00_80_00;
pub(crate) const BLACK: u32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    pub width: i32,
    pub height: i32,
    /// zeilenweise von oben, je Punkt `0xRRGGBB`
    pub pixels: Vec<u32>,
}

impl Surface {
    pub fn new(width: i32, height: i32, color: u32) -> Self {
        let (width, height) = (width.max(0), height.max(0));
        Self { width, height, pixels: vec![color; width as usize * height as usize] }
    }

    /// Ein neues Bild, gleich bemalt
    pub(crate) fn drawn(width: i32, height: i32, draw: impl FnOnce(&mut Canvas<'_>)) -> Self {
        let mut surface = Self::new(width, height, BLACK);
        draw(&mut surface.canvas());
        surface
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    fn index(&self, x: i32, y: i32) -> usize {
        y as usize * self.width as usize + x as usize
    }

    /// Zeichnen auf das ganze Bild
    pub(crate) fn canvas(&mut self) -> Canvas<'_> {
        Canvas { surface: self, clip: None, holes: Vec::new() }
    }

    /// Kopiert `area` von einem gleich großen Bild.
    pub(crate) fn copy_area(&mut self, from: &Self, area: Rect) {
        let area = area.intersection(&self.bounds()).intersection(&from.bounds());
        for y in area.top..area.bottom {
            if area.left < area.right {
                let (start, source) = (self.index(area.left, y), from.index(area.left, y));
                let width = area.width() as usize;
                self.pixels[start..start + width].copy_from_slice(&from.pixels[source..source + width]);
            }
        }
    }
}

/// Was neu zu zeichnen ist, Punkt für Punkt. Windows führt dafür Listen von Rechtecken; das Ergebnis ist dasselbe.
#[derive(Debug, Clone, Default)]
pub(crate) struct Mask {
    width: i32,
    height: i32,
    marked: Vec<bool>,
    /// darin liegt alles, was markiert ist
    bounds: Rect,
}

impl Mask {
    pub fn new(width: i32, height: i32) -> Self {
        let (width, height) = (width.max(0), height.max(0));
        Self { width, height, marked: vec![false; width as usize * height as usize], bounds: Rect::default() }
    }

    pub fn mark(&mut self, area: Rect) {
        let area = area.intersection(&Rect::new(0, 0, self.width, self.height));
        if area.is_empty() {
            return;
        }
        for y in area.top..area.bottom {
            let start = (y * self.width + area.left) as usize;
            self.marked[start..start + area.width() as usize].fill(true);
        }
        self.bounds = self.bounds.union(&area);
    }

    pub fn is_empty(&self) -> bool {
        self.bounds.is_empty()
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn clear(&mut self) {
        self.marked.fill(false);
        self.bounds = Rect::default();
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        self.bounds.contains(x, y) && self.marked[(y * self.width + x) as usize]
    }
}

/// Wohin gezeichnet wird: nur wo `clip` markiert ist und kein Loch ist.
pub(crate) struct Canvas<'a> {
    surface: &'a mut Surface,
    clip: Option<&'a Mask>,
    holes: Vec<Rect>,
}

impl<'a> Canvas<'a> {
    pub fn clipped(surface: &'a mut Surface, clip: &'a Mask) -> Self {
        Self { surface, clip: Some(clip), holes: Vec::new() }
    }

    /// Hier zeichnet niemand mehr.
    pub fn exclude(&mut self, hole: Rect) {
        self.holes.push(hole);
    }

    /// Zeichnet mit einem weiteren Loch, das danach wieder offen ist.
    pub fn with_hole(&mut self, hole: Rect, draw: impl FnOnce(&mut Self)) {
        self.holes.push(hole);
        draw(self);
        self.holes.pop();
    }

    /// Mehr als dieser Bereich ändert sich sicher nicht.
    fn reach(&self) -> Rect {
        let all = self.surface.bounds();
        self.clip.map_or(all, |clip| clip.bounds().intersection(&all))
    }

    fn is_open(&self, x: i32, y: i32) -> bool {
        self.surface.bounds().contains(x, y)
            && self.clip.is_none_or(|clip| clip.contains(x, y))
            && !self.holes.iter().any(|hole| hole.contains(x, y))
    }

    pub fn get(&self, x: i32, y: i32) -> Option<u32> {
        self.is_open(x, y).then(|| self.surface.pixels[self.surface.index(x, y)])
    }

    pub fn set(&mut self, x: i32, y: i32, color: u32) {
        self.change(x, y, |_| color);
    }

    fn change(&mut self, x: i32, y: i32, change: impl Fn(u32) -> u32) {
        if self.is_open(x, y) {
            let index = self.surface.index(x, y);
            let pixel = &mut self.surface.pixels[index];
            *pixel = change(*pixel);
        }
    }

    /// Jeder Punkt aus `area` bekommt eine neue Farbe, abhängig von Ort und alter Farbe.
    pub fn paint(&mut self, area: Rect, color: impl Fn(i32, i32, u32) -> u32) {
        let area = area.intersection(&self.reach());
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                self.change(x, y, |old| color(x, y, old));
            }
        }
    }

    pub fn fill(&mut self, area: Rect, color: u32) {
        self.paint(area, |_, _, _| color);
    }

    pub fn invert(&mut self, area: Rect) {
        self.paint(area, |_, _, old| old ^ 0xFF_FFFF);
    }

    /// Die oberen `height` Zeilen eines Bildes
    pub fn draw(&mut self, left: i32, top: i32, image: &Image, height: i32) {
        self.paint(Rect::sized(left, top, image.width, height.min(image.height)), |x, y, _| {
            image.pixels[((y - top) * image.width + x - left) as usize]
        });
    }

    pub fn copy(&mut self, left: i32, top: i32, from: &Surface) {
        self.paint(Rect::sized(left, top, from.width, from.height), |x, y, _| {
            from.pixels[from.index(x - left, y - top)]
        });
    }

    pub fn frame(&mut self, area: Rect, color: u32) {
        let Rect { left, top, right, bottom } = area;
        for edge in [
            Rect::new(left, top, right, top + 1),
            Rect::new(left, bottom - 1, right, bottom),
            Rect::new(left, top, left + 1, bottom),
            Rect::new(right - 1, top, right, bottom),
        ] {
            self.fill(edge, color);
        }
    }

    /// Eine waagerechte, senkrechte oder genau schräge Linie; der letzte Punkt gehört nicht dazu.
    pub fn line(&mut self, from: (i32, i32), to: (i32, i32), color: u32) {
        let step = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
        let (mut x, mut y) = from;
        while (x, y) != to {
            self.set(x, y, color);
            (x, y) = (x + step.0, y + step.1);
        }
    }

    /// Schrift: `text` sagt je Punkt, wie viel von `color` zu sehen ist.
    pub fn write(&mut self, left: i32, top: i32, text: &Text, color: u32) {
        self.paint(Rect::sized(left, top, text.width, text.height), |x, y, old| {
            let part = u32::from(text.coverage[((y - top) * text.width + x - left) as usize]);
            let mix = |shift: u32| {
                let (old, new) = (old >> shift & 0xFF, color >> shift & 0xFF);
                ((old * (255 - part) + new * part + 127) / 255) << shift
            };
            mix(16) | mix(8) | mix(0)
        });
    }
}

/// Ein fertig in Punkte umgerechneter Text
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Text {
    pub width: i32,
    pub height: i32,
    /// zeilenweise von oben, 0 nichts bis 255 ganz
    pub coverage: Vec<u8>,
}

/// Die Texte, die im Bild des Tisches stehen. In welcher Sprache, weiß die Engine nicht.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    pub score: Text,
    pub moves: Text,
    pub digits: [Text; 10],
    pub won: Text,
}
