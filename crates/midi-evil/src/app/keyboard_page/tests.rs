//! The Keyboard view through whole frames of the application: every control by its keys and by
//! name, what each says, what an instrument is sent and what a take is given.

use std::{cell::RefCell, rc::Rc, time::Duration};

use evil_synth::{LiveControls, PERFORMANCE_SOURCE_COUNT, Patch};
use web_time::Instant;

use super::super::test_harness::*;
use super::*;
use crate::midi_input::scripted::{ScriptedMidi, port};
use crate::midi_ports::MidiStanding;
use egui::{
    Key,
    accesskit::{Action, ActionData, Node, NodeId},
};

mod browser;
mod left_moved;

#[derive(Default)]
struct Played {
    starts: usize,
    notes: Vec<NoteEvent>,
    sustain: bool,
    bend: f32,
    values: [f32; PERFORMANCE_SOURCE_COUNT],
    refuse_start: Option<String>,
    refuse_update: Option<String>,
    state: Option<LiveState>,
    starts_with_the_view: bool,
    /// The name of the patch the last instrument was started with.
    patch: String,
    notes_at_once: Option<u8>,
    refused_change: Option<LiveRefusal>,
    /// The page was left then, and nobody has asked yet.
    left_at: Option<Instant>,
}

/// A live output that sounds nothing and keeps what it is sent.
#[derive(Clone, Default)]
struct ScriptedLive(Rc<RefCell<Played>>);

impl ScriptedLive {
    fn take_notes(&self) -> Vec<NoteEvent> {
        std::mem::take(&mut self.0.borrow_mut().notes)
    }
}

impl LiveOutput for ScriptedLive {
    fn starts_with_the_view(&self) -> bool {
        self.0.borrow().starts_with_the_view
    }

    fn take_leaving(&mut self) -> Option<Instant> {
        self.0.borrow_mut().left_at.take()
    }

    fn start(
        &mut self,
        patch: &Patch,
        _controls: &LiveControls,
    ) -> Result<Box<dyn LiveInstrument>, String> {
        let mut played = self.0.borrow_mut();
        played.starts += 1;
        played.patch.clone_from(&patch.name);
        match &played.refuse_start {
            Some(reason) => Err(reason.clone()),
            None => Ok(Box::new(self.clone())),
        }
    }

    fn start_pads(
        &mut self,
        _kit: &evil_beats::DrumKit,
    ) -> Result<Box<dyn crate::live_output::LivePads>, String> {
        Err("this script plays no pads".to_owned())
    }
}

impl LiveInstrument for ScriptedLive {
    fn state(&self) -> LiveState {
        self.0.borrow().state.clone().unwrap_or(LiveState::Ready)
    }

    fn sample_rate(&self) -> u32 {
        evil_synth::preset("lead").unwrap().sample_rate
    }

    fn notes_at_once(&self) -> Option<u8> {
        self.0.borrow().notes_at_once
    }

    fn take_refused_change(&mut self) -> Option<LiveRefusal> {
        self.0.borrow_mut().refused_change.take()
    }

    fn update_performance_only(
        &mut self,
        values: [f32; PERFORMANCE_SOURCE_COUNT],
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) -> Result<(), String> {
        let mut played = self.0.borrow_mut();
        if let Some(reason) = &played.refuse_update {
            return Err(reason.clone());
        }
        played.values = values;
        played.bend = controls.bend;
        played.sustain = sustain;
        played.notes.extend(events);
        Ok(())
    }

    fn update(
        &mut self,
        patch: &Patch,
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) -> Result<(), String> {
        self.update_performance_only(
            patch.effective_performance_values(),
            controls,
            sustain,
            events,
        )
    }
}

fn settle(harness: &mut Harness) {
    for _ in 0..3 {
        harness.run(vec![]);
    }
}

/// A project of one synth track, shown in `view`, playing through a scripted instrument.
fn shown_in(view: View) -> (Harness, ScriptedLive) {
    let mut harness = Harness::new(project_with(&[&[]]));
    let live = ScriptedLive::default();
    harness.app.live_output = Box::new(live.clone());
    harness.app.select_view(view);
    settle(&mut harness);
    (harness, live)
}

/// The same, with a device chosen as the MIDI input.
fn with_a_device() -> (Harness, ScriptedLive, ScriptedMidi) {
    let (mut harness, live) = shown_in(View::Keyboard);
    let midi = ScriptedMidi::new(MidiStanding::Granted, MidiStanding::Granted);
    midi.set_ports(vec![port("a", "Keys")]);
    harness.read_midi_from(&midi);
    settle(&mut harness);
    let list = harness.node("MIDI input port").0;
    harness.action(list, Action::Click, None);
    harness.run(vec![]);
    harness.click("Keys");
    settle(&mut harness);
    assert_eq!(midi.listeners("a"), 1);
    (harness, live, midi)
}

fn focus(harness: &mut Harness, name: &str) {
    let node = harness.node(name).0;
    harness.action(node, Action::Focus, None);
    harness.run(vec![]);
}

fn focused_name(harness: &Harness) -> String {
    harness
        .focused()
        .and_then(|widget| harness.node_of(widget))
        .and_then(|node| node.label().map(str::to_owned))
        .unwrap_or_default()
}

/// Everything announced over the frames a command takes to settle.
fn said_after(harness: &mut Harness, events: Vec<egui::Event>) -> Vec<String> {
    harness.run(events);
    let mut said = harness.announcements();
    for _ in 0..4 {
        harness.run(vec![]);
        said.extend(harness.announcements());
    }
    said
}

fn click(node: NodeId) -> egui::Event {
    egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: Action::Click,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node: node,
        data: None,
    })
}

fn said_by(harness: &mut Harness, name: &str) -> Vec<String> {
    let node = harness.node(name).0;
    said_after(harness, vec![click(node)])
}

fn values(harness: &Harness) -> [f32; PERFORMANCE_SOURCE_COUNT] {
    harness
        .app
        .patch_lab
        .as_ref()
        .unwrap()
        .patch
        .effective_performance_values()
}

fn number(harness: &Harness, name: &str) -> f64 {
    harness.node(name).1.numeric_value().unwrap()
}

fn center_of(node: &Node) -> egui::Pos2 {
    let bounds = node.bounds().unwrap();
    egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    )
}

fn pointer(position: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

const XY_1_X: &str = "XY 1 X, Filter cutoff";
const XY_1_Y: &str = "XY 1 Y, Filter resonance";

/// Every stop of the view, in order, by Tab from its first control.
fn walk(harness: &mut Harness) -> Vec<String> {
    focus(harness, "Letter keys play notes");
    let mut stops = vec![focused_name(harness)];
    for _ in 0..60 {
        harness.run(vec![plain(Key::Tab)]);
        harness.run(vec![]);
        let name = focused_name(harness);
        if name.is_empty() || name == stops[0] {
            break;
        }
        stops.push(name);
        if stops.last().is_some_and(|name| name.starts_with("Piano: ")) {
            break;
        }
    }
    stops
}

#[test]
fn every_stop_of_the_view_is_named_once_and_the_switch_is_the_first() {
    let (mut harness, _) = shown_in(View::Keyboard);
    let stops = walk(&mut harness);
    assert_eq!(
        stops,
        [
            "Letter keys play notes",
            "Edit / save synth patch",
            "Octave down",
            "Octave up",
            "Velocity",
            "Velocity, value",
            "Sustain",
            "All notes off",
            "Pitch bend",
            "Pitch bend, value",
            "Center pitch bend",
            XY_1_X,
            "XY 1 X, Filter cutoff, value",
            XY_1_Y,
            "XY 1 Y, Filter resonance, value",
            "Center XY 1",
            "XY 2 X, Delay time (seconds)",
            "XY 2 X, Delay time (seconds), value",
            "XY 2 Y, Delay mix",
            "XY 2 Y, Delay mix, value",
            "Center XY 2",
            "Performance knob",
            "Performance knob, value",
            "Center performance knob",
            "Piano: C3 to B5. Holding nothing. Sustain off.",
        ]
    );
    for view in [View::Keyboard, View::Synth] {
        harness.app.select_view(view);
        settle(&mut harness);
        let own = walk(&mut harness);
        let names: Vec<_> = harness
            .nodes()
            .iter()
            .filter(|node| node.supports_action(Action::Focus))
            .map(|node| node.label().unwrap_or_default().to_owned())
            .collect();
        assert!(
            // The patch editor above the smaller keyboard is not this view's.
            view == View::Synth || names.iter().all(|name| !name.is_empty()),
            "{names:?}"
        );
        for name in own {
            let carrying = names.iter().filter(|other| **other == name).count();
            assert_eq!(carrying, 1, "{view:?}: {name}");
        }
    }
}

#[test]
fn no_control_is_drawn_over_another_or_past_the_side_at_either_width() {
    for (view, width) in [
        (View::Keyboard, 900.0),
        (View::Keyboard, 1440.0),
        (View::Synth, 900.0),
        (View::Synth, 1440.0),
    ] {
        let (mut harness, _) = shown_in(view);
        harness.width = width;
        settle(&mut harness);
        let drawn: Vec<_> = walk(&mut harness)
            .into_iter()
            .map(|name| {
                let bounds = harness.node(&name).1.bounds().unwrap();
                (name, bounds)
            })
            .collect();
        for (index, (name, bounds)) in drawn.iter().enumerate() {
            assert!(bounds.x1 <= f64::from(width), "{view:?} {width}: {name}");
            assert!(bounds.height() >= 24.0, "large enough to press: {name}");
            for (other, over) in &drawn[index + 1..] {
                let shared = bounds.intersect(*over);
                assert!(
                    shared.width() <= 0.5 || shared.height() <= 0.5,
                    "{view:?} {width}: {name} and {other}"
                );
            }
        }
    }
}

#[test]
fn the_keyboard_under_the_synth_view_has_the_same_first_controls() {
    let (mut harness, live) = shown_in(View::Synth);
    assert_eq!(
        walk(&mut harness),
        [
            "Letter keys play notes",
            "Octave down",
            "Octave up",
            "Velocity",
            "Velocity, value",
            "Sustain",
            "All notes off",
            "Piano: C3 to B5. Holding nothing. Sustain off.",
        ]
    );
    harness.click("Letter keys play notes");
    harness.app.select_view(View::Keyboard);
    settle(&mut harness);
    harness.run_holding(vec![plain(Key::A)]);
    assert_eq!(live.0.borrow().starts, 0, "one switch, shared and kept");
}

#[test]
fn f6_lands_on_the_piano_which_reads_what_is_held_when_asked() {
    let (mut harness, _) = shown_in(View::Keyboard);
    for _ in 0..4 {
        harness.key(plain(Key::F6));
        if focused_name(&harness).starts_with("Piano") {
            break;
        }
    }
    assert_eq!(
        focused_name(&harness),
        "Piano: C3 to B5. Holding nothing. Sustain off."
    );
    harness.run_holding(vec![plain(Key::A), plain(Key::D), plain(Key::G)]);
    settle(&mut harness);
    assert_eq!(
        focused_name(&harness),
        "Piano: C3 to B5. Holding nothing. Sustain off.",
        "playing says nothing"
    );
    assert_eq!(harness.announcements(), Vec::<String>::new());
    harness.key(plain(Key::Enter));
    assert_eq!(
        focused_name(&harness),
        "Piano: C3 to B5. Holding C3, E3, G3. Sustain off."
    );
    assert_eq!(
        said_after(&mut harness, vec![plain(Key::Enter)]),
        ["Piano: C3 to B5. Holding C3, E3, G3. Sustain off."],
        "the same reading asked for again is said"
    );
}

#[test]
fn a_chord_goes_on_sounding_through_a_change_of_each_control() {
    let (mut harness, live) = shown_in(View::Keyboard);
    harness.run_holding(vec![plain(Key::A), plain(Key::D)]);
    assert_eq!(
        live.take_notes(),
        [NoteEvent::On(48, 100), NoteEvent::On(52, 100)]
    );
    for name in [
        "Velocity",
        "Pitch bend",
        XY_1_X,
        XY_1_Y,
        "XY 2 X, Delay time (seconds)",
        "XY 2 Y, Delay mix",
        "Performance knob",
    ] {
        let before = number(&harness, name);
        focus(&mut harness, name);
        for key in [Key::ArrowUp, Key::PageDown, Key::Home, Key::ArrowRight] {
            harness.key(plain(key));
            assert_ne!(number(&harness, name), before, "{name}, {key:?}");
        }
        harness.key(plain(Key::End));
        assert_eq!(focused_name(&harness), name);
        assert_eq!(live.take_notes(), [], "{name}");
    }
    for name in [
        "Center pitch bend",
        "Center XY 1",
        "Center XY 2",
        "Center performance knob",
        "Sustain",
        "Sustain",
    ] {
        harness.click(name);
        assert_eq!(live.take_notes(), [], "{name}");
    }
    assert_eq!(values(&harness), [0.5; PERFORMANCE_SOURCE_COUNT]);
    assert_eq!(harness.app.keyboard.bend(), 0.0);
}

#[test]
fn each_axis_takes_its_own_keys_and_says_what_it_moves() {
    let (mut harness, live) = shown_in(View::Keyboard);
    assert!(
        harness
            .app
            .patch_lab
            .as_ref()
            .unwrap()
            .patch
            .performance
            .is_none(),
        "opening the view writes nothing to the patch"
    );
    harness.run_holding(vec![plain(Key::A)]);
    focus(&mut harness, XY_1_X);
    harness.key(plain(Key::ArrowRight));
    assert_eq!(values(&harness), [0.52, 0.5, 0.5, 0.5, 0.5]);
    assert_eq!(live.0.borrow().values, [0.52, 0.5, 0.5, 0.5, 0.5]);
    harness.key(plain(Key::PageUp));
    let axis = harness.node(XY_1_X).1;
    assert_eq!(axis.numeric_value(), Some(72.0));
    assert_eq!(axis.value(), Some("72 percent, plus 1.32 octaves"));
    assert_eq!(
        axis.description(),
        Some("In percent. 100 is plus 3.00 octaves.")
    );
    focus(&mut harness, XY_1_Y);
    harness.key(plain(Key::Home));
    assert_eq!(values(&harness)[1], 0.0);
    // The lead has no delay, so what the second pad moves is not in use.
    let axis = harness.node("XY 2 Y, Delay mix").1;
    assert_eq!(
        (axis.value(), axis.description()),
        (
            Some("50 percent. Inactive: enable delay."),
            Some("In percent. Inactive: enable delay.")
        )
    );
    harness
        .app
        .patch_lab
        .as_mut()
        .unwrap()
        .patch
        .performance_mut_or_insert_legacy()
        .routes
        .clear();
    settle(&mut harness);
    let axis = harness.node("XY 1 X, unassigned").1;
    assert_eq!(
        axis.value(),
        Some("72 percent. No route of this patch uses it.")
    );
    assert_eq!(said_by(&mut harness, "Center XY 1"), ["XY 1 centered."]);
    assert_eq!(values(&harness)[..2], [0.5, 0.5]);
    focus(&mut harness, "Performance knob");
    harness.key(plain(Key::End));
    assert_eq!(values(&harness)[4], 1.0);
    assert_eq!(
        said_by(&mut harness, "Center performance knob"),
        ["Performance knob centered."]
    );
    assert_eq!(values(&harness)[4], 0.5);
}

#[test]
fn a_bend_set_from_the_keys_stays_until_center() {
    let (mut harness, live) = shown_in(View::Keyboard);
    harness.run_holding(vec![plain(Key::A)]);
    focus(&mut harness, "Pitch bend");
    harness.key(plain(Key::PageUp));
    settle(&mut harness);
    let wheel = harness.node("Pitch bend").1;
    assert_eq!(wheel.numeric_value(), Some(10.0));
    assert_eq!(wheel.value(), Some("plus 0.20 semitones"));
    assert_eq!(
        wheel.description(),
        Some("In percent. 100 is plus 2.00 semitones.")
    );
    assert!((live.0.borrow().bend - 0.1).abs() < 1e-6);
    let wheel = harness.node("Pitch bend").0;
    harness.action(
        wheel,
        Action::SetValue,
        Some(ActionData::NumericValue(-50.0)),
    );
    settle(&mut harness);
    assert_eq!(harness.app.keyboard.bend(), -0.5);
    assert_eq!(
        said_by(&mut harness, "Center pitch bend"),
        ["Pitch bend centered."]
    );
    assert_eq!(live.0.borrow().bend, 0.0);
}

/// Near the wheel's top, well above its center.
fn up_the_wheel(harness: &Harness) -> egui::Pos2 {
    let wheel = harness.node("Pitch bend").1;
    let bounds = wheel.bounds().unwrap();
    egui::pos2(center_of(&wheel).x, bounds.y0 as f32 + 8.0)
}

#[test]
fn the_pointers_bend_springs_back_however_the_pointer_lets_go() {
    let (mut harness, live) = shown_in(View::Keyboard);
    harness.run_holding(vec![plain(Key::A)]);
    let position = up_the_wheel(&harness);
    let outside = egui::pos2(-50.0, position.y);
    for (how, last) in [
        ("a click with no drag", vec![pointer(position, false)]),
        (
            "a release outside the window",
            vec![egui::Event::PointerMoved(outside), pointer(outside, false)],
        ),
        ("the pointer gone", vec![egui::Event::PointerGone]),
    ] {
        harness.run_holding(vec![
            egui::Event::PointerMoved(position),
            pointer(position, true),
        ]);
        assert!(live.0.borrow().bend > 0.5, "{how}");
        harness.run(vec![]);
        assert!(live.0.borrow().bend > 0.5, "{how}: held, it stays");
        harness.run(last);
        harness.run(vec![pointer(position, false)]);
        harness.run(vec![]);
        assert_eq!(live.0.borrow().bend, 0.0, "{how}");
    }
    // Pressed and let go between two frames.
    harness.run(vec![
        egui::Event::PointerMoved(position),
        pointer(position, true),
        pointer(position, false),
    ]);
    harness.run(vec![]);
    assert_eq!(live.0.borrow().bend, 0.0);
}

#[test]
fn a_window_that_loses_the_focus_springs_the_pointers_bend() {
    let (mut harness, live) = shown_in(View::Keyboard);
    harness.run_holding(vec![plain(Key::A)]);
    let position = up_the_wheel(&harness);
    harness.run_holding(vec![
        egui::Event::PointerMoved(position),
        pointer(position, true),
    ]);
    assert!(live.0.borrow().bend > 0.5);
    // Long enough for a press that has not moved to be a drag.
    for _ in 0..15 {
        unfocused_frame(&mut harness);
        assert_eq!(live.0.borrow().bend, 0.0, "the button is still down");
    }
}

#[test]
fn a_device_bends_on_while_another_window_has_the_focus() {
    let (mut harness, live, midi) = with_a_device();
    unfocused_frame(&mut harness);
    midi.send("a", &[0x90, 60, 80]);
    midi.send("a", &[0xe0, 0x7f, 0x7f]);
    for _ in 0..3 {
        unfocused_frame(&mut harness);
    }
    assert_eq!(live.0.borrow().bend, 1.0);
    assert_eq!(live.take_notes(), [NoteEvent::On(60, 80)]);
}

fn unfocused_frame(harness: &mut Harness) {
    harness.time += 0.1;
    let context = harness.context.clone();
    harness.output = crate::headless_frame::run(
        &context,
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(harness.width, 900.0),
            )),
            time: Some(harness.time),
            focused: false,
            ..Default::default()
        },
        |ui| eframe::App::ui(&mut harness.app, ui, &mut harness.frame),
    );
}

#[test]
fn a_bend_from_a_device_is_not_sprung_and_a_click_on_the_wheel_takes_it() {
    let (mut harness, live, midi) = with_a_device();
    midi.send("a", &[0x90, 60, 80]);
    midi.send("a", &[0xe0, 0x7f, 0x7f]);
    settle(&mut harness);
    assert_eq!(live.0.borrow().bend, 1.0);
    let position = up_the_wheel(&harness);
    harness.run(vec![
        egui::Event::PointerMoved(position),
        pointer(position, true),
    ]);
    harness.run(vec![pointer(position, false)]);
    harness.run(vec![]);
    assert_eq!(live.0.borrow().bend, 0.0);
}

#[test]
fn the_pad_is_the_pointers_and_a_double_click_centers_it() {
    let (mut harness, live) = shown_in(View::Keyboard);
    harness.run_holding(vec![plain(Key::A)]);
    live.take_notes();
    let rail = harness.node(XY_1_X).1.bounds().unwrap();
    // The pad stands above its two rails.
    let position = egui::pos2(rail.x1 as f32 - 30.0, rail.y0 as f32 - 100.0);
    harness.run(vec![
        egui::Event::PointerMoved(position),
        pointer(position, true),
        pointer(position, false),
    ]);
    let moved = values(&harness);
    assert!(moved[0] > 0.6, "{moved:?}");
    assert!((number(&harness, XY_1_X) / 100.0 - f64::from(moved[0])).abs() < 0.01);
    harness.time -= 0.09;
    harness.run(vec![pointer(position, true), pointer(position, false)]);
    assert_eq!(values(&harness), [0.5; PERFORMANCE_SOURCE_COUNT]);
    assert_eq!(live.take_notes(), []);
}

#[test]
fn escape_silences_the_view_and_the_synth_together_and_keeps_the_focus() {
    let (mut harness, live, midi) = with_a_device();
    midi.send("a", &[0x90, 60, 80]);
    midi.send("a", &[0xb0, 64, 127]);
    midi.send("a", &[0xe0, 0, 0]);
    focus(&mut harness, "Performance knob");
    settle(&mut harness);
    assert!(live.0.borrow().sustain);
    assert_eq!(live.take_notes(), [NoteEvent::On(60, 80)]);
    assert_eq!(
        said_after(&mut harness, vec![plain(Key::Escape)]),
        ["All notes off."]
    );
    assert_eq!(live.take_notes(), [NoteEvent::Panic]);
    assert!(!live.0.borrow().sustain && live.0.borrow().bend == 0.0);
    assert_eq!(number(&harness, "Pitch bend"), 0.0);
    assert_eq!(focused_name(&harness), "Performance knob");
    assert!(said_after(&mut harness, vec![plain(Key::Escape)]).is_empty());
    assert_eq!(said_by(&mut harness, "All notes off"), ["All notes off."]);
}

#[test]
fn an_escape_that_closes_a_list_stops_nothing() {
    let (mut harness, live, midi) = with_a_device();
    midi.send("a", &[0x90, 60, 80]);
    midi.send("a", &[0xb0, 64, 127]);
    settle(&mut harness);
    live.take_notes();
    let list = harness.node("MIDI input port").0;
    harness.action(list, Action::Click, None);
    harness.run(vec![]);
    assert!(egui::Popup::is_any_open(&harness.context));
    assert!(said_after(&mut harness, vec![plain(Key::Escape)]).is_empty());
    assert!(!egui::Popup::is_any_open(&harness.context));
    assert_eq!(live.take_notes(), []);
    assert!(live.0.borrow().sustain);
    assert_eq!(focused_name(&harness), "MIDI input port");
}

#[test]
fn a_devices_end_lets_go_what_it_left_under_the_pedal_and_nothing_else() {
    for ending in ["all sound off", "all notes off", "the device gone"] {
        let (mut harness, live, midi) = with_a_device();
        harness.run_holding(vec![plain(Key::A)]);
        midi.send("a", &[0xb0, 64, 127]);
        midi.send("a", &[0x90, 60, 80]);
        midi.send("a", &[0x90, 64, 80]);
        midi.send("a", &[0x80, 60, 0]);
        harness.run(vec![]);
        live.take_notes();
        match ending {
            "all sound off" => midi.send("a", &[0xb0, 120, 0]),
            "all notes off" => midi.send("a", &[0xb0, 123, 0]),
            _ => midi.set_ports(vec![]),
        }
        harness.run(vec![]);
        harness.run(vec![]);
        assert_eq!(
            live.take_notes(),
            [
                NoteEvent::Off(64),
                NoteEvent::ReleaseSustained(60),
                NoteEvent::ReleaseSustained(64)
            ],
            "{ending}"
        );
        assert!(!live.0.borrow().sustain, "{ending}");
        assert!(
            harness.app.keyboard.holds(48),
            "{ending}: the letter goes on"
        );
    }
}

#[test]
fn a_chord_played_here_rings_on_under_the_views_sustain_when_an_idle_device_ends() {
    for ending in ["all sound off", "all notes off", "the device gone"] {
        let (mut harness, live, midi) = with_a_device();
        harness.click("Sustain");
        harness.run_holding(vec![plain(Key::A), plain(Key::D)]);
        harness.run(vec![release(Key::A), release(Key::D)]);
        assert_eq!(live.take_notes().len(), 4, "struck and let go");
        match ending {
            "all sound off" => midi.send("a", &[0xb0, 120, 0]),
            "all notes off" => midi.send("a", &[0xb0, 123, 0]),
            _ => midi.set_ports(vec![]),
        }
        harness.run(vec![]);
        harness.run(vec![]);
        assert_eq!(live.take_notes(), [], "{ending}");
        assert!(live.0.borrow().sustain, "{ending}");
    }
}

#[test]
fn a_bend_silenced_under_the_pointer_stays_at_the_center_until_it_lets_go() {
    for silenced_by in ["Escape", "All notes off", "Center pitch bend"] {
        let (mut harness, live, midi) = with_a_device();
        midi.send("a", &[0x90, 60, 80]);
        settle(&mut harness);
        let position = up_the_wheel(&harness);
        let further = position + egui::vec2(0.0, 12.0);
        harness.run_holding(vec![
            egui::Event::PointerMoved(position),
            pointer(position, true),
        ]);
        harness.run_holding(vec![egui::Event::PointerMoved(further)]);
        assert!(live.0.borrow().bend > 0.3, "{silenced_by}");
        if silenced_by == "Escape" {
            harness.run_holding(vec![plain(Key::Escape)]);
        } else {
            // By a screen reader or a key, the button on the wheel still down.
            let node = harness.node(silenced_by).0;
            harness.run_holding(vec![click(node)]);
        }
        for drag in [position, further, position] {
            harness.run_holding(vec![egui::Event::PointerMoved(drag)]);
            assert_eq!(harness.app.keyboard.bend(), 0.0, "{silenced_by}");
            assert_eq!(number(&harness, "Pitch bend"), 0.0, "{silenced_by}");
        }
        // A device still bends, and what it set outlasts the pointer.
        midi.send("a", &[0xe0, 0x7f, 0x7f]);
        harness.run_holding(vec![egui::Event::PointerMoved(further)]);
        assert_eq!(harness.app.keyboard.bend(), 1.0, "{silenced_by}");
        harness.run(vec![pointer(further, false)]);
        harness.run(vec![]);
        assert_eq!(harness.app.keyboard.bend(), 1.0, "{silenced_by}");
        harness.run_holding(vec![
            egui::Event::PointerMoved(position),
            pointer(position, true),
        ]);
        let bend = harness.app.keyboard.bend();
        assert!(bend > 0.3 && bend < 1.0, "{silenced_by}: the wheel again");
    }
}

#[test]
fn a_take_of_overlapping_letters_and_midi_holds_what_sounded_when_it_did() {
    let (mut harness, live, midi) = with_a_device();
    let started_at = begin_a_take(&mut harness, Duration::from_secs(4));
    let at = |seconds| started_at + Duration::from_secs(seconds);
    midi.send_at("a", &[0x90, 48, 80], at(1));
    midi.send_at("a", &[0x90, 60, 70], at(2));
    midi.send_at("a", &[0x80, 60, 0], at(3));
    midi.send_at("a", &[0xb0, 1, 40], at(3));
    // The letter A is the pitch the device already holds.
    harness.run_holding(vec![plain(Key::A)]);
    midi.send("a", &[0x80, 48, 0]);
    harness.run(vec![]);
    assert_eq!(
        live.take_notes(),
        [
            NoteEvent::On(48, 80),
            NoteEvent::On(60, 70),
            NoteEvent::Off(60)
        ]
    );
    harness.run(vec![release(Key::A)]);
    assert_eq!(live.take_notes(), [NoteEvent::Off(48)]);
    harness.app.finish_recording();
    // 480 ticks a beat at 120 beats a minute: 960 a second.
    let notes = harness.notes(0);
    assert_eq!(notes.len(), 2, "{notes:?}");
    let near = |ticks: u64, seconds: u64| ticks.abs_diff(seconds * 960) <= 2;
    let low = notes.iter().find(|note| note.pitch == 48).unwrap();
    assert!(near(low.start_tick, 1), "{low:?}");
    assert_eq!(low.velocity, 80);
    assert!(low.duration_ticks >= 3 * 960 - 2, "to the letter's release");
    let high = notes.iter().find(|note| note.pitch == 60).unwrap();
    assert!(near(high.start_tick, 2) && near(high.duration_ticks, 1));
    assert_eq!(harness.app.project.tracks[0].controllers.len(), 1);
}

/// Ends the take in one frame, by the key that plays and stops.
fn stop_with_space(harness: &mut Harness) {
    // No control has the focus that would take Space itself.
    harness.context.memory_mut(|memory| {
        if let Some(focused) = memory.focused() {
            memory.surrender_focus(focused);
        }
    });
    harness.run(vec![plain(Key::Space)]);
    assert!(harness.app.recorder.is_none());
}

/// Both ends of a note, in seconds of a take: 960 ticks each, 480 a beat at 120 beats a minute.
fn assert_lasts(note: &evil_project::Note, from: u64, to: u64) {
    let near = |ticks: u64, seconds: u64| ticks.abs_diff(seconds * 960) <= 2;
    assert!(near(note.start_tick, from), "{note:?}");
    assert!(near(note.start_tick + note.duration_ticks, to), "{note:?}");
}

#[test]
fn a_release_that_came_before_the_takes_end_ends_its_note_when_it_came() {
    for ended_by in ["Stop", "another instrument", "another view"] {
        let (mut harness, _, midi) = with_a_device();
        let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
        let at = |seconds| started_at + Duration::from_secs(seconds);
        midi.send_at("a", &[0x90, 60, 80], at(1));
        harness.run(vec![]);
        midi.send_at("a", &[0x80, 60, 0], at(2));
        midi.send_at("a", &[0x90, 64, 80], at(3));
        midi.send_at("a", &[0x80, 64, 0], at(4));
        match ended_by {
            "Stop" => stop_with_space(&mut harness),
            "another view" => {
                let node = harness.node("MIXER").0;
                harness.run(vec![click(node)]);
            }
            _ => {
                // The view still draws its keyboard; its instrument is another one's.
                harness.app.keyboard_binding = Some((0, "another".to_owned()));
                harness.run(vec![]);
            }
        }
        harness.app.finish_recording();
        let notes = harness.notes(0);
        assert_eq!(notes.len(), 2, "{ended_by}: {notes:?}");
        assert_lasts(&notes[0], 1, 2);
        assert_lasts(&notes[1], 3, 4);
    }
}

#[test]
fn a_release_heard_as_the_instrument_fails_ends_its_note_when_it_came() {
    let (mut harness, live, midi) = with_a_device();
    let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
    let at = |seconds| started_at + Duration::from_secs(seconds);
    midi.send_at("a", &[0x90, 60, 80], at(1));
    harness.run(vec![]);
    live.0.borrow_mut().state = Some(LiveState::Failed("it stopped".to_owned()));
    midi.send_at("a", &[0x80, 60, 0], at(2));
    midi.send_at("a", &[0x90, 64, 80], at(3));
    harness.run(vec![]);
    harness.app.finish_recording();
    let [note] = harness.notes(0) else {
        panic!("{:?}", harness.notes(0));
    };
    assert_lasts(note, 1, 2);
}

#[test]
fn a_first_note_that_the_takes_end_overtakes_is_in_the_take() {
    let (mut harness, live, midi) = with_a_device();
    let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
    let at = |seconds| started_at + Duration::from_secs(seconds);
    midi.send_at("a", &[0x90, 60, 80], at(1));
    midi.send_at("a", &[0x80, 60, 0], at(2));
    stop_with_space(&mut harness);
    assert_eq!(live.0.borrow().starts, 0, "no instrument was asked for yet");
    let [note] = harness.notes(0) else {
        panic!("{:?}", harness.notes(0));
    };
    assert_lasts(note, 1, 2);
}

#[test]
fn a_note_that_waits_on_a_loading_instrument_is_not_in_the_take_that_ends_before_it() {
    let (mut harness, live, midi) = with_a_device();
    midi.send("a", &[0x90, 60, 80]);
    midi.send("a", &[0x80, 60, 0]);
    settle(&mut harness);
    let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
    live.0.borrow_mut().state = Some(LiveState::Loading);
    midi.send_at("a", &[0x90, 64, 80], started_at + Duration::from_secs(1));
    stop_with_space(&mut harness);
    assert!(harness.notes(0).is_empty(), "{:?}", harness.notes(0));
}

#[test]
fn a_repeated_press_of_the_devices_strikes_again_in_the_sound_and_in_the_take() {
    let (mut harness, live, midi) = with_a_device();
    let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
    let at = |seconds| started_at + Duration::from_secs(seconds);
    midi.send_at("a", &[0x90, 60, 40], at(1));
    midi.send_at("a", &[0x90, 60, 120], at(2));
    midi.send_at("a", &[0x80, 60, 0], at(3));
    harness.run(vec![]);
    assert_eq!(
        live.take_notes(),
        [
            NoteEvent::On(60, 40),
            NoteEvent::On(60, 120),
            NoteEvent::Off(60)
        ]
    );
    harness.app.finish_recording();
    let [first, second] = harness.notes(0) else {
        panic!("{:?}", harness.notes(0));
    };
    assert_eq!((first.velocity, second.velocity), (40, 120));
    assert_lasts(first, 1, 2);
    assert_lasts(second, 2, 3);
}

/// How far the instrument has come when an event of the table below reaches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    NoneYet,
    Loading,
    Ready,
    Failed,
    RefusesTheUpdate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Happens {
    Press,
    Release,
    Repeat,
    Silence,
    TakeEnded,
}

/// A take's note: its pitch, its velocity, and its first and last second.
type Recorded = (u8, u8, u64, u64);

/// A device's middle C, pressed at one second and held, meets `happens` at two. It was struck in
/// this view where an instrument could play it, and in the Notes view where none could. Returns
/// what was sent to the instrument from then on, and the take's notes, where second eight
/// is when `happens` is drawn, and sixteen when a take it did not end does.
fn what_sounds_and_what_is_recorded(
    instrument: Stage,
    happens: Happens,
) -> (Vec<NoteEvent>, Vec<Recorded>) {
    let (mut harness, live, midi) = with_a_device();
    let began_elsewhere = matches!(instrument, Stage::NoneYet | Stage::Loading);
    if began_elsewhere {
        harness.app.select_view(View::Notes);
        settle(&mut harness);
    }
    let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
    let at = |seconds| started_at + Duration::from_secs(seconds);
    midi.send_at("a", &[0x90, 60, 40], at(1));
    harness.run(vec![]);
    if began_elsewhere {
        harness.app.select_view(View::Keyboard);
        harness.run(vec![]);
    }
    match instrument {
        Stage::NoneYet | Stage::Ready => {}
        Stage::Loading => {
            live.0.borrow_mut().state = Some(LiveState::Loading);
            midi.send_at("a", &[0x90, 72, 100], at(1));
            harness.run(vec![]);
        }
        Stage::Failed => {
            live.0.borrow_mut().state = Some(LiveState::Failed("it stopped".to_owned()));
        }
        Stage::RefusesTheUpdate => {
            live.0.borrow_mut().refuse_update = Some("bad cutoff".to_owned());
        }
    }
    live.take_notes();
    match happens {
        Happens::Press => {
            midi.send_at("a", &[0x90, 64, 90], at(2));
            midi.send_at("a", &[0x80, 64, 0], at(3));
            harness.run(vec![]);
        }
        Happens::Release => {
            midi.send_at("a", &[0x80, 60, 0], at(2));
            harness.run(vec![]);
        }
        Happens::Repeat => {
            midi.send_at("a", &[0x90, 60, 90], at(2));
            midi.send_at("a", &[0x80, 60, 0], at(3));
            harness.run(vec![]);
        }
        Happens::Silence => harness.run(vec![plain(Key::Escape)]),
        Happens::TakeEnded => {
            midi.send_at("a", &[0x90, 64, 90], at(2));
            midi.send_at("a", &[0x80, 64, 0], at(3));
            midi.send_at("a", &[0x80, 60, 0], at(4));
            stop_with_space(&mut harness);
        }
    }
    // Eight more seconds, so what ended here is told from what the take's own end closes.
    let began = &mut harness.app.recording_started_at;
    *began = began.map(|started_at| started_at - Duration::from_secs(8));
    harness.app.finish_recording();
    let second = |tick: u64| (tick + 480) / 960;
    let mut recorded: Vec<_> = harness
        .notes(0)
        .iter()
        .map(|note| {
            let end = note.start_tick + note.duration_ticks;
            (
                note.pitch,
                note.velocity,
                second(note.start_tick),
                second(end),
            )
        })
        .collect();
    recorded.sort_unstable();
    (live.take_notes(), recorded)
}

#[test]
fn a_take_holds_what_sounded_however_far_the_instrument_has_come() {
    use Happens::*;
    use NoteEvent::{Off, On, Panic};
    use Stage::*;
    let held_to = |end| (60, 40, 1, end);
    let struck = vec![On(64, 90), Off(64)];
    let again = vec![On(60, 90), Off(60)];
    let repeated = vec![held_to(2), (60, 90, 2, 3)];
    for (instrument, happens, sounded, recorded) in [
        (
            NoneYet,
            Press,
            struck.clone(),
            vec![held_to(16), (64, 90, 2, 3)],
        ),
        (NoneYet, Release, vec![], vec![held_to(2)]),
        (NoneYet, Repeat, again.clone(), repeated.clone()),
        (NoneYet, Silence, vec![], vec![held_to(8)]),
        (NoneYet, TakeEnded, vec![], vec![held_to(4), (64, 90, 2, 3)]),
        (Loading, Press, vec![], vec![held_to(16)]),
        (Loading, Release, vec![], vec![held_to(2)]),
        (Loading, Repeat, vec![], vec![held_to(3)]),
        (Loading, Silence, vec![], vec![held_to(8)]),
        (Loading, TakeEnded, vec![], vec![held_to(4)]),
        (Ready, Press, struck, vec![held_to(16), (64, 90, 2, 3)]),
        (Ready, Release, vec![Off(60)], vec![held_to(2)]),
        (Ready, Repeat, again, repeated),
        (Ready, Silence, vec![Panic], vec![held_to(8)]),
        // The end overtakes what waits: it is the take's, and never reaches the instrument.
        (Ready, TakeEnded, vec![], vec![held_to(4), (64, 90, 2, 3)]),
        (Failed, Press, vec![], vec![held_to(8)]),
        (Failed, Release, vec![], vec![held_to(2)]),
        (Failed, Repeat, vec![], vec![held_to(3)]),
        (Failed, Silence, vec![], vec![held_to(8)]),
        (Failed, TakeEnded, vec![], vec![held_to(4)]),
        (RefusesTheUpdate, Press, vec![], vec![held_to(8)]),
        (RefusesTheUpdate, Release, vec![], vec![held_to(2)]),
        (RefusesTheUpdate, Repeat, vec![], vec![held_to(3)]),
        (RefusesTheUpdate, Silence, vec![], vec![held_to(8)]),
        // Nobody has asked it yet, so nothing says it would refuse.
        (
            RefusesTheUpdate,
            TakeEnded,
            vec![],
            vec![held_to(4), (64, 90, 2, 3)],
        ),
    ] {
        assert_eq!(
            what_sounds_and_what_is_recorded(instrument, happens),
            (sounded, recorded),
            "{instrument:?}, {happens:?}"
        );
    }
}

#[test]
fn a_second_release_in_one_frame_does_not_overtake_the_first() {
    let (mut harness, _, midi) = with_a_device();
    let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
    let at = |seconds| started_at + Duration::from_secs(seconds);
    midi.send_at("a", &[0x90, 60, 80], at(1));
    harness.run(vec![]);
    midi.send_at("a", &[0x80, 60, 0], at(2));
    midi.send_at("a", &[0xb0, 1, 40], at(3));
    midi.send_at("a", &[0x80, 60, 0], at(4));
    harness.run(vec![]);
    harness.app.finish_recording();
    let [note] = harness.notes(0) else {
        panic!("{:?}", harness.notes(0));
    };
    assert_lasts(note, 1, 2);
    let [controller] = &harness.app.project.tracks[0].controllers[..] else {
        panic!("one controller");
    };
    assert!(controller.tick.abs_diff(3 * 960) <= 2);
}

#[test]
fn a_release_ends_what_began_in_another_view_where_no_instrument_starts() {
    for unplayable in ["the audio", "the patch"] {
        let (mut harness, live, midi) = with_a_device();
        harness.app.select_view(View::Notes);
        settle(&mut harness);
        let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
        let at = |seconds| started_at + Duration::from_secs(seconds);
        midi.send_at("a", &[0x90, 60, 80], at(1));
        harness.run(vec![]);
        harness.app.select_view(View::Keyboard);
        harness.run(vec![]);
        if unplayable == "the patch" {
            harness.app.keyboard_error = Some("gone".to_owned());
        } else {
            live.0.borrow_mut().refuse_start = Some("no device".to_owned());
        }
        midi.send_at("a", &[0x80, 60, 0], at(2));
        midi.send_at("a", &[0x90, 64, 80], at(3));
        harness.run(vec![]);
        harness.app.finish_recording();
        let [note] = harness.notes(0) else {
            panic!("{unplayable}: {:?}", harness.notes(0));
        };
        assert_lasts(note, 1, 2);
    }
}

/// Why the view that a take goes on in cannot play, or that it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    With(Stage),
    PatchNotLoaded,
    ADrumTrack,
}

#[test]
fn a_wheel_and_a_pedal_let_go_in_this_view_are_in_the_take_whatever_can_play() {
    for (shown, attacks) in [
        (Shown::With(Stage::NoneYet), 1),
        (Shown::With(Stage::Loading), 0),
        (Shown::With(Stage::Ready), 1),
        (Shown::With(Stage::Failed), 0),
        (Shown::With(Stage::RefusesTheUpdate), 0),
        (Shown::PatchNotLoaded, 0),
        // Not a synth track's view: a take there holds what the device sends, as elsewhere.
        (Shown::ADrumTrack, 1),
    ] {
        let (mut harness, live, midi) = with_a_device();
        if !matches!(shown, Shown::With(Stage::NoneYet)) {
            // An instrument is asked for by a note, from well before the take.
            let earlier = Instant::now() - Duration::from_secs(20);
            midi.send_at("a", &[0x90, 50, 80], earlier);
            midi.send_at("a", &[0x80, 50, 0], earlier);
            settle(&mut harness);
        }
        harness.app.select_view(View::Notes);
        settle(&mut harness);
        if shown == Shown::PatchNotLoaded {
            harness.app.patch_lab = None;
            harness.app.project.instruments[0].source = InstrumentSource::Synth {
                patch: "gone.json".into(),
            };
        } else if shown == Shown::ADrumTrack {
            harness.app.project.instruments[0].source = InstrumentSource::DrumKit {
                kit: "maxwell".into(),
                base_note: 48,
            };
        }
        let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
        let at = |seconds| started_at + Duration::from_secs(seconds);
        midi.send_at("a", &[0xe0, 0, 96], at(1));
        midi.send_at("a", &[0xb0, 64, 127], at(1));
        harness.run(vec![]);
        harness.app.select_view(View::Keyboard);
        harness.run(vec![]);
        if shown != Shown::With(Stage::NoneYet) {
            midi.send_at("a", &[0x90, 72, 100], at(1));
            harness.run(vec![]);
        }
        assert_eq!(harness.app.view(), View::Keyboard, "{shown:?}");
        assert_eq!(
            harness.app.keyboard_error.is_some(),
            shown == Shown::PatchNotLoaded
        );
        // What the instrument has come to is found in the frame that hears the resets.
        match shown {
            Shown::With(Stage::Loading) => live.0.borrow_mut().state = Some(LiveState::Loading),
            Shown::With(Stage::Failed) => {
                live.0.borrow_mut().state = Some(LiveState::Failed("it stopped".to_owned()));
            }
            Shown::With(Stage::RefusesTheUpdate) => {
                live.0.borrow_mut().refuse_update = Some("bad cutoff".to_owned());
            }
            _ => {}
        }
        midi.send_at("a", &[0xe0, 0, 64], at(2));
        midi.send_at("a", &[0xb0, 64, 0], at(2));
        midi.send_at("a", &[0xd0, 30], at(2));
        midi.send_at("a", &[0x90, 64, 90], at(3));
        harness.run(vec![]);
        harness.app.finish_recording();
        let track = &harness.app.project.tracks[0];
        let second = |tick: u64| (tick + 480) / 960;
        let bends: Vec<_> = track
            .pitch_bends
            .iter()
            .map(|bend| (second(bend.tick), bend.value))
            .collect();
        assert_eq!(bends, [(1, 4096), (2, 0)], "{shown:?}");
        let pedal: Vec<_> = track
            .controllers
            .iter()
            .map(|event| (second(event.tick), event.controller, event.value))
            .collect();
        assert_eq!(pedal, [(1, 64, 127), (2, 64, 0)], "{shown:?}");
        assert_eq!(track.aftertouch.len(), 1, "{shown:?}");
        let struck = track.notes.iter().filter(|note| note.pitch == 64).count();
        assert_eq!(struck, attacks, "{shown:?}");
    }
}

#[test]
fn a_message_from_before_the_last_frame_was_done_does_not_end_a_note_before_it_began() {
    let (mut harness, _, midi) = with_a_device();
    begin_a_take(&mut harness, Duration::from_secs(8));
    let before_the_letter = Instant::now();
    harness.run_holding(vec![plain(Key::A)]);
    // Its first press joins the letter's note, and its second strikes it again.
    midi.send_at("a", &[0x90, 48, 70], before_the_letter);
    midi.send_at("a", &[0x90, 48, 80], before_the_letter);
    harness.run_holding(vec![]);
    harness.app.finish_recording();
    let notes = harness.notes(0);
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(
        notes.iter().all(|note| note.duration_ticks < 9 * 960),
        "none goes on to the end: {notes:?}"
    );
}

#[test]
fn a_letter_pressed_while_the_instrument_loads_leaves_its_pitch_to_the_device() {
    let (mut harness, live, midi) = with_a_device();
    live.0.borrow_mut().state = Some(LiveState::Loading);
    harness.run_holding(vec![plain(Key::A)]);
    live.0.borrow_mut().state = None;
    harness.run_holding(vec![]);
    assert_eq!(live.take_notes(), [], "thrown away, and not made up for");
    harness.node("Piano: C3 to B5. Holding nothing. Sustain off.");
    midi.send("a", &[0x90, 48, 80]);
    harness.run_holding(vec![]);
    midi.send("a", &[0x80, 48, 0]);
    harness.run_holding(vec![]);
    assert_eq!(
        live.take_notes(),
        [NoteEvent::On(48, 80), NoteEvent::Off(48)]
    );
    harness.run(vec![release(Key::A)]);
    harness.run_holding(vec![plain(Key::A)]);
    assert_eq!(live.take_notes(), [NoteEvent::On(48, 100)]);
}

#[test]
fn another_track_is_refused_during_a_take_which_goes_on_with_its_own() {
    let mut harness = Harness::new(project_with(&[&[], &[]]));
    let live = ScriptedLive::default();
    harness.app.live_output = Box::new(live.clone());
    harness.app.select_view(View::Keyboard);
    settle(&mut harness);
    begin_a_take(&mut harness, Duration::from_secs(1));
    harness.run_holding(vec![plain(Key::A)]);
    let refused = crate::speech::unavailable_reason(crate::speech::Unavailable::WhileRecording);
    let other = harness.app.project.tracks[1].name.clone();
    let row = harness
        .nodes()
        .iter()
        .filter_map(|node| node.label().map(str::to_owned))
        .find(|name| name.contains(&other) && name.contains('2'))
        .unwrap();
    assert_eq!(said_by(&mut harness, &row), [refused]);
    assert_eq!(harness.app.roll.selected_track, 0);
    assert_eq!(live.take_notes(), [NoteEvent::On(48, 100)], "it plays on");
    harness.run(vec![release(Key::A)]);
    harness.app.finish_recording();
    assert_eq!(harness.notes(0).len(), 1);
    assert!(harness.notes(1).is_empty());
}

#[test]
fn a_key_of_the_devices_let_go_in_this_view_ends_the_note_it_began_in_another() {
    let (mut harness, _, midi) = with_a_device();
    harness.app.select_view(View::Notes);
    settle(&mut harness);
    let started_at = begin_a_take(&mut harness, Duration::from_secs(4));
    midi.send_at("a", &[0x90, 60, 80], started_at + Duration::from_secs(1));
    harness.run(vec![]);
    harness.app.select_view(View::Keyboard);
    harness.run(vec![]);
    midi.send_at("a", &[0x80, 60, 0], started_at + Duration::from_secs(2));
    harness.run(vec![]);
    harness.app.finish_recording();
    let [note] = harness.notes(0) else {
        panic!("{:?}", harness.notes(0));
    };
    assert!(note.duration_ticks.abs_diff(960) <= 2, "{note:?}");
}

#[test]
fn a_note_no_instrument_plays_is_not_put_in_a_take_and_its_failure_is_said_once() {
    let (mut harness, live) = shown_in(View::Keyboard);
    live.0.borrow_mut().refuse_start = Some("no device".to_owned());
    begin_a_take(&mut harness, Duration::from_secs(1));
    harness.run_holding(vec![plain(Key::A)]);
    let mut said = harness.announcements();
    for _ in 0..4 {
        harness.run(vec![]);
        said.extend(harness.announcements());
    }
    assert_eq!(said, ["Could not start keyboard audio: no device"]);
    assert_eq!(
        harness.app.status,
        "Could not start keyboard audio: no device"
    );
    assert_eq!(live.0.borrow().starts, 1, "a held key asks once");
    harness.run(vec![release(Key::A)]);
    live.0.borrow_mut().refuse_start = None;
    harness.run_holding(vec![plain(Key::S)]);
    harness.run(vec![]);
    live.0.borrow_mut().refuse_update = Some("bad cutoff".to_owned());
    assert_eq!(
        said_after(&mut harness, vec![]),
        ["Could not update keyboard audio: bad cutoff"]
    );
    harness.app.finish_recording();
    let pitches: Vec<_> = harness.notes(0).iter().map(|note| note.pitch).collect();
    assert!(!pitches.contains(&48), "{pitches:?}");
}

#[test]
fn a_note_pressed_while_the_instrument_loads_neither_sounds_nor_is_recorded() {
    let (mut harness, live) = shown_in(View::Keyboard);
    begin_a_take(&mut harness, Duration::from_secs(1));
    live.0.borrow_mut().state = Some(LiveState::Loading);
    harness.run_holding(vec![plain(Key::A)]);
    live.0.borrow_mut().state = None;
    harness.run_holding(vec![plain(Key::S)]);
    harness.run(vec![release(Key::S)]);
    assert_eq!(
        live.take_notes(),
        [NoteEvent::On(50, 100), NoteEvent::Off(50)]
    );
    live.0.borrow_mut().state = Some(LiveState::Failed("it stopped".to_owned()));
    assert_eq!(
        said_after(&mut harness, vec![]),
        ["Could not start keyboard audio: it stopped"]
    );
    harness.app.finish_recording();
    let pitches: Vec<_> = harness.notes(0).iter().map(|note| note.pitch).collect();
    assert_eq!(pitches, [50]);
}

#[test]
fn the_way_to_the_synth_view_is_drawn_only_where_that_view_is_shown() {
    let (mut harness, _) = shown_in(View::Keyboard);
    let context = harness.context.clone();
    for (platform, shown) in [
        (crate::platform::Platform::Desktop, true),
        (crate::platform::Platform::Browser, false),
    ] {
        crate::platform::install(&context, platform);
        harness.output = crate::headless_frame::run(&context, egui::RawInput::default(), |ui| {
            harness.app.keyboard_panel(ui);
        });
        let names: Vec<_> = harness
            .nodes()
            .iter()
            .filter_map(|node| node.label().map(str::to_owned))
            .collect();
        let has = |name: &str| names.iter().any(|drawn| drawn == name);
        assert!(has("Letter keys play notes"));
        assert_eq!(has("Edit / save synth patch"), shown, "{platform:?}");
    }
}

#[test]
fn a_drum_track_says_once_for_each_choice_that_it_plays_no_keyboard() {
    let message = "Select a synth instrument to edit and play it.";
    let mut project = project_with(&[&[]]);
    for name in ["Drums", "More drums"] {
        let instrument = project
            .add_instrument(Instrument::drum_kit(name, "maxwell"))
            .unwrap();
        project
            .add_track(Track {
                name: name.into(),
                instrument,
                ..Track::default()
            })
            .unwrap();
    }
    let mut harness = Harness::new(project);
    harness.app.roll.selected_track = 1;
    settle(&mut harness);
    harness.app.select_view(View::Keyboard);
    assert_eq!(said_after(&mut harness, vec![]), [message]);
    assert_eq!(harness.app.status, message);
    assert_eq!(said_by(&mut harness, message), [message], "pressed");
    harness.app.roll.selected_track = 2;
    assert_eq!(said_after(&mut harness, vec![]), [message], "another track");
    harness.app.select_view(View::Notes);
    settle(&mut harness);
    harness.app.select_view(View::Keyboard);
    assert_eq!(
        said_after(&mut harness, vec![]),
        [message],
        "the view again"
    );
    for _ in 0..4 {
        harness.key(plain(Key::F6));
        if focused_name(&harness) == message {
            return;
        }
    }
    panic!("F6 never reached the message");
}

#[test]
fn a_patch_that_will_not_load_is_said_and_retry_says_what_came_of_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut project = project_with(&[&[]]);
    project.instruments[0].source = InstrumentSource::Synth {
        patch: "gone.json".into(),
    };
    let mut harness = Harness::new(project);
    let live = ScriptedLive::default();
    harness.app.live_output = Box::new(live.clone());
    harness.app.project_base = Some(directory.path().to_path_buf());
    harness.app.select_view(View::Keyboard);
    let said = said_after(&mut harness, vec![]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Could not load synth patch: "));
    harness.run(vec![plain(Key::A)]);
    assert_eq!(live.0.borrow().starts, 0);
    focus(&mut harness, "Retry instrument");
    assert_eq!(said_after(&mut harness, vec![plain(Key::Enter)]), said);
    let patch = evil_synth::preset("lead").unwrap();
    std::fs::write(
        directory.path().join("gone.json"),
        patch.to_json_pretty().unwrap(),
    )
    .unwrap();
    assert_eq!(
        said_after(&mut harness, vec![plain(Key::Enter)]),
        [format!("Instrument loaded: {}.", patch.name)]
    );
    assert_eq!(
        focused_name(&harness),
        "Piano: C3 to B5. Holding nothing. Sustain off."
    );
}

#[test]
fn an_octave_is_said_on_the_status_line_and_to_the_screen_reader() {
    let (mut harness, _) = shown_in(View::Keyboard);
    assert_eq!(said_after(&mut harness, vec![plain(Key::X)]), ["C4 to B6."]);
    assert_eq!(harness.app.status, "C4 to B6.");
    assert_eq!(said_by(&mut harness, "Octave down"), ["C3 to B5."]);
}

#[test]
fn what_is_typed_into_a_field_plays_nothing_in_the_frame_that_ends_the_typing_nor_after() {
    for (view, field) in [
        (View::Keyboard, "Velocity, value"),
        (View::Keyboard, "Track name"),
        (View::Synth, "Velocity, value"),
        (View::Synth, "Project name"),
    ] {
        for ending in [Key::Enter, Key::Escape] {
            let (mut harness, live) = shown_in(view);
            let base = harness.app.keyboard.base();
            focus(&mut harness, field);
            assert!(harness.context.text_edit_focused(), "{field}");
            live.take_notes();
            harness.run_holding(vec![
                plain(Key::S),
                egui::Event::Text("s".into()),
                plain(Key::X),
                egui::Event::Text("x".into()),
                plain(ending),
            ]);
            assert!(!harness.context.text_edit_focused(), "{ending:?} ends it");
            let case = format!("{field} in {view:?}, ended by {ending:?}");
            assert_eq!(live.take_notes(), [], "{case}");
            assert_eq!(harness.app.keyboard.base(), base, "{case}");
            harness.run_holding(vec![]);
            assert_eq!(live.take_notes(), [], "{case}, a frame later");
            harness.run(vec![release(Key::S), release(Key::X), release(ending)]);
            harness.run_holding(vec![plain(Key::S)]);
            assert_eq!(
                live.take_notes(),
                [NoteEvent::On(base + 2, 100)],
                "{case}, then a letter"
            );
        }
    }
}

#[test]
fn what_is_typed_in_the_frame_a_field_takes_the_focus_plays_nothing() {
    let (mut harness, live) = shown_in(View::Keyboard);
    let node = harness.node("Velocity, value").0;
    live.take_notes();
    harness.run_holding(vec![
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: Action::Focus,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: node,
            data: None,
        }),
        plain(Key::S),
    ]);
    assert!(harness.context.text_edit_focused());
    assert_eq!(live.take_notes(), []);
}

#[test]
fn a_letter_struck_anew_within_a_frame_is_whose_the_keys_are_then() {
    let struck_anew = || vec![release(Key::A), plain(Key::A)];

    let (mut harness, live) = shown_in(View::Keyboard);
    let base = harness.app.keyboard.base();
    focus(&mut harness, "Track name");
    harness.run_holding(vec![plain(Key::A)]);
    focus(&mut harness, "Sustain");
    harness.run_holding(vec![]);
    assert_eq!(live.take_notes(), [], "typed, and held since");
    harness.run_holding(struck_anew());
    assert_eq!(live.take_notes(), [NoteEvent::On(base, 100)]);

    let (mut harness, live) = shown_in(View::Keyboard);
    harness.run_holding(vec![plain(Key::A)]);
    focus(&mut harness, "Track name");
    harness.run_holding(struck_anew());
    live.take_notes();
    focus(&mut harness, "Sustain");
    harness.run_holding(vec![]);
    assert_eq!(live.take_notes(), [], "played, and then typed");
}

#[test]
fn a_letter_held_past_a_field_sounds_again_once_the_field_is_left() {
    let (mut harness, live) = shown_in(View::Keyboard);
    let base = harness.app.keyboard.base();
    live.take_notes();
    harness.run_holding(vec![plain(Key::A)]);
    assert_eq!(live.take_notes(), [NoteEvent::On(base, 100)]);
    focus(&mut harness, "Track name");
    assert!(harness.context.text_edit_focused());
    harness.run_holding(vec![]);
    assert_eq!(live.take_notes(), [NoteEvent::Off(base)]);
    focus(&mut harness, "Sustain");
    harness.run_holding(vec![]);
    assert_eq!(live.take_notes(), [NoteEvent::On(base, 100)]);
}
