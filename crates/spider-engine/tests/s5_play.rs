//! Abschlusstests zu Schritt 5 bis 7: die Aufzeichnungen, Schritt für Schritt.

mod common;

use common::{pictures, replay};
use spider_testkit::recordings;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn play(names: &[&str]) {
    for name in names {
        for recording in recordings(name) {
            assert!(replay(pictures(), &recording, true) > 0);
        }
    }
}

/// 5.1
#[test]
fn games_1() {
    play(&["games/four_suits", "games/one_suit", "games/overlapping"]);
}

#[test]
fn games_2() {
    play(&["games/two_suits", "games/large", "games/won"]);
}

/// 5.2
#[test]
fn mouse() {
    play(&["mouse/"]);
}

/// 5.3
#[test]
fn resize() {
    play(&["resize/"]);
}

/// 6.1, 6.2, 6.6
#[test]
fn commands() {
    play(&["commands/one", "commands/two", "commands/closing", "commands/saved_games"]);
}

/// 7.5
#[test]
fn ending() {
    play(&["commands/ending", "commands/two_at_once"]);
}
