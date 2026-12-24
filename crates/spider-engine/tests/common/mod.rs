//! Spielt Aufzeichnungen nach. Aufbau der Dateien: `tests/golden/README.md`.
#![allow(dead_code, reason = "jeder Test braucht nur einen Teil")]

use serde_json::{Value, json};
use spider_engine::{
    Answer, COLUMNS, Card, Command, Engine, Game, Host, Image, Input, Labels, Options, PICTURE_COUNT, Pictures,
    Question, Rect, Settings, Sound,
};
use spider_testkit::{Recording, table_sum, test_picture};
use std::collections::VecDeque;

pub fn pictures() -> Pictures {
    let image = |number| {
        let bitmap = test_picture(number);
        Image { width: bitmap.width as i32, height: bitmap.height as i32, pixels: bitmap.pixels }
    };
    Pictures::new((0..PICTURE_COUNT).map(image).collect()).unwrap()
}

pub fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or_else(|| panic!("keine Zahl: {value}"))
}

pub fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap_or_else(|| panic!("keine Liste: {value}"))
}

pub fn options(value: &[Value]) -> Options {
    let on = |i: usize| number(&value[i]) != 0;
    Options {
        animate: on(0),
        save_on_exit: on(1),
        load_at_start: on(2),
        ask_before_saving: on(3),
        ask_before_opening: on(4),
        sound: on(5),
    }
}

pub fn bytes(numbers: &[Value]) -> Vec<u8> {
    numbers.iter().flat_map(|n| (number(n) as i32).to_le_bytes()).collect()
}

/// Schreibt mit, was das Spiel von außen will.
#[derive(Default)]
pub struct Log {
    pub entries: Vec<Value>,
    pub seed: u32,
    pub file: Option<Vec<u8>>,
    pub read_only: bool,
}

impl Host for Log {
    fn play(&mut self, sound: Sound) {
        self.entries.push(json!(["sound", 124 + sound as i32]));
    }

    fn seed(&mut self) -> u32 {
        self.seed
    }

    fn save_settings(&mut self, _: &Settings) {
        self.entries.push(json!(["settings"]));
    }

    fn has_saved_game(&self) -> bool {
        self.file.is_some()
    }

    fn read_saved_game(&mut self) -> Option<Vec<u8>> {
        self.file.clone()
    }

    fn write_saved_game(&mut self, bytes: &[u8]) -> bool {
        let numbers: Vec<i32> = bytes.as_chunks().0.iter().map(|b| i32::from_le_bytes(*b)).collect();
        self.entries.push(json!(["write", !self.read_only, numbers]));
        if !self.read_only {
            self.file = Some(bytes.to_vec());
        }
        !self.read_only
    }
}

pub struct Player {
    pub engine: Engine,
    pub log: Log,
    pub now: u64,
    boxes: VecDeque<String>,
    dialogs: VecDeque<String>,
    /// Bilder während eines Flugs oder Tipps mitschreiben
    pub watching: bool,
}

pub const COMMANDS: [(i64, Command); 14] = [
    (40005, Command::New),
    (40006, Command::Restart),
    (40010, Command::Undo),
    (40007, Command::Deal),
    (40013, Command::Hint),
    (40017, Command::Difficulty),
    (40014, Command::Statistics),
    (40015, Command::Options),
    (40011, Command::Save),
    (40012, Command::Open),
    (40002, Command::About),
    (40004, Command::Exit),
    (40003, Command::Help),
    (40016, Command::Deal),
];

impl Player {
    pub fn new(pictures: Pictures, size: (i32, i32), options: Options) -> Self {
        let settings = Settings { options, suits: 1, statistics: Default::default() };
        let mut engine = Engine::new(pictures, Labels::default(), settings);
        engine.resize(size.0, size.1);
        let mut player = Self {
            engine,
            log: Log::default(),
            now: 1000,
            boxes: VecDeque::new(),
            dialogs: VecDeque::new(),
            watching: true,
        };
        player.settle();
        player
    }

    /// Wie eine Aufzeichnung beginnt: vor ihrem ersten Schritt.
    pub fn start(pictures: Pictures, recording: &Recording) -> Self {
        let header = &recording.header;
        let size = (number(&header["size"][0]) as i32, number(&header["size"][1]) as i32);
        let mut player = Self::new(pictures, size, options(list(&header["options"])));
        player.log.seed = number(&header["seed"]) as u32;
        if list(&recording.steps[0]["do"]).is_empty() {
            player.dialogs.push_back(format!("suits {}", header["suits"]));
            player.event(&json!(["first"]));
        }
        player
    }

    pub fn sum(&self) -> String {
        let screen = self.engine.screen();
        table_sum(screen.width as usize, screen.height as usize, &screen.pixels)
    }

    /// Beantwortet Rückfragen aus dem Vorrat, so wie beim Aufnehmen.
    fn answer(&mut self, question: Question) {
        let (id, kind) = match question {
            Question::NewGame => (3, 4),
            Question::Restart => (4, 4),
            Question::Overwrite => (16, 4),
            Question::Open => (17, 4),
            Question::ResetStatistics => (52, 4),
            Question::SaveFirst => (50, 3),
            Question::EmptyColumn => (5, 0),
            // für beides hat das Original nur einen Text
            Question::SaveFailed | Question::OpenFailed => (18, 0),
            Question::About => (107, -1),
            Question::Options => (117, -1),
            Question::Statistics => (118, -1),
            Question::Difficulty => (119, -1),
            Question::GameOver => (130, -1),
            Question::Help => {
                self.log.entries.push(json!(["help"]));
                return self.engine.answer(Answer::Yes, &mut self.log);
            }
        };
        if kind < 0 {
            let text = self.dialogs.pop_front().unwrap_or("cancel".into());
            self.log.entries.push(json!(["dialog", id, text]));
            let words: Vec<&str> = text.split(' ').collect();
            let numbers: Vec<Value> = words[1..].iter().map(|word| word.parse::<i64>().unwrap().into()).collect();
            let answer = match words[0] {
                "suits" => Answer::Suits(number(&numbers[0]) as u8),
                "options" => Answer::Options(options(&numbers)),
                "reset" => Answer::Reset,
                "ok" => Answer::Yes,
                _ => Answer::Cancel,
            };
            self.engine.answer(answer, &mut self.log);
            if answer == Answer::Reset {
                assert_eq!(self.engine.question(), Some(Question::ResetStatistics));
                self.answer(Question::ResetStatistics);
                // hier bleibt der Dialog offen, in der Aufzeichnung ist er damit zu Ende
                assert_eq!(self.engine.question(), Some(Question::Statistics));
                self.engine.answer(Answer::Yes, &mut self.log);
            }
            return;
        }
        let given = self.boxes.pop_front().unwrap_or("cancel".into());
        let text = match (kind, given.as_str()) {
            (0, _) => "ok",
            (4, "cancel") => "no",
            (_, text) => text,
        };
        self.log.entries.push(json!(["ask", id, kind, text]));
        let answer = match text {
            "yes" | "ok" => Answer::Yes,
            "no" => Answer::No,
            _ => Answer::Cancel,
        };
        self.engine.answer(answer, &mut self.log);
    }

    /// Bis nichts mehr aussteht. Flüge werden 0, 30, 60 und 90 ms nach ihrem Beginn angesehen, Tipps zu Beginn.
    pub fn settle(&mut self) {
        loop {
            self.engine.advance(self.now, &mut self.log);
            if let Some((start, end)) = self.engine.motion() {
                let (moments, wait) = if end - start == 100 { (&[0, 30, 60, 90][..], 5) } else { (&[0][..], 250) };
                for moment in moments.iter().filter(|_| self.watching) {
                    self.engine.advance(start + moment, &mut self.log);
                    self.log.entries.push(json!(["wait", wait, self.sum()]));
                }
                self.now = end;
            } else if let Some(question) = self.engine.question() {
                self.answer(question);
            } else {
                return;
            }
        }
    }

    pub fn event(&mut self, event: &Value) {
        let event = list(event);
        let point = || (number(&event[1]) as i32, number(&event[2]) as i32);
        let input = match event[0].as_str().unwrap() {
            "first" => Input::Start,
            "down" => Input::LeftDown(point().0, point().1),
            "move" => Input::Drag(point().0, point().1),
            "up" => Input::LeftUp(point().0, point().1),
            "rdown" => Input::RightDown(point().0, point().1),
            "rup" => Input::RightUp,
            "close" => Input::Close,
            "command" => Input::Command(COMMANDS.iter().find(|(id, _)| event[1] == *id).unwrap().1),
            other => {
                match other {
                    "size" => self.engine.resize(point().0, point().1),
                    "seed" => self.log.seed = number(&event[1]) as u32,
                    "answer" => self.boxes.push_back(event[1].as_str().unwrap().into()),
                    "dialog" => {
                        let words = event[1..].iter().map(|w| w.as_str().map_or(w.to_string(), String::from));
                        self.dialogs.push_back(words.collect::<Vec<_>>().join(" "));
                    }
                    "forget" => (self.boxes, self.dialogs) = Default::default(),
                    "options" => self.engine.game_mut().options = options(&event[1..]),
                    "readonly" => self.log.read_only = event[1] == 1,
                    "nofile" => self.log.file = None,
                    "file" => self.log.file = Some(bytes(&event[1..])),
                    "table" => set_table(&mut self.engine, &event[1..]),
                    _ => panic!("unbekannt: {other}"),
                }
                self.engine.look_for_saved_game(&self.log);
                return self.settle();
            }
        };
        self.engine.input(input);
        self.settle();
    }
}

/// `table` aus den Aufzeichnungen
pub fn set_table(engine: &mut Engine, numbers: &[Value]) {
    let mut next = numbers.iter().map(|n| number(n) as usize);
    let mut take = || next.next().unwrap();
    let game = engine.game_mut();
    for card in &mut game.deck.cards {
        let number = take();
        *card = Card { suit: (number / 13) as u8, rank: (number % 13) as u8 };
    }
    (game.deck.suits, game.deck.next, game.rows_dealt) = (take() as u8, take(), take());
    (game.score, game.moves) = (take() as i32, take() as i32);
    game.completed = [0; 4];
    for place in 0..take() {
        let suit = take();
        game.completed_order[place] = suit as u8;
        game.completed[suit] += 1;
    }
    for column in &mut game.columns {
        let count = take();
        column.face_down = take();
        column.cards = (0..count).map(|_| take() as u8).collect();
        column.spacing = 28;
    }
    game.cards_left = game.columns.iter().map(|column| column.cards.len() as i32).sum();
    assert!(next.next().is_none());
    engine.table_was_set();
}

pub fn hints(game: &Game) -> Value {
    let row = |hint: &spider_engine::Hint| {
        let to_index = hint.to_index.map_or(-1, |index| index as i64);
        json!([i32::from(hint.quality == 3), hint.from, hint.from_index, hint.to, to_index, hint.quality])
    };
    game.hints.iter().map(row).collect()
}

pub fn statistics(game: &Game) -> Value {
    let rows = game
        .statistics
        .iter()
        .map(|s| json!([s.high_score, s.wins, s.losses, s.most_wins, s.most_losses, s.streak, i32::from(s.winning)]));
    rows.collect()
}

/// Der Zustand, so gegliedert wie in den Aufzeichnungen
fn state(engine: &Engine) -> Value {
    let game = engine.game();
    let mut undo = vec![json!(game.undo.len())];
    if let Some(last) = game.undo.back() {
        undo.extend([json!(i32::from(last.turned)), json!(last.from), json!(last.to), json!(last.index)]);
    }
    let o = game.options;
    let options = [o.animate, o.save_on_exit, o.load_at_start, o.ask_before_saving, o.ask_before_opening, o.sound];
    let column = |c: usize| {
        let column = &game.columns[c];
        let cards = column.cards.iter().map(|&n| usize::from(n));
        (c.to_string(), std::iter::once(column.face_down).chain(cards).collect::<Value>())
    };
    json!({
        "suits": game.deck.suits, "seed": game.seed, "next": game.deck.next, "cards_left": game.cards_left,
        "rows": game.rows_dealt, "gap": game.gap, "margin": game.margin, "moves": game.moves, "score": game.score,
        "spacing": game.columns.iter().map(|column| column.spacing).collect::<Vec<_>>(),
        "over": i32::from(game.over), "undo": undo,
        "hints": if game.hints_valid { hints(game) } else { Value::Null }, "hint": game.hint_next,
        "completed": game.completed, "completed_order": game.completed_order[..game.completed_count()],
        "options": options.map(i32::from), "statistics": statistics(game),
        "saved": i32::from(engine.is_enabled(Command::Open)),
        "menu": COMMANDS.map(|(_, command)| if engine.is_enabled(command) { "1" } else { "0" }).concat(),
        "columns": (0..COLUMNS).map(column).collect::<serde_json::Map<_, _>>(),
    })
}

/// Spielt ganz nach. Nach jedem Schritt müssen Ereignisse, Zustand und Bild stimmen. `check_pictures`: auch das Bild
pub fn replay(pictures: Pictures, recording: &Recording, check_pictures: bool) -> usize {
    let mut player = Player::start(pictures, recording);
    let mut want = json!({"hints": null, "columns": {}});
    for (n, step) in recording.steps.iter().enumerate() {
        let place = || {
            format!("{} Schritt {n} {}", recording.name, step["do"].to_string().chars().take(200).collect::<String>())
        };
        list(&step["do"]).iter().for_each(|event| player.event(event));

        let log = std::mem::take(&mut player.log.entries);
        let wanted = step["log"].as_array().map_or(&[][..], Vec::as_slice);
        for (i, (got, want)) in log.iter().zip(wanted).enumerate() {
            let skip = !check_pictures && got[0] == "wait" && want[0] == "wait";
            assert!(skip || got == want, "{}\nEreignis {i}: {got}\nstatt {want}", place());
        }
        assert_eq!(log.len(), wanted.len(), "{}: {log:?}\nstatt {wanted:?}", place());

        for (key, value) in step["state"].as_object().into_iter().flatten() {
            if key == "columns" {
                value.as_object().unwrap().iter().for_each(|(c, column)| want["columns"][c] = column.clone());
            } else {
                want[key] = value.clone();
            }
        }
        assert_eq!(player.engine.is_closed(), step.get("closed").is_some(), "{}", place());
        let got = state(&player.engine);
        for (key, got) in got.as_object().unwrap() {
            if key != "menu" || !player.engine.is_closed() {
                assert_eq!(got, &want[key], "{}: {key}", place());
            }
        }
        if check_pictures && let Some(picture) = step.get("picture") {
            assert_eq!(player.sum(), picture.as_str().unwrap(), "{}: anderes Bild", place());
        }
        // künstliche Tische haben weniger Karten
        if player.engine.game().deck.next > 0
            && !recording.name.contains("at_once")
            && !recording.name.contains("long_columns")
        {
            assert_eq!(player.engine.game().total_cards(), 104, "{}", place());
        }
    }
    recording.steps.len()
}

pub fn rect(value: &Value) -> Rect {
    let n = |i: usize| number(&value[i]) as i32;
    Rect::new(n(0), n(1), n(2), n(3))
}
