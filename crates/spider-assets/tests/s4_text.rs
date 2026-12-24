//! 4.4: Die Schrift bleibt in dem Bereich des Punktefelds, der beim Vergleich mit dem Original nicht zählt.

#[path = "../../spider-engine/tests/common/mod.rs"]
mod common;

use common::{Player, options, pictures};
use serde_json::json;
use spider_assets::labels;
use spider_engine::Labels;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

#[test]
fn the_score_stays_in_its_place() {
    for (score_text, moves_text) in [("Punkte:", "Züge:"), ("Score:", "Moves:")] {
        let mut player = Player::new(pictures(), (784, 581), options(&[0, 0, 0, 1, 1, 1].map(|n| json!(n))));
        for number in [0, 7, 10, 99, 500, 1234, 8888, 9999] {
            let game = player.engine.game_mut();
            (game.score, game.moves) = (number, number);
            let mut draw = |labels: Labels| {
                player.engine.set_labels(labels);
                player.settle();
                player.engine.screen().pixels.clone()
            };
            let plain = draw(Labels::default());
            let written = draw(labels(score_text, moves_text, "?"));
            let (mut left, mut right) = (0, 0);
            for (i, _) in plain.iter().zip(&written).enumerate().filter(|(_, (a, b))| a != b) {
                let (x, y) = (i as i32 % 784 - (784 - 200) / 2, i as i32 / 784 - (581 - 106));
                assert!((11..100).contains(&x) || (110..190).contains(&x), "{number}: {x}, {y}");
                assert!((31..79).contains(&y), "{number}: {x}, {y}");
                if x < 100 { left += 1 } else { right += 1 }
            }
            assert!(left > 300 && right > 40, "{number}: {left} {right}");
        }
    }
}
