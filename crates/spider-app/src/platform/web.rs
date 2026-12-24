//! Der Browser: alles liegt im `localStorage` dieser Seite. Die `spider.exe` hat 526 KB,
//! als Hex-Text passt sie gut in die üblichen 5 MB.

use super::{Item, Place, Platform};
use crate::app::SpiderApp;
use eframe::egui::{self, DroppedFile};
use spider_assets::Sound;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::{JsCast as _, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, Blob, Event, HtmlAnchorElement, HtmlCanvasElement,
    HtmlInputElement, Storage, Url, Window,
};

const PREFIX: &str = "spiderforge:";

/// Gelesene Dateien; kommt eine an, zeichnet das Fenster neu.
#[derive(Clone)]
struct Inbox {
    files: Rc<RefCell<Vec<Vec<u8>>>>,
    ctx: Rc<RefCell<Option<egui::Context>>>,
}

impl Inbox {
    fn put(&self, bytes: Vec<u8>) {
        self.files.borrow_mut().push(bytes);
        if let Some(ctx) = &*self.ctx.borrow() {
            ctx.request_repaint();
        }
    }
}

pub fn run() {
    spawn_local(async {
        let window = web_sys::window().expect("kein Browserfenster");
        let canvas = window
            .document()
            .and_then(|document| document.get_element_by_id("table"))
            .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
            .expect("die Seite hat kein <canvas id=\"table\">");
        let _ = canvas.focus();
        // ?seed=5 wie --seed 5
        let address = window.location().search().unwrap_or_default();
        let seed = address.trim_start_matches('?').split('&').find_map(|part| part.strip_prefix("seed=")?.parse().ok());
        let start = Box::new(move |cc: &eframe::CreationContext<'_>| {
            Ok(Box::new(SpiderApp::new(&cc.egui_ctx, Box::new(Web::new(window)), seed)) as Box<dyn eframe::App>)
        });
        // ohne Rauschen gegen Farbstreifen: Jeder Punkt soll genau die Farbe des Originals haben
        let options = eframe::WebOptions { dithering: false, ..Default::default() };
        eframe::WebRunner::new().start(canvas, options, start).await.expect("Start fehlgeschlagen");
    });
}

struct Web {
    window: Window,
    picker: Option<HtmlInputElement>,
    _on_change: Closure<dyn FnMut(Event)>,
    inbox: Inbox,
    sounds: Vec<Sound>,
    speaker: Option<Speaker>,
}

/// Der Ton des Browsers, sobald er erlaubt ist
struct Speaker {
    context: AudioContext,
    buffers: Vec<Option<AudioBuffer>>,
    playing: Option<AudioBufferSourceNode>,
}

impl Speaker {
    fn open(sounds: &[Sound]) -> Option<Self> {
        let context = AudioContext::new().ok()?;
        let buffer = |sound: &Sound| {
            let channels = usize::from(sound.channels);
            let length = sound.samples.len() / channels;
            let buffer = context.create_buffer(channels as u32, length as u32, sound.rate as f32).ok()?;
            for channel in 0..channels {
                let samples = sound.samples.iter().skip(channel).step_by(channels);
                let values: Vec<f32> = samples.map(|&sample| f32::from(sample) / 32768.0).collect();
                buffer.copy_to_channel(&values, channel as i32).ok()?;
            }
            Some(buffer)
        };
        let buffers = sounds.iter().map(buffer).collect();
        Some(Self { context, buffers, playing: None })
    }

    fn play(&mut self, number: usize) -> Option<()> {
        if let Some(before) = self.playing.take() {
            #[expect(deprecated, reason = "stop() ohne Zeitpunkt")]
            let _ = before.stop();
        }
        let source = self.context.create_buffer_source().ok()?;
        source.set_buffer(self.buffers.get(number)?.as_ref());
        source.connect_with_audio_node(&self.context.destination()).ok()?;
        source.start().ok()?;
        self.playing = Some(source);
        Some(())
    }
}

fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes.iter().flat_map(|b| [DIGITS[usize::from(b >> 4)] as char, DIGITS[usize::from(b & 15)] as char]).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    text.as_bytes().chunks(2).map(|pair| Some(digit(pair[0])? << 4 | digit(*pair.get(1)?)?)).collect()
}

impl Web {
    fn new(window: Window) -> Self {
        let inbox = Inbox { files: Rc::default(), ctx: Rc::default() };
        let picker = window
            .document()
            .and_then(|document| document.create_element("input").ok())
            .and_then(|element| element.dyn_into::<HtmlInputElement>().ok());
        let (input, target) = (picker.clone(), inbox.clone());
        let on_change = Closure::<dyn FnMut(Event)>::new(move |_| {
            let Some(input) = &input else { return };
            let Some(files) = input.files() else { return };
            for file in (0..files.length()).filter_map(|i| files.get(i)) {
                let target = target.clone();
                spawn_local(async move {
                    if let Ok(buffer) = JsFuture::from(file.array_buffer()).await {
                        target.put(js_sys::Uint8Array::new(&buffer).to_vec());
                    }
                });
            }
            input.set_value("");
        });
        if let Some(picker) = &picker {
            picker.set_type("file");
            picker.set_accept(".zip,.exe,.sav");
            let _ = picker.add_event_listener_with_callback("change", on_change.as_ref().unchecked_ref());
        }
        Self { window, picker, _on_change: on_change, inbox, sounds: Vec::new(), speaker: None }
    }

    fn storage(&self) -> Option<Storage> {
        self.window.local_storage().ok()?
    }

    /// Bietet `bytes` zum Herunterladen an.
    fn download(&self, name: &str, bytes: &[u8]) -> Option<()> {
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let url = Url::create_object_url_with_blob(&Blob::new_with_u8_array_sequence(&parts).ok()?).ok()?;
        let link: HtmlAnchorElement = self.window.document()?.create_element("a").ok()?.dyn_into().ok()?;
        link.set_href(&url);
        link.set_download(name);
        link.click();
        Url::revoke_object_url(&url).ok()
    }
}

fn key(item: Item) -> String {
    format!("{PREFIX}{}", item.file_name())
}

impl Platform for Web {
    fn place(&self) -> Place {
        Place::Browser
    }

    fn wake(&mut self, ctx: egui::Context) {
        *self.inbox.ctx.borrow_mut() = Some(ctx);
    }

    fn unix_seconds(&self) -> u32 {
        (js_sys::Date::now() / 1000.0) as u32
    }

    fn locale(&self) -> String {
        self.window.navigator().language().unwrap_or_default()
    }

    fn can_store(&self) -> bool {
        let test = format!("{PREFIX}test");
        self.storage()
            .is_some_and(|storage| storage.set_item(&test, "").and_then(|()| storage.remove_item(&test)).is_ok())
    }

    fn load(&self, item: Item) -> Option<Vec<u8>> {
        let text = self.storage()?.get_item(&key(item)).ok()??;
        if item == Item::Settings { Some(text.into_bytes()) } else { from_hex(&text) }
    }

    fn store(&mut self, item: Item, bytes: &[u8]) -> bool {
        let text = if item == Item::Settings { String::from_utf8_lossy(bytes).into_owned() } else { to_hex(bytes) };
        self.storage().is_some_and(|storage| storage.set_item(&key(item), &text).is_ok())
    }

    fn forget(&mut self, item: Item) {
        if let Some(storage) = self.storage() {
            let _ = storage.remove_item(&key(item));
        }
    }

    fn find_original(&mut self) -> Option<Vec<u8>> {
        self.load(Item::Original)
    }

    fn pick_file(&mut self) {
        if let Some(picker) = &self.picker {
            picker.click();
        }
    }

    fn read_dropped(&mut self, file: Arc<dyn DroppedFile + Send + Sync>) {
        let inbox = self.inbox.clone();
        spawn_local(async move {
            if let Ok(bytes) = file.bytes_async().await {
                inbox.put(bytes);
            }
        });
    }

    fn arrived_files(&mut self) -> Vec<Vec<u8>> {
        self.inbox.files.take()
    }

    fn offer_file(&mut self, name: &str, bytes: &[u8]) {
        let _ = self.download(name, bytes);
    }

    fn set_sounds(&mut self, sounds: &[Sound]) {
        self.sounds = sounds.to_vec();
    }

    fn touched(&mut self) {
        if self.speaker.is_none() && !self.sounds.is_empty() {
            self.speaker = Speaker::open(&self.sounds);
        }
        if let Some(speaker) = &self.speaker
            && speaker.context.state() == web_sys::AudioContextState::Suspended
        {
            let _ = speaker.context.resume();
        }
    }

    fn play(&mut self, number: usize) {
        self.speaker.as_mut().and_then(|speaker| speaker.play(number));
    }
}
