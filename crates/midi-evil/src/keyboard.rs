//! Performance-page input and drawing. Audio lives in `live_player`.
use std::collections::BTreeSet;

use eframe::egui::{
    self, Align2, Color32, EventFilter, FontId, Key, Pos2, Rect, RichText, Stroke, TextureHandle,
    Vec2, pos2, vec2,
};
use evil_synth::{Patch, PerformanceRoute, PerformanceSource};

use crate::{controls::Knob, theme};

const KEY_MAP: [(Key, &str); 18] = [
    (Key::A, "A"),
    (Key::W, "W"),
    (Key::S, "S"),
    (Key::E, "E"),
    (Key::D, "D"),
    (Key::F, "F"),
    (Key::T, "T"),
    (Key::G, "G"),
    (Key::Y, "Y"),
    (Key::H, "H"),
    (Key::U, "U"),
    (Key::J, "J"),
    (Key::K, "K"),
    (Key::O, "O"),
    (Key::L, "L"),
    (Key::P, "P"),
    (Key::Semicolon, ";"),
    (Key::Quote, "'"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteEvent {
    On(u8, u8),
    Off(u8),
    Panic,
}

pub struct KeyboardState {
    pub velocity: u8,
    pub sustain: bool,
    pub bend: f32,
    base: u8,
    held: BTreeSet<u8>,
    suppressed: BTreeSet<u8>,
}

impl Default for KeyboardState {
    fn default() -> Self {
        Self {
            velocity: 100,
            sustain: false,
            bend: 0.0,
            base: 48,
            held: BTreeSet::new(),
            suppressed: BTreeSet::new(),
        }
    }
}

impl KeyboardState {
    pub fn reset(&mut self) {
        self.held.clear();
        self.suppressed.clear();
        self.sustain = false;
        self.bend = 0.0;
    }

    fn silence(&mut self, desired: BTreeSet<u8>) -> Vec<NoteEvent> {
        self.suppressed.extend(&self.held);
        self.suppressed.extend(desired);
        self.held.clear();
        self.sustain = false;
        self.bend = 0.0;
        vec![NoteEvent::Panic]
    }

    fn reconcile(&mut self, mut desired: BTreeSet<u8>) -> Vec<NoteEvent> {
        self.suppressed.retain(|pitch| desired.contains(pitch));
        desired.retain(|pitch| !self.suppressed.contains(pitch));
        let mut events: Vec<_> = self
            .held
            .difference(&desired)
            .copied()
            .map(NoteEvent::Off)
            .collect();
        events.extend(
            desired
                .difference(&self.held)
                .map(|&pitch| NoteEvent::On(pitch, self.velocity)),
        );
        self.held = desired;
        events
    }
}

pub fn show(
    ui: &mut egui::Ui,
    patch: &mut Patch,
    state: &mut KeyboardState,
    badge: &TextureHandle,
    bend_range: f32,
) -> Vec<NoteEvent> {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("EVIL KEYS")
                .size(23.0)
                .strong()
                .color(theme::IVORY),
        );
        ui.label(RichText::new(&patch.name).monospace().color(theme::PURPLE));
        theme::label(ui, "DR. MAXWELL'S PERFORMANCE LAB");
    });
    let panic = performance_controls(ui, state);
    ui.add_space(8.0);
    let deck_height = (ui.available_height() * 0.43).clamp(164.0, 310.0);
    let plate_width = if ui.available_width() < 800.0 {
        104.0
    } else {
        136.0
    };
    let knob_width = if ui.available_width() < 800.0 {
        108.0
    } else {
        132.0
    };
    let pad_width = ((ui.available_width() - plate_width - knob_width - 28.0) / 2.0).max(120.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(plate_width, deck_height),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                let width = (plate_width - 12.0).min(deck_height * 0.47);
                ui.image((badge.id(), vec2(width, width * 0.6)));
                theme::label(ui, "PITCH");
                let height = (deck_height - width * 0.6 - 55.0).max(48.0);
                pitch_wheel(ui, &mut state.bend, height);
                ui.label(
                    RichText::new(format!("{:+.2} st", state.bend * bend_range))
                        .monospace()
                        .color(theme::IVORY),
                );
            },
        );
        performance_xy_pad(
            ui,
            patch,
            "01 / XY 1",
            PerformanceSource::Xy1X,
            PerformanceSource::Xy1Y,
            vec2(pad_width, deck_height),
            theme::RED,
        );
        performance_xy_pad(
            ui,
            patch,
            "02 / XY 2",
            PerformanceSource::Xy2X,
            PerformanceSource::Xy2Y,
            vec2(pad_width, deck_height),
            theme::PURPLE,
        );
        performance_knob_panel(ui, patch, vec2(knob_width, deck_height));
    });
    ui.add_space(10.0);
    key_hint(ui);
    let height = (ui.available_height() - 3.0).clamp(100.0, 340.0);
    piano(ui, state, height, panic)
}

/// The same performance input as the full keyboard page, without its XY deck.
pub fn show_compact(ui: &mut egui::Ui, state: &mut KeyboardState) -> Vec<NoteEvent> {
    let narrow = ui.available_width() < 700.0;
    let panic = ui
        .scope(|ui| {
            if narrow {
                ui.spacing_mut().slider_width = 80.0;
                ui.spacing_mut().item_spacing.x = 6.0;
            }
            performance_controls(ui, state)
        })
        .inner;
    if !narrow {
        key_hint(ui);
    }
    piano(ui, state, if narrow { 84.0 } else { 100.0 }, panic)
}

fn accepts_keys(ui: &egui::Ui) -> bool {
    !ui.ctx().text_edit_focused() && ui.input(|i| i.focused && !i.modifiers.any())
}

fn performance_controls(ui: &mut egui::Ui, state: &mut KeyboardState) -> bool {
    let accepts_keys = accepts_keys(ui);
    let mut panic = ui.input(|i| !i.focused || (accepts_keys && i.key_pressed(Key::Escape)));
    ui.horizontal_wrapped(|ui| {
        theme::label(ui, "OCTAVE");
        if ui
            .add_enabled(state.base >= 12, egui::Button::new("−"))
            .clicked()
            || (accepts_keys && ui.input(|i| i.key_pressed(Key::Z)))
        {
            state.base = state.base.saturating_sub(12);
        }
        ui.monospace(format!(
            "C{} – B{}",
            i16::from(state.base) / 12 - 1,
            i16::from(state.base) / 12 + 1
        ));
        if ui
            .add_enabled(state.base < 84, egui::Button::new("+"))
            .clicked()
            || (accepts_keys && ui.input(|i| i.key_pressed(Key::X)))
        {
            state.base = (state.base + 12).min(84);
        }
        ui.separator();
        ui.add(egui::Slider::new(&mut state.velocity, 1..=127).text("Velocity"));
        crate::controls::switch(
            ui,
            "keyboard-sustain",
            &mut state.sustain,
            "SUSTAIN",
            "Sustain",
        )
        .on_hover_text("Hold released notes until sustain is turned off");
        panic |= ui
            .button("All notes off")
            .on_hover_text("Escape · clear held notes and delay tails")
            .clicked();
    });
    panic
}

fn key_hint(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        theme::label(ui, "PLAY / THREE OCTAVES");
        ui.label(
            RichText::new("A W S E D F T G Y H U J K…  ·  Z / X octave  ·  Esc silence")
                .size(11.0)
                .color(theme::MUTED),
        );
    });
}

fn piano(ui: &mut egui::Ui, state: &mut KeyboardState, height: f32, panic: bool) -> Vec<NoteEvent> {
    let (response, painter) = ui.allocate_painter(
        vec2(ui.available_width(), height),
        egui::Sense::click_and_drag(),
    );
    let geometry = key_geometry(response.rect.shrink(2.0), state.base);
    let mut desired = BTreeSet::new();
    if accepts_keys(ui) {
        ui.input(|input| {
            for (offset, (key, _)) in KEY_MAP.iter().enumerate() {
                if input.key_down(*key) {
                    desired.insert(state.base + offset as u8);
                }
            }
        });
    }
    if ui.input(|i| {
        i.focused
            && i.pointer.primary_down()
            && i.pointer
                .press_origin()
                .is_some_and(|origin| response.rect.contains(origin))
    }) && let Some(position) = ui.input(|i| i.pointer.interact_pos())
        && let Some(pitch) = key_at(&geometry, position)
    {
        desired.insert(pitch);
    }
    let events = if panic {
        state.silence(desired)
    } else {
        state.reconcile(desired)
    };
    for key in &geometry {
        draw_key(&painter, key, state.held.contains(&key.pitch), state.base);
    }
    events
}

fn pitch_wheel(ui: &mut egui::Ui, bend: &mut f32, height: f32) {
    let (response, painter) =
        ui.allocate_painter(vec2(46.0, height), egui::Sense::click_and_drag());
    let rect = response.rect;
    painter.rect_filled(rect, 5.0, theme::BACKGROUND);
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    if response.is_pointer_button_down_on()
        && let Some(position) = response.interact_pointer_pos()
    {
        *bend = (1.0 - 2.0 * (position.y - rect.top()) / rect.height()).clamp(-1.0, 1.0);
    } else {
        *bend = 0.0;
    }
    for i in 1..12 {
        let y = rect.top() + rect.height() * i as f32 / 12.0;
        painter.line_segment(
            [pos2(rect.left() + 7.0, y), pos2(rect.right() - 7.0, y)],
            Stroke::new(1.0, theme::BORDER),
        );
    }
    let y = rect.center().y - *bend * (height / 2.0 - 6.0);
    painter.rect_filled(
        Rect::from_center_size(pos2(rect.center().x, y), vec2(32.0, 8.0)),
        2.0,
        theme::RED,
    );
    response.on_hover_text("Hold and drag to bend pitch · release to return to center");
}

fn source_routes(routes: &[PerformanceRoute], source: PerformanceSource) -> Vec<&PerformanceRoute> {
    routes
        .iter()
        .filter(|route| route.source == source)
        .collect()
}

fn axis_destination_caption(
    patch: &Patch,
    routes: &[PerformanceRoute],
    source: PerformanceSource,
) -> String {
    let assigned = source_routes(routes, source);
    let Some(first) = assigned.first() else {
        return format!("{}: Unassigned", source.short_label());
    };
    let status = if first.destination.is_active_for(patch) {
        String::new()
    } else {
        " (off)".to_owned()
    };
    if assigned.len() == 1 {
        format!(
            "{}: {}{}",
            source.short_label(),
            first.destination.short_label(),
            status
        )
    } else {
        format!(
            "{}: {}{} +{}",
            source.short_label(),
            first.destination.short_label(),
            status,
            assigned.len() - 1
        )
    }
}

fn axis_offset_readout(
    patch: &Patch,
    routes: &[PerformanceRoute],
    source: PerformanceSource,
    value: f32,
) -> (bool, String) {
    let assigned = source_routes(routes, source);
    if assigned.is_empty() {
        return (false, "Unassigned".to_owned());
    }
    let active: Vec<_> = assigned
        .iter()
        .copied()
        .filter(|route| route.destination.is_active_for(patch))
        .collect();
    let Some(first) = active.first() else {
        let reason = assigned[0]
            .destination
            .inactive_reason(patch)
            .unwrap_or("Inactive");
        return (false, format!("Inactive: {reason}"));
    };
    let offset = (value * 2.0 - 1.0) * first.depth;
    let suffix = if active.len() > 1 {
        format!(" +{}", active.len() - 1)
    } else {
        String::new()
    };
    (
        true,
        format!("{}{suffix}", first.destination.format_offset(offset)),
    )
}

fn performance_xy_pad(
    ui: &mut egui::Ui,
    patch: &mut Patch,
    title: &str,
    x_source: PerformanceSource,
    y_source: PerformanceSource,
    size: Vec2,
    color: Color32,
) {
    let values = patch.effective_performance_values();
    let mut point = vec2(values[x_source.index()], values[y_source.index()]);
    let (axes, value, active) = {
        let routes = patch.effective_performance_routes();
        let axes = format!(
            "{}   /   {}",
            axis_destination_caption(patch, &routes, x_source),
            axis_destination_caption(patch, &routes, y_source)
        );
        let (x_active, x_readout) = axis_offset_readout(patch, &routes, x_source, point.x);
        let (y_active, y_readout) = axis_offset_readout(patch, &routes, y_source, point.y);
        (
            axes,
            format!("{x_readout}   /   {y_readout}"),
            x_active || y_active,
        )
    };
    if xy_pad(ui, title, &axes, &value, active, &mut point, size, color) {
        let patchbay = patch.performance_mut_or_insert_legacy();
        patchbay.values[x_source.index()] = point.x;
        patchbay.values[y_source.index()] = point.y;
    }
}

fn performance_knob_panel(ui: &mut egui::Ui, patch: &mut Patch, size: Vec2) {
    let values = patch.effective_performance_values();
    let mut knob_value = values[PerformanceSource::Knob.index()];
    let (destination, readout, active) = {
        let routes = patch.effective_performance_routes();
        let assigned = source_routes(&routes, PerformanceSource::Knob);
        let destination = match assigned.as_slice() {
            [] => "Unassigned".to_owned(),
            [only] => only.destination.label(),
            [first, rest @ ..] => format!("{} +{}", first.destination.label(), rest.len()),
        };
        let (active, readout) =
            axis_offset_readout(patch, &routes, PerformanceSource::Knob, knob_value);
        (destination, readout, active)
    };
    let mut center_clicked = false;
    let outer = ui.allocate_rect(
        Rect::from_min_size(ui.cursor().min, size),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(outer.rect, 4.0, theme::PANEL);
    ui.painter().rect_stroke(
        outer.rect,
        4.0,
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    let inner = outer.rect.shrink2(vec2(8.0, 10.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            ui.label(
                RichText::new("03 / KNOB")
                    .monospace()
                    .size(12.0)
                    .color(theme::GREEN),
            );
            ui.add_space(4.0);
            ui.add(
                Knob::new(
                    &mut knob_value,
                    0.0..=1.0,
                    "performance-knob",
                    "KNOB",
                    "Performance knob",
                )
                .step(0.02),
            );
            ui.label(RichText::new(destination).size(10.0).color(theme::MUTED));
            ui.label(
                RichText::new(readout)
                    .monospace()
                    .size(10.5)
                    .color(if active { theme::IVORY } else { theme::MUTED }),
            );
            if ui
                .small_button("Center")
                .on_hover_text("Return the performance knob to neutral center (0.5)")
                .clicked()
            {
                knob_value = 0.5;
                center_clicked = true;
            }
        });
    });
    if center_clicked || (knob_value - values[PerformanceSource::Knob.index()]).abs() > 1e-6 {
        patch.performance_mut_or_insert_legacy().values[PerformanceSource::Knob.index()] =
            knob_value.clamp(0.0, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn xy_pad(
    ui: &mut egui::Ui,
    title: &str,
    axes: &str,
    value: &str,
    enabled: bool,
    point: &mut Vec2,
    size: Vec2,
    color: Color32,
) -> bool {
    let outer = ui
        .allocate_rect(
            Rect::from_min_size(ui.cursor().min, size),
            egui::Sense::hover(),
        )
        .rect;
    let pad = Rect::from_min_max(outer.min + vec2(12.0, 34.0), outer.max - vec2(12.0, 48.0));
    let id = ui.make_persistent_id(("performance-xy-pad", title));
    let response = ui.interact(pad, id, egui::Sense::click_and_drag());
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let painter = ui.painter();
    painter.rect_filled(outer, 4.0, theme::PANEL);
    painter.rect_stroke(
        outer,
        4.0,
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    painter.text(
        outer.min + vec2(12.0, 14.0),
        Align2::LEFT_CENTER,
        title,
        FontId::monospace(12.0),
        color,
    );
    painter.rect_filled(pad, 2.0, theme::BACKGROUND);
    for i in 1..8 {
        let fraction = i as f32 / 8.0;
        let x = pad.left() + pad.width() * fraction;
        let y = pad.top() + pad.height() * fraction;
        painter.line_segment(
            [pos2(x, pad.top()), pos2(x, pad.bottom())],
            Stroke::new(0.5, theme::BORDER.gamma_multiply(0.5)),
        );
        painter.line_segment(
            [pos2(pad.left(), y), pos2(pad.right(), y)],
            Stroke::new(0.5, theme::BORDER.gamma_multiply(0.5)),
        );
    }
    let mut changed = false;
    if response.double_clicked() {
        *point = vec2(0.5, 0.5);
        changed = true;
    } else if (response.is_pointer_button_down_on() || response.clicked())
        && let Some(position) = response.interact_pointer_pos()
    {
        *point = vec2(
            ((position.x - pad.left()) / pad.width()).clamp(0.0, 1.0),
            ((pad.bottom() - position.y) / pad.height()).clamp(0.0, 1.0),
        );
        changed = true;
    }
    if response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        ui.input(|input| {
            let step = if input.modifiers.shift { 0.005 } else { 0.02 };
            let dx = input.num_presses(Key::ArrowRight) as f32
                - input.num_presses(Key::ArrowLeft) as f32;
            let dy =
                input.num_presses(Key::ArrowUp) as f32 - input.num_presses(Key::ArrowDown) as f32;
            if dx != 0.0 || dy != 0.0 {
                point.x = (point.x + dx * step).clamp(0.0, 1.0);
                point.y = (point.y + dy * step).clamp(0.0, 1.0);
                changed = true;
            }
            if input.key_pressed(Key::Home) {
                *point = vec2(0.5, 0.5);
                changed = true;
            }
        });
        ui.painter()
            .rect_stroke(pad, 2.0, Stroke::new(1.5, color), egui::StrokeKind::Outside);
    }
    let painter = ui.painter();
    let cursor = pos2(
        pad.left() + point.x.clamp(0.0, 1.0) * pad.width(),
        pad.bottom() - point.y.clamp(0.0, 1.0) * pad.height(),
    );
    let clipped = painter.with_clip_rect(pad.intersect(painter.clip_rect()));
    for radius in [28.0, 19.0, 11.0] {
        clipped.circle_filled(
            cursor,
            radius,
            color.gamma_multiply(if enabled || changed { 0.09 } else { 0.025 }),
        );
    }
    clipped.line_segment(
        [pos2(cursor.x, pad.top()), pos2(cursor.x, pad.bottom())],
        Stroke::new(1.0, color.gamma_multiply(0.4)),
    );
    clipped.line_segment(
        [pos2(pad.left(), cursor.y), pos2(pad.right(), cursor.y)],
        Stroke::new(1.0, color.gamma_multiply(0.4)),
    );
    clipped.circle_stroke(cursor, 5.0, Stroke::new(2.0, color));
    painter.text(
        pos2(outer.left() + 12.0, outer.bottom() - 31.0),
        Align2::LEFT_CENTER,
        axes,
        FontId::proportional(10.0),
        theme::MUTED,
    );
    painter.text(
        pos2(outer.left() + 12.0, outer.bottom() - 13.0),
        Align2::LEFT_CENTER,
        value,
        FontId::monospace(11.0),
        if enabled { theme::IVORY } else { theme::MUTED },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{title} ({axes})"))
    });
    response
        .on_hover_cursor(egui::CursorIcon::Crosshair)
        .on_hover_text("Drag or use arrow keys to modulate · Double-click or Home centers");
    changed
}

struct PianoKey {
    pitch: u8,
    rect: Rect,
    black: bool,
}

fn key_geometry(rect: Rect, base: u8) -> Vec<PianoKey> {
    let width = rect.width() / 21.0;
    let mut keys = Vec::with_capacity(36);
    let mut whites = 0;
    for offset in 0..36 {
        let pitch = base + offset;
        let black = matches!(pitch % 12, 1 | 3 | 6 | 8 | 10);
        let key = if black {
            Rect::from_min_size(
                pos2(
                    rect.left() + whites as f32 * width - width * 0.31,
                    rect.top(),
                ),
                vec2(width * 0.62, rect.height() * 0.63),
            )
        } else {
            let r = Rect::from_min_size(
                pos2(rect.left() + whites as f32 * width, rect.top()),
                vec2(width, rect.height()),
            );
            whites += 1;
            r
        };
        keys.push(PianoKey {
            pitch,
            rect: key,
            black,
        });
    }
    keys.sort_by_key(|key| key.black);
    keys
}

fn key_at(keys: &[PianoKey], position: Pos2) -> Option<u8> {
    keys.iter()
        .rev()
        .find(|key| key.rect.contains(position))
        .map(|key| key.pitch)
}

fn draw_key(painter: &egui::Painter, key: &PianoKey, down: bool, base: u8) {
    let rect = key.rect.shrink2(vec2(0.8, 1.0));
    let fill = if down {
        theme::RED
    } else if key.black {
        Color32::from_rgb(39, 32, 46)
    } else {
        Color32::from_rgb(229, 218, 193)
    };
    painter.rect_filled(rect.translate(vec2(1.0, 3.0)), 3.0, theme::BACKGROUND);
    painter.rect_filled(rect, 3.0, fill);
    let bevel = Rect::from_min_max(
        pos2(rect.left() + 2.0, rect.bottom() - 7.0),
        rect.max - vec2(2.0, 1.0),
    );
    painter.rect_filled(
        bevel,
        2.0,
        if down {
            Color32::from_rgb(147, 44, 63)
        } else if key.black {
            theme::BACKGROUND
        } else {
            Color32::from_rgb(166, 151, 137)
        },
    );
    painter.line_segment(
        [
            rect.left_top() + vec2(2.0, 2.0),
            rect.right_top() + vec2(-2.0, 2.0),
        ],
        Stroke::new(
            2.0,
            if key.black {
                theme::BORDER
            } else {
                theme::IVORY
            },
        ),
    );
    let text_color = if key.black || down {
        theme::TEXT
    } else {
        theme::PANEL
    };
    if key.pitch.is_multiple_of(12) {
        painter.text(
            rect.center_bottom() - vec2(0.0, 21.0),
            Align2::CENTER_BOTTOM,
            format!("C{}", i16::from(key.pitch) / 12 - 1),
            FontId::monospace(12.0),
            text_color,
        );
    }
    if let Some((_, label)) = KEY_MAP.get(usize::from(key.pitch - base)) {
        painter.text(
            rect.center_bottom()
                - vec2(
                    0.0,
                    if key.pitch.is_multiple_of(12) {
                        43.0
                    } else {
                        21.0
                    },
                ),
            Align2::CENTER_BOTTOM,
            label,
            FontId::monospace(10.0),
            text_color.gamma_multiply(0.7),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_keyboard_plays_chords_and_silences_on_focus_loss() {
        let context = egui::Context::default();
        context.enable_accesskit();
        theme::install(&context);
        let mut state = KeyboardState::default();
        let mut frame = |events, focused| {
            let mut notes = Vec::new();
            let _ = crate::headless_frame::run(
                &context,
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 220.0))),
                    events,
                    focused,
                    ..Default::default()
                },
                |ui| {
                    notes = show_compact(ui, &mut state);
                },
            );
            notes
        };
        frame(vec![], true);
        let key = |key, pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert_eq!(
            frame(vec![key(Key::A, true), key(Key::D, true)], true),
            vec![NoteEvent::On(48, 100), NoteEvent::On(52, 100)]
        );
        assert!(frame(vec![], true).is_empty());
        assert_eq!(
            frame(vec![key(Key::A, false)], true),
            vec![NoteEvent::Off(48)]
        );
        assert_eq!(frame(vec![], false), vec![NoteEvent::Panic]);
    }

    #[test]
    fn black_keys_win_overlap_and_all_keys_are_reachable() {
        let keys = key_geometry(Rect::from_min_size(Pos2::ZERO, vec2(840.0, 240.0)), 48);
        for key in &keys {
            let point = if key.black {
                key.rect.center()
            } else {
                key.rect.center_bottom() - vec2(0.0, 12.0)
            };
            assert_eq!(key_at(&keys, point), Some(key.pitch));
        }
        assert_eq!(key_at(&keys, pos2(-1.0, 100.0)), None);
    }

    #[test]
    fn held_keys_emit_edges_not_repeated_triggers_and_glissando_releases_first() {
        let mut state = KeyboardState::default();
        assert_eq!(
            state.reconcile(BTreeSet::from([60, 64])),
            vec![NoteEvent::On(60, 100), NoteEvent::On(64, 100)]
        );
        assert!(state.reconcile(BTreeSet::from([60, 64])).is_empty());
        assert_eq!(
            state.reconcile(BTreeSet::from([62, 64])),
            vec![NoteEvent::Off(60), NoteEvent::On(62, 100)]
        );
        assert_eq!(
            state.reconcile(BTreeSet::new()),
            vec![NoteEvent::Off(62), NoteEvent::Off(64)]
        );
    }

    #[test]
    fn panic_requires_held_keys_to_be_released_before_retriggering() {
        let mut state = KeyboardState::default();
        state.reconcile(BTreeSet::from([60, 64]));
        state.sustain = true;
        assert_eq!(
            state.silence(BTreeSet::from([60, 64])),
            vec![NoteEvent::Panic]
        );
        assert!(!state.sustain);
        assert!(state.reconcile(BTreeSet::from([60, 64])).is_empty());
        assert!(state.reconcile(BTreeSet::from([64])).is_empty());
        assert_eq!(
            state.reconcile(BTreeSet::from([60, 64])),
            vec![NoteEvent::On(60, 100)]
        );
    }

    #[test]
    fn xy_pads_and_knob_materialize_lazily_preserve_base_patch_and_keep_held_chords() {
        let context = egui::Context::default();
        context.enable_accesskit();
        theme::install(&context);
        let badge = context.load_texture(
            "badge",
            egui::ColorImage::filled([4, 4], Color32::BLACK),
            Default::default(),
        );
        let mut state = KeyboardState::default();
        let mut patch = evil_synth::preset("lead").unwrap();
        let original_filter = patch.filter.clone();
        let original_delay = patch.delay.clone();
        assert!(patch.performance.is_none());

        let mut text = String::new();
        let run = |context: &egui::Context,
                   patch: &mut Patch,
                   state: &mut KeyboardState,
                   text: &mut String,
                   events: Vec<egui::Event>,
                   show_text_edit: bool,
                   focus_text: bool| {
            let mut note_events = Vec::new();
            let output = crate::headless_frame::run(
                context,
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1_000.0, 520.0))),
                    events,
                    focused: true,
                    ..Default::default()
                },
                |ui| {
                    if show_text_edit {
                        let response = ui.text_edit_singleline(text);
                        if focus_text {
                            response.request_focus();
                        }
                    }
                    note_events = show(ui, patch, state, &badge, 2.0);
                },
            );
            (note_events, output)
        };

        // Merely opening Keyboard does not materialize `patch.performance`.
        let (events, _) = run(
            &context,
            &mut patch,
            &mut state,
            &mut text,
            vec![],
            false,
            false,
        );
        assert!(events.is_empty());
        assert!(patch.performance.is_none());

        // Hold a chord (A = C3 / 48, D = E3 / 52).
        let key_event = |key, pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (chord_on, output) = run(
            &context,
            &mut patch,
            &mut state,
            &mut text,
            vec![key_event(Key::A, true), key_event(Key::D, true)],
            false,
            false,
        );
        assert_eq!(
            chord_on,
            vec![NoteEvent::On(48, 100), NoteEvent::On(52, 100)]
        );

        // Locate XY1 pad via AccessKit label, focus/click near top-right, and nudge via arrow key
        // while still holding the chord.
        let xy1_id = output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find_map(|(id, node)| {
                node.label()
                    .is_some_and(|label| label.starts_with("01 / XY 1"))
                    .then_some(*id)
            })
            .expect("XY1 accesskit node");
        let xy1_bounds = output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find(|(id, _)| *id == xy1_id)
            .and_then(|(_, node)| node.bounds())
            .expect("XY1 bounds");
        let click_pos = pos2(
            (xy1_bounds.x0 + (xy1_bounds.x1 - xy1_bounds.x0) * 0.8) as f32,
            (xy1_bounds.y0 + (xy1_bounds.y1 - xy1_bounds.y0) * 0.2) as f32,
        );
        let (during_drag, _) = run(
            &context,
            &mut patch,
            &mut state,
            &mut text,
            vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
                key_event(Key::A, true),
                key_event(Key::D, true),
            ],
            false,
            false,
        );
        // Held chord stayed active with no spurious Off or Panic events!
        assert!(during_drag.is_empty());
        assert!(patch.performance.is_some());
        let values = patch.effective_performance_values();
        assert!(values[0] > 0.7 && values[1] > 0.7);
        assert_eq!(patch.filter, original_filter);
        assert_eq!(patch.delay, original_delay);

        // Arrow key steps the focused XY pad without dropping the held chord.
        let prev_x = values[0];
        let (during_arrow, _) = run(
            &context,
            &mut patch,
            &mut state,
            &mut text,
            vec![
                key_event(Key::ArrowRight, true),
                key_event(Key::ArrowRight, false),
                key_event(Key::A, true),
                key_event(Key::D, true),
            ],
            false,
            false,
        );
        assert!(during_arrow.is_empty());
        assert!(patch.effective_performance_values()[0] > prev_x);

        // Real text entry DOES suppress the computer-keyboard piano.
        let (first_text, _) = run(
            &context,
            &mut patch,
            &mut state,
            &mut text,
            vec![],
            true,
            true,
        );
        let (second_text, _) = run(
            &context,
            &mut patch,
            &mut state,
            &mut text,
            vec![],
            true,
            false,
        );
        let suppressed: Vec<_> = first_text.into_iter().chain(second_text).collect();
        assert_eq!(suppressed, vec![NoteEvent::Off(48), NoteEvent::Off(52)]);
    }
}
