//! Berechnete Muster statt der Karten und die Prüfsumme der Bilder, beides genau wie beim Aufnehmen.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub width: usize,
    pub height: usize,
    /// `0xRRGGBB`, zeilenweise von oben
    pub pixels: Vec<u32>,
}

/// So viele Bilder hat das Spiel: 52 Karten, Rückseite, Filz, leere Spalte und das Bild im Info-Fenster.
pub const PICTURES: usize = 56;

/// Der Name in der `spider.exe`; `#` steht vor Nummern.
pub fn picture_name(number: usize) -> String {
    match number {
        0..52 => format!("CARD{}", number + 1),
        52 => "CARDBACK".into(),
        53 => "FELT".into(),
        54 => "#108".into(),
        55 => "#106".into(),
        _ => panic!("kein Bild {number}"),
    }
}

/// Eine Zahl, die zufällig aussieht.
fn mix(a: u32, b: u32, c: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA6B) ^ c.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    h ^ h >> 15
}

pub fn test_picture(number: usize) -> Bitmap {
    let (width, height) = match number {
        53 => (64, 64),
        55 => (359, 242),
        _ => (71, 96),
    };
    // so viele Farben wie im Original: Zahlenkarten 2, Bildkarten 16, der Rest 256
    let colors: u32 = match number {
        0..52 if number % 13 < 10 => 2,
        0..52 => 16,
        _ => 256,
    };
    let n = number as u32;
    let color = |x: usize, y: usize| mix(n, mix(n, x as u32, 1000 + y as u32) >> 8 & (colors - 1), 7) & 0xFF_FFFF;
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| color(x, y))).collect();
    Bitmap { width, height, pixels }
}

fn add(sum: u64, value: u32) -> u64 {
    let sum = (sum ^ u64::from(value)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    sum ^ sum >> 32
}

fn sum(width: usize, height: usize, pixels: impl Iterator<Item = u32>) -> String {
    let start = add(add(0xCBF2_9CE4_8422_2325, width as u32), height as u32);
    format!("{:016x}", pixels.fold(start, add))
}

pub fn picture_sum(width: usize, height: usize, pixels: &[u32]) -> String {
    assert_eq!(pixels.len(), width * height);
    sum(width, height, pixels.iter().copied())
}

/// Die Prüfsumme des Tisches. Wo im Punktefeld die Schrift steht, zählt nichts: Dort hat das Original eine von Windows.
pub fn table_sum(width: usize, height: usize, pixels: &[u32]) -> String {
    assert_eq!(pixels.len(), width * height);
    let left = (width as i32 - 200) / 2;
    let top = height as i32 - 106;
    let is_text =
        |x: i32, y: i32| (left + 10..(width as i32 + 200) / 2).contains(&x) && (top + 30..top + 80).contains(&y);
    let shown = pixels.iter().enumerate().map(
        |(i, &pixel)| {
            if is_text((i % width) as i32, (i / width) as i32) { 0 } else { pixel }
        },
    );
    sum(width, height, shown)
}
