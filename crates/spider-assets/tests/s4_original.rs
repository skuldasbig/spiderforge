//! 4.3: drei der Spiele mit den echten Karten. Braucht `SPIDER_ASSETS`, den Ordner mit der `spider.exe`.
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::disallowed_methods)]

#[path = "../../spider-engine/tests/common/mod.rs"]
mod common;

use common::{Player, list};
use spider_testkit::{golden, recordings};

#[test]
fn real_cards_look_the_same() {
    let Some(folder) = std::env::var_os("SPIDER_ASSETS") else {
        eprintln!("AUSGELASSEN: SPIDER_ASSETS ist nicht gesetzt");
        return;
    };
    let program = std::fs::read(std::path::Path::new(&folder).join("spider.exe")).expect("spider.exe");
    let pictures = spider_assets::open(&program).unwrap().0.pictures;
    let mut compared = 0;
    for line in golden("real_pictures") {
        let name = format!("games/{}#0", line["game"].as_str().unwrap());
        let games = recordings("games/");
        let recording = games.iter().find(|recording| recording.name == name).unwrap();
        let mut player = Player::start(pictures.clone(), recording);
        player.watching = false;
        let sums = list(&line["pictures"]);
        assert_eq!(sums.len(), recording.steps.len());
        for (n, (step, sum)) in recording.steps.iter().zip(sums).enumerate() {
            list(&step["do"]).iter().for_each(|event| player.event(event));
            assert_eq!(player.sum(), sum.as_str().unwrap(), "{name} Schritt {n}");
            compared += 1;
        }
    }
    assert!(compared > 370, "{compared}");
}
