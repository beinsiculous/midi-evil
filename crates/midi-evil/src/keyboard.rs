//! The Keyboard view, and the smaller keyboard under the Synth view: the letters, the pointer and
//! the controls a person plays with, and how they are drawn. Which pitches are held is
//! `note_sources`' to know, what is said is `speech::keyboard`'s, and the sound is made elsewhere:
//! the application takes the notes made here with the time each came.
use std::collections::BTreeSet;

use eframe::egui::{
    self, Align2, Color32, FontId, Key, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Vec2,
    pos2, vec2,
};
use evil_synth::{Patch, PerformanceRoute, PerformanceSource};
use web_time::Instant;

mod touched;

use touched::TouchedKeys;

use crate::{
    accessibility::Accessible,
    announcer::Announcer,
    controls::{self, Knob, Rail, Unit, Wheel, WheelPointer},
    escape::FocusBefore,
    fingers,
    live_sound::StruckBy,
    note_sources::{NoteEvent, NoteSources},
    platform::Platform,
    recording::{InputEvent, LeftMoved},
    regions::{self, Region},
    speech::keyboard::{self as speech, Moves},
    theme,
};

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

/// The keys that play here, from the lowest pitch up.
fn letters(platform: Platform) -> &'static [(Key, &'static str)] {
    if platform.plays_the_apostrophe() {
        &KEY_MAP
    } else {
        &KEY_MAP[..KEY_MAP.len() - 1]
    }
}

/// What the keys beside the letters do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardCommand {
    OctaveDown,
    OctaveUp,
    Silence,
}

impl KeyboardCommand {
    pub const ALL: [Self; 3] = [Self::OctaveDown, Self::OctaveUp, Self::Silence];

    pub fn key(self) -> Key {
        match self {
            Self::OctaveDown => Key::Z,
            Self::OctaveUp => Key::X,
            Self::Silence => Key::Escape,
        }
    }
}

/// The keys that play here, for the keyboard notes.
pub fn playing_keys(platform: Platform) -> impl Iterator<Item = Key> {
    letters(platform).iter().map(|&(key, _)| key)
}

/// The least a MIDI device bends by. The wheel's keys come back to within less of the center than
/// that, by the rounding of their steps, which is the center.
const LEAST_BEND: f32 = 1.0 / 8192.0;
const LOWEST_BASE: u8 = 0;
/// The top octave there is begins here.
const HIGHEST_OCTAVE: u8 = 108;
/// The most octaves drawn at once.
const OCTAVES: u8 = 3;
/// How far the keys are drawn inside what they are pressed in.
const PIANO_EDGE: f32 = 2.0;
/// A step of a pad's axis or of the knob.
const POSITION_STEP: f64 = 0.02;
/// Between a pad's two rails and its Center.
const AXIS_CONTROLS_GAP: f32 = 3.0;

/// The room a pad's two rails and its Center take under it.
fn axis_controls_height(context: &egui::Context) -> f32 {
    let of_fingers = 3.0 * crate::layout::TOUCH_TARGET + 2.0 * AXIS_CONTROLS_GAP;
    if crate::layout::of(context).touch {
        of_fingers
    } else {
        100.0
    }
}

/// What last moved a control that both a person here and a MIDI device move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MovedBy {
    #[default]
    View,
    Midi,
}

/// One thing the application is given to play or to record, in the order they came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// Played, and in a take once it is.
    Note(NoteEvent),
    /// What a device sent that plays nothing here, which a take is given all the same: a
    /// controller, or the release of a note it began in another view.
    ForTheTake(InputEvent),
    /// The sustain or the bend that is heard went back to rest, whatever put it back, or the
    /// device that moved it is done: a take in which a device left it moved is given its reset,
    /// and any other nothing.
    CameToRest(LeftMoved),
}

/// What the pointer has of the wheel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PointerOnTheWheel {
    #[default]
    Away,
    /// It holds the wheel, or let it go in a frame not yet drawn: the bend is its own, and goes
    /// back to the center with it.
    Bends,
    /// The bend was put back under it, and moves by it no more until it has let go.
    Silenced,
}

pub struct KeyboardState {
    velocity: u8,
    /// Written by `sustain_to` alone, so that no way of lifting it is kept from a take.
    sustain: bool,
    sustain_moved_by: MovedBy,
    /// Written by `bend_to` alone, for the same reason.
    bend: f32,
    pointer_on_the_wheel: PointerOnTheWheel,
    base: u8,
    /// How many octaves the piano draws from there.
    pub(crate) octaves: u8,
    touched: TouchedKeys,
    /// Whether the letters, Z, X and Escape are the keyboard's. Kept for the visit, whatever
    /// else is reset.
    letters_play: bool,
    sources: NoteSources,
    /// What was made since the application last took it, each with the time its input came.
    made: Vec<(Made, Instant)>,
    /// The latest of those times yet.
    made_last_at: Option<Instant>,
    window_was_focused: bool,
    focus_before: FocusBefore,
    /// The letters that went down in a field being typed in, or under a question. They are its own
    /// until they come up, though the typing or the question ends first.
    typed_letters: BTreeSet<Key>,
    /// The letters that were down when this was last drawn.
    letters_down: BTreeSet<Key>,
    strikes_nothing_this_frame: bool,
    /// The piano button takes the focus the next time it is drawn.
    focus_piano: bool,
    /// On a phone, the wheel, the pads and the knob are shown over the keys.
    deck_shown: bool,
}

impl Default for KeyboardState {
    fn default() -> Self {
        Self {
            velocity: 100,
            sustain: false,
            sustain_moved_by: MovedBy::View,
            bend: 0.0,
            pointer_on_the_wheel: PointerOnTheWheel::Away,
            base: 48,
            octaves: OCTAVES,
            touched: TouchedKeys::default(),
            letters_play: true,
            sources: NoteSources::default(),
            made: Vec::new(),
            made_last_at: None,
            window_was_focused: true,
            focus_before: FocusBefore::default(),
            typed_letters: BTreeSet::new(),
            letters_down: BTreeSet::new(),
            strikes_nothing_this_frame: false,
            focus_piano: false,
            deck_shown: false,
        }
    }
}

impl KeyboardState {
    /// Whether the letters, Z, X and Escape are the keyboard's.
    pub fn letters_play(&self) -> bool {
        self.letters_play
    }

    pub fn sustain(&self) -> bool {
        self.sustain
    }

    pub fn bend(&self) -> f32 {
        self.bend
    }

    /// The lowest pitch the letters play.
    #[cfg(test)]
    pub fn base(&self) -> u8 {
        self.base
    }

    /// A dialog stopped the frames before this one heard the keyboard. What its input says is
    /// down may have come up under the dialog, so none of it is struck until it is let go.
    pub fn a_dialog_stopped_the_frame(&mut self) {
        self.strikes_nothing_this_frame = true;
    }

    /// No keyboard is shown, so what is struck when one next is was struck for it.
    pub fn is_left(&mut self) {
        self.strikes_nothing_this_frame = false;
    }

    /// Whether some source holds this pitch and it has not been silenced.
    pub fn holds(&self, pitch: u8) -> bool {
        self.sources.sounding().contains(&pitch)
    }

    /// Whether nothing is held, sustained, bent or waiting to be played.
    #[cfg(test)]
    pub fn is_still(&self) -> bool {
        self.made.is_empty() && !self.is_heard()
    }

    fn is_heard(&self) -> bool {
        !self.sources.sounding().is_empty() || self.sustain || self.bend != 0.0
    }

    /// Forgets everything held and made, for another instrument or another view, and gives what
    /// came to rest by it.
    #[must_use = "a take is given what came to rest while a keyboard is shown"]
    pub fn reset(&mut self) -> Vec<(Made, Instant)> {
        self.sources = NoteSources::default();
        self.touched.let_go();
        self.made.clear();
        self.pointer_on_the_wheel = PointerOnTheWheel::Away;
        let now = Instant::now();
        self.lift_the_sustain(now);
        self.bend_to(0.0, now);
        self.take_made()
    }

    fn sustain_to(&mut self, sustain: bool, moved_by: MovedBy, at: Instant) {
        let came_to_rest = self.sustain && !sustain;
        self.sustain = sustain;
        self.sustain_moved_by = moved_by;
        if came_to_rest {
            self.keep(Made::CameToRest(LeftMoved::Pedal), at);
        }
    }

    fn bend_to(&mut self, bend: f32, at: Instant) {
        let bend = if bend.abs() < LEAST_BEND { 0.0 } else { bend };
        let came_to_rest = self.bend != 0.0 && bend == 0.0;
        self.bend = bend;
        if came_to_rest {
            self.keep(Made::CameToRest(LeftMoved::Bend), at);
        }
    }

    fn lift_the_sustain(&mut self, at: Instant) {
        self.sustain_to(false, MovedBy::View, at);
    }

    /// Puts the bend back, and keeps it from a pointer that still holds the wheel.
    fn center_the_bend(&mut self, at: Instant) {
        self.bend_to(0.0, at);
        if self.pointer_on_the_wheel == PointerOnTheWheel::Bends {
            self.pointer_on_the_wheel = PointerOnTheWheel::Silenced;
        }
    }

    /// What was made and not yet taken.
    pub fn made(&self) -> &[(Made, Instant)] {
        &self.made
    }

    /// What was made since the last call, in order.
    pub fn take_made(&mut self) -> Vec<(Made, Instant)> {
        std::mem::take(&mut self.made)
    }

    /// Who struck the notes among these: the device, only when nothing on this page struck one.
    pub fn struck_by(&self, made: &[(Made, Instant)]) -> Option<StruckBy> {
        let mut struck = made.iter().filter_map(|(made, _)| match *made {
            Made::Note(NoteEvent::On(pitch, _)) => Some(pitch),
            Made::Note(_) | Made::ForTheTake(_) | Made::CameToRest(_) => None,
        });
        let first = struck.next()?;
        let all_the_devices = std::iter::once(first)
            .chain(struck)
            .all(|pitch| self.sources.is_the_devices(pitch));
        Some(if all_the_devices {
            StruckBy::MidiDevice
        } else {
            StruckBy::ThisPage
        })
    }

    /// Nothing played these: what was struck among them, and is still held, does not sound.
    pub fn were_not_heard(&mut self, made: &[(Made, Instant)]) {
        for (made, _) in made {
            if let Made::Note(NoteEvent::On(pitch, _)) = *made {
                self.sources.was_not_heard(pitch);
                self.touched.was_not_heard(pitch);
            }
        }
    }

    /// Stops everything: what is held stays silent until its own source lets it go, and the
    /// sustain and the bend go back. Says whether there was anything to stop.
    pub fn silence(&mut self) -> bool {
        self.silence_at(Instant::now())
    }

    fn silence_at(&mut self, at: Instant) -> bool {
        let was_heard = self.is_heard();
        self.sources.silence();
        self.touched.let_go();
        self.lift_the_sustain(at);
        self.center_the_bend(at);
        self.make(vec![NoteEvent::Panic], at);
        was_heard
    }

    /// The page was left at this time, which no frame may have seen: what a frame that finds the
    /// focus gone does is done, and is not done again by one that finds it gone for the same
    /// leaving.
    pub fn page_was_left(&mut self, at: Instant) {
        self.silence_at(at);
        self.window_was_focused = false;
    }

    fn make(&mut self, notes: Vec<NoteEvent>, at: Instant) {
        for note in notes {
            self.keep(Made::Note(note), at);
        }
    }

    /// A device's message may have come while the last frame was drawn, before what that frame
    /// made and heard of after it: it is given the later time, since a take would read a note
    /// that ends before it begins as one that goes on to the take's end.
    fn keep(&mut self, made: Made, at: Instant) {
        let at = self.made_last_at.map_or(at, |last| last.max(at));
        self.made_last_at = Some(at);
        self.made.push((made, at));
    }

    /// What a device sent that is a take's alone, in its place among the notes.
    pub fn midi_for_the_take(&mut self, event: InputEvent, at: Instant) {
        self.keep(Made::ForTheTake(event), at);
    }

    pub fn midi_pressed(&mut self, pitch: u8, velocity: u8, at: Instant) {
        let notes = self.sources.midi_pressed(pitch, velocity);
        self.make(notes, at);
    }

    pub fn midi_released(&mut self, pitch: u8, at: Instant) {
        let notes = self.sources.midi_released(pitch);
        if notes.is_empty() && !self.holds(pitch) {
            // Not a note of this view's; it may end one a take was given in another.
            self.midi_for_the_take(InputEvent::NoteOff { pitch }, at);
        }
        self.make(notes, at);
    }

    /// The device said all its notes are off, or it is gone: what it holds is let go, and what it
    /// left sounding under a sustain ends, its keys let go before or not. A pedal of its own that
    /// is down is lifted.
    pub fn midi_emptied(&mut self, at: Instant) {
        let notes = self.sources.midi_emptied();
        self.make(notes, at);
        // The pedal in a take is the device's alone, so it comes up there even where a sustain of
        // the view's own stays on here: what the device played ends in both.
        self.keep(Made::CameToRest(LeftMoved::Pedal), at);
        if self.sustain_moved_by == MovedBy::Midi {
            self.lift_the_sustain(at);
        }
    }

    pub fn midi_bent(&mut self, bend: f32, at: Instant) {
        self.bend_to(bend, at);
        if self.pointer_on_the_wheel == PointerOnTheWheel::Bends {
            self.pointer_on_the_wheel = PointerOnTheWheel::Away;
        }
    }

    /// The device's pedal. A pedal that finds the sustain as it would set it has not moved it.
    pub fn midi_sustained(&mut self, sustain: bool, at: Instant) {
        if sustain != self.sustain {
            self.sustain_to(sustain, MovedBy::Midi, at);
        }
    }

    /// Sends the focus to the piano button once it is drawn, from a control that has gone.
    pub fn focus_the_piano(&mut self) {
        self.focus_piano = true;
    }

    fn highest_base(&self) -> u8 {
        HIGHEST_OCTAVE - 12 * (self.octaves - 1)
    }

    /// Draws as many octaves as leave a finger its width on a white key, in the width there is.
    fn fit_the_octaves(&mut self, ui: &egui::Ui, width: f32) {
        const OCTAVE: f32 = 7.0 * crate::layout::TOUCH_TARGET;
        self.octaves = if crate::layout::of(ui.ctx()).touch {
            let fit = (width - 2.0 * PIANO_EDGE) / OCTAVE;
            (fit as u8).clamp(1, OCTAVES)
        } else {
            OCTAVES
        };
        self.base = self.base.min(self.highest_base());
    }

    /// Moves the keyboard an octave, and says where it is.
    fn octave(&mut self, up: bool) -> String {
        let end = if up { self.highest_base() } else { LOWEST_BASE };
        if self.base == end {
            return if up {
                speech::HIGHEST_OCTAVE
            } else {
                speech::LOWEST_OCTAVE
            }
            .to_owned();
        }
        self.base = if up { self.base + 12 } else { self.base - 12 };
        speech::octave_changed(self.base, self.octaves)
    }
}

/// What one drawing of the keyboard is given besides its state.
pub struct Surroundings<'a> {
    pub announcer: &'a mut Announcer,
    /// A menu, a list or a window is up, and Escape is its own.
    pub behind_a_popup: bool,
    /// The application asks something in its own window, and what is typed is the question's.
    pub behind_a_question: bool,
}

/// What this frame's keys and buttons did, gathered as the controls are drawn.
#[derive(Default)]
struct Heard {
    letters: BTreeSet<u8>,
    escape: bool,
    all_notes_off: bool,
    behind_a_question: bool,
    said: Vec<String>,
}

#[cfg(test)]
impl KeyboardState {
    pub fn piano_drawn_on(&self) -> Option<Rect> {
        self.touched.drawn_on()
    }
}

/// Between the deck and the piano.
const DECK_GAP: f32 = 8.0;
/// The least height that leaves a finger its own under the black keys.
const TOUCH_PIANO: f32 = 124.0;
/// What the letters' line needs beside the controls to be read whole.
const KEY_HINT: f32 = 330.0;

/// The least height the view's piano has. In Wide its keys are the largest thing in the view, and
/// elsewhere a white key keeps a finger's height under the black ones.
fn piano_at_least(context: &egui::Context) -> f32 {
    if crate::layout::of(context).is_wide() {
        170.0
    } else {
        TOUCH_PIANO
    }
}

/// Draws the view, the controls that are played from anywhere first, and returns what its
/// commands say.
pub fn show(
    ui: &mut egui::Ui,
    patch: &mut Patch,
    state: &mut KeyboardState,
    badge: &TextureHandle,
    bend_range: f32,
    surroundings: Surroundings<'_>,
) -> Option<String> {
    if crate::layout::of(ui.ctx()).is_phone() {
        return show_on_a_phone(ui, patch, state, bend_range, surroundings);
    }
    let mut heard = hear_the_escape(ui, state, surroundings.behind_a_popup);
    heard.behind_a_question = surroundings.behind_a_question;
    state.fit_the_octaves(ui, ui.available_width());
    ui.horizontal_wrapped(|ui| {
        letters_switch(ui, state);
        performance_controls(ui, state, &mut heard);
        let button = piano_button(ui, state, surroundings.announcer);
        regions::prefer_stop(ui.ctx(), Region::Editor, button.id);
        if ui.available_size_before_wrap().x > KEY_HINT {
            key_hint(ui, state);
        }
    });
    ui.add_space(6.0);
    // The piano is given its height first, and the deck scrolls in what is left where that is
    // less than it needs.
    let height = ui.available_height() - DECK_GAP;
    let piano_height = (height * 0.42).clamp(piano_at_least(ui.ctx()), 320.0);
    let deck_room = (height - piano_height).max(0.0);
    let scroll = egui::ScrollArea::vertical()
        .id_salt("keyboard-view")
        .max_height(deck_room)
        .min_scrolled_height(0.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            crate::accessibility::following_the_focus(ui, |ui| {
                deck(ui, patch, state, badge, bend_range, deck_room, &mut heard);
            });
        });
    ui.add_space(DECK_GAP);
    hear_the_letters(ui, state, &mut heard);
    let height = ui.available_height().max(piano_height);
    let (keys, painter) = place_the_piano(ui, height);
    piano(ui, state, &keys, &painter, &mut heard);
    crate::accessibility::name_scroll_bars(ui.ctx(), scroll.id, speech::KEYBOARD);
    state.focus_before.remember(ui);
    finish(heard)
}

/// The view on a phone: a row or two of controls and the keys, as high as there is room for. The
/// deck comes over the upper half of the keys, or on a phone on its side beside them, when it is
/// asked for, and with it the controls that are not for playing with the fingers.
fn show_on_a_phone(
    ui: &mut egui::Ui,
    patch: &mut Patch,
    state: &mut KeyboardState,
    bend_range: f32,
    surroundings: Surroundings<'_>,
) -> Option<String> {
    /// The keys beside the deck, one octave of them.
    const KEYS_BESIDE: f32 = 7.0 * crate::layout::TOUCH_TARGET + 2.0 * PIANO_EDGE + 2.0;
    /// With less than this for it, the deck has the keys' room too.
    const LEAST_DECK: f32 = 96.0;
    /// The keys go this far into the margins, so that an octave of them on the narrowest phone is
    /// a finger's width each.
    const PAST_THE_MARGIN: f32 = 6.0;
    /// In a view lower than this the velocity is on the deck, and its row is the keys'.
    const WITH_VELOCITY: f32 = 320.0;
    const GAP: f32 = 4.0;
    let sideways = crate::layout::of(ui.ctx()).sideways;
    let mut heard = hear_the_escape(ui, state, surroundings.behind_a_popup);
    heard.behind_a_question = surroundings.behind_a_question;
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    let whole = ui.available_width();
    let deck_shown = state.deck_shown;
    let velocity_in_the_row = ui.available_height() >= WITH_VELOCITY;
    let keys_width = if deck_shown && sideways {
        KEYS_BESIDE
    } else if sideways {
        whole
    } else {
        whole + 2.0 * PAST_THE_MARGIN
    };
    state.fit_the_octaves(ui, keys_width);
    crate::layout::part(ui, "keyboard-controls", |ui| {
        ui.horizontal_wrapped(|ui| {
            octave_buttons(ui, state, &mut heard);
            sustain_switch(ui, state);
            let deck =
                ui.add(crate::layout::short_button(ui.ctx(), "XY & bend").selected(deck_shown));
            regions::prefer_stop(ui.ctx(), Region::Editor, deck.id);
            if deck.clicked() {
                state.deck_shown = !deck_shown;
                // What had the focus may be what goes.
                deck.request_focus();
                ui.ctx().request_repaint();
            }
            all_notes_off(ui, &mut heard);
            if !sideways && velocity_in_the_row {
                velocity(ui, state);
            }
        });
    });
    let height = ui.available_height();
    let piano = |ui: &mut egui::Ui, height: f32| {
        let place = Rect::from_min_size(ui.cursor().min, vec2(whole, height));
        let place = if sideways {
            place
        } else {
            place.expand2(vec2(PAST_THE_MARGIN, 0.0))
        };
        in_its_place(ui, "keys", place, |ui| place_the_piano(ui, height))
    };
    let mut keys = None;
    if !deck_shown {
        let_go_of_the_wheel(state);
        keys = Some(piano(ui, height));
    } else {
        let mut deck = |ui: &mut egui::Ui, height: f32| {
            deck_on_a_phone(
                ui,
                patch,
                state,
                bend_range,
                height,
                sideways || !velocity_in_the_row,
                &mut *surroundings.announcer,
                &mut heard,
            );
        };
        if sideways {
            let room = Rect::from_min_size(ui.cursor().min, vec2(whole, height));
            let (left, right) = room.split_left_right_at_x(room.right() - KEYS_BESIDE);
            let left = left.with_max_x(left.right() - GAP);
            // Each in its place whatever the other needs.
            in_its_place(ui, "deck", left, |ui| deck(ui, height));
            keys = Some(in_its_place(ui, "keys", right, |ui| {
                place_the_piano(ui, height)
            }));
        } else {
            let over_the_keys = height - TOUCH_PIANO.max(height * 0.42) - GAP;
            if over_the_keys >= LEAST_DECK {
                deck(ui, over_the_keys);
                keys = Some(piano(ui, ui.available_height()));
            } else {
                deck(ui, height);
            }
        }
    }
    let unplayed = Unplayed { heard, piano: keys };
    unplayed.play(ui, state)
}

/// Draws a part of the view in this place, which is what it has whatever it needs.
fn in_its_place<R>(
    ui: &mut egui::Ui,
    name: &str,
    place: Rect,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let place = egui::UiBuilder::new()
        .scope_id(egui::Id::unique(("in-its-place", name)))
        .max_rect(place)
        .layout(egui::Layout::top_down(egui::Align::Min));
    body(&mut ui.new_child(place))
}

/// The pointer that bent the wheel has nothing to hold once the wheel is not drawn.
fn let_go_of_the_wheel(state: &mut KeyboardState) {
    if state.pointer_on_the_wheel == PointerOnTheWheel::Bends {
        state.center_the_bend(Instant::now());
    }
    state.pointer_on_the_wheel = PointerOnTheWheel::Away;
}

/// The wheel and the two pads in the `room` there is, and under them, scrolled to, each one's
/// keyboard controls and the knob.
#[allow(clippy::too_many_arguments)]
fn deck_on_a_phone(
    ui: &mut egui::Ui,
    patch: &mut Patch,
    state: &mut KeyboardState,
    bend_range: f32,
    room: f32,
    with_velocity: bool,
    announcer: &mut Announcer,
    heard: &mut Heard,
) {
    const WHEEL: f32 = 60.0;
    const GAP: f32 = 4.0;
    /// What of the controls under the pads is in sight, so that they are found.
    const IN_SIGHT: f32 = 10.0;
    const LEAST: f32 = 88.0;
    /// An axis's slider and its number.
    const LEAST_AXIS: f32 = 140.0;
    let scroll = egui::ScrollArea::vertical()
        .id_salt("keyboard-view")
        .max_height(room)
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            crate::accessibility::following_the_focus(ui, |ui| {
                let height = (room - IN_SIGHT).max(LEAST);
                let under_the_wheel = crate::layout::of(ui.ctx()).target() + GAP;
                let width = ((ui.available_width() - WHEEL - 2.0 * GAP) / 2.0).floor();
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(WHEEL, height),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| pitch_wheel(ui, state, bend_range, height - under_the_wheel),
                    );
                    for (title, axes, color) in PADS {
                        performance_xy_pad(ui, patch, title, axes, vec2(width, height), color);
                    }
                });
                let whole = ui.available_width();
                let half = ((whole - GAP) / 2.0).floor();
                let beside = half >= LEAST_AXIS;
                let mut sliders = |ui: &mut egui::Ui| {
                    for (pad, (_, axes, _)) in ["XY 1", "XY 2"].into_iter().zip(PADS) {
                        ui.vertical(|ui| {
                            ui.set_width(if beside { half } else { whole });
                            theme::label(ui, pad);
                            axis_controls(ui, patch, pad, axes, heard);
                        });
                    }
                };
                if beside {
                    ui.horizontal_top(&mut sliders);
                } else {
                    sliders(ui);
                }
                ui.horizontal_wrapped(|ui| {
                    performance_knob_panel(ui, patch, vec2(128.0, 184.0), heard);
                    ui.vertical(|ui| {
                        center_the_wheel(ui, state, heard);
                        letters_switch(ui, state);
                        piano_button(ui, state, announcer);
                        if with_velocity {
                            velocity(ui, state);
                        }
                    });
                });
            });
        });
    crate::accessibility::name_scroll_bars(ui.ctx(), scroll.id, speech::KEYBOARD);
}

/// A compact keyboard that has been drawn and has not yet heard what plays it.
#[must_use = "it plays nothing until it is played"]
pub struct Unplayed {
    heard: Heard,
    /// None where the view is too low for keys.
    piano: Option<(egui::Response, egui::Painter)>,
}

/// The same performance input as the full keyboard page, without its XY deck. It is drawn first
/// and played by [`Unplayed::play`] once everything else on the page is drawn: whether a letter
/// is a field's is known only then. A view too low to share leaves the keys out: the letters, a
/// device and the controls play on.
pub fn show_compact(
    ui: &mut egui::Ui,
    state: &mut KeyboardState,
    with_keys: bool,
    surroundings: Surroundings<'_>,
) -> Unplayed {
    let mut heard = hear_the_escape(ui, state, surroundings.behind_a_popup);
    heard.behind_a_question = surroundings.behind_a_question;
    state.fit_the_octaves(ui, ui.available_width());
    let layout = crate::layout::of(ui.ctx());
    let narrow = !layout.is_wide();
    ui.scope(|ui| {
        if narrow {
            ui.spacing_mut().item_spacing.x = 6.0;
        }
        if layout.is_phone() {
            controls_on_a_phone(ui, state, surroundings.announcer, &mut heard);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            letters_switch(ui, state);
            performance_controls(ui, state, &mut heard);
            piano_button(ui, state, surroundings.announcer);
            if ui.available_size_before_wrap().x > KEY_HINT {
                key_hint(ui, state);
            }
        });
    });
    let piano = with_keys.then(|| {
        let touch = crate::layout::of(ui.ctx()).touch;
        place_the_piano(ui, if touch { TOUCH_PIANO } else { 90.0 })
    });
    Unplayed { heard, piano }
}

/// The small keyboard's controls in one row: what is pressed while playing in sight, and the rest
/// in a menu.
fn controls_on_a_phone(
    ui: &mut egui::Ui,
    state: &mut KeyboardState,
    announcer: &mut Announcer,
    heard: &mut Heard,
) {
    /// The row with Sustain in it.
    const WITH_SUSTAIN: f32 = 330.0;
    crate::layout::part(ui, "small-keyboard-controls", |ui| {
        ui.horizontal(|ui| {
            // On its side the view has no row for them.
            let sideways = crate::layout::of(ui.ctx()).sideways;
            let sustain_fits = !sideways && ui.available_width() >= WITH_SUSTAIN;
            if !sideways {
                octave_buttons(ui, state, heard);
            }
            if sustain_fits {
                sustain_switch(ui, state);
            }
            controls::menu_that_stays(ui, "Keys", |ui| {
                if sideways {
                    ui.horizontal(|ui| octave_buttons(ui, state, heard));
                }
                if !sustain_fits {
                    sustain_switch(ui, state);
                }
                letters_switch(ui, state);
                velocity(ui, state);
                all_notes_off(ui, heard);
                piano_button(ui, state, announcer);
            });
        });
    });
}

impl Unplayed {
    /// Hears the letters and the pointer, and returns what the keyboard's commands say.
    pub fn play(mut self, ui: &egui::Ui, state: &mut KeyboardState) -> Option<String> {
        hear_the_letters(ui, state, &mut self.heard);
        match &self.piano {
            Some((keys, painter)) => piano(ui, state, keys, painter, &mut self.heard),
            None => {
                state.touched.let_go();
                strike(ui, state, &BTreeSet::new(), &mut self.heard);
            }
        }
        state.focus_before.remember(ui);
        finish(self.heard)
    }
}

fn finish(heard: Heard) -> Option<String> {
    (!heard.said.is_empty()).then(|| heard.said.join(" "))
}

/// Whether the letters, Z, X and Escape are the keyboard's: the first control of either
/// keyboard, since what follows it is played from anywhere.
pub fn letters_switch(ui: &mut egui::Ui, state: &mut KeyboardState) {
    controls::switch(
        ui,
        "keyboard-letters",
        &mut state.letters_play,
        "LETTER KEYS",
        speech::LETTER_KEYS_PLAY,
    );
}

/// Whether the letters, Z, X and Escape are heard: the switch is on and no modifier is held.
fn hears_the_keys(ui: &egui::Ui, state: &KeyboardState) -> bool {
    state.letters_play && ui.input(|input| input.focused && !input.modifiers.any())
}

/// Heard before anything is drawn, so that what an Escape took the focus from is drawn with it.
fn hear_the_escape(ui: &egui::Ui, state: &KeyboardState, behind_a_popup: bool) -> Heard {
    let escape = hears_the_keys(ui, state)
        && ui.input(|input| input.key_pressed(KeyboardCommand::Silence.key()))
        && state
            .focus_before
            .escape_is_the_instruments(ui, behind_a_popup);
    Heard {
        escape,
        ..Heard::default()
    }
}

/// What the letters, Z and X do this frame. They act wherever the focus is, but in a field being
/// typed in, which is known only once the fields are drawn.
fn hear_the_letters(ui: &egui::Ui, state: &mut KeyboardState, heard: &mut Heard) {
    let letters = letters(crate::platform::of(ui.ctx()));
    let down: BTreeSet<Key> = ui.input(|input| {
        letters
            .iter()
            .map(|(key, _)| *key)
            .filter(|key| input.key_down(*key))
            .collect()
    });
    // One let go and struck again since the last frame is down in both, and is a new strike.
    let held_since: BTreeSet<Key> = std::mem::replace(&mut state.letters_down, down.clone())
        .into_iter()
        .filter(|key| down.contains(key) && !ui.input(|input| input.key_released(*key)))
        .collect();
    state.typed_letters.retain(|key| held_since.contains(key));
    if state.focus_before.a_field_has_the_keys(ui) {
        // One struck before the field had the focus sounds again once it is left.
        state.typed_letters.extend(down.difference(&held_since));
        return;
    }
    if heard.behind_a_question {
        // egui still says these are down. One struck before the question sounds until it is let go.
        state.typed_letters.extend(down.difference(&held_since));
    }
    if !hears_the_keys(ui, state) {
        return;
    }
    for (command, up) in [
        (KeyboardCommand::OctaveDown, false),
        (KeyboardCommand::OctaveUp, true),
    ] {
        let presses = ui.input(|input| input.num_presses(command.key()));
        if let Some(said) = (0..presses).map(|_| state.octave(up)).last() {
            heard.said.push(said);
            // The octave is shown above, and was drawn before this was known.
            ui.ctx().request_repaint();
        }
    }
    for (offset, (key, _)) in letters.iter().enumerate() {
        if down.contains(key) && !state.typed_letters.contains(key) {
            heard.letters.insert(state.base + offset as u8);
        }
    }
}

/// The octave, the velocity, the sustain and All notes off, in the row the caller has begun.
fn performance_controls(ui: &mut egui::Ui, state: &mut KeyboardState, heard: &mut Heard) {
    theme::label(ui, "OCTAVE");
    octave_buttons(ui, state, heard);
    velocity(ui, state);
    sustain_switch(ui, state);
    all_notes_off(ui, heard);
}

fn octave_buttons(ui: &mut egui::Ui, state: &mut KeyboardState, heard: &mut Heard) {
    // At an end the button stays enabled, since a disabled one is no stop, and says so.
    if fingers::pressed(
        &ui.add(crate::layout::short_button(ui.ctx(), "−"))
            .named(speech::OCTAVE_DOWN),
    ) {
        heard.said.push(state.octave(false));
    }
    ui.monospace(format!(
        "C{} – B{}",
        i16::from(state.base) / 12 - 1,
        i16::from(state.base) / 12 - 2 + i16::from(state.octaves)
    ));
    if fingers::pressed(
        &ui.add(crate::layout::short_button(ui.ctx(), "+"))
            .named(speech::OCTAVE_UP),
    ) {
        heard.said.push(state.octave(true));
    }
}

fn velocity(ui: &mut egui::Ui, state: &mut KeyboardState) {
    /// The least it is worked at. A row with less left has none of it.
    const LEAST: f32 = 150.0;
    const MOST: f32 = 190.0;
    let left = ui.available_size_before_wrap().x;
    let width = if left < LEAST { MOST } else { left.min(MOST) };
    ui.add(Rail::new(
        &mut state.velocity,
        1..=127,
        "keyboard-velocity",
        "VELOCITY",
        speech::VELOCITY,
        width,
    ));
}

fn sustain_switch(ui: &mut egui::Ui, state: &mut KeyboardState) {
    let mut sustain = state.sustain;
    let switch = controls::switch(
        ui,
        "keyboard-sustain",
        &mut sustain,
        "SUSTAIN",
        speech::SUSTAIN,
    )
    .explained("Hold released notes until sustain is turned off");
    let switched = if fingers::of(ui.ctx()).lead() {
        fingers::presses(&switch) % 2 == 1
    } else {
        switch.changed()
    };
    if switched {
        state.sustain_to(!state.sustain, MovedBy::View, Instant::now());
        ui.ctx().request_repaint();
    }
}

fn all_notes_off(ui: &mut egui::Ui, heard: &mut Heard) {
    heard.all_notes_off |= fingers::pressed(
        &ui.button("All notes off")
            .named(speech::ALL_NOTES_OFF)
            .explained("Escape · clear held notes and delay tails"),
    );
}

fn key_hint(ui: &mut egui::Ui, state: &KeyboardState) {
    ui.label(
        RichText::new(if state.letters_play {
            "A W S E D F T G Y H U J K…  ·  Z / X octave  ·  Esc silence"
        } else {
            speech::LETTERS_ARE_OFF
        })
        .size(theme::CAPTION)
        .color(theme::MUTED),
    );
}

/// The piano as a button: what a screen reader is told of the keys beneath it, read when it is
/// reached and again when it is pressed, and never while notes are played.
fn piano_button(
    ui: &mut egui::Ui,
    state: &mut KeyboardState,
    announcer: &mut Announcer,
) -> egui::Response {
    crate::layout::wrap_before_a_button(ui, "Piano");
    let response = ui
        .scope_builder(
            egui::UiBuilder::new().scope_id(egui::Id::unique("keyboard-piano")),
            |ui| ui.button("Piano"),
        )
        .inner;
    if std::mem::take(&mut state.focus_piano) {
        response.request_focus();
    }
    let name = announcer.on_demand_name(
        response.id,
        response.has_focus(),
        speech::piano(
            state.base,
            state.octaves,
            state.sources.sounding(),
            state.sustain,
        ),
        response.clicked(),
    );
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label(name);
        node.set_description(speech::PIANO_HELP);
    });
    response.on_hover_text(speech::PIANO_HELP)
}

/// What a pointer plays on and no key reaches, so it is no stop: the controls beside it are.
const POINTER_ONLY: Sense = Sense::CLICK.union(Sense::DRAG);

fn place_the_piano(ui: &mut egui::Ui, height: f32) -> (egui::Response, egui::Painter) {
    ui.allocate_painter(vec2(ui.available_width(), height), POINTER_ONLY)
}

/// The piano's keys, and the notes this frame's keys, pointer and commands make.
fn piano(
    ui: &egui::Ui,
    state: &mut KeyboardState,
    response: &egui::Response,
    painter: &egui::Painter,
    heard: &mut Heard,
) {
    let geometry = key_geometry(response.rect.shrink(PIANO_EDGE), state.base, state.octaves);
    let mut pointer = BTreeSet::new();
    let window_focused = ui.input(|input| input.focused);
    let fingers = crate::fingers::of(ui.ctx());
    if window_focused
        && !fingers.lead()
        && !crate::layout::press_is_cut(ui.ctx())
        && response.is_pointer_button_down_on()
        && ui.input(|input| input.pointer.primary_down())
        && let Some(position) = ui.input(|input| input.pointer.interact_pos())
        && let Some((_, pitch)) = key_at(&geometry, position)
    {
        pointer.insert(pitch);
    }
    state.touched.drawn_at(response.rect);
    // Behind a question it plays nothing, and a finger that stays down through one lifts first.
    if fingers.all_gone() || !ui.is_enabled() {
        state.touched.let_go();
    }
    let visible = response.rect.intersect(painter.clip_rect());
    for change in fingers.changes() {
        let came_down_here = ui.is_enabled() && change.began_on(response, visible);
        state
            .touched
            .change(change, came_down_here, key_at(&geometry, change.at));
    }
    strike(ui, state, &pointer, heard);
    let sounding = state.sources.sounding();
    let letters = letters(crate::platform::of(ui.ctx()));
    for key in &geometry {
        draw_key(
            painter,
            key,
            sounding.contains(&key.pitch),
            state.base,
            letters,
        );
    }
}

/// The keyboard while a panel is in its view's place: what the pointer and fingers held is let
/// go, and what is not on the screen plays on.
pub fn play_covered(
    ui: &egui::Ui,
    state: &mut KeyboardState,
    behind_a_popup: bool,
    behind_a_question: bool,
) -> Option<String> {
    let mut heard = hear_the_escape(ui, state, behind_a_popup);
    heard.behind_a_question = behind_a_question;
    hear_the_letters(ui, state, &mut heard);
    state.touched.let_go();
    let_go_of_the_wheel(state);
    strike(ui, state, &BTreeSet::new(), &mut heard);
    state.focus_before.remember(ui);
    finish(heard)
}

/// The notes this frame's letters, pointer, fingers and commands make.
fn strike(ui: &egui::Ui, state: &mut KeyboardState, pointer: &BTreeSet<u8>, heard: &mut Heard) {
    let window_focused = ui.input(|input| input.focused);
    let touched = state.touched.held(ui.input(|input| input.time));
    let notes = state
        .sources
        .hold(&heard.letters, pointer, &touched, state.velocity);
    // A window that loses the focus hears no key let go.
    let focus_lost =
        std::mem::replace(&mut state.window_was_focused, window_focused) && !window_focused;
    if heard.escape || heard.all_notes_off || focus_lost {
        // What was pressed in the frame that silences is held, and never struck.
        let was_heard = state.silence();
        if heard.all_notes_off || (heard.escape && was_heard) {
            heard.said.push(speech::SILENCED.to_owned());
        }
        ui.ctx().request_repaint();
    } else if std::mem::take(&mut state.strikes_nothing_this_frame) {
        state.sources.silence();
        state.touched.let_go();
    } else {
        state.make(notes, Instant::now());
    }
}

/// The width of a pad's sliders where they stand beside it.
const SLIDERS_BESIDE: f32 = 144.0;

/// The wheel, the two pads and the knob, each with its keyboard controls, in `room` or the least
/// they need.
fn deck(
    ui: &mut egui::Ui,
    patch: &mut Patch,
    state: &mut KeyboardState,
    badge: &TextureHandle,
    bend_range: f32,
    room: f32,
    heard: &mut Heard,
) {
    /// The least width an XY pad is played at.
    const PAD: f32 = 110.0;
    let sliders = axis_controls_height(ui.ctx());
    let higher = crate::layout::of(ui.ctx()).target() - crate::layout::MOUSE_TARGET;
    let narrow = !crate::layout::of(ui.ctx()).is_wide();
    let plate_width = if narrow { 104.0 } else { 136.0 };
    let knob_width = if narrow { 108.0 } else { 132.0 };
    let pad_width = ((ui.available_width() - plate_width - knob_width - 28.0) / 2.0).max(150.0);
    // Where the sliders under a pad would leave too little of it, they stand beside it, if that
    // leaves enough of its width.
    let beside = room < sliders + 190.0 && pad_width >= PAD + SLIDERS_BESIDE + 8.0;
    let under_a_pad = if beside { 0.0 } else { sliders };
    let deck_height = room.clamp(under_a_pad + 172.0 + 2.0 * higher, under_a_pad + 260.0);
    let pad_height = deck_height - under_a_pad;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(plate_width, deck_height),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                let mut left = deck_height - 132.0 - 2.0 * higher;
                let width = (plate_width - 12.0).min(pad_height * 0.47);
                if left - width * 0.6 >= 80.0 {
                    ui.image((badge.id(), vec2(width, width * 0.6)));
                    left -= width * 0.6;
                }
                theme::label(ui, "PITCH");
                let height = left.max(48.0);
                pitch_wheel(ui, state, bend_range, height);
                center_the_wheel(ui, state, heard);
            },
        );
        for (pad, (title, axes, color)) in ["XY 1", "XY 2"].into_iter().zip(PADS) {
            let layout = if beside {
                egui::Layout::left_to_right(egui::Align::Min)
            } else {
                egui::Layout::top_down(egui::Align::Center)
            };
            ui.allocate_ui_with_layout(vec2(pad_width, deck_height), layout, |ui| {
                let gap = ui.spacing().item_spacing.x;
                let across = if beside {
                    pad_width - SLIDERS_BESIDE - gap
                } else {
                    pad_width
                };
                performance_xy_pad(ui, patch, title, axes, vec2(across, pad_height), color);
                let mut sliders = |ui: &mut egui::Ui| axis_controls(ui, patch, pad, axes, heard);
                if beside {
                    ui.vertical(|ui| {
                        ui.set_width(SLIDERS_BESIDE);
                        sliders(ui);
                    });
                } else {
                    sliders(ui);
                }
            });
        }
        performance_knob_panel(ui, patch, vec2(knob_width, deck_height), heard);
    });
}

/// The two pads: their titles, what moves each axis and their colours.
const PADS: [(&str, [PerformanceSource; 2], Color32); 2] = [
    (
        "01 / XY 1",
        [PerformanceSource::Xy1X, PerformanceSource::Xy1Y],
        theme::RED,
    ),
    (
        "02 / XY 2",
        [PerformanceSource::Xy2X, PerformanceSource::Xy2Y],
        theme::PURPLE,
    ),
];

fn pitch_wheel(ui: &mut egui::Ui, state: &mut KeyboardState, bend_range: f32, height: f32) {
    let now = Instant::now();
    let mut bend = state.bend;
    let pointer = Wheel::new(
        &mut bend,
        -1.0..=1.0,
        "keyboard-bend",
        speech::PITCH_BEND,
        height,
    )
    .words(&|bend| speech::bend_value(bend, bend_range))
    .help(&speech::bend_help(bend_range))
    .pointer_moves_it(state.pointer_on_the_wheel != PointerOnTheWheel::Silenced)
    .show(ui);
    state.bend_to(bend, now);
    // A button let go while another window has the focus is never heard of.
    let pointer = match pointer {
        WheelPointer::Down if !ui.input(|input| input.focused) => WheelPointer::LetGo,
        pointer => pointer,
    };
    // A press and a release in one frame are the pointer's too.
    if pointer != WheelPointer::Away && state.pointer_on_the_wheel == PointerOnTheWheel::Away {
        state.pointer_on_the_wheel = PointerOnTheWheel::Bends;
    }
    // However the pointer let go: a click, a release outside the window, a lost focus. A bend set
    // from the keys, or by a device, stays.
    if pointer != WheelPointer::Down
        && std::mem::take(&mut state.pointer_on_the_wheel) == PointerOnTheWheel::Bends
    {
        state.bend_to(0.0, now);
    }
    ui.label(
        RichText::new(format!("{:+.2} st", state.bend * bend_range))
            .monospace()
            .color(theme::IVORY),
    );
}

fn center_the_wheel(ui: &mut egui::Ui, state: &mut KeyboardState, heard: &mut Heard) {
    if ui
        .button("Center")
        .named(speech::CENTER_PITCH_BEND)
        .on_hover_text("Return the pitch bend to its center")
        .clicked()
    {
        state.center_the_bend(Instant::now());
        heard.said.push(speech::PITCH_BEND_CENTERED.to_owned());
    }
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
    [x_source, y_source]: [PerformanceSource; 2],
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

/// What this axis or the knob moves in this patch.
fn moves(patch: &Patch, source: PerformanceSource) -> Moves {
    let routes = patch.effective_performance_routes();
    let assigned = source_routes(&routes, source);
    let Some(first) = assigned.first() else {
        return Moves::Nothing;
    };
    let active: Vec<_> = assigned
        .iter()
        .filter(|route| route.destination.is_active_for(patch))
        .collect();
    match active.first() {
        Some(route) => Moves::Active {
            destination: route.destination,
            depth: route.depth,
            others: active.len() - 1,
        },
        None => Moves::Inactive {
            destination: first.destination,
            reason: first
                .destination
                .inactive_reason(patch)
                .unwrap_or("Not in use"),
        },
    }
}

/// Takes up a new position of one axis or the knob, writing the patch only when it moved.
fn set_position(patch: &mut Patch, source: PerformanceSource, position: f32) {
    if patch.effective_performance_values()[source.index()] != position {
        patch.performance_mut_or_insert_legacy().values[source.index()] = position;
    }
}

/// Under a pad, each of its axes as a control of its own, since one stop cannot say two values,
/// and a Center that does what a double click on the pad does.
fn axis_controls(
    ui: &mut egui::Ui,
    patch: &mut Patch,
    pad: &str,
    axes: [PerformanceSource; 2],
    heard: &mut Heard,
) {
    ui.spacing_mut().item_spacing.y = AXIS_CONTROLS_GAP;
    for axis in axes {
        let moves = moves(patch, axis);
        let mut position = patch.effective_performance_values()[axis.index()];
        ui.add(
            Rail::new(
                &mut position,
                0.0..=1.0,
                ("keyboard-axis", axis),
                axis.short_label(),
                &speech::axis_name(axis.label(), &moves),
                ui.available_width(),
            )
            .unit(Unit::Percent)
            .step(POSITION_STEP)
            .words(&|position| speech::position_value(position, &moves))
            .help(&speech::axis_help(&moves)),
        );
        set_position(patch, axis, position);
    }
    if ui
        .button("Center")
        .named(speech::center_pad(pad))
        .on_hover_text("Return both axes to the center")
        .clicked()
    {
        for axis in axes {
            set_position(patch, axis, 0.5);
        }
        heard.said.push(speech::pad_centered(pad));
    }
}

fn performance_knob_panel(ui: &mut egui::Ui, patch: &mut Patch, size: Vec2, heard: &mut Heard) {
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
    let moves = moves(patch, PerformanceSource::Knob);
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
                    .size(theme::CAPTION)
                    .color(theme::GREEN),
            );
            ui.add_space(4.0);
            ui.add(
                Knob::new(
                    &mut knob_value,
                    0.0..=1.0,
                    "performance-knob",
                    "KNOB",
                    speech::PERFORMANCE_KNOB,
                )
                .unit(Unit::Percent)
                .step(POSITION_STEP)
                .words(&|position| speech::position_value(position, &moves))
                .help(&speech::knob_help(&moves)),
            );
            ui.label(
                RichText::new(destination)
                    .size(theme::CAPTION)
                    .color(theme::MUTED),
            );
            ui.label(
                RichText::new(readout)
                    .monospace()
                    .size(theme::CAPTION)
                    .color(if active { theme::IVORY } else { theme::MUTED }),
            );
            if ui
                .button("Center")
                .named(speech::CENTER_PERFORMANCE_KNOB)
                .on_hover_text("Return the performance knob to its center")
                .clicked()
            {
                knob_value = 0.5;
                heard
                    .said
                    .push(speech::PERFORMANCE_KNOB_CENTERED.to_owned());
            }
        });
    });
    set_position(patch, PerformanceSource::Knob, knob_value);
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
    /// A pad less high than this has its title and its axes in one line, and no more words.
    const WITH_WORDS: f32 = 170.0;
    let low = outer.height() < WITH_WORDS;
    let pad = if low {
        Rect::from_min_max(outer.min + vec2(4.0, 20.0), outer.max - vec2(4.0, 4.0))
    } else {
        Rect::from_min_max(outer.min + vec2(12.0, 34.0), outer.max - vec2(12.0, 48.0))
    };
    let id = ui.make_persistent_id(("performance-xy-pad", title));
    let response = ui.interact(pad, id, POINTER_ONLY);
    let painter = ui.painter();
    painter.rect_filled(outer, 4.0, theme::PANEL);
    painter.rect_stroke(
        outer,
        4.0,
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    if low {
        theme::text_within(
            painter,
            outer.width() - 10.0,
            outer.min + vec2(5.0, 10.0),
            &format!("{}  {axes}", title.split_at(5).1),
            FontId::proportional(theme::CAPTION),
            theme::text_color(color),
        );
    } else {
        painter.text(
            outer.min + vec2(12.0, 14.0),
            Align2::LEFT_CENTER,
            title,
            FontId::monospace(theme::CAPTION),
            theme::text_color(color),
        );
    }
    painter.rect_filled(pad, 2.0, theme::BACKGROUND);
    painter.rect_stroke(
        pad,
        2.0,
        Stroke::new(1.0, theme::CONTROL_OUTLINE),
        egui::StrokeKind::Outside,
    );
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
    let cut = crate::layout::press_is_cut(ui.ctx());
    if response.double_clicked() && !cut {
        *point = vec2(0.5, 0.5);
        changed = true;
    } else if (response.is_pointer_button_down_on() || response.clicked())
        && !cut
        && let Some(position) = response.interact_pointer_pos()
    {
        *point = vec2(
            ((position.x - pad.left()) / pad.width()).clamp(0.0, 1.0),
            ((pad.bottom() - position.y) / pad.height()).clamp(0.0, 1.0),
        );
        changed = true;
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
    if !low {
        theme::text_within(
            painter,
            outer.width() - 24.0,
            pos2(outer.left() + 12.0, outer.bottom() - 31.0),
            axes,
            FontId::proportional(theme::CAPTION),
            theme::MUTED,
        );
        theme::text_within(
            painter,
            outer.width() - 24.0,
            pos2(outer.left() + 12.0, outer.bottom() - 13.0),
            value,
            FontId::monospace(theme::CAPTION),
            if enabled { theme::IVORY } else { theme::MUTED },
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::Crosshair)
        .on_hover_text(speech::PAD_HINT);
    changed
}

struct PianoKey {
    pitch: u8,
    rect: Rect,
    black: bool,
}

fn key_geometry(rect: Rect, base: u8, octaves: u8) -> Vec<PianoKey> {
    let width = rect.width() / (7.0 * f32::from(octaves));
    let mut keys = Vec::with_capacity(12 * usize::from(octaves));
    let mut whites = 0;
    for offset in 0..12 * octaves {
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

/// The key under `position`: its place among those drawn, and its pitch.
fn key_at(keys: &[PianoKey], position: Pos2) -> Option<(usize, u8)> {
    keys.iter()
        .rev()
        .enumerate()
        .find(|(_, key)| key.rect.contains(position))
        .map(|(place, key)| (place, key.pitch))
}

fn draw_key(
    painter: &egui::Painter,
    key: &PianoKey,
    down: bool,
    base: u8,
    letters: &[(Key, &str)],
) {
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
    let text_color = theme::words_on(fill);
    if key.pitch.is_multiple_of(12) {
        painter.text(
            rect.center_bottom() - vec2(0.0, 21.0),
            Align2::CENTER_BOTTOM,
            format!("C{}", i16::from(key.pitch) / 12 - 1),
            FontId::monospace(theme::CAPTION),
            text_color,
        );
    }
    if let Some((_, label)) = letters.get(usize::from(key.pitch - base)) {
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
            FontId::monospace(theme::CAPTION),
            text_color,
        );
    }
}

#[cfg(test)]
mod tests;
