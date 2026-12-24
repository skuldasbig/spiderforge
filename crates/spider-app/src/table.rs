//! Der Spieltisch im Fenster: gibt der Engine Eingaben und zeigt ihr Bild als eine Textur.

use eframe::egui::{
    self, Color32, ColorImage, Event, PointerButton, Pos2, Rect, Sense, TextureHandle, TextureOptions, TouchPhase, Ui,
    Vec2, emath::GuiRounding as _,
};
use spider_engine::{Engine, Input, Surface};

/// So lange muss ein Finger ruhen, bis er wie die rechte Maustaste wirkt.
const LONG_PRESS_SECONDS: f64 = 0.5;
/// So weit darf er dabei wandern, in Punkten des Bildschirms.
const STILL: f32 = 8.0;

/// So breit passen alle Spalten nebeneinander. In schmaleren Fenstern schneidet das Original die letzte an; auf einem
/// Handy wäre das lästig.
const ALL_COLUMNS: f32 = 720.0;

/// Ein Finger, der gerade aufliegt
struct Touch {
    since: f64,
    start: Pos2,
    /// Er ist gewandert oder schon als langer Druck erkannt.
    decided: bool,
}

#[derive(Default)]
pub struct Table {
    texture: Option<TextureHandle>,
    touch: Option<Touch>,
    /// Der lange Druck zeigt gerade eine Karte.
    peeking: bool,
}

/// Wo der Tisch auf dem Bildschirm liegt
#[derive(Clone, Copy)]
struct View {
    place: Rect,
    /// Kleine Fenster zeigen ihn verkleinert.
    scale: f32,
}

impl View {
    fn new(area: Rect, pixels_per_point: f32) -> Self {
        let place = Rect::from_min_size(area.min.round_to_pixels(pixels_per_point), area.size().round());
        let smallest = Vec2::new(Engine::SMALLEST_WIDTH as f32, Engine::SMALLEST_HEIGHT as f32);
        if place.width() >= smallest.x && place.height() >= smallest.y {
            return Self { place, scale: 1.0 };
        }
        let fit = place.size() / Vec2::new(ALL_COLUMNS, smallest.y);
        Self { place, scale: fit.x.min(fit.y).clamp(0.05, 1.0) }
    }

    fn table_size(&self) -> (i32, i32) {
        let size = (self.place.size() / self.scale).round();
        (size.x as i32, size.y as i32)
    }

    fn point(&self, at: Pos2) -> (i32, i32) {
        let point = ((at - self.place.min) / self.scale).floor();
        (point.x as i32, point.y as i32)
    }
}

fn color_image(screen: &Surface) -> ColorImage {
    let size = [screen.width.max(1) as usize, screen.height.max(1) as usize];
    let color = |p: &u32| Color32::from_rgb((p >> 16) as u8, (p >> 8) as u8, *p as u8);
    let mut pixels: Vec<Color32> = screen.pixels.iter().map(color).collect();
    pixels.resize(size[0] * size[1], Color32::BLACK);
    ColorImage::new(size, pixels)
}

impl Table {
    /// Passt die Größe an und gibt Eingaben weiter. `active`: Kein Dialog und kein Menü ist offen.
    pub fn input(&mut self, ui: &mut Ui, engine: &mut Engine, active: bool) {
        let view = View::new(ui.max_rect(), ui.pixels_per_point());
        let (width, height) = view.table_size();
        engine.resize(width, height);
        // damit nicht ein anderes Bedienelement die Klicks bekommt
        ui.interact(view.place, ui.scope_id().with("table"), Sense::click_and_drag());
        if !active {
            self.touch = None;
            return;
        }
        let (events, now) = ui.input(|input| (input.events.clone(), input.time));
        for event in &events {
            self.event(event, view, engine, now);
        }
        self.long_press(ui, view, engine, now);
    }

    fn event(&mut self, event: &Event, view: View, engine: &mut Engine, now: f64) {
        match *event {
            Event::Touch { phase: TouchPhase::Start, pos, .. } if view.place.contains(pos) => {
                self.touch = Some(Touch { since: now, start: pos, decided: false });
            }
            Event::Touch { phase: TouchPhase::End | TouchPhase::Cancel, .. } => self.touch = None,
            Event::PointerMoved(at) => {
                if let Some(touch) = self.touch.as_mut().filter(|touch| touch.start.distance(at) > STILL) {
                    touch.decided = true;
                }
                if !self.peeking {
                    let (x, y) = view.point(at);
                    engine.input(Input::Drag(x, y));
                }
            }
            Event::PointerButton { pos, button, pressed, .. } => {
                let (x, y) = view.point(pos);
                match (button, pressed) {
                    (PointerButton::Primary, true) if view.place.contains(pos) => engine.input(Input::LeftDown(x, y)),
                    (PointerButton::Primary, false) if std::mem::take(&mut self.peeking) => {
                        engine.input(Input::RightUp)
                    }
                    (PointerButton::Primary, false) => engine.input(Input::LeftUp(x, y)),
                    (PointerButton::Secondary, true) if view.place.contains(pos) => {
                        engine.input(Input::RightDown(x, y))
                    }
                    (PointerButton::Secondary, false) => engine.input(Input::RightUp),
                    _ => {}
                }
            }
            // die Taste geht vielleicht außerhalb hoch
            Event::WindowFocused(false) => {
                engine.input(Input::CancelDrag);
                engine.input(Input::RightUp);
            }
            _ => {}
        }
    }

    /// Ein ruhender Finger zeigt die Karte darunter, statt sie zu ziehen.
    fn long_press(&mut self, ui: &Ui, view: View, engine: &mut Engine, now: f64) {
        let Some(touch) = self.touch.as_mut().filter(|touch| !touch.decided) else { return };
        let left = touch.since + LONG_PRESS_SECONDS - now;
        if left > 0.0 {
            ui.ctx().request_repaint_after_secs(left as f32);
            return;
        }
        touch.decided = true;
        self.peeking = true;
        let (x, y) = view.point(touch.start);
        engine.input(Input::CancelDrag);
        engine.input(Input::RightDown(x, y));
    }

    pub fn paint(&mut self, ui: &Ui, engine: &mut Engine) {
        let view = View::new(ui.max_rect(), ui.pixels_per_point());
        if engine.take_changed() || self.texture.is_none() {
            let image = color_image(engine.screen());
            // bei krummer Vergrößerung lieber weich als ungleich breite Punkte
            let whole = (ui.pixels_per_point() * view.scale).fract() == 0.0;
            let options = if whole { TextureOptions::NEAREST } else { TextureOptions::LINEAR };
            match &mut self.texture {
                Some(texture) => texture.set(image, options),
                None => self.texture = Some(ui.ctx().load_texture("table", image, options)),
            }
        }
        if let Some(texture) = &self.texture {
            let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter().image(texture.id(), view.place, whole, Color32::WHITE);
        }
    }
}

/// Ein Bild aus der `spider.exe` als Textur
pub fn load_image(ctx: &egui::Context, name: &str, image: &spider_engine::Image) -> TextureHandle {
    let surface = Surface { width: image.width, height: image.height, pixels: image.pixels.clone() };
    ctx.load_texture(name, color_image(&surface), TextureOptions::LINEAR)
}
