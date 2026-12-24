# 🕷️ SpiderForge

<p align="center">
  🇩🇪 <strong>Deutsch</strong> &nbsp;|&nbsp; 🇬🇧 <a href="README.en.md">English</a>
</p>

> **Der Klassiker *Spider Solitaire* aus Windows XP als Reimplementierung in modernem Rust.**  
> *Dieselben Karten, dieselben Regeln, dasselbe Feuerwerk – nativ und im Browser.*

<p align="center">
  <a href="https://skuldasbig.github.io/spiderforge/">
    <strong>🎮 Direkt im Browser spielen (WebAssembly)</strong>
  </a>
</p>

<p align="center">
  <img src="docs/game.png" alt="SpiderForge: Die Karten werden ausgeteilt" width="49%">
  <img src="docs/won.png" alt="SpiderForge: Feuerwerk nach dem Gewinn" width="49%">
</p>

---

## 📖 Über das Projekt

Zwei Kartenspiele, zehn Spalten und die Frage, ob man vor dem letzten Austeilen nicht doch noch einen Zug übersehen hat.

**SpiderForge** bringt dieses Spiel auf heutige Systeme: ohne alte Windows-Schnittstellen, mit einer Codebasis für Windows, Linux und das Web.

---

## 🔬 Wie ist SpiderForge entstanden?

Kein Nachbau „nach Augenmaß“, sondern schrittweise aus der Analyse des Originals:

1. 🔍 **Reverse Engineering:** Die originale `spider.exe` wurde maschinell in C-Code übertragen.
2. 🧹 **Bereinigung:** Dieser Code wurde Funktion für Funktion in lesbares C überführt.
3. 🦀 **Portierung:** Das saubere C wurde nach Rust übertragen, mit Vergleichstests.

Die Messlatte sind **86 aufgezeichnete Abläufe mit über 10 700 Eingaben**: ganze Spiele, jede Mausbewegung beim Ziehen, wechselnde Fenstergrößen, alle Rückfragen, Spielstände. Nach jedem der rund 5300 Schritte müssen Karten, Punkte, Menü und Statistik übereinstimmen, und dazu **jeder Bildpunkt des Tisches** – auch mitten im Ziehen und während Karten fliegen. Das Feuerwerk wird Funke für Funke verglichen.

**Was nicht gleich ist:** Menü, Dialoge und Schrift zeichnete früher Windows selbst. Hier zeichnet sie `egui`: mit derselben Wirkung, aber auf Deutsch und Englisch und nicht punktgenau. Statt der Windows-Hilfe gibt es ein Fenster mit Regeln und Tasten.

---

## ⚠️ Wichtig: Originaldateien & Copyright

Dieses Repository enthält **keine Original-Dateien** des Spiels. Die Bildschirmfotos zeigen das Spiel mit geladenen Originaldaten.

Zum Spielen brauchst du die Kartenbilder und Töne aus Windows XP. Es genügt eines von beiden:

* 📥 **[Microsoft Solitaire und Spider Solitaire (Windows XP) auf archive.org](https://archive.org/details/ms_solitaire_windows_xp)** – das Archiv [`ms_solitaire_windows_xp.zip`](https://archive.org/download/ms_solitaire_windows_xp/ms_solitaire_windows_xp.zip) (ca. 0,4 MB), Entpacken ist nicht nötig
* oder die `spider.exe` aus deinem eigenen Windows XP: `C:\WINDOWS\system32\spider.exe`

Benutzt werden davon nur die Bilder und Töne. Die Datei wird gelesen, nie ausgeführt.

---

## 🚀 Spiel starten

### 🌐 Im Browser

<p align="center">
  <img src="docs/menu.png" alt="SpiderForge: spider.exe im Browser laden" width="60%">
</p>

1. [SpiderForge öffnen](https://skuldasbig.github.io/spiderforge/).
2. Das ZIP-Archiv oder die `spider.exe` ins Fenster ziehen oder über den Button auswählen.
3. Fertig. Die Datei bleibt **nur lokal** in deinem Browser gespeichert – beim nächsten Besuch startet das Spiel sofort.

Schließt du den Tab mitten im Spiel, geht es beim nächsten Mal genau dort weiter. Auf Handy und Tablet ziehst du mit dem Finger.

### 🖥️ Windows & Linux

Fertige Pakete gibt es unter **Releases**: **Windows x86_64** (`.zip`) und **Linux x86_64** (`.AppImage` und `.tar.gz`).

Lege das ZIP-Archiv oder die `spider.exe` neben das Programm, oder starte es und wähle die Datei aus. Dann merkt es sie sich.

Alternativ: `spiderforge --assets <Ordner>` oder die Umgebungsvariable `SPIDER_ASSETS`. `spiderforge --help` nennt alle Schalter.

---

## 🎮 Steuerung

| Aktion | Eingabe |
| :--- | :--- |
| Karten bewegen | ziehen |
| Neue Reihe geben | <kbd>D</kbd>, Klick auf den Stapel oder *Karten geben!* |
| Möglichen Zug zeigen | <kbd>M</kbd> oder Klick auf das Punktefeld |
| Verdeckte Karte ansehen | rechte Maustaste halten, auf dem Handy langer Druck |
| Rückgängig | <kbd>Strg</kbd>+<kbd>Z</kbd> |
| Neues Spiel | <kbd>F2</kbd> |
| Schwierigkeit, Statistik, Optionen | <kbd>F3</kbd>, <kbd>F4</kbd>, <kbd>F5</kbd> |
| Speichern, Öffnen | <kbd>Strg</kbd>+<kbd>S</kbd>, <kbd>Strg</kbd>+<kbd>O</kbd> |
| Regeln und Tasten | <kbd>F1</kbd> |
| Fenster verkleinern | <kbd>Esc</kbd> |

Im Browser gehört <kbd>F5</kbd> dem Browser; die Optionen stehen dort im Menü.

---

## ✨ Features

- 🎯 **Originaltreue:** Regeln, Punkte und jeder Bildpunkt des Tisches werden gegen Aufnahmen des Originals geprüft.
- 🕸️ **Alle drei Schwierigkeiten:** eine, zwei oder vier Farben, mit eigener Statistik.
- 💾 **Spielstände des Originals:** Eine `spider.sav` lässt sich einfach ins Fenster ziehen, und umgekehrt liest das Original unsere.
- 🌍 **Deutsch und Englisch**, umschaltbar im Menü *Sprache*; ohne Auswahl gilt die Sprache des Systems.
- 🔊 **Die sechs Töne** und das Feuerwerk nach dem Gewinn.
- 🦀 **Eine Codebasis** mit `egui`/OpenGL für Windows, Linux und WebAssembly.

---

## 🛠️ Selbst kompilieren

### Voraussetzungen

* [Rust](https://www.rust-lang.org/) – die passende Version holt `rustup` anhand von [rust-toolchain.toml](rust-toolchain.toml) selbst
* Nur Linux:
  ```bash
  sudo apt-get install pkg-config libasound2-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
    libxinerama-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev
  ```

### Bauen & Ausführen

```bash
# Desktop (Windows / Linux)
cargo run --release -p spider-app -- --assets <Ordner-mit-der-spider.exe>

# Web
cargo install trunk --version 0.22.2 --locked
cd crates/spider-app
trunk serve --release
```

Der Web-Build landet mit `trunk build --release` in `dist/` und braucht einen Webserver (ein Doppelklick auf `index.html` genügt nicht).

### Tests

```bash
cargo test --workspace
```

Dafür braucht es keine Originaldatei: Die Tests spielen mit berechneten Mustern statt der Karten und mit einer nachgebauten `spider.exe`. Mit der echten laufen einige zusätzlich:

```bash
SPIDER_ASSETS=<Ordner> cargo test --workspace
```

PowerShell: `$env:SPIDER_ASSETS="<Ordner>"; cargo test --workspace`

Alles auf einmal, auch als WebAssembly, in einem unsichtbaren Browser und mit dem echten Fenster (braucht Node, Trunk, `wasm-bindgen-cli` in der Version aus `Cargo.lock`, einen Chrome oder Edge und Python):

```bash
node tools/check.mjs
```

Ob die Tests gut genug sind, prüft `python tools/mutants.py spider-engine 40`: Es baut zufällige Fehler ein und meldet, welche niemand bemerkt.

---

## 🗂️ Projektstruktur

| Ordner | Inhalt |
| :--- | :--- |
| `crates/spider-engine` | Regeln, Ablauf, Eingaben, Animation, Feuerwerk und der Tisch als Bild – `no_std`, ohne Betriebssystem |
| `crates/spider-assets` | liest Bilder und Töne aus der `spider.exe`, auch direkt aus dem ZIP-Archiv; dazu die eingebaute Schrift |
| `crates/spider-app` | Fenster, Menü, Dialoge, beide Sprachen; die Unterschiede zwischen Desktop und Browser nur in `src/platform` |
| `crates/spider-testkit` | nur für Tests: Aufnahmen, Testbilder und die nachgebaute `spider.exe` |
| `tests/golden` | Aufnahmen aus dem Original (nur Zahlen und Prüfsummen) |
| `tools` | Prüfskripte |
| `docs` | Bildschirmfotos |

---

## 🚢 Pipeline

[GitHub Actions](.github/workflows/build.yml) testet und baut bei jedem Push und Pull Request für Windows, Linux und Web. Die Web-Version wird dabei in einem echten Chrome angespielt, die Linux-Version als Fenster fotografiert und mit dem Original verglichen.

* Push auf `main` → Web-Version wird auf **GitHub Pages** veröffentlicht (einmalig unter *Settings → Pages* die Quelle „GitHub Actions“ wählen).
* Tag `v*` (z. B. `v0.1.0`) → **GitHub Release** mit allen Paketen.

---

## ⚖️ Rechtlicher Hinweis

SpiderForge ist ein Fan- und Erhaltungsprojekt ohne Verbindung zu Microsoft. Alle Markennamen und Originaldaten gehören den jeweiligen Rechteinhabern.

Die eingebaute Schrift *Liberation Sans Bold* steht unter der [SIL Open Font License](crates/spider-assets/font/LICENSE.txt).
