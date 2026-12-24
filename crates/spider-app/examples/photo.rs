//! 4.5: Startet die App als echtes Fenster, teilt ein aufgezeichnetes Spiel aus, fotografiert sich und vergleicht das Foto
//! mit dem Bild des Originals. Danach schließt es sich wie ein Spieler. Gestartet von `tools/window_check.py`.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    photo::main();
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::disallowed_methods, reason = "ein Test, kein Teil des Spiels")]
mod photo {
    use eframe::egui::{Key, Modifiers, Ui, Vec2, ViewportCommand};
    use spider_app::platform::native::Native;
    use spider_app::platform::{Item, Platform as _};
    use spider_app::{MENU_HEIGHT, SpiderApp};
    use spider_engine::Question;
    use spider_testkit::{recordings, table_sum, test_program};
    use std::sync::{Arc, Mutex};

    const SIZE: [usize; 2] = [784, 581];

    struct Photo {
        app: SpiderApp,
        frames: u32,
        sum: Arc<Mutex<Option<String>>>,
    }

    impl eframe::App for Photo {
        fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
            self.app.ui(ui, frame);
            let ctx = ui.ctx().clone();
            ctx.request_repaint();
            self.frames += 1;
            match self.frames {
                5 => ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                    SIZE[0] as f32,
                    SIZE[1] as f32 + MENU_HEIGHT,
                ))),
                20 => {
                    // eine Farbe ist gewählt: wie die Eingabetaste
                    let engine = self.app.engine().expect("das Spiel hat seine Datei");
                    assert_eq!(engine.question(), Some(Question::Difficulty));
                    ctx.input_mut(|input| {
                        input.events.push(eframe::egui::Event::Key {
                            key: Key::Enter,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                        });
                    });
                    self.app.ui(ui, frame);
                }
                40 => {
                    let sum = self.sum.clone();
                    ctx.request_screenshot(move |image| {
                        let [width, height] = image.resolution();
                        assert_eq!([width, height - MENU_HEIGHT as usize], SIZE, "Größe des Fotos");
                        let rgb = image.pixels()[width * MENU_HEIGHT as usize..].iter();
                        let pixels: Vec<u32> = rgb.map(|p| u32::from_be_bytes([0, p.r(), p.g(), p.b()])).collect();
                        *sum.lock().unwrap() = Some(table_sum(SIZE[0], SIZE[1], &pixels));
                    });
                }
                60 => {
                    let engine = self.app.engine().unwrap();
                    engine.input(spider_engine::Input::Command(spider_engine::Command::Exit));
                }
                70 => {
                    let engine = self.app.engine().unwrap();
                    assert_eq!(engine.question(), Some(Question::SaveFirst), "vor dem Schließen wird gefragt");
                    engine.answer(spider_engine::Answer::No, &mut Nobody);
                }
                600.. => panic!("das Fenster schließt sich nicht"),
                _ => {}
            }
        }
    }

    struct Nobody;

    impl spider_engine::Host for Nobody {
        fn play(&mut self, _: spider_engine::Sound) {}
        fn seed(&mut self) -> u32 {
            0
        }
        fn save_settings(&mut self, _: &spider_engine::Settings) {}
        fn has_saved_game(&self) -> bool {
            false
        }
        fn read_saved_game(&mut self) -> Option<Vec<u8>> {
            None
        }
        fn write_saved_game(&mut self, _: &[u8]) -> bool {
            false
        }
    }

    pub fn main() {
        let games = recordings("games/one_suit");
        let game = games.iter().find(|game| game.header["name"] == "one_suit").unwrap();
        assert_eq!((&game.header["seed"], &game.header["size"][0]), (&11.into(), &SIZE[0].into()));
        let want = game.steps[0]["picture"].as_str().unwrap();

        let folder = std::env::temp_dir().join(format!("spider-photo-{}", std::process::id()));
        let mut platform = Native::in_folder(folder.clone());
        assert!(platform.store(Item::Original, &test_program(&[])));
        platform.store(Item::Settings, b"AnimDeal=0\nSound=0\nLanguage=de\n");

        let sum = Arc::<Mutex<Option<String>>>::default();
        let result = sum.clone();
        let start = Box::new(move |cc: &eframe::CreationContext<'_>| {
            cc.egui_ctx.set_pixels_per_point(1.0); // ein Punkt des Tisches ist einer des Bildschirms
            let app = SpiderApp::new(&cc.egui_ctx, Box::new(platform), Some(11));
            Ok(Box::new(Photo { app, frames: 0, sum }) as Box<dyn eframe::App>)
        });
        let ended =
            eframe::run_native("Spider", eframe::NativeOptions { dithering: false, ..Default::default() }, start);
        let settings = std::fs::read_to_string(folder.join("settings.ini")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&folder);
        ended.expect("das Fenster geht auf");

        let got = result.lock().unwrap().take().expect("es gibt ein Foto");
        assert_eq!(got, want, "das Foto ist nicht das Bild des Originals");
        assert!(settings.contains("WndWidth=784\n"), "die Größe des Fensters ist gespeichert: {settings}");
        println!("PASS  Foto des Fensters gleich dem Original, Schließen mit Rückfrage");
    }
}
