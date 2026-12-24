//! Windows und Linux: Einstellungen und die Originaldatei liegen in einem Ordner des Benutzers.

use super::audio::Speaker;
use super::{Item, Place, Platform};
use crate::app::SpiderApp;
use crate::settings::Stored;
use eframe::egui::{Context, DroppedFile, ViewportBuilder};
use spider_assets::{ARCHIVE_NAME, FILE_NAME, Sound};
use spider_engine::Engine;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::SystemTime;
use std::{env, fs, thread};

const TITLE: &str = "Spider";
const START_SIZE: [f32; 2] = [800.0, 600.0];
const SMALLEST_SIZE: [f32; 2] = [Engine::SMALLEST_WIDTH as f32, Engine::SMALLEST_HEIGHT as f32];

const FOLDER: &str = "spiderforge";

const USAGE: &str = "spiderforge [--assets FOLDER] [--data FOLDER] [--seed NUMBER] [--mute]

  --assets FOLDER   folder with spider.exe or the ZIP archive of
                    https://archive.org/details/ms_solitaire_windows_xp; otherwise SPIDER_ASSETS,
                    next to the program, in the current folder or from the last run
  --data FOLDER     folder for settings and saved games
  --seed NUMBER     the first game has this seed, every further one the next
  --mute            no sounds
  --version, --help";

/// Was auf der Befehlszeile steht
#[derive(Default)]
struct Arguments {
    assets: Option<PathBuf>,
    data: Option<PathBuf>,
    seed: Option<u32>,
    mute: bool,
}

impl Arguments {
    /// `Err`: was zu sagen ist, und der Rückgabewert des Programms
    fn read(mut words: impl Iterator<Item = String>) -> Result<Self, (String, i32)> {
        let mut found = Self::default();
        while let Some(word) = words.next() {
            match word.as_str() {
                "--mute" => found.mute = true,
                "--help" => return Err((USAGE.into(), 0)),
                "--version" => return Err((format!("spiderforge {}", env!("CARGO_PKG_VERSION")), 0)),
                "--assets" | "--data" | "--seed" => {
                    let Some(value) = words.next() else { return Err((format!("{word} ?\n\n{USAGE}"), 2)) };
                    match word.as_str() {
                        "--assets" => found.assets = Some(value.into()),
                        "--data" => found.data = Some(value.into()),
                        _ => found.seed = Some(value.parse().map_err(|_| (format!("{word} {value} ?\n\n{USAGE}"), 2))?),
                    }
                }
                _ => return Err((format!("{word} ?\n\n{USAGE}"), 2)),
            }
        }
        Ok(found)
    }
}

pub fn run() {
    let arguments = Arguments::read(env::args().skip(1)).unwrap_or_else(|(text, code)| {
        if code == 0 {
            println!("{text}")
        } else {
            eprintln!("{text}")
        }
        std::process::exit(code)
    });
    let platform = Native::new(&arguments);
    let stored = Stored::from_text(&platform.text(Item::Settings));
    let viewport = ViewportBuilder::default().with_title(TITLE).with_min_inner_size(SMALLEST_SIZE);
    let viewport = match stored.window {
        // wie im Original beim ersten Mal so groß wie der Bildschirm
        None => viewport.with_inner_size(START_SIZE).with_maximized(true),
        Some(window) => {
            let viewport = viewport.with_inner_size(window.size).with_maximized(window.maximized);
            // unter einem maximierten Fenster und unter Wayland ist die Lage nicht bekannt
            match window.position {
                Some(position) if !window.maximized => viewport.with_position(position),
                _ => viewport,
            }
        }
    };
    let viewport = match eframe::icon_data::from_png_bytes(include_bytes!("../../../../icon.png")) {
        Ok(icon) => viewport.with_icon(icon),
        Err(_) => viewport,
    };
    // ohne Rauschen gegen Farbstreifen: Jeder Punkt soll genau die Farbe des Originals haben
    let options = eframe::NativeOptions { viewport, dithering: false, ..Default::default() };
    let start = Box::new(move |cc: &eframe::CreationContext<'_>| {
        Ok(Box::new(SpiderApp::new(&cc.egui_ctx, Box::new(platform), arguments.seed)) as Box<dyn eframe::App>)
    });
    if let Err(error) = eframe::run_native(TITLE, options, start) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

pub struct Native {
    /// wohin geschrieben wird
    home: Option<PathBuf>,
    /// wo die `spider.exe` liegen könnte, das Wichtigste zuerst
    places: Vec<PathBuf>,
    ctx: Option<Context>,
    sender: mpsc::Sender<Vec<u8>>,
    arrived: mpsc::Receiver<Vec<u8>>,
    /// ein Auswahldialog ist offen
    picking: Arc<AtomicBool>,
    sounds: Vec<Arc<Sound>>,
    speaker: Option<Speaker>,
    mute: bool,
}

fn variable(name: &str) -> Option<PathBuf> {
    env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from)
}

fn user_folder() -> Option<PathBuf> {
    let base = variable("LOCALAPPDATA")
        .or_else(|| variable("XDG_CONFIG_HOME"))
        .or_else(|| Some(variable("HOME")?.join(".config")))?;
    Some(base.join(FOLDER))
}

impl Native {
    fn new(arguments: &Arguments) -> Self {
        let beside = env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from));
        let places = [arguments.assets.clone(), variable("SPIDER_ASSETS"), beside, env::current_dir().ok()];
        let home = arguments.data.clone().or_else(user_folder);
        Self { mute: arguments.mute, ..Self::with(home, places.into_iter().flatten().collect()) }
    }

    fn with(home: Option<PathBuf>, places: Vec<PathBuf>) -> Self {
        let (sender, arrived) = mpsc::channel();
        let (sounds, speaker) = (Vec::new(), None);
        Self { home, places, ctx: None, sender, arrived, picking: Arc::default(), sounds, speaker, mute: false }
    }

    /// Alles in einem einzigen Ordner und ohne Ton, für Tests.
    pub fn in_folder(folder: PathBuf) -> Self {
        Self { mute: true, ..Self::with(Some(folder), Vec::new()) }
    }

    fn path(&self, item: Item) -> Option<PathBuf> {
        Some(self.home.as_ref()?.join(item.file_name()))
    }

    fn text(&self, item: Item) -> String {
        self.load(item).and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default()
    }

    fn write(home: &std::path::Path, target: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
        // erst vollständig daneben schreiben, dann tauschen
        let draft = target.with_extension("neu");
        fs::create_dir_all(home)?;
        fs::write(&draft, bytes)?;
        fs::rename(&draft, target)
    }
}

impl Platform for Native {
    fn place(&self) -> Place {
        Place::Window
    }

    fn wake(&mut self, ctx: Context) {
        self.ctx = Some(ctx);
    }

    fn unix_seconds(&self) -> u32 {
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |time| time.as_secs() as u32)
    }

    fn locale(&self) -> String {
        sys_locale::get_locale().unwrap_or_default()
    }

    fn can_store(&self) -> bool {
        self.home.is_some()
    }

    fn load(&self, item: Item) -> Option<Vec<u8>> {
        fs::read(self.path(item)?).ok()
    }

    fn store(&mut self, item: Item, bytes: &[u8]) -> bool {
        let Some((home, target)) = self.home.as_ref().zip(self.path(item)) else { return false };
        let done = Self::write(home, &target, bytes);
        if let Err(error) = &done {
            eprintln!("{}: {error}", target.display());
        }
        done.is_ok()
    }

    fn forget(&mut self, item: Item) {
        if let Some(path) = self.path(item) {
            let _ = fs::remove_file(path);
        }
    }

    fn find_original(&mut self) -> Option<Vec<u8>> {
        // unter Linux zählt Groß- und Kleinschreibung
        let names = [FILE_NAME, ARCHIVE_NAME];
        let named = |entry: &fs::DirEntry| names.iter().any(|name| entry.file_name().eq_ignore_ascii_case(name));
        let folders = self.places.iter().filter_map(|place| fs::read_dir(place).ok());
        let found = folders.flatten().filter_map(Result::ok).filter(named).map(|entry| entry.path());
        let kept = self.path(Item::Original);
        found.chain(kept).filter_map(|path| fs::read(path).ok()).find(|bytes| spider_assets::open(bytes).is_ok())
    }

    /// Der Dialog läuft nebenher, damit das Fenster weiter reagiert.
    fn pick_file(&mut self) {
        if self.picking.swap(true, Ordering::SeqCst) {
            return;
        }
        let (sender, ctx, picking) = (self.sender.clone(), self.ctx.clone(), self.picking.clone());
        thread::spawn(move || {
            let chosen =
                rfd::FileDialog::new().add_filter("spider.exe, ZIP, spider.sav", &["exe", "zip", "sav"]).pick_file();
            picking.store(false, Ordering::SeqCst);
            // eine unlesbare Datei gilt wie eine leere: Die Startseite sagt, dass sie nicht passt
            let bytes = chosen.map(|path| fs::read(path).unwrap_or_default());
            if bytes.is_some_and(|bytes| sender.send(bytes).is_ok())
                && let Some(ctx) = ctx
            {
                ctx.request_repaint();
            }
        });
    }

    fn read_dropped(&mut self, file: Arc<dyn DroppedFile + Send + Sync>) {
        let _ = self.sender.send(file.bytes().unwrap_or_default());
    }

    fn arrived_files(&mut self) -> Vec<Vec<u8>> {
        self.arrived.try_iter().collect()
    }

    /// Der Spielstand liegt schon als Datei im Ordner des Spielers; hier darf er sich einen Platz aussuchen.
    fn offer_file(&mut self, name: &str, bytes: &[u8]) {
        let (name, bytes) = (name.to_owned(), bytes.to_vec());
        thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file()
                && let Err(error) = fs::write(&path, bytes)
            {
                eprintln!("{}: {error}", path.display());
            }
        });
    }

    fn set_sounds(&mut self, sounds: &[Sound]) {
        self.sounds = sounds.iter().cloned().map(Arc::new).collect();
        if !self.mute {
            self.speaker = Speaker::open().inspect_err(|error| eprintln!("Ton: {error}")).ok();
        }
    }

    fn touched(&mut self) {}

    fn play(&mut self, number: usize) {
        if let (Some(speaker), Some(sound)) = (&self.speaker, self.sounds.get(number)) {
            speaker.play(sound.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &[&str]) -> Result<Arguments, (String, i32)> {
        Arguments::read(words.iter().map(|word| (*word).to_owned()))
    }

    #[test]
    fn arguments_are_understood() {
        let found = read(&["--seed", "4294967295", "--mute", "--data", "x", "--assets", "y"]).ok().unwrap();
        assert_eq!((found.seed, found.mute), (Some(u32::MAX), true));
        assert_eq!((found.data, found.assets), (Some("x".into()), Some("y".into())));
        for (words, code) in
            [(&["--help"][..], 0), (&["--version"], 0), (&["--seed", "x"], 2), (&["--data"], 2), (&["x"], 2)]
        {
            assert_eq!(read(words).err().unwrap().1, code, "{words:?}");
        }
    }
}
