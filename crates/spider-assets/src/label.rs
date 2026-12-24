//! Rechnet die wenigen Texte, die im Bild des Tisches stehen, in Punkte um. Die Schrift ist Liberation Sans Bold, so breit
//! wie die Arial von Windows; ihre Lizenz liegt daneben.

use ab_glyph::{Font as _, FontRef, Glyph, PxScale, ScaleFont as _, point};
use spider_engine::{Labels, Text};

static FONT: &[u8] = include_bytes!("../font/LiberationSans-Bold.ttf");

/// So hoch wie eine Zeile im Punktefeld
const LINE_HEIGHT: i32 = 20;
const LINE_BASE: f32 = 13.0;
const LINE_SIZE: f32 = 13.0;
/// 48 Punkt bei 96 Punkten je Zoll, wie im Original
const WON_SIZE: f32 = 64.0;

/// `size`: die Größe der Schrift in Bildpunkten, `base`: wo sie steht, von oben gezählt
fn text(content: &str, size: f32, height: i32, base: f32) -> Text {
    let font = FontRef::try_from_slice(FONT).expect("die eingebaute Schrift ist lesbar");
    let scale = PxScale::from(size * font.height_unscaled() / font.units_per_em().unwrap_or(2048.0));
    let scaled = font.as_scaled(scale);
    let mut x = 0.0;
    let mut glyphs: Vec<Glyph> = Vec::new();
    for letter in content.chars() {
        let id = scaled.glyph_id(letter);
        x += glyphs.last().map_or(0.0, |before| scaled.kern(before.id, id));
        glyphs.push(id.with_scale_and_position(scale, point(x, base)));
        x += scaled.h_advance(id);
    }
    let width = x.ceil() as i32;
    let mut coverage = vec![0u8; (width * height) as usize];
    for outline in glyphs.into_iter().filter_map(|glyph| font.outline_glyph(glyph)) {
        let corner = outline.px_bounds().min;
        outline.draw(|dx, dy, part| {
            let (x, y) = (corner.x as i32 + dx as i32, corner.y as i32 + dy as i32);
            if (0..width).contains(&x) && (0..height).contains(&y) {
                let pixel = &mut coverage[(y * width + x) as usize];
                *pixel = pixel.saturating_add((part * 255.0 + 0.5) as u8);
            }
        });
    }
    Text { width, height, coverage }
}

/// `score` und `moves` stehen im Punktefeld vor den Zahlen, `won` erscheint nach einem Sieg.
pub fn labels(score: &str, moves: &str, won: &str) -> Labels {
    let line = |content: &str| text(content, LINE_SIZE, LINE_HEIGHT, LINE_BASE);
    Labels {
        score: line(score),
        moves: line(moves),
        digits: core::array::from_fn(|digit| line(&digit.to_string())),
        won: text(won, WON_SIZE, (WON_SIZE * 1.2) as i32, WON_SIZE * 0.95),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Kein Buchstabe stößt an den Rand seines Bildes, außer links und rechts, wo der nächste anschließt.
    #[test]
    fn letters_are_whole() {
        let labels = labels("Punkte:", "Züge:", "Gewonnen!");
        for text in labels.digits.iter().chain([&labels.score, &labels.moves, &labels.won]) {
            let row = |y: i32| &text.coverage[(y * text.width) as usize..((y + 1) * text.width) as usize];
            assert!(row(0).iter().chain(row(text.height - 1)).all(|&part| part == 0));
            assert!(text.coverage.iter().filter(|&&part| part > 200).count() > 10);
        }
        assert!(labels.digits.iter().all(|digit| digit.width == labels.digits[0].width), "Zahlen wackeln nicht");
    }
}
