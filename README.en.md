# 🕷️ SpiderForge

<p align="center">
  🇩🇪 <a href="README.md">Deutsch</a> &nbsp;|&nbsp; 🇬🇧 <strong>English</strong>
</p>

> **The classic *Spider Solitaire* from Windows XP, reimplemented in modern Rust.**  
> *Same cards, same rules, same fireworks – native and in the browser.*

<p align="center">
  <a href="https://skuldasbig.github.io/spiderforge/">
    <strong>🎮 Play directly in the browser (WebAssembly)</strong>
  </a>
</p>

<p align="center">
  <img src="docs/game.png" alt="SpiderForge: dealing the cards" width="49%">
  <img src="docs/won.png" alt="SpiderForge: fireworks after a win" width="49%">
</p>

The game speaks English and German. Choose in the *Language* menu; until then it follows your system.

---

## 📖 About the Project

Two decks, ten columns, and the question whether you missed a move before dealing the last row.

**SpiderForge** brings the game to today's systems: no legacy Windows APIs, one code base for Windows, Linux and the web.

---

## 🔬 How was SpiderForge made?

It is not a recreation "by eye". It was derived step by step from the original:

1. 🔍 **Reverse engineering:** the original `spider.exe` was mechanically lifted to C.
2. 🧹 **Cleanup:** that code was turned into readable C, function by function.
3. 🦀 **Port:** the clean C was ported to Rust, with comparison tests.

The yardstick is a set of **86 recordings with more than 10,700 inputs**: whole games, every mouse movement of a drag, changing window sizes, all questions, saved games. After each of about 5,300 steps the cards, the score, the menu and the statistics have to match, and **every pixel of the table** as well – even in the middle of a drag and while cards are flying. The fireworks are compared spark by spark.

**What is not identical:** Windows itself used to draw the menu, the dialogs and the text. Here `egui` draws them: with the same effect, but in English and German, and not pixel for pixel. Instead of Windows Help there is a window with rules and keys.

---

## ⚠️ Important: Original Files & Copyright

This repository contains **no original game files**. The screenshots show the game with the original data loaded.

To play you need the card pictures and sounds of Windows XP. One of these is enough:

* 📥 **[Microsoft Solitaire and Spider Solitaire (Windows XP) on archive.org](https://archive.org/details/ms_solitaire_windows_xp)** – the archive [`ms_solitaire_windows_xp.zip`](https://archive.org/download/ms_solitaire_windows_xp/ms_solitaire_windows_xp.zip) (about 0.4 MB), no need to unpack it
* or `spider.exe` from your own copy of Windows XP: `C:\WINDOWS\system32\spider.exe`

Only its pictures and sounds are used. The file is read, never executed.

---

## 🚀 Getting Started

### 🌐 In the browser

<p align="center">
  <img src="docs/menu.png" alt="SpiderForge: loading spider.exe in the browser" width="60%">
</p>

1. [Open SpiderForge](https://skuldasbig.github.io/spiderforge/).
2. Drag the ZIP archive or `spider.exe` into the window, or pick it with the button.
3. Done. The file is stored **only locally** in your browser – next time the game starts right away.

If you close the tab in the middle of a game, it continues right there next time. On phones and tablets you drag with your finger.

### 🖥️ Windows & Linux

Ready-made packages are under **Releases**: **Windows x86_64** (`.zip`) and **Linux x86_64** (`.AppImage` and `.tar.gz`).

Put the ZIP archive or `spider.exe` next to the program, or start it and choose the file. It will remember it.

Alternatively: `spiderforge --assets <folder>` or the environment variable `SPIDER_ASSETS`. `spiderforge --help` lists all switches.

---

## 🎮 Controls

| Action | Input |
| :--- | :--- |
| Move cards | drag |
| Deal a new row | <kbd>D</kbd>, click on the stock, or *Deal!* |
| Show an available move | <kbd>M</kbd> or click on the score box |
| Look at a covered card | hold the right mouse button, on phones a long press |
| Undo | <kbd>Ctrl</kbd>+<kbd>Z</kbd> |
| New game | <kbd>F2</kbd> |
| Difficulty, statistics, options | <kbd>F3</kbd>, <kbd>F4</kbd>, <kbd>F5</kbd> |
| Save, open | <kbd>Ctrl</kbd>+<kbd>S</kbd>, <kbd>Ctrl</kbd>+<kbd>O</kbd> |
| Rules and keys | <kbd>F1</kbd> |
| Minimize the window | <kbd>Esc</kbd> |

In the browser <kbd>F5</kbd> belongs to the browser; the options are in the menu there.

---

## ✨ Features

- 🎯 **Faithful:** rules, score and every pixel of the table are checked against recordings of the original.
- 🕸️ **All three difficulties:** one, two or four suits, each with its own statistics.
- 💾 **Saved games of the original:** just drag a `spider.sav` into the window; the original reads ours, too.
- 🌍 **English and German**, switchable in the *Language* menu; until then it follows your system.
- 🔊 **All six sounds**, and the fireworks after a win.
- 🦀 **One code base** with `egui`/OpenGL for Windows, Linux and WebAssembly.

---

## 🛠️ Building It Yourself

### Requirements

* [Rust](https://www.rust-lang.org/) – `rustup` picks the right version from [rust-toolchain.toml](rust-toolchain.toml)
* Linux only:
  ```bash
  sudo apt-get install pkg-config libasound2-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
    libxinerama-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev
  ```

### Build & run

```bash
# Desktop (Windows / Linux)
cargo run --release -p spider-app -- --assets <folder-with-spider.exe>

# Web
cargo install trunk --version 0.22.2 --locked
cd crates/spider-app
trunk serve --release
```

`trunk build --release` puts the web build into `dist/`; it needs a web server (double-clicking `index.html` is not enough).

### Tests

```bash
cargo test --workspace
```

No original file is needed: the tests play with computed patterns instead of the cards and with a rebuilt `spider.exe`. A few more run with the real one:

```bash
SPIDER_ASSETS=<folder> cargo test --workspace
```

PowerShell: `$env:SPIDER_ASSETS="<folder>"; cargo test --workspace`

Everything at once, including WebAssembly, an invisible browser and the real window (needs Node, Trunk, `wasm-bindgen-cli` in the version from `Cargo.lock`, Chrome or Edge, and Python):

```bash
node tools/check.mjs
```

`python tools/mutants.py spider-engine 40` tells whether the tests are good enough: it plants random errors and reports those that nobody noticed.

---

## 🗂️ Project Structure

| Folder | Content |
| :--- | :--- |
| `crates/spider-engine` | rules, game flow, input, animation, fireworks and the table as a picture – `no_std`, no operating system |
| `crates/spider-assets` | reads pictures and sounds from `spider.exe`, also straight from the ZIP archive; plus the built-in font |
| `crates/spider-app` | window, menu, dialogs, both languages; the differences between desktop and browser only in `src/platform` |
| `crates/spider-testkit` | for tests only: recordings, test pictures and the rebuilt `spider.exe` |
| `tests/golden` | recordings of the original (numbers and checksums only) |
| `tools` | check scripts |
| `docs` | screenshots |

---

## 🚢 Pipeline

[GitHub Actions](.github/workflows/build.yml) tests and builds every push and pull request for Windows, Linux and the web. The web version is played in a real Chrome, the Linux version is photographed as a window and compared with the original.

* Push to `main` → the web version is published on **GitHub Pages** (once, choose "GitHub Actions" as the source under *Settings → Pages*).
* Tag `v*` (e.g. `v0.1.0`) → **GitHub Release** with all packages.

---

## ⚖️ Legal Notice

SpiderForge is a fan and preservation project with no connection to Microsoft. All trademarks and original data belong to their respective owners.

The built-in font *Liberation Sans Bold* is licensed under the [SIL Open Font License](crates/spider-assets/font/LICENSE.txt).
