//! Die Zufallszahlen von Microsofts C-Bibliothek. Von ihnen hängt ab, welches Spiel zu einer Startzahl gehört.

#[derive(Debug, Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// 0 bis 32767
    pub fn roll(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.0 >> 16 & 0x7FFF) as i32
    }
}
