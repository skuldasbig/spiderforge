# AGENTS.md — Arbeitsregeln für SpiderForge

Rust-Reimplementierung von *Spider Solitaire* aus Windows XP.
Aufbau und Befehle: siehe [README.md](README.md).

## Harte Regeln

1. **Keine Originaldateien ins Repository** – weder `spider.exe` noch das ZIP-Archiv noch einzelne Kartenbilder oder Töne, auch nicht als Testdaten. Ausnahme sind die Bildschirmfotos in `docs`.
2. **Alles bleibt im Repository.** Code und Tests verweisen auf keine Ordner außerhalb. Daten von außen kommen nur über die Umgebungsvariable `SPIDER_ASSETS`.
3. **Die Aufnahmen in `tests/golden` sind die Referenz.** Weicht ein Lauf ab, ist der Code falsch, nicht die Aufnahme.
4. **Eigenheiten des Originals bleiben**, auch wenn sie wie Fehler aussehen. Nur Abstürze werden behoben.
5. **Die Engine bleibt für sich.** `spider-engine` ist `no_std` und kennt kein Fenster, kein Betriebssystem und keine Uhr.
6. **Was vom Betriebssystem abhängt, steht nur in `spider-app/src/platform`.** Ein Test und Clippy passen darauf auf.
7. **Jeder Text steht in beiden Sprachen** in `spider-app/src/language.rs`, nirgends sonst.
8. **Jede Bibliothek muss für `wasm32-unknown-unknown` bauen**, außer denen für Fenster und Ton in `platform/native.rs`. Kein `unsafe` im eigenen Code.

## Ablauf einer Änderung

1. Änderung umsetzen, mit einem Test, der ohne sie fehlschlägt.
2. `node tools/check.mjs tests` – bei Regeln oder Zeichnen zusätzlich mit `SPIDER_ASSETS`.
3. Vor dem Push `node tools/check.mjs`: Tests, Form, WebAssembly, Browser und das echte Fenster.

## Commits

`typ(bereich): Kurzbeschreibung` (`feat`, `fix`, `refactor`, `docs`, `chore`, `test`).
