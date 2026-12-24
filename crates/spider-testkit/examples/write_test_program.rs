//! Schreibt die nachgebaute `spider.exe` in eine Datei, für `tools/web_check.mjs`.
#![allow(clippy::disallowed_methods)]

fn main() {
    let path = std::env::args().nth(1).expect("Aufruf: write_test_program DATEI");
    std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).expect("kein Ordner");
    std::fs::write(path, spider_testkit::test_program(&[])).expect("nicht geschrieben");
}
