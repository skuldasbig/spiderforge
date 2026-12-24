//! Farben und Rahmen, angelehnt an Windows XP.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    emath::GuiRounding as _,
};

pub const FACE: Color32 = Color32::from_rgb(0xEC, 0xE9, 0xD8);
pub const SHADOW: Color32 = Color32::from_rgb(0xAC, 0xA8, 0x99);
pub const HIGHLIGHT: Color32 = Color32::from_rgb(0x31, 0x6A, 0xC5);
const BUTTON: Color32 = Color32::from_rgb(0xF6, 0xF5, 0xF0);
const BUTTON_BORDER: Color32 = Color32::from_rgb(0x00, 0x3C, 0x74);

const TITLE: Color32 = Color32::from_rgb(0x00, 0x54, 0xE3);
const TITLE_HEIGHT: f32 = 24.0;

pub const TEXT: FontId = FontId::proportional(12.0);

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.panel_fill = FACE;
        v.window_fill = FACE;
        v.window_corner_radius = CornerRadius::ZERO;
        v.menu_corner_radius = CornerRadius::ZERO;
        v.window_stroke = Stroke::new(1.0, SHADOW);
        v.override_text_color = Some(Color32::BLACK);
        v.selection.bg_fill = HIGHLIGHT;
        v.hyperlink_color = HIGHLIGHT;
        for (widget, fill) in [
            (&mut v.widgets.inactive, BUTTON),
            (&mut v.widgets.hovered, Color32::from_rgb(0xFF, 0xF3, 0xCE)),
            (&mut v.widgets.active, Color32::from_rgb(0xE2, 0xE0, 0xD5)),
            (&mut v.widgets.open, FACE),
        ] {
            widget.weak_bg_fill = fill;
            widget.bg_fill = Color32::WHITE;
            widget.bg_stroke = Stroke::new(1.0, BUTTON_BORDER);
            widget.corner_radius = CornerRadius::same(3);
            widget.expansion = 0.0;
        }
        for font in style.text_styles.values_mut() {
            font.size = TEXT.size;
        }
        style.spacing.item_spacing = Vec2::new(6.0, 2.0);
        style.spacing.icon_width = 12.0;
        style.spacing.icon_width_inner = 6.0;
        style.spacing.icon_spacing = 4.0;
        style.spacing.interact_size.y = 18.0;
        style.interaction.selectable_labels = false;
    });
}

/// Ein Dialog über dem gesperrten Spiel. `true`: das Kreuz oben rechts wurde angeklickt.
/// `aside`: unten rechts statt in der Mitte, damit das Feuerwerk zu sehen ist
pub fn dialog(ctx: &egui::Context, title: &str, size: Vec2, aside: bool, content: impl FnOnce(&mut Ui, Rect)) -> bool {
    let frame = egui::Frame::new().fill(FACE).stroke(Stroke::new(3.0, TITLE)).inner_margin(Margin::ZERO);
    let id = egui::Id::unique(("dialog", title));
    let mut shown = egui::Modal::new(id).backdrop_color(Color32::TRANSPARENT).frame(frame);
    if aside {
        shown = shown.area(egui::Modal::default_area(id).anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -10.0)));
    }
    shown
        .show(ctx, |ui| {
            let (all, whole) = ui.allocate_exact_size(size + Vec2::new(0.0, TITLE_HEIGHT), Sense::hover());
            whole.widget_info(|| WidgetInfo::labeled(Role::Dialog, true, title)); // für Vorleseprogramme und Tests
            let bar = Rect::from_min_size(all.min, Vec2::new(size.x, TITLE_HEIGHT));
            ui.painter().rect_filled(bar, 0.0, TITLE);
            bold(ui, bar.left_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, title, Color32::WHITE);
            let cross = Rect::from_center_size(bar.right_center() - Vec2::new(13.0, 0.0), Vec2::splat(16.0));
            let response = ui.interact(cross, ui.scope_id().with("cross"), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "×"));
            let red = Color32::from_rgb(0xE0, 0x43, if response.hovered() { 0x43 } else { 0x1E });
            ui.painter().rect(cross, 3.0, red, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            let inner = cross.shrink(4.5);
            for (from, to) in [(inner.left_top(), inner.right_bottom()), (inner.right_top(), inner.left_bottom())] {
                ui.painter().line_segment([from, to], Stroke::new(1.5, Color32::WHITE));
            }
            let place = Rect::from_min_size(bar.left_bottom(), size);
            content(ui, place);
            response.clicked()
        })
        .inner
}

/// Fette Schrift gibt es in den Schriften von `egui` nicht: zweimal, um einen Bildpunkt versetzt.
pub fn bold(ui: &Ui, at: egui::Pos2, anchor: Align2, text: &str, color: Color32) -> Rect {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), TEXT, color);
    // erst runden, sonst fällt der Versatz je nach Lage weg
    let corner = anchor.anchor_size(at, galley.size()).min.round_to_pixels(ui.pixels_per_point());
    let area = Rect::from_min_size(corner, galley.size());
    ui.painter().galley(corner + Vec2::new(1.0 / ui.pixels_per_point(), 0.0), galley.clone(), color);
    ui.painter().galley(corner, galley, color);
    area
}
