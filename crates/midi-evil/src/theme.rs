use eframe::egui::{self, Color32, FontId, RichText, Stroke, TextStyle};

use crate::layout::{Layout, MOUSE_TARGET};

pub const BACKGROUND: Color32 = Color32::from_rgb(19, 17, 25);
pub const PANEL: Color32 = Color32::from_rgb(30, 26, 38);
pub const RAISED: Color32 = Color32::from_rgb(43, 36, 53);
/// Around panels and buttons, which are known without it.
pub const BORDER: Color32 = Color32::from_rgb(68, 57, 79);
/// Around a control known only by its outline: a text field, a switch, a knob, a slider, a pad.
pub const CONTROL_OUTLINE: Color32 = Color32::from_rgb(124, 110, 138);
pub const TEXT: Color32 = Color32::from_rgb(238, 231, 215);
pub const MUTED: Color32 = Color32::from_rgb(164, 153, 177);
pub const IVORY: Color32 = Color32::from_rgb(249, 226, 159);
/// For shapes, notes and outlines; words are [`RED_TEXT`].
pub const RED: Color32 = Color32::from_rgb(216, 73, 91);
/// [`RED`] light enough to read as words.
pub const RED_TEXT: Color32 = Color32::from_rgb(238, 112, 126);
pub const GREEN: Color32 = Color32::from_rgb(131, 194, 161);
pub const PURPLE: Color32 = Color32::from_rgb(166, 128, 208);
/// Words on a note, a lit pad or a held key.
pub const INK: Color32 = Color32::from_rgb(8, 7, 11);

/// The four sizes of text there are. A caption is the least that is read with ease, and nothing is
/// written smaller.
pub const CAPTION: f32 = 11.0;
pub const BODY: f32 = 13.0;
pub const TITLE: f32 = 16.0;
pub const DISPLAY: f32 = 21.0;

/// One line of painted words, cut with "…" where they are longer than `width`.
pub fn cut_to_fit(
    painter: &egui::Painter,
    words: String,
    font: FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut line = egui::text::LayoutJob::simple_singleline(words, font, color);
    line.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    painter.layout_job(line)
}

pub fn install(context: &egui::Context) {
    let mut style = (*context.style_of(egui::Theme::Dark)).clone();
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = BACKGROUND;
    visuals.faint_bg_color = RAISED;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = Color32::from_rgb(91, 55, 88);
    visuals.selection.stroke = Stroke::new(1.0, IVORY);
    visuals.hyperlink_color = IVORY;
    visuals.warn_fg_color = IVORY;
    visuals.error_fg_color = RED_TEXT;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = 5.into();
    visuals.menu_corner_radius = 3.into();
    visuals.slider_trailing_fill = true;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = 3.into();
        widget.fg_stroke = Stroke::new(1.0, TEXT);
        widget.bg_stroke = Stroke::new(1.0, BORDER);
    }
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.bg_fill = RAISED;
    visuals.widgets.inactive.weak_bg_fill = RAISED;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(65, 48, 73);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(65, 48, 73);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, PURPLE);
    visuals.widgets.active.bg_fill = Color32::from_rgb(105, 49, 70);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(105, 49, 70);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, RED);
    visuals.widgets.open.bg_fill = RAISED;
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.interact_size.y = MOUSE_TARGET;
    style.spacing.slider_width = 110.0;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(BODY));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(BODY));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(CAPTION));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(BODY));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(TITLE));
    context.set_theme(egui::Theme::Dark);
    context.set_style_of(egui::Theme::Dark, style);
}

/// Sizes every button, field and list for `layout`'s pointer.
pub fn size_for(context: &egui::Context, layout: Layout) {
    context.style_mut_of(egui::Theme::Dark, |style| {
        style.spacing.interact_size.y = layout.target();
        style.spacing.interact_size.x = style.spacing.interact_size.x.max(layout.target());
    });
}

pub fn panel() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .inner_margin(12)
        .stroke(Stroke::new(1.0, BORDER))
}

/// Text on one line from `left_center`, cut short with a mark where it is wider than `width`.
pub fn text_within(
    painter: &egui::Painter,
    width: f32,
    left_center: egui::Pos2,
    text: &str,
    font: egui::FontId,
    color: Color32,
) {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = painter.layout_job(job);
    let at = left_center - egui::vec2(0.0, galley.size().y / 2.0);
    painter.galley(at, galley, color);
}

pub fn label(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(CAPTION).strong().color(MUTED));
}

pub fn section(ui: &mut egui::Ui, title: &str, accent: Color32, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(4)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 1.0).max(0.0));
            ui.label(
                RichText::new(title)
                    .size(CAPTION)
                    .strong()
                    .color(text_color(accent)),
            );
            ui.separator();
            body(ui);
        });
}

pub fn track_color(index: usize) -> Color32 {
    [
        RED,
        PURPLE,
        IVORY,
        GREEN,
        Color32::from_rgb(111, 166, 199),
        Color32::from_rgb(212, 146, 110),
    ][index % 6]
}

/// A colour of the palette as words are written in it: the same hue, light enough to read on a
/// panel, a raised surface and the background.
pub fn text_color(color: Color32) -> Color32 {
    if color == RED { RED_TEXT } else { color }
}

/// The colour for words on a painted surface: whichever of [`TEXT`] and [`INK`] reads better.
pub fn words_on(fill: Color32) -> Color32 {
    if contrast(TEXT, fill) >= contrast(INK, fill) {
        TEXT
    } else {
        INK
    }
}

/// Paints the outline a text field is known by. egui draws a field's with the stroke it draws a
/// button's with, which may be fainter; a field with focus or under the pointer keeps egui's.
pub fn outline_field(ui: &egui::Ui, field: &egui::Response) {
    if !field.has_focus() && !field.hovered() && ui.is_rect_visible(field.rect) {
        ui.painter().rect_stroke(
            field.rect,
            3,
            Stroke::new(1.0, CONTROL_OUTLINE),
            egui::StrokeKind::Inside,
        );
    }
}

/// How far apart two opaque colours are in lightness, from 1 to 21, as WCAG 2.2 counts it.
pub fn contrast(one: Color32, other: Color32) -> f32 {
    let luminance = |color: Color32| {
        let linear = egui::Rgba::from(color);
        0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[cfg(test)]
mod tests;
