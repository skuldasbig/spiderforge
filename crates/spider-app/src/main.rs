//! Startet das Spiel als Fenster oder im Browser.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    spider_app::platform::run();
}
