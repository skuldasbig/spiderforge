//! Abschlusstests zu Schritt 4: der Tisch, Punkt für Punkt.

mod common;

use common::{Player, list, number, options, pictures, rect, set_table};
use serde_json::json;
use spider_testkit::golden;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// 4.1 und 4.2: 120 zufällige Tische in fünf Größen, ganz und nur in Teilen neu gezeichnet
#[test]
fn tables_look_the_same() {
    let plain = options(&[json!(0), json!(0), json!(0), json!(1), json!(1), json!(1)]);
    let mut overlapping = 0;
    for (n, line) in golden("tables").iter().enumerate() {
        let size = (number(&line["size"][0]) as i32, number(&line["size"][1]) as i32);
        let mut player = Player::new(pictures(), size, plain);
        set_table(&mut player.engine, list(&line["table"]));
        player.settle();
        let game = player.engine.game();
        assert_eq!(json!(game.columns.iter().map(|c| c.spacing).collect::<Vec<_>>()), line["spacing"], "Tisch {n}");
        assert_eq!(player.sum(), line["picture"].as_str().unwrap(), "Tisch {n}");
        overlapping += usize::from(game.gap < 0);

        let areas: Vec<_> = list(&line["areas"]).iter().map(rect).collect();
        player.engine.paint_over(0xC8_3CA0, &areas);
        player.settle();
        assert_eq!(player.sum(), line["partial"].as_str().unwrap(), "Tisch {n}, nur Teile");
        let screen = player.engine.screen();
        for (i, &pixel) in screen.pixels.iter().enumerate() {
            let (x, y) = (i as i32 % screen.width, i as i32 / screen.width);
            assert!(pixel == 0xC8_3CA0 || areas.iter().any(|area| area.contains(x, y)), "Tisch {n}: {x}, {y}");
        }
    }
    assert!(overlapping > 30);
}
