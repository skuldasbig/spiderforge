//! Alles zusammen: das Spiel, sein Bild und was gerade geschieht.
//!
//! Im Original warten Flüge, Rückfragen und Dialoge in Schleifen. Hier wartet nichts: Eine Aktion legt ihre [`Step`]s in
//! eine Schlange, und [`Engine::advance`] arbeitet sie ab, bis einer Zeit braucht oder eine Antwort.

use crate::deck::RANKS;
use crate::fireworks::Fireworks;
use crate::flow::{After, Command, Question};
use crate::game::{COLUMNS, FACE_DOWN_DEALT, Game, LEVELS, Options, ROWS_MAX};
use crate::geometry::Rect;
use crate::motion::{Kind, Motion, Moving, flight_position};
use crate::mouse::Drag;
use crate::pictures::{CARD_HEIGHT, CARD_WIDTH, Pictures};
use crate::render::Painter;
use crate::rng::Rng;
use crate::statistics::Statistics;
use crate::surface::{BLACK, Canvas, Labels, Mask, Surface};
use alloc::collections::VecDeque;
use alloc::vec::Vec;

/// Die sechs Töne, in der Reihenfolge ihrer Nummern im Original
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Card,
    Drop,
    Hint,
    NoHint,
    PickUp,
    Won,
}

/// Was dauerhaft gespeichert wird
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub options: Options,
    /// Schwierigkeit: 1, 2 oder 4 Farben
    pub suits: u8,
    pub statistics: [Statistics; LEVELS],
}

impl Default for Settings {
    fn default() -> Self {
        Self { options: Options::default(), suits: 1, statistics: Default::default() }
    }
}

/// Was die Engine von außen braucht
pub trait Host {
    fn play(&mut self, sound: Sound);
    /// Die Startzahl des nächsten neuen Spiels, im Original die Uhrzeit in Sekunden
    fn seed(&mut self) -> u32;
    fn save_settings(&mut self, settings: &Settings);
    fn has_saved_game(&self) -> bool;
    fn read_saved_game(&mut self) -> Option<Vec<u8>>;
    /// `false`, wenn es misslingt
    fn write_saved_game(&mut self, bytes: &[u8]) -> bool;
}

/// Punkte auf dem Tisch dürfen auch außerhalb liegen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Der erste Beginn: öffnet den Spielstand, wenn es so eingestellt ist, sonst fragt es nach der Schwierigkeit.
    Start,
    LeftDown(i32, i32),
    /// mit gedrückter linker Taste
    Drag(i32, i32),
    LeftUp(i32, i32),
    /// Die gezogenen Karten gehen zurück.
    CancelDrag,
    RightDown(i32, i32),
    RightUp,
    Command(Command),
    /// Das Fenster soll geschlossen werden.
    Close,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Step {
    /// Legt die nächste Karte auf eine Spalte; `row`: für eine neue Reihe, sonst zu Beginn
    DealCard {
        column: usize,
        row: bool,
    },
    /// Die Karte ist angekommen.
    Landed {
        column: usize,
        row: bool,
    },
    FinishStart,
    FinishRow,
    CheckSuit(usize),
    RemoveSuit(usize),
    /// Die oberste Karte einer fertigen Farbe fliegt weg.
    TakeCard(usize),
    CardTaken(usize),
    FinishSuit(usize),
    RepaintAll,
    Flash(Rect),
}

pub struct Engine {
    pub(crate) pictures: Pictures,
    pub(crate) labels: Labels,
    pub(crate) game: Game,
    pub(crate) screen: Surface,
    /// was neu zu zeichnen ist, sobald nichts anderes zu tun ist
    pub(crate) pending: Mask,
    /// das Bild hat sich geändert
    pub(crate) changed: bool,
    pub(crate) rng: Rng,

    pub(crate) drag: Option<Drag>,
    /// Die rechte Taste zeigt diese verdeckte Karte ganz.
    pub(crate) peek: Option<(usize, usize)>,

    pub(crate) inputs: VecDeque<Input>,
    pub(crate) steps: VecDeque<Step>,
    motion: Option<Motion>,
    pub(crate) fireworks: Option<Fireworks>,
    pub(crate) question: Option<(Question, After)>,
    pub(crate) saved_game_exists: bool,
    pub(crate) closed: bool,
    new_size: Option<(i32, i32)>,
    /// Millisekunden; während einer Folge von Flügen der Zeitpunkt, bis zu dem alles geschehen ist
    pub(crate) time: u64,
}

impl Engine {
    /// Kleiner ist der Tisch des Originals nie.
    pub const SMALLEST_WIDTH: i32 = 600;
    pub const SMALLEST_HEIGHT: i32 = 400;

    pub fn new(pictures: Pictures, labels: Labels, settings: Settings) -> Self {
        let mut engine = Self {
            pictures,
            labels,
            game: Game::new(settings.suits, settings.options, settings.statistics),
            screen: Surface::new(0, 0, BLACK),
            pending: Mask::default(),
            changed: true,
            rng: Rng::new(1),
            drag: None,
            peek: None,
            inputs: VecDeque::new(),
            steps: VecDeque::new(),
            motion: None,
            fireworks: None,
            question: None,
            saved_game_exists: false,
            closed: false,
            new_size: None,
            time: 0,
        };
        engine.set_size(Self::SMALLEST_WIDTH, Self::SMALLEST_HEIGHT);
        engine
    }

    // ---- von außen ----

    pub fn input(&mut self, input: Input) {
        self.inputs.push_back(input);
    }

    /// Eine andere Größe des Tisches. Was gerade fliegt, ist dann sofort da.
    pub fn resize(&mut self, width: i32, height: i32) {
        let size = (width.max(1), height.max(1));
        self.new_size = (size != (self.screen.width, self.screen.height)).then_some(size);
    }

    pub fn screen(&self) -> &Surface {
        &self.screen
    }

    /// Hat sich das Bild seit dem letzten Aufruf geändert?
    pub fn take_changed(&mut self) -> bool {
        core::mem::take(&mut self.changed)
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    #[doc(hidden)]
    pub fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    pub fn settings(&self) -> Settings {
        Settings { options: self.game.options, suits: self.game.deck.suits, statistics: self.game.statistics }
    }

    /// Das Fenster darf zu.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Es bewegt sich etwas; das nächste Bild soll bald kommen.
    pub fn is_moving(&self) -> bool {
        self.motion.is_some() || self.fireworks.is_some()
    }

    /// Beginn und Ende des Flugs oder Blinkens, das gerade läuft
    pub fn motion(&self) -> Option<(u64, u64)> {
        self.motion.as_ref().map(|motion| (motion.start, motion.end()))
    }

    /// Andere Texte im Bild. Das Spiel bemerkt davon nichts.
    pub fn set_labels(&mut self, labels: Labels) {
        self.labels = labels;
        self.repaint(self.game.score_box_rect());
    }

    /// Lässt die Zeit bis `now` vergehen: beendet, was fertig ist, und verarbeitet die Eingaben.
    pub fn advance(&mut self, now: u64, host: &mut dyn Host) {
        let now = now.max(self.time);
        loop {
            if let Some(motion) = &self.motion {
                if now < motion.end() && self.new_size.is_none() {
                    self.show_motion(now);
                    return;
                }
                self.time = motion.end().min(now);
                self.finish_motion();
            } else if let Some((width, height)) =
                self.new_size.take_if(|_| self.question.is_some() || self.steps.is_empty())
            {
                self.time = now;
                self.set_size(width, height);
            } else if self.question.is_some() {
                self.time = now;
                break;
            } else if let Some(step) = self.steps.pop_front() {
                self.run(step, host);
            } else {
                self.time = now;
                self.update();
                let Some(input) = self.inputs.pop_front() else { break };
                self.handle(input, host);
            }
        }
        self.update();
        if self.fireworks.as_ref().is_some_and(|fireworks| now > fireworks.last) {
            self.fireworks_frame(now);
        }
    }

    fn handle(&mut self, input: Input, host: &mut dyn Host) {
        match input {
            Input::Start => self.start(host),
            Input::LeftDown(x, y) => self.left_down(x, y, host),
            Input::Drag(x, y) => self.dragged(x, y),
            Input::LeftUp(x, y) => self.left_up(x, y, host),
            Input::CancelDrag => self.cancel_drag(),
            Input::RightDown(x, y) => self.right_down(x, y),
            Input::RightUp => self.right_up(),
            Input::Command(command) => self.command(command, host),
            Input::Close => self.close(host),
        }
    }

    // ---- zeichnen ----

    /// Zeichnet sofort, ohne auf die nächste Erneuerung zu warten.
    pub(crate) fn draw_now(&mut self, draw: impl FnOnce(&Painter<'_>, &mut Canvas<'_>)) {
        let painter = Painter { pictures: &self.pictures, labels: &self.labels, game: &self.game };
        draw(&painter, &mut self.screen.canvas());
        self.changed = true;
    }

    pub(crate) fn painter(&self) -> Painter<'_> {
        Painter { pictures: &self.pictures, labels: &self.labels, game: &self.game }
    }

    /// Dieser Teil des Tisches ist veraltet.
    pub(crate) fn repaint(&mut self, area: Rect) {
        self.pending.mark(area);
    }

    pub(crate) fn repaint_all(&mut self) {
        self.pending.mark(self.screen.bounds());
    }

    /// Zeichnet jetzt neu, was veraltet ist, und nur das.
    pub(crate) fn update(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let mut canvas = Canvas::clipped(&mut self.screen, &self.pending);
        if let Some(fireworks) = &self.fireworks {
            canvas.copy(0, 0, &fireworks.picture);
        } else {
            Painter { pictures: &self.pictures, labels: &self.labels, game: &self.game }.table(&mut canvas);
        }
        drop(canvas);
        self.pending.clear();
        self.changed = true;
    }

    fn set_size(&mut self, width: i32, height: i32) {
        self.cancel_drag();
        self.peek = None;
        self.game.set_size(width, height);
        self.game.fit_columns();
        self.screen = Surface::new(width, height, BLACK);
        self.pending = Mask::new(width, height);
        self.repaint_all();
        if self.fireworks.take().is_some() {
            self.start_fireworks();
        }
        self.changed = true;
    }

    // ---- was Zeit braucht ----

    fn begin(&mut self, kind: Kind) {
        self.motion = Some(Motion { kind, start: self.time });
    }

    fn show_motion(&mut self, now: u64) {
        let Some(Motion { kind: Kind::Flight { moving, from, to, .. }, start }) = &mut self.motion else { return };
        let (left, top) = flight_position(from, to, now - *start);
        moving.move_to(&mut self.screen, left, top);
        self.changed = true;
    }

    fn finish_motion(&mut self) {
        match self.motion.take().map(|motion| motion.kind) {
            Some(Kind::Flight { mut moving, from, to, dealt }) => {
                moving.move_to(&mut self.screen, to.left, to.top);
                if dealt {
                    self.repaint(from);
                }
            }
            Some(Kind::Flash(area)) => self.screen.canvas().invert(area),
            None => {}
        }
        self.changed = true;
    }

    fn fly_dealt_card(&mut self, column: usize) {
        let index = self.game.count(column) - 1;
        let before = crate::deck::CARDS - self.game.deck.next + 1; // die Karte ist schon aus dem Stapel
        let left = self.game.stock_stack_x(before.div_ceil(COLUMNS) as i32 - 1);
        let from = Rect::sized(left, self.game.bottom_row_y(), CARD_WIDTH, CARD_HEIGHT);
        let painter = self.painter();
        let moving = Moving::new(painter.single_card(column, index), painter.behind_stock_card(before), from);
        let to = self.game.card_rect(column, index);
        self.begin(Kind::Flight { moving, from, to, dealt: true });
    }

    fn fly_removed_card(&mut self, column: usize) {
        let index = self.game.count(column) - 1;
        let from = self.game.card_rect(column, index);
        let left = self.game.foundation_x(self.game.completed_count() - 1);
        let to = Rect::sized(left, self.game.bottom_row_y(), CARD_WIDTH, CARD_HEIGHT);
        let painter = self.painter();
        let moving = Moving::new(painter.single_card(column, index), painter.behind_cards(column, index), from);
        self.begin(Kind::Flight { moving, from, to, dealt: false });
    }

    // ---- die Schritte ----

    /// Diese Schritte kommen als Nächstes, vor allen, die schon warten.
    pub(crate) fn next_steps(&mut self, steps: impl DoubleEndedIterator<Item = Step>) {
        steps.rev().for_each(|step| self.steps.push_front(step));
    }

    pub(crate) fn play(&self, sound: Sound, host: &mut dyn Host) {
        if self.game.options.sound {
            host.play(sound);
        }
    }

    fn run(&mut self, step: Step, host: &mut dyn Host) {
        let animate = self.game.options.animate;
        match step {
            Step::DealCard { column, row } => {
                self.game.lay_next_card(column, true);
                if animate {
                    self.fly_dealt_card(column);
                    self.next_steps([Step::Landed { column, row }].into_iter());
                } else if row {
                    let index = self.game.count(column) - 1;
                    self.draw_now(|painter, canvas| painter.card_in_place(canvas, column, index));
                }
            }
            Step::Landed { column, row } => {
                self.play(Sound::Card, host);
                if row && self.game.gap < 0 {
                    // das Bild hat die Nachbarn verdeckt
                    self.repaint(self.game.card_rect(column, self.game.count(column) - 1));
                    self.update();
                }
            }
            Step::FinishStart => self.game.cards_left = (FACE_DOWN_DEALT + COLUMNS) as i32,
            Step::FinishRow => {
                self.game.rows_dealt += 1;
                self.game.cards_left += COLUMNS as i32;
                self.game.forget_hints();
                self.game.undo.clear();
                self.fit_columns();
            }
            Step::CheckSuit(column) => {
                if self.game.is_complete_suit(column) {
                    self.next_steps([Step::RemoveSuit(column), Step::RepaintAll].into_iter());
                }
            }
            Step::RemoveSuit(column) => {
                self.update();
                let last = self.game.count(column) - 1;
                self.game.complete_suit(self.game.card(column, last).suit);
                if animate {
                    let cards = core::iter::repeat_n(Step::TakeCard(column), RANKS);
                    self.next_steps(cards.chain([Step::FinishSuit(column)]).collect::<Vec<_>>().into_iter());
                } else {
                    let first = last + 1 - RANKS;
                    self.repaint(self.game.tail_rect(column, first));
                    self.game.columns[column].cards.truncate(first);
                    self.play(Sound::Card, host);
                    self.next_steps([Step::FinishSuit(column)].into_iter());
                }
            }
            Step::TakeCard(column) => {
                self.fly_removed_card(column);
                self.next_steps([Step::CardTaken(column)].into_iter());
            }
            Step::CardTaken(column) => {
                self.game.columns[column].cards.pop();
                self.play(Sound::Card, host);
            }
            Step::FinishSuit(column) => {
                self.game.score_suit();
                self.fit_columns();
                if !animate {
                    let place = self.game.completed_count() - 1;
                    self.draw_now(|painter, canvas| painter.foundation(canvas, place, 0, 0));
                }
                if self.game.turn_last_card(column) {
                    self.repaint(self.game.tail_rect(column, self.game.count(column) - 1));
                }
                self.repaint(self.game.score_box_rect());
                self.update();
                if self.game.cards_left <= 0 {
                    self.win(host);
                }
            }
            Step::RepaintAll => {
                self.repaint_all();
                self.update();
            }
            Step::Flash(area) => {
                self.screen.canvas().invert(area);
                self.changed = true;
                self.begin(Kind::Flash(area));
            }
        }
    }

    // ---- austeilen ----

    pub(crate) fn start_game(&mut self, seed: u32, host: &mut dyn Host) {
        if !self.game.over {
            self.record_result(false, host);
        }
        self.game.shuffle(seed, &mut self.rng);
        self.repaint_all();
        self.update(); // der leere Tisch
        for i in 0..FACE_DOWN_DEALT {
            self.game.lay_next_card(i % COLUMNS, false);
        }
        self.repaint_all();
        if self.game.options.animate {
            self.update();
        }
        let cards = (0..COLUMNS).map(|column| Step::DealCard { column, row: false });
        self.steps.extend(cards.chain([Step::FinishStart]));
    }

    pub(crate) fn deal_row(&mut self, host: &mut dyn Host) {
        if self.game.rows_dealt >= ROWS_MAX {
            return;
        }
        if self.game.any_empty() {
            self.ask(Question::EmptyColumn, After::Nothing);
            return;
        }
        if !self.game.options.animate {
            self.play(Sound::Card, host);
            self.repaint(self.game.stock_rect());
        }
        let cards = (0..COLUMNS).map(|column| Step::DealCard { column, row: true });
        self.steps.extend(cards.chain([Step::FinishRow]).chain((0..COLUMNS).map(Step::CheckSuit)));
    }

    // ---- Züge ----

    /// Passt die Abstände an und zeichnet jede geänderte Spalte neu.
    pub(crate) fn fit_columns(&mut self) -> bool {
        let changed = self.game.fit_columns();
        for &column in &changed {
            let left = self.game.column_x(column);
            self.repaint(Rect::new(left, 0, left + CARD_WIDTH, self.game.height));
        }
        !changed.is_empty()
    }

    /// Die Karte, auf die etwas gelegt wird
    fn target_index(&self, column: usize) -> usize {
        self.game.count(column).saturating_sub(1)
    }

    fn after_move(&mut self, to: usize, target: usize) {
        self.repaint(self.game.tail_rect(to, target));
        if self.fit_columns() {
            let column = self.game.tail_rect(to, target);
            self.repaint(Rect::new(column.left, 0, column.right, self.game.bottom_row_y()));
        }
        self.draw_now(|painter, canvas| painter.score_box(canvas, 0, 0));
    }

    pub(crate) fn move_cards(&mut self, from: usize, index: usize, to: usize) {
        let target = self.target_index(to);
        if index > 0 && !self.game.is_face_up(from, index - 1) {
            self.repaint(self.game.tail_rect(from, index));
        }
        if self.game.move_cards(from, index, to) {
            self.repaint(self.game.tail_rect(from, self.game.count(from) - 1));
        }
        self.after_move(to, target);
    }

    pub(crate) fn undo(&mut self) {
        let Some(entry) = self.game.undo.pop_back() else { return };
        let target = self.target_index(entry.from);
        self.repaint(self.game.tail_rect(entry.to, entry.index));
        self.game.move_back(entry);
        self.after_move(entry.from, target);
    }

    pub(crate) fn show_hint(&mut self, host: &mut dyn Host) {
        let Some(hint) = self.game.next_hint() else {
            self.play(Sound::NoHint, host);
            return;
        };
        self.play(Sound::Hint, host);
        let from = self.game.tail_rect(hint.from, hint.from_index);
        let to = self.game.tail_rect(hint.to, hint.to_index.unwrap_or(0));
        self.steps.extend([Step::Flash(from), Step::Flash(to)]);
    }

    // ---- das Ende ----

    fn win(&mut self, host: &mut dyn Host) {
        self.game.over = true;
        self.record_result(true, host);
        self.start_fireworks();
        self.play(Sound::Won, host);
        self.ask(Question::GameOver, After::Nothing);
    }

    fn start_fireworks(&mut self) {
        let painter = self.painter();
        let table = Surface::drawn(self.screen.width, self.screen.height, |canvas| painter.table(canvas));
        self.fireworks = Some(Fireworks::new(table, self.time, &mut self.rng));
    }

    fn fireworks_frame(&mut self, now: u64) {
        let Some(fireworks) = &mut self.fireworks else { return };
        let area = fireworks.frame(now, &mut self.rng, &self.labels.won);
        self.screen.copy_area(&fireworks.picture, area);
        self.changed = true;
    }

    pub(crate) fn stop_fireworks(&mut self) {
        if self.fireworks.take().is_some() {
            self.repaint_all();
            self.update();
        }
    }

    pub(crate) fn record_result(&mut self, won: bool, host: &mut dyn Host) {
        if self.game.record_result(won) {
            host.save_settings(&self.settings());
        }
    }

    // ---- für Tests ----

    /// Ein fertiger Tisch statt eines ausgeteilten; danach wird alles neu gezeichnet.
    #[doc(hidden)]
    pub fn table_was_set(&mut self) {
        self.game.over = false;
        self.game.forget_hints();
        self.game.undo.clear();
        self.fit_columns();
        self.repaint_all();
    }

    #[doc(hidden)]
    pub fn paint_over(&mut self, color: u32, areas: &[Rect]) {
        self.screen.pixels.fill(color);
        areas.iter().for_each(|&area| self.repaint(area));
    }
}
