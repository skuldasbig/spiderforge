# Aufzeichnungen

Aufgenommen mit einer Fassung des Spiels in C, die Schritt für Schritt und Bild für Bild gegen den Maschinencode des
Originals geprüft ist. Es stehen nur Zahlen und Prüfsummen darin.
Gespielt wurde mit berechneten Mustern statt der Karten (`spider-testkit/src/pictures.rs`), außer in `real_pictures.jsonl`.

**Weicht ein Test ab, ist der Rust-Code falsch, nicht die Aufzeichnung.** Nie von Hand ändern.

## Gespielte Aufzeichnungen: `games`, `mouse`, `resize`, `commands`

Eine Zeile JSON je Schritt. Eine Zeile mit `name` beginnt ein neues Spiel: Schwierigkeit, Startzahl, Größe des Tisches,
Einstellungen (Animation, beim Beenden speichern, beim Start öffnen, vor Speichern fragen, vor Öffnen fragen, Ton).

| Feld | Bedeutung |
|---|---|
| `do` | die Eingaben dieses Schritts, in ihrer Reihenfolge |
| `log` | was dabei geschah: `sound` Nummer · `ask` Textnummer, Art (0 OK, 4 Ja/Nein, 3 Ja/Nein/Abbrechen), Antwort · `dialog` Nummer, Antwort · `write` gelungen?, Spielstand · `settings` gespeichert · `help` · `wait` Millisekunden, Bild davor |
| `picture` | Prüfsumme des Tisches ohne die Schrift im Punktefeld |
| `state` | nur, was sich geändert hat. `columns`: Spalte → verdeckte Karten, dann die Kartennummern · `undo`: Anzahl, letzter Eintrag · `menu`: 0 gesperrt, 1 frei, Reihenfolge wie `COMMANDS` in `spider-engine/tests/common/mod.rs` |
| `closed` | das Fenster ist zu |

Eingaben: `down` `move` `up` linke Taste, `rdown` `rup` rechte Taste, `command` Nummer des Menübefehls, `size` neue Größe,
`seed` Startzahl des nächsten Spiels, `answer` und `dialog` vorbereitete Antworten (`forget` verwirft den Rest), `file`
Spielstand-Datei mit diesem Inhalt, `nofile` keine, `readonly` Schreiben misslingt, `table` ein fertiger Tisch wie in
`tables.jsonl`, `options` Einstellungen, `close` Fenster schließen, `first` Programmstart.

`wait` 5 ist ein Bild eines Kartenflugs: 0, 30, 60 und 90 ms nach dessen Beginn. `wait` 250 ist ein Tipp, erst Quelle, dann Ziel.

## Die übrigen

| Datei | Inhalt |
|---|---|
| `tables.jsonl` | zufällige Tische. `table`: 104 Karten (Farbe × 13 + Rang), Schwierigkeit, nächste Karte, Reihen, Punkte, Züge, Anzahl fertiger Farben, diese, je Spalte Anzahl, verdeckte, Kartennummern. Dazu Abstände, Bild, `partial`: nur `areas` neu gemalt auf Grund `0xC83CA0`, `pick`: aufnehmbar?, `complete`: volle Farbe?, `hints` |
| `logic.jsonl` | Mischen (2.000 Startzahlen), Ablegen für alle Kartenpaare, Punkte und Statistik, 200 Einträge ins Undo |
| `fireworks.jsonl` | jedes fünfte von 300 Bildern: Farbe der Schrift, alle Funken als links, oben, Größe, Farbe. `ellipse`: wie Windows Kreise dieser Größe malt |
| `assets.jsonl` | wie Windows die Bilder liest, Testbilder und Originale; Kenndaten der Töne |
| `real_pictures.jsonl` | Prüfsummen dreier Spiele mit den echten Karten, für Tests mit `SPIDER_ASSETS` |
