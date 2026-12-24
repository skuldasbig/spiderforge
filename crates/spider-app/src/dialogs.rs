//! Rückfragen und Dialoge.

use crate::language::Texts;
use crate::style;
use eframe::egui::{
    self, Align2, Button, Checkbox, Color32, Context, Galley, Key, Modifiers, Pos2, RadioButton, Rect, Stroke,
    StrokeKind, TextureHandle, Ui, Vec2,
};
use spider_engine::{Answer, Game, LEVELS, Options, Question};
use std::sync::Arc;

/// mindestens; längere Texte machen alle Knöpfe des Dialogs breiter
const BUTTON_SIZE: Vec2 = Vec2::new(75.0, 23.0);
const BUTTON_GAP: f32 = 8.0;
const LINE: f32 = 19.0;

/// Ein offener Dialog und was der Spieler darin gerade eingestellt hat
pub struct Open {
    pub question: Question,
    suits: u8,
    options: Options,
    level: usize,
}

impl Open {
    pub fn new(question: Question, game: &Game) -> Self {
        Self { question, suits: game.deck.suits, options: game.options, level: game.level() }
    }
}

/// Die Knöpfe unten in der Mitte
fn buttons(ui: &mut Ui, place: Rect, buttons: &[(&str, Answer)], answer: &mut Option<Answer>) {
    let text_width =
        |text: &str| ui.painter().layout_no_wrap(text.to_owned(), style::TEXT, Color32::BLACK).size().x.ceil();
    let longest = buttons.iter().map(|(text, _)| text_width(text)).fold(0.0, f32::max);
    let size = Vec2::new(BUTTON_SIZE.x.max(longest + 20.0), BUTTON_SIZE.y);
    let width = buttons.len() as f32 * (size.x + BUTTON_GAP) - BUTTON_GAP;
    let mut corner = Pos2::new((place.center().x - width / 2.0).round(), place.bottom() - BUTTON_SIZE.y - 10.0);
    for (text, meaning) in buttons {
        if ui.put(Rect::from_min_size(corner, size), Button::new(*text)).clicked() {
            *answer = Some(*meaning);
        }
        corner.x += size.x + BUTTON_GAP;
    }
}

/// Text, den auch Vorleseprogramme und Tests finden
fn label(ui: &mut Ui, at: Pos2, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), style::TEXT, Color32::BLACK);
    ui.put(Rect::from_min_size(at, galley.size()), egui::Label::new(text).extend());
}

fn right_label(ui: &mut Ui, at: Pos2, text: &str) {
    let width = ui.painter().layout_no_wrap(text.to_owned(), style::TEXT, Color32::BLACK).size().x;
    label(ui, at - Vec2::new(width, 0.0), text);
}

/// Eine Rückfrage mit Text. Die Eingabetaste wählt wie im Original die vorsichtigste Antwort, Esc auch.
fn message(ctx: &Context, title: &str, text: &str, choices: &[(&str, Answer)]) -> Option<Answer> {
    const WIDTH: f32 = 290.0;
    let galley: Arc<Galley> = ctx.fonts_mut(|fonts| fonts.layout(text.to_owned(), style::TEXT, Color32::BLACK, WIDTH));
    let size = Vec2::new(WIDTH + 40.0, galley.size().y + 78.0);
    let mut answer = None;
    let closed = style::dialog(ctx, title, size, false, |ui, place| {
        let area = Rect::from_min_size(place.min + Vec2::new(20.0, 20.0), Vec2::new(WIDTH, galley.size().y));
        ui.put(area, egui::Label::new(text).wrap());
        buttons(ui, place, choices, &mut answer);
    });
    let careful = choices.last().map(|(_, answer)| *answer);
    answer.or(if closed || pressed(ctx, Key::Enter) || pressed(ctx, Key::Escape) { careful } else { None })
}

fn pressed(ctx: &Context, key: Key) -> bool {
    ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key))
}

/// Zeigt den offenen Dialog, bis der Spieler antwortet.
pub fn show(ctx: &Context, open: &mut Open, texts: &Texts, game: &Game, about: &TextureHandle) -> Option<Answer> {
    let yes_no = [(texts.yes, Answer::Yes), (texts.no, Answer::No)];
    let ask = |text: &str| message(ctx, texts.title, text, &yes_no);
    let tell = |text: &str| message(ctx, texts.title, text, &[(texts.ok, Answer::Yes)]);
    match open.question {
        Question::NewGame => ask(texts.ask_new_game),
        Question::Restart => ask(texts.ask_restart),
        Question::Overwrite => ask(texts.ask_overwrite),
        Question::Open => ask(texts.ask_open),
        Question::ResetStatistics => ask(texts.ask_reset),
        Question::SaveFirst => {
            message(ctx, texts.title, texts.ask_save, &[yes_no[0], yes_no[1], (texts.cancel, Answer::Cancel)])
        }
        Question::EmptyColumn => tell(texts.empty_column),
        Question::SaveFailed => tell(texts.save_failed),
        Question::OpenFailed => tell(texts.open_failed),
        Question::Difficulty => difficulty(ctx, open, texts),
        Question::Options => options(ctx, open, texts),
        Question::Statistics => statistics(ctx, open, texts, game),
        Question::About => about_dialog(ctx, texts, about),
        Question::Help => help(ctx, texts),
        Question::GameOver => game_over(ctx, texts),
    }
}

/// Ein Dialog mit OK und Abbrechen; die Eingabetaste ist OK, Esc und das Kreuz sind Abbrechen.
fn form(
    ctx: &Context,
    title: &str,
    size: Vec2,
    texts: &Texts,
    content: impl FnOnce(&mut Ui, Pos2) -> Answer,
) -> Option<Answer> {
    let (mut answer, mut ok) = (None, Answer::Cancel);
    let closed = style::dialog(ctx, title, size, false, |ui, place| {
        ok = content(ui, place.min);
        buttons(ui, place, &[(texts.ok, ok), (texts.cancel, Answer::Cancel)], &mut answer);
    });
    let cancel = closed || pressed(ctx, Key::Escape);
    answer.or(cancel.then_some(Answer::Cancel)).or_else(|| pressed(ctx, Key::Enter).then_some(ok))
}

/// `ui.put` setzt sonst in die Mitte.
fn left<W: egui::Widget>(widget: W) -> impl egui::Widget {
    move |ui: &mut Ui| {
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.with_layout(layout, |ui| ui.add(widget)).inner
    }
}

fn row(origin: Pos2, x: f32, y: f32, width: f32) -> Rect {
    Rect::from_min_size(origin + Vec2::new(x, y), Vec2::new(width, LINE))
}

fn difficulty(ctx: &Context, open: &mut Open, texts: &Texts) -> Option<Answer> {
    form(ctx, texts.difficulty_title, Vec2::new(290.0, 140.0), texts, |ui, origin| {
        label(ui, origin + Vec2::new(16.0, 14.0), texts.difficulty_prompt);
        for (n, (suits, text)) in [1, 2, 4].into_iter().zip(texts.difficulty_choices).enumerate() {
            let place = row(origin, 28.0, 38.0 + (LINE + 2.0) * n as f32, 240.0);
            if ui.put(place, left(RadioButton::new(open.suits == suits, text))).clicked() {
                open.suits = suits;
            }
        }
        Answer::Suits(open.suits)
    })
}

fn options(ctx: &Context, open: &mut Open, texts: &Texts) -> Option<Answer> {
    form(ctx, texts.options_title, Vec2::new(310.0, 184.0), texts, |ui, origin| {
        let o = &mut open.options;
        let values = [
            &mut o.animate,
            &mut o.save_on_exit,
            &mut o.load_at_start,
            &mut o.ask_before_saving,
            &mut o.ask_before_opening,
            &mut o.sound,
        ];
        for (n, (value, text)) in values.into_iter().zip(texts.option_names).enumerate() {
            ui.put(row(origin, 16.0, 12.0 + (LINE + 2.0) * n as f32, 280.0), left(Checkbox::new(value, text)));
        }
        Answer::Options(open.options)
    })
}

/// Ein Rahmen, dessen Oberkante die Überschrift unterbricht
fn group(ui: &mut Ui, place: Rect, title: &str) {
    let frame = Rect::from_min_max(place.min + Vec2::new(0.0, 6.0), place.max);
    ui.painter().rect_stroke(frame, 4.0, Stroke::new(1.0, style::SHADOW), StrokeKind::Inside);
    let at = place.min + Vec2::new(8.0, -1.0);
    let size = ui.painter().layout_no_wrap(title.to_owned(), style::TEXT, Color32::BLACK).size();
    ui.painter().rect_filled(Rect::from_min_size(at, size).expand2(Vec2::new(2.0, 0.0)), 0.0, style::FACE);
    label(ui, at, title);
}

fn statistics(ctx: &Context, open: &mut Open, texts: &Texts, game: &Game) -> Option<Answer> {
    let mut answer = None;
    let closed = style::dialog(ctx, texts.statistics_title, Vec2::new(250.0, 306.0), false, |ui, place| {
        let origin = place.min;
        for level in 0..LEVELS {
            let tab = Rect::from_min_size(origin + Vec2::new(12.0 + 76.0 * level as f32, 10.0), Vec2::new(74.0, 21.0));
            if ui.put(tab, Button::selectable(open.level == level, texts.levels[level])).clicked() {
                open.level = level;
            }
        }
        let s = &game.statistics[open.level];
        let wide = |y: f32, height: f32| Rect::from_min_size(origin + Vec2::new(12.0, y), Vec2::new(226.0, height));
        group(ui, wide(40.0, 40.0), texts.high_score);
        group(ui, wide(88.0, 78.0), texts.percentage);
        group(ui, wide(174.0, 80.0), texts.streaks);
        let current = format!("{} {}", s.streak, if s.winning { texts.current_wins } else { texts.current_losses });
        for (y, name, value) in [
            (56.0, "", s.high_score.to_string()),
            (104.0, texts.wins, s.wins.to_string()),
            (104.0 + LINE, texts.losses, s.losses.to_string()),
            (104.0 + 2.0 * LINE, texts.win_rate, format!("{} %", s.win_rate())),
            (191.0, texts.most_wins, s.most_wins.to_string()),
            (191.0 + LINE, texts.most_losses, s.most_losses.to_string()),
            (191.0 + 2.0 * LINE, texts.current, current),
        ] {
            if !name.is_empty() {
                label(ui, origin + Vec2::new(24.0, y), name);
            }
            right_label(ui, origin + Vec2::new(226.0, y), &value);
        }
        buttons(ui, place, &[(texts.ok, Answer::Yes), (texts.reset, Answer::Reset)], &mut answer);
    });
    let done = closed || pressed(ctx, Key::Enter) || pressed(ctx, Key::Escape);
    answer.or(done.then_some(Answer::Yes))
}

fn about_dialog(ctx: &Context, texts: &Texts, about: &TextureHandle) -> Option<Answer> {
    let picture = about.resolution_vec2();
    let mut answer = None;
    let closed = style::dialog(ctx, texts.about_title, picture + Vec2::new(20.0, 56.0), false, |ui, place| {
        let area = Rect::from_min_size(place.min + Vec2::splat(10.0), picture);
        let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        ui.painter().image(about.id(), area, whole, Color32::WHITE);
        for (n, line) in texts.about_lines.iter().enumerate() {
            label(ui, place.min + Vec2::new(25.0, 110.0 + LINE * n as f32), line);
        }
        buttons(ui, place, &[(texts.ok, Answer::Yes)], &mut answer);
    });
    let done = closed || pressed(ctx, Key::Enter) || pressed(ctx, Key::Escape);
    answer.or(done.then_some(Answer::Yes))
}

fn help(ctx: &Context, texts: &Texts) -> Option<Answer> {
    const GAP: f32 = 10.0;
    // auf einem Handy schmaler
    let width = 420f32.min(ctx.content_rect().width() - 48.0);
    let height = |text: &&str| {
        ctx.fonts_mut(|fonts| fonts.layout((*text).to_owned(), style::TEXT, Color32::BLACK, width)).size().y
    };
    let heights: Vec<f32> = texts.help_lines.iter().map(height).collect();
    let size = Vec2::new(width + 32.0, heights.iter().map(|height| height + GAP).sum::<f32>() + 54.0);
    let mut answer = None;
    let closed = style::dialog(ctx, texts.help_title, size, false, |ui, place| {
        let mut corner = place.min + Vec2::new(16.0, 14.0);
        for (text, height) in texts.help_lines.iter().zip(&heights) {
            let area = Rect::from_min_size(corner, Vec2::new(width, *height));
            let lines = egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min));
            ui.scope_builder(lines, |ui| ui.add(egui::Label::new(*text).wrap()));
            corner.y += height + GAP;
        }
        buttons(ui, place, &[(texts.ok, Answer::Yes)], &mut answer);
    });
    let done = closed || pressed(ctx, Key::Enter) || pressed(ctx, Key::Escape);
    answer.or(done.then_some(Answer::Yes))
}

fn game_over(ctx: &Context, texts: &Texts) -> Option<Answer> {
    let mut answer = None;
    let closed = style::dialog(ctx, texts.game_over_title, Vec2::new(250.0, 96.0), true, |ui, place| {
        for (n, line) in texts.game_over.iter().enumerate() {
            let at = place.center_top() + Vec2::new(0.0, 14.0 + LINE * n as f32);
            let width = ui.painter().layout_no_wrap((*line).to_owned(), style::TEXT, Color32::BLACK).size().x;
            label(ui, Align2::CENTER_TOP.anchor_size(at, Vec2::new(width, 0.0)).min, line);
        }
        buttons(ui, place, &[(texts.yes, Answer::Yes), (texts.no, Answer::No)], &mut answer);
    });
    if pressed(ctx, Key::Enter) {
        return Some(Answer::Yes);
    }
    answer.or((closed || pressed(ctx, Key::Escape)).then_some(Answer::No))
}
