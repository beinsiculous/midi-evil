//! One parameter control, drawn with four faces: a dial, a fader, a rail and a wheel. What a
//! person does to it — its keys, its accessibility actions, its typed field, a pointer drag and a
//! held key as one edit — and what it says of itself are written here once; `Knob`, `Fader`,
//! `Rail` and `Wheel` only choose the face.

use super::finger_choice;
use super::readout::{Readout, number_text};
use crate::key_help::ChordModifier;
use crate::speech::mixer as speech;
use eframe::egui::{
    self, EventFilter, Id, Key, Modifiers, Rect, Response, Sense, Ui, WidgetInfo,
    accesskit::{Action, ActionData},
    emath::Numeric,
    vec2,
};
use std::ops::RangeInclusive;

/// What a parameter's number counts, which its value text says in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    None,
    /// Stored as a fraction from 0 to 1; shown, typed and read from 0 to 100.
    Percent,
    Decibels,
    Seconds,
    Hertz,
    Cents,
    Semitones,
    Octaves,
    Beats,
}

impl Unit {
    /// How many shown units one stored unit is.
    fn scale(self) -> f64 {
        if self == Self::Percent { 100.0 } else { 1.0 }
    }
}

/// What a key does to a focused dial or fader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKey {
    StepUp,
    StepDown,
    TenStepsUp,
    TenStepsDown,
    Lowest,
    Highest,
}

/// The keys a focused dial or fader takes, in the order the key help lists them: the one table
/// the controls, the key dispatch and the help all read. An arrow held with Shift steps as the
/// plain arrow does; every other modified key is not the control's.
pub const PARAMETER_KEYS: [(ChordModifier, Key, ParameterKey); 12] = [
    (ChordModifier::None, Key::ArrowUp, ParameterKey::StepUp),
    (ChordModifier::None, Key::ArrowRight, ParameterKey::StepUp),
    (ChordModifier::None, Key::ArrowDown, ParameterKey::StepDown),
    (ChordModifier::None, Key::ArrowLeft, ParameterKey::StepDown),
    (ChordModifier::Shift, Key::ArrowUp, ParameterKey::StepUp),
    (ChordModifier::Shift, Key::ArrowRight, ParameterKey::StepUp),
    (ChordModifier::Shift, Key::ArrowDown, ParameterKey::StepDown),
    (ChordModifier::Shift, Key::ArrowLeft, ParameterKey::StepDown),
    (ChordModifier::None, Key::PageUp, ParameterKey::TenStepsUp),
    (
        ChordModifier::None,
        Key::PageDown,
        ParameterKey::TenStepsDown,
    ),
    (ChordModifier::None, Key::Home, ParameterKey::Lowest),
    (ChordModifier::None, Key::End, ParameterKey::Highest),
];

/// The parameter command a key pressed with these modifiers is, if any.
pub fn parameter_key(key: Key, modifiers: Modifiers) -> Option<ParameterKey> {
    let modifier = ChordModifier::of_editor_press(modifiers)?;
    PARAMETER_KEYS
        .iter()
        .find(|(bound_modifier, bound_key, _)| *bound_modifier == modifier && *bound_key == key)
        .map(|(_, _, command)| *command)
}

/// Which face a parameter is drawn with.
#[derive(Clone, Copy)]
pub(super) enum Face<'a> {
    /// Turned by a drag up or to the right; `width` is the column it sits in.
    Dial { caption: &'a str, width: f32 },
    /// Moved by a vertical drag along its slot.
    Fader { height: f32 },
    /// Moved by a horizontal drag along its slot, its caption and its field beside it.
    Rail { caption: &'a str, width: f32 },
    /// Moved by a vertical drag along the whole of it.
    Wheel { height: f32 },
}

impl Face<'_> {
    /// How far along its range a pointer pressed here sets this face; a dial is turned, and set
    /// nowhere.
    fn fraction_at(self, rect: Rect, pointer: egui::Pos2) -> Option<f64> {
        match self {
            Self::Dial { .. } => None,
            Self::Fader { .. } => Some(super::paint::fader_fraction_at(rect, pointer.y)),
            Self::Rail { .. } => Some(super::paint::rail_fraction_at(rect, pointer.x)),
            Self::Wheel { .. } => Some(super::paint::wheel_fraction_at(rect, pointer.y)),
        }
    }
}

/// A rail's typed field, and the height of the row it stands in.
const RAIL_FIELD_WIDTH: f32 = 52.0;
const RAIL_HEIGHT: f32 = 24.0;
const WHEEL_WIDTH: f32 = 46.0;
const FADER_WIDTH: f32 = 56.0;
/// How much of a logarithmic slot one step of its keys covers.
const LOGARITHMIC_STEP: f64 = 1.0 / 20.0;

/// The way along a parameter's range, from 0 at its lowest value to 1 at its highest.
#[derive(Clone, Copy)]
struct Way {
    minimum: f64,
    maximum: f64,
    /// Where the way is logarithmic, the value it starts from: the lowest, or the least above a
    /// lowest of zero, which has no logarithm and is the way's very start.
    logarithmic_from: Option<f64>,
}

impl Way {
    fn fraction(self, value: f64) -> f64 {
        let value = value.clamp(self.minimum, self.maximum);
        if self.maximum <= self.minimum {
            return 0.0;
        }
        match self.logarithmic_from {
            Some(from) => (value.max(from) / from).ln() / (self.maximum / from).ln(),
            None => (value - self.minimum) / (self.maximum - self.minimum),
        }
    }

    fn value_at(self, fraction: f64) -> f64 {
        match self.logarithmic_from {
            Some(_) if fraction <= 0.0 => self.minimum,
            Some(from) => from * (self.maximum / from).powf(fraction),
            None => self.minimum + fraction * (self.maximum - self.minimum),
        }
    }
}

pub(super) struct Parameter<'a, Number> {
    pub value: &'a mut Number,
    pub range: RangeInclusive<Number>,
    pub parameter: Id,
    pub name: &'a str,
    pub unit: Unit,
    pub step: f64,
    pub logarithmic: bool,
    /// Makes the range logarithmic, each step of its keys a twentieth of the way along it, to the
    /// nearest whole `step`; and says the least value above a lowest of zero.
    pub steps_along_the_way_from: Option<f64>,
    /// The value's words, given the stored value, where the unit's own do not say it.
    pub words: Option<&'a dyn Fn(f64) -> String>,
    /// What the control's description says on the desktop, where a screen reader is given the
    /// value as a bare number, in place of the unit.
    pub help: Option<&'a str>,
    /// What it does, where neither its name nor its value says: in its description everywhere,
    /// and with how a pointer moves it.
    pub explanation: Option<&'a str>,
    /// Whether a pointer on a slot sets the value; its keys do either way.
    pub pointer_moves_it: bool,
}

impl<'a, Number: Numeric> Parameter<'a, Number> {
    pub fn new(
        value: &'a mut Number,
        range: RangeInclusive<Number>,
        parameter: impl std::hash::Hash + std::fmt::Debug,
        name: &'a str,
    ) -> Self {
        Self {
            value,
            range,
            parameter: Id::unique(parameter),
            name,
            unit: Unit::None,
            step: if Number::INTEGRAL { 1.0 } else { 0.01 },
            logarithmic: false,
            steps_along_the_way_from: None,
            words: None,
            help: None,
            explanation: None,
            pointer_moves_it: true,
        }
    }
}

#[derive(Clone, Copy)]
struct Drag {
    value: f64,
    delta: egui::Vec2,
}

/// A stored value as it is shown, read through its own shortest text so a single-precision
/// fraction such as 0.62 shows as 62, not 62.0000004.
fn shown<Number: Numeric + std::fmt::Display>(value: &Number, scale: f64) -> f64 {
    let exact = value.to_string().parse::<f64>().unwrap_or(value.to_f64());
    let scaled = exact * scale;
    format!("{scaled:.9}").parse::<f64>().unwrap_or(scaled)
}

impl<Number: Numeric + std::fmt::Display> Parameter<'_, Number> {
    pub(super) fn show(self, ui: &mut Ui, face: Face<'_>) -> Response {
        let id = super::parameter_id(ui, self.parameter);
        let scale = self.unit.scale();
        let minimum = self.range.start().to_f64();
        let maximum = self.range.end().to_f64();
        let original = self.value.to_f64();
        let logarithmic = self.logarithmic && minimum > 0.0;
        let step = self.step;
        let steps_along_the_way = self.steps_along_the_way_from.is_some();
        let way = Way {
            minimum,
            maximum,
            logarithmic_from: match self.steps_along_the_way_from {
                Some(_) if minimum > 0.0 => Some(minimum),
                Some(smallest) => Some(smallest),
                None => logarithmic.then_some(minimum),
            },
        };
        let whole_steps = |value: f64| {
            // Through its decimal text, or a thousandth would be stored a rounding away from it.
            let whole = (value / step).round() * step;
            format!("{whole:.9}").parse().unwrap_or(whole)
        };
        let stepped = |value: f64, steps: f64| {
            if steps_along_the_way {
                whole_steps(way.value_at(way.fraction(value) + steps * LOGARITHMIC_STEP))
            } else {
                value + steps * step
            }
        };
        let fraction = |value: f64| way.fraction(value);
        let in_a_row = matches!(face, Face::Rail { .. });
        let sets_where_pressed = !matches!(face, Face::Dial { .. });
        let layout = crate::layout::of(ui.ctx());
        // What the typed field under a control is higher by for a finger.
        let higher = layout.target() - crate::layout::MOUSE_TARGET;
        let least = if layout.touch { layout.target() } else { 0.0 };
        let (width, height, control) = match face {
            Face::Dial { width, .. } if width < 60.0 => {
                (width, 85.0 + higher, vec2(width.max(least), 54.0))
            }
            Face::Dial { width, .. } => (width, 107.0 + higher, vec2(width, 76.0)),
            Face::Fader { height } => (
                FADER_WIDTH,
                height + 26.0 + higher,
                vec2(least.max(28.0), height),
            ),
            // Its slot takes what its caption leaves.
            Face::Rail { width, .. } => {
                let height = least.max(RAIL_HEIGHT);
                (width, height, vec2(0.0, height))
            }
            Face::Wheel { height } => (56.0, height + 26.0 + higher, vec2(WHEEL_WIDTH, height)),
        };
        let enabled = ui.is_enabled();
        let unavailable = super::why_unavailable(ui.ctx());
        let opacity = ui.opacity();
        if unavailable.is_some() {
            ui.multiply_opacity(ui.visuals().disabled_alpha());
        }
        // Steps start from the value as it reads, so a hundred of them end where counting by
        // hand would and not a rounding away from it.
        let as_read = shown(&*self.value, 1.0);
        let mut candidate = as_read;
        let inner = ui.allocate_ui_with_layout(
            vec2(width, height),
            if in_a_row {
                egui::Layout::left_to_right(egui::Align::Center)
            } else {
                egui::Layout::top_down(egui::Align::Center)
            },
            |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 3.0;
                let rect = if let Face::Rail { caption, .. } = face {
                    super::paint::caption(ui, caption);
                    let gap = ui.spacing().item_spacing.x;
                    let length = ui.available_width() - gap - RAIL_FIELD_WIDTH;
                    ui.allocate_space(vec2(length.max(RAIL_HEIGHT), control.y))
                        .1
                } else {
                    let (_, space) = ui.allocate_space(vec2(width, control.y));
                    Rect::from_center_size(space.center(), control)
                };
                let mut response = ui.interact(rect, id, Sense::click_and_drag());
                crate::custom_editors::register_parameter(ui.ctx(), id);
                // A slot answers the press itself, before it is known for a click or a drag.
                let slot_pressed = sets_where_pressed
                    && response.is_pointer_button_down_on()
                    && ui.input(|input| input.pointer.primary_pressed());
                // The wheel is an instrument, and takes every drag as a dial does.
                let (moves, finger_at) = match face {
                    Face::Fader { .. } | Face::Rail { .. } => {
                        let heard = finger_choice::heard(ui, &response, in_a_row);
                        (heard.moves, heard.finger_at)
                    }
                    Face::Dial { .. } | Face::Wheel { .. } => (true, None),
                };
                if response.clicked()
                    || (moves
                        && (response.drag_started()
                            || slot_pressed
                            || (finger_at.is_some() && !response.has_focus())))
                {
                    response.request_focus();
                }
                if enabled {
                    if response.has_focus() {
                        ui.memory_mut(|memory| {
                            memory.set_focus_lock_filter(
                                id,
                                EventFilter {
                                    horizontal_arrows: true,
                                    vertical_arrows: true,
                                    ..Default::default()
                                },
                            )
                        });
                        candidate = keyed(ui, candidate, minimum, maximum, stepped);
                        hold_if_a_key_is_down(ui, id, |key| parameter_key(key, Modifiers::NONE));
                    }
                    ui.input(|input| {
                        let steps = input.num_accesskit_action_requests(id, Action::Increment)
                            as f64
                            - input.num_accesskit_action_requests(id, Action::Decrement) as f64;
                        if steps != 0.0 {
                            candidate = stepped(candidate, steps);
                        }
                        for request in input.accesskit_action_requests(id, Action::SetValue) {
                            if let Some(ActionData::NumericValue(value)) = request.data
                                && value.is_finite()
                            {
                                candidate = value / scale;
                            }
                        }
                    });
                    if sets_where_pressed
                        && moves
                        && (response.is_pointer_button_down_on()
                            || response.clicked()
                            || response.drag_stopped()
                            || finger_at.is_some())
                    {
                        // From the press to the release is one edit, a pause before the first
                        // move included. The focus the press asks for arrives a frame later.
                        super::dragging(ui, id, !slot_pressed);
                    }
                    if self.pointer_moves_it
                        && moves
                        && !crate::layout::press_is_cut(ui.ctx())
                        && (slot_pressed
                            || response.clicked()
                            || response.dragged()
                            || response.drag_stopped()
                            || finger_at.is_some())
                        && let Some(pointer) = finger_at.or(response.interact_pointer_pos())
                        && let Some(along) = face.fraction_at(response.rect, pointer)
                    {
                        // The value is set where the slot is pressed, and follows the pointer
                        // along it while dragged, as the slider it replaced did: the frame that
                        // lets go may hold the pointer's last move.
                        candidate = way.value_at(along);
                        if steps_along_the_way {
                            candidate = whole_steps(candidate);
                        }
                    } else if response.dragged() && !sets_where_pressed {
                        super::dragging(ui, id, true);
                        let mut drag =
                            ui.data_mut(|data| data.get_temp::<Drag>(id))
                                .unwrap_or(Drag {
                                    value: original,
                                    delta: egui::Vec2::ZERO,
                                });
                        let total = response.total_drag_delta().unwrap_or_default();
                        let movement = total - drag.delta;
                        let fine = ui.input(|input| input.modifiers.shift);
                        // A dial turns by a drag up or to the right, two hundred points end to
                        // end.
                        let distance = f64::from(movement.x - movement.y);
                        if distance != 0.0 {
                            if fine {
                                drag.value += distance * self.step * 0.1;
                            } else if steps_along_the_way {
                                drag.value =
                                    way.value_at(way.fraction(drag.value) + distance / 200.0);
                            } else if logarithmic {
                                drag.value = (drag.value.max(minimum).ln()
                                    + distance / 200.0 * (maximum / minimum).ln())
                                .exp();
                            } else {
                                drag.value += distance * (maximum - minimum) / 200.0;
                            }
                            drag.value = drag.value.clamp(minimum, maximum);
                            candidate = drag.value;
                        }
                        drag.delta = total;
                        ui.data_mut(|data| data.insert_temp(id, drag));
                    } else {
                        ui.data_mut(|data| data.remove::<Drag>(id));
                    }
                }
                if candidate != as_read && candidate.is_finite() && enabled {
                    candidate = candidate.clamp(minimum, maximum);
                    if Number::INTEGRAL {
                        candidate = candidate.round();
                    }
                    *self.value = Number::from_f64(candidate);
                }
                if let Some(reason) = unavailable
                    && self.value.to_f64() != original
                {
                    *self.value = Number::from_f64(original);
                    super::refuse_a_change(ui.ctx(), id, reason);
                }
                if self.value.to_f64() != original {
                    response.mark_changed();
                }
                match face {
                    Face::Dial { caption, .. } => {
                        super::paint::dial(ui, &response, fraction(self.value.to_f64()), caption)
                    }
                    Face::Fader { .. } => {
                        super::paint::fader(ui, &response, fraction(self.value.to_f64()))
                    }
                    Face::Rail { .. } => {
                        super::paint::rail(ui, &response, fraction(self.value.to_f64()))
                    }
                    Face::Wheel { .. } => {
                        super::paint::wheel(ui, &response, fraction(self.value.to_f64()))
                    }
                }
                let mut typed = shown(self.value, scale);
                let before_typing = typed;
                let readout = ui.add(Readout {
                    value: &mut typed,
                    integral: Number::INTEGRAL,
                    range: minimum * scale..=maximum * scale,
                    id: id.with("readout"),
                    name: self.name,
                    suffix: speech::unit_symbol(self.unit),
                    step: self.step * scale,
                    width: if in_a_row { RAIL_FIELD_WIDTH } else { width },
                });
                crate::custom_editors::register_parameter(ui.ctx(), readout.id);
                if readout.has_focus() {
                    // The field's own arrows step it; held, they are one edit as the control's are.
                    hold_if_a_key_is_down(ui, readout.id, |key| {
                        matches!(key, Key::ArrowUp | Key::ArrowDown).then_some(ParameterKey::StepUp)
                    });
                }
                if typed != before_typing {
                    if let Some(reason) = unavailable {
                        super::refuse_a_change(ui.ctx(), readout.id, reason);
                    } else {
                        *self.value = Number::from_f64(typed / scale);
                    }
                }
                self.describe(ui, id, &response, enabled, scale);
                // Given here, or egui would describe both with the hover text: the name again,
                // and how a pointer moves them, at every step. The browser says the unit with
                // the value.
                let counted = if crate::platform::of(ui.ctx()).says_values_in_words() {
                    String::new()
                } else {
                    self.help
                        .map_or_else(|| speech::counted_in(self.unit), str::to_owned)
                };
                let description = [counted.as_str(), self.explanation.unwrap_or_default()]
                    .join(" ")
                    .trim()
                    .to_owned();
                for control in [id, readout.id] {
                    ui.ctx().accesskit_node_builder(control, |node| {
                        node.set_description(description.as_str());
                    });
                    if let Some(reason) = unavailable {
                        super::describe(ui.ctx(), control, reason);
                    }
                }
                let mut response = if readout.has_focus() || readout.lost_focus() {
                    readout.union(response)
                } else {
                    response.union(readout)
                };
                // Text changes in an uncommitted native draft are not model edits.
                response.flags.set(
                    egui::response::Flags::CHANGED,
                    self.value.to_f64() != original,
                );
                response
            },
        );
        ui.set_opacity(opacity);
        let moved_by = match face {
            Face::Dial { .. } => speech::dial_hint(self.name),
            Face::Fader { .. } | Face::Rail { .. } => speech::fader_hint(self.name),
            Face::Wheel { .. } => crate::speech::keyboard::WHEEL_HINT.to_owned(),
        };
        inner.inner.on_hover_text(match self.explanation {
            Some(explanation) => format!("{explanation}\n{moved_by}"),
            None => moved_by,
        })
    }

    /// The control as assistive technology is given it: a slider in its shown units, whose
    /// value text says the unit — "62 percent" — and whose name never does.
    fn describe(&self, ui: &Ui, id: Id, response: &Response, enabled: bool, scale: f64) {
        let minimum = self.range.start().to_f64();
        let maximum = self.range.end().to_f64();
        let value = self.value.to_f64();
        let number = shown(&*self.value, scale);
        response.widget_info(|| WidgetInfo::slider(enabled, number, self.name));
        let words = self.words.map_or_else(
            || {
                speech::parameter_value(
                    &number_text(number, self.step * scale, Number::INTEGRAL),
                    self.unit,
                )
            },
            |words| words(value),
        );
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_numeric_value(number);
            node.set_min_numeric_value(minimum * scale);
            node.set_max_numeric_value(maximum * scale);
            node.set_numeric_value_step(self.step * scale);
            node.set_value(words);
            if enabled {
                node.add_action(Action::SetValue);
                if value < maximum {
                    node.add_action(Action::Increment);
                }
                if value > minimum {
                    node.add_action(Action::Decrement);
                }
            }
        });
    }
}

/// The value after this frame's parameter keys, pressed or repeated, in the order they came.
/// `stepped` gives the value so many steps from another.
fn keyed(
    ui: &Ui,
    mut value: f64,
    minimum: f64,
    maximum: f64,
    stepped: impl Fn(f64, f64) -> f64,
) -> f64 {
    ui.input(|input| {
        for event in &input.events {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            match parameter_key(*key, *modifiers) {
                Some(ParameterKey::StepUp) => value = stepped(value, 1.0),
                Some(ParameterKey::StepDown) => value = stepped(value, -1.0),
                Some(ParameterKey::TenStepsUp) => value = stepped(value, 10.0),
                Some(ParameterKey::TenStepsDown) => value = stepped(value, -10.0),
                Some(ParameterKey::Lowest) => value = minimum,
                Some(ParameterKey::Highest) => value = maximum,
                // A saved value may lie outside what the control edits: only its own keys move it.
                None => continue,
            }
            // Each key ends in range, so several in one frame end where they would one at a time.
            value = value.clamp(minimum, maximum);
        }
    });
    value
}

/// Marks the focused control as held while one of its keys is down: what that key does, from
/// its press to its release, is one edit.
fn hold_if_a_key_is_down(ui: &Ui, id: Id, command: impl Fn(Key) -> Option<ParameterKey>) {
    let held = ui.input(|input| {
        PARAMETER_KEYS
            .iter()
            .map(|(_, key, _)| *key)
            .find(|key| input.key_down(*key) && command(*key).is_some())
    });
    if let Some(key) = held {
        super::holding(ui, id, key);
    }
}
