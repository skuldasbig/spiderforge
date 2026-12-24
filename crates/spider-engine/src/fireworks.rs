//! Das Feuerwerk nach einem Sieg: zwei Garben zu je 100 Funken, dahinter eine Schrift, die durch die Farben läuft.
//! Der Zufall wird in derselben Reihenfolge verbraucht wie im Original.

use crate::geometry::Rect;
use crate::rng::Rng;
use crate::surface::{BLACK, Canvas, Surface, Text};

const SPARKS: usize = 100;
/// So lange braucht die Schrift einmal durch alle Farben.
const COLOR_CIRCLE_MS: u64 = 10_000;

/// 50 sind die Breite oder Höhe des Tisches, je nachdem, was kleiner ist; y zeigt nach oben. Die Tiefe zählt nur, wenn
/// eine Richtung auf Länge 1 gebracht wird.
#[derive(Debug, Clone, Copy, Default)]
struct Vector {
    x: f32,
    y: f32,
}

impl Vector {
    fn plus(self, other: Self) -> Self {
        Self { x: self.x + other.x, y: self.y + other.y }
    }

    fn times(self, factor: f32) -> Self {
        Self { x: self.x * factor, y: self.y * factor }
    }
}

/// Anteile von 0 bis 1
#[derive(Debug, Clone, Copy, Default)]
struct Color {
    red: f32,
    green: f32,
    blue: f32,
}

impl Color {
    fn rgb(self) -> u32 {
        let byte = |part: f32| (part * 255.0) as i32 as u32 & 0xFF;
        byte(self.red) << 16 | byte(self.green) << 8 | byte(self.blue)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Spark {
    position: Vector,
    /// Von dort platzt die Garbe; dorthin steigt der Funke zuerst.
    center: Vector,
    /// nach dem Platzen
    speed: Vector,
    color: Color,
    /// Sekunden
    lifetime: f32,
    /// Teil der Lebensdauer; ab 1 ist er erloschen
    age: f32,
    size: f32,
}

#[derive(Debug, Clone)]
struct Burst {
    sparks: [Spark; SPARKS],
    /// Sekunden
    started: f32,
    /// große negative Zahlen verblassen schnell
    fading: Color,
    dark: usize,
}

/// -1 bis 1, meist nahe 0
fn difference(rng: &mut Rng) -> f32 {
    let first = rng.roll() as f32;
    (first - rng.roll() as f32) * PART_OF_RANDOM
}

/// 1 / 32767
#[expect(clippy::excessive_precision, reason = "so steht es im Original")]
const PART_OF_RANDOM: f32 = 3.051_850_9e-5;

fn seconds(now: u64) -> f32 {
    (now as f64 * f64::from(0.001f32)) as f32
}

fn random_direction(rng: &mut Rng) -> Vector {
    let z = difference(rng);
    let y = difference(rng);
    let x = difference(rng);
    Vector { x, y }.times(1.0 / libm::sqrtf(x * x + y * y + z * z))
}

/// Jede Farbe verblasst langsam oder schnell, mindestens eine langsam.
fn random_fading(rng: &mut Rng) -> Color {
    let mut slow = || rng.roll() % 2 != 0;
    let (red, green) = (slow(), slow());
    let blue = slow() || !red && !green;
    let fading = |slow: bool| if slow { -2.0 } else { -150.0 };
    Color { red: fading(red), green: fading(green), blue: fading(blue) }
}

impl Burst {
    fn new(now: u64, rng: &mut Rng) -> Self {
        let center = Vector { x: difference(rng) * 20.0, y: 30.0 };
        let speed = rng.roll() as f32 * PART_OF_RANDOM * 10.0 + 20.0;
        let fading = random_fading(rng);
        let sparks = core::array::from_fn(|_| {
            let direction = random_direction(rng);
            Spark {
                center,
                speed: center.plus(direction.times(speed)),
                color: Color { red: 0.1, green: 0.1, blue: 0.1 },
                size: 0.2,
                lifetime: (difference(rng) * 0.125 + 1.0) * 4.0,
                ..Spark::default()
            }
        });
        Self { sparks, started: seconds(now), fading, dark: 0 }
    }

    fn advance(&mut self, now: u64, rng: &mut Rng) {
        let time = seconds(now) - self.started - 1.0; // nach einer Sekunde platzt sie
        self.dark = 0;
        for spark in &mut self.sparks {
            if time < 0.0 {
                spark.rise(time, rng);
            } else {
                spark.fall(time, self.fading);
                self.dark += usize::from(spark.age >= 1.0);
            }
        }
    }
}

impl Spark {
    /// Vor dem Platzen steigen alle dicht beieinander auf.
    fn rise(&mut self, time: f32, rng: &mut Rng) {
        let behind = (difference(rng) + 1.0) * 0.05;
        self.position = self.center.times(time - behind).times(1.0 / 1.5);
    }

    /// Danach fliegen sie auseinander, von der Luft gebremst und nach unten gezogen.
    fn fall(&mut self, time: f32, fading: Color) {
        const DRAG: f32 = 1.8;
        const GRAVITY: Vector = Vector { x: 0.0, y: -6.8 };
        let reached = (1.0 - libm::expf(-DRAG * time)) * 0.308_642; // 1 / DRAG / DRAG
        let thrown = self.speed.times(DRAG).plus(GRAVITY).times(reached);
        let fallen = GRAVITY.times(time).times(1.0 / DRAG);
        self.position = fallen.plus(thrown);

        let age = time / self.lifetime;
        self.age = age;
        let fade = |fading: f32| libm::expf(age * fading * age);
        self.color = Color { red: fade(fading.red), green: fade(fading.green), blue: fade(fading.blue) };
        self.size = libm::expf(-age * age);
    }
}

/// einmal im Farbkreis: Rot, Gelb, Grün, Türkis, Blau, Violett
fn circle_color(position: f32) -> Color {
    let part = position as i32;
    let rising = position - part as f32;
    let falling = 1.0 - rising;
    let (red, green, blue) = match part % 6 {
        0 => (1.0, rising, 0.0),
        1 => (falling, 1.0, 0.0),
        2 => (0.0, 1.0, rising),
        3 => (0.0, falling, 1.0),
        4 => (rising, 0.0, 1.0),
        _ => (1.0, 0.0, falling),
    };
    Color { red, green, blue }
}

/// So malt Windows gefüllte Kreise mit den Durchmessern 2, 4, 6, 8, 10 und 12: `#` schwarzer Rand, `o` Farbe.
const CIRCLES: [&[&str]; 6] = [
    &["#.", "#."],
    &[".##.", "#oo#", "#oo#", ".##."],
    &["..##..", ".#oo#.", "#oooo#", "#oooo#", ".#oo#.", "..##.."],
    &["...##...", ".##oo##.", ".#oooo#.", "#oooooo#", "#oooooo#", ".#oooo#.", ".##oo##.", "...##..."],
    &[
        "....##....",
        "..##oo##..",
        ".#oooooo#.",
        ".#oooooo#.",
        "#oooooooo#",
        "#oooooooo#",
        ".#oooooo#.",
        ".#oooooo#.",
        "..##oo##..",
        "....##....",
    ],
    &[
        ".....##.....",
        "..###oo###..",
        ".#oooooooo#.",
        ".#oooooooo#.",
        ".#oooooooo#.",
        "#oooooooooo#",
        "#oooooooooo#",
        ".#oooooooo#.",
        ".#oooooooo#.",
        ".#oooooooo#.",
        "..###oo###..",
        ".....##.....",
    ],
];

fn draw_circle(canvas: &mut Canvas<'_>, place: Rect, color: u32) {
    let Some(rows) = (place.width() as usize / 2).checked_sub(1).and_then(|size| CIRCLES.get(size)) else { return };
    for (y, row) in (place.top..).zip(*rows) {
        for (x, letter) in (place.left..).zip(row.bytes()) {
            match letter {
                b'#' => canvas.set(x, y, BLACK),
                b'o' => canvas.set(x, y, color),
                _ => {}
            }
        }
    }
}

pub(crate) struct Fireworks {
    /// das stehende Bild des Tisches
    table: Surface,
    /// was zu sehen ist
    pub picture: Surface,
    /// was das letzte Bild verändert hat
    painted: Rect,
    bursts: [Burst; 2],
    started: u64,
    /// von wann das letzte Bild ist
    pub last: u64,
}

impl Fireworks {
    pub fn new(table: Surface, now: u64, rng: &mut Rng) -> Self {
        let bursts = core::array::from_fn(|_| Burst::new(now, rng));
        Self { picture: table.clone(), painted: table.bounds(), table, bursts, started: now, last: now }
    }

    fn text_color(&self, now: u64) -> u32 {
        let time = (now - self.started) % COLOR_CIRCLE_MS;
        circle_color(time as f32 * 0.0001 * 6.0).rgb()
    }

    /// Lage und Farbe aller Funken, die zu sehen sind; erloschene Garben beginnen neu.
    fn sparks(&mut self, now: u64, rng: &mut Rng, mut show: impl FnMut(Rect, u32)) {
        let (width, height) = (self.table.width, self.table.height);
        let unit = (width.min(height) / 50) as f32;
        for burst in &mut self.bursts {
            burst.advance(now, rng);
            for spark in burst.sparks.iter().filter(|spark| spark.age < 1.0) {
                let half = (spark.size * 12.0) as i32 / 2;
                let x = width / 2 + (unit * spark.position.x) as i32;
                let y = height - height / 2 - (unit * spark.position.y) as i32;
                show(Rect::new(x - half, y - half, x + half, y + half), spark.color.rgb());
            }
            if burst.dark == SPARKS {
                *burst = Burst::new(now, rng);
            }
        }
    }

    /// Das nächste Bild. Zurück kommt, was sich geändert hat.
    pub fn frame(&mut self, now: u64, rng: &mut Rng, won: &Text) -> Rect {
        self.last = now;
        let before = core::mem::take(&mut self.painted);
        self.picture.copy_area(&self.table, before);

        let place = Rect::sized(
            (self.table.width - won.width) / 2,
            (self.table.height - won.height) / 2,
            won.width,
            won.height,
        );
        let color = self.text_color(now);
        let mut picture = core::mem::replace(&mut self.picture, Surface::new(0, 0, BLACK));
        let mut painted = place;
        let mut canvas = picture.canvas();
        canvas.write(place.left, place.top, won, color);
        self.sparks(now, rng, |place, color| {
            draw_circle(&mut canvas, place, color);
            painted = painted.union(&place);
        });
        drop(canvas);
        self.picture = picture;
        self.painted = painted;
        before.union(&painted)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use alloc::vec::Vec;
    use spider_testkit::golden;

    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// 7.3: jedes fünfte von 300 Bildern in zwei Größen
    #[test]
    fn s7_sparks_fly_like_in_the_original() {
        let lines = golden("fireworks");
        let mut compared = 0;
        let mut largest = 0;
        for (start, header) in lines.iter().enumerate().filter(|(_, line)| line.get("size").is_some()) {
            let number = |value: &serde_json::Value| value.as_i64().unwrap() as i32;
            let table = Surface::new(number(&header["size"][0]), number(&header["size"][1]), BLACK);
            let mut now = header["now"].as_u64().unwrap();
            let mut rng = Rng::new(header["random"].as_u64().unwrap() as u32);
            let mut fireworks = Fireworks::new(table, now, &mut rng);
            let mut wanted = lines[start + 1..].iter();
            for frame in 0..300 {
                now += if frame < 200 { 33 } else { 120 };
                let mut sparks = Vec::new();
                fireworks.sparks(now, &mut rng, |place, color| sparks.push((place, color)));
                if frame % 5 != 4 {
                    continue;
                }
                let want = wanted.next().unwrap();
                assert_eq!((want["frame"].as_u64(), want["now"].as_u64()), (Some(frame), Some(now)));
                assert!(near(fireworks.text_color(now), number(&want["text"]) as u32), "Schrift in Bild {frame}");
                let list = want["sparks"].as_array().unwrap();
                assert_eq!(sparks.len(), list.len(), "Bild {frame}");
                for ((place, color), want) in sparks.iter().zip(list) {
                    let off = (place.left - number(&want[0])).abs().max((place.top - number(&want[1])).abs());
                    assert!(
                        off <= 1 && (place.width() - number(&want[2])).abs() <= 2,
                        "Bild {frame}: {place:?}, {want}"
                    );
                    assert!(near(*color, number(&want[3]) as u32), "Bild {frame}: {color:06x}, {want}");
                    largest = largest.max(off);
                    compared += 1;
                }
            }
        }
        assert!(compared > 20_000, "{compared}");
        std::println!("{compared} Funken, höchstens {largest} Punkte daneben");
    }

    fn near(a: u32, b: u32) -> bool {
        [16, 8, 0].iter().all(|shift| (a >> shift & 0xFF).abs_diff(b >> shift & 0xFF) <= 1)
    }

    #[test]
    fn s7_circles_look_like_those_of_windows() {
        for line in golden("fireworks").iter().filter(|line| line.get("ellipse").is_some()) {
            let size = line["ellipse"].as_i64().unwrap() as i32;
            let mut surface = Surface::new(size + 4, size + 4, 0xFF_FFFF);
            draw_circle(&mut surface.canvas(), Rect::sized(2, 2, size, size), 0xFF_0000);
            let letter = |pixel: &u32| match *pixel {
                BLACK => '#',
                0xFF_0000 => 'o',
                _ => '.',
            };
            let rows: Vec<serde_json::Value> = surface
                .pixels
                .chunks(size as usize + 4)
                .map(|row| row.iter().map(letter).collect::<alloc::string::String>().into())
                .collect();
            assert_eq!(line["rows"].as_array().unwrap(), &rows, "Durchmesser {size}");
        }
    }
}
