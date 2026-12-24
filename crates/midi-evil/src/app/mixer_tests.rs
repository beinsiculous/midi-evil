//! The Mixer view through whole application frames: the fader's keys and their undo, the names
//! every control is heard by, where focus goes after each command, what each command says, and
//! the levels read on demand.

use eframe::egui::accesskit::{self, Action};
use evil_project::{EffectParameter, MixerAutomationEvent, MixerParameter, Part, Pattern};
use evil_synth::{Bitcrush, ChannelMeter, Delay, InsertEffect, MixAnalysis, Reverb};

use super::front_end_tests::{browser, spoken};
use super::test_harness::*;
use super::*;
use crate::effect_ui::EffectType;
use crate::speech::mixer::ITS_AUTOMATION_DRIVES_NOTHING;
use egui::Key;

fn shown_in_the_mixer(project: Project) -> Harness {
    let mut harness = Harness::new(project);
    harness.app.select_view(View::Mixer);
    harness.run(vec![]);
    harness.run(vec![]);
    harness
}

fn one_track() -> Project {
    let mut project = project_with(&[&[note_at(60, 0, 480)]]);
    project.instruments[0].gain = 0.5;
    project
}

/// One track whose instrument holds a Bitcrush and two Delays.
fn three_inserts() -> Project {
    let mut project = one_track();
    project.instruments[0].inserts = vec![
        InsertEffect::Bitcrush(Bitcrush::default()),
        InsertEffect::Delay(Delay::default()),
        InsertEffect::Delay(Delay::default()),
    ];
    project
}

fn focused_name(harness: &Harness) -> String {
    harness
        .focused()
        .and_then(|widget| harness.node_of(widget))
        .and_then(|node| node.label().map(str::to_owned))
        .unwrap_or_default()
}

fn focus(harness: &mut Harness, name: &str) {
    let node = harness.node(name).0;
    harness.action(node, Action::Focus, None);
    harness.run(vec![]);
}

/// A press, then the frames focus and names take to settle.
fn press_and_settle(harness: &mut Harness, name: &str) {
    harness.click(name);
    harness.run(vec![]);
    harness.run(vec![]);
}

fn inserts(harness: &Harness) -> Vec<EffectType> {
    harness.app.project.instruments[0]
        .inserts
        .iter()
        .map(EffectType::of)
        .collect()
}

fn gain(harness: &Harness) -> f32 {
    harness.app.project.instruments[0].gain
}

fn assert_gain(harness: &Harness, expected: f32) {
    assert!(
        (gain(harness) - expected).abs() < 1e-5,
        "{} is not {expected}",
        gain(harness)
    );
}

#[test]
fn a_fader_takes_every_parameter_key_and_an_increment_and_says_its_value_in_percent() {
    let mut harness = shown_in_the_mixer(one_track());
    focus(&mut harness, "Track 1 gain");
    for (key, expected) in [
        (Key::ArrowUp, 0.51),
        (Key::ArrowRight, 0.52),
        (Key::ArrowDown, 0.51),
        (Key::ArrowLeft, 0.5),
        (Key::PageUp, 0.6),
        (Key::PageDown, 0.5),
        (Key::End, 1.0),
        (Key::Home, 0.0),
    ] {
        harness.key(plain(key));
        assert_gain(&harness, expected);
        assert_eq!(focused_name(&harness), "Track 1 gain", "{key:?}");
    }
    harness.key(plain(Key::PageUp));
    let fader = harness.node("Track 1 gain").1;
    assert_eq!(fader.role(), accesskit::Role::Slider);
    assert_eq!(fader.value(), Some("10 percent"));
    assert_eq!(fader.numeric_value(), Some(10.0));
    let fader = harness.node("Track 1 gain").0;
    harness.action(fader, Action::Increment, None);
    assert_gain(&harness, 0.11);
}

#[test]
fn a_held_key_is_one_undo_entry_and_taps_and_actions_are_one_each() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    focus(&mut harness, "Track 1 gain");
    harness.run_holding(vec![plain(Key::ArrowUp)]);
    harness.run_holding(vec![repeat(Key::ArrowUp)]);
    harness.run_holding(vec![repeat(Key::ArrowUp)]);
    harness.run(vec![release(Key::ArrowUp)]);
    assert_gain(&harness, 0.53);
    harness.key(plain(Key::ArrowUp));
    harness.key(plain(Key::ArrowUp));
    assert_gain(&harness, 0.55);
    harness.app.undo();
    assert_gain(&harness, 0.54);
    harness.app.undo();
    assert_gain(&harness, 0.53);
    harness.app.undo();
    assert_gain(&harness, 0.5);
    let fader = harness.node("Track 1 gain").0;
    harness.action(fader, Action::Increment, None);
    harness.action(fader, Action::Increment, None);
    harness.app.undo();
    assert_gain(&harness, 0.51);
}

#[test]
fn a_held_key_on_the_typed_field_is_one_undo_entry() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    focus(&mut harness, "Track 1 gain, value");
    harness.run_holding(vec![plain(Key::ArrowUp)]);
    harness.run_holding(vec![repeat(Key::ArrowUp)]);
    harness.run(vec![release(Key::ArrowUp)]);
    assert!(gain(&harness) > 0.5);
    harness.app.undo();
    assert_gain(&harness, 0.5);
}

#[test]
fn a_last_repeat_arriving_with_its_release_stays_in_the_holds_one_entry() {
    for name in ["Track 1 gain", "Track 1 gain, value"] {
        let mut harness = shown_in_the_mixer(one_track());
        harness.app.history.clear();
        focus(&mut harness, name);
        harness.run_holding(vec![plain(Key::ArrowUp)]);
        harness.run_holding(vec![repeat(Key::ArrowUp)]);
        one_frame_then_settle(
            &mut harness,
            vec![repeat(Key::ArrowUp), release(Key::ArrowUp)],
        );
        assert_gain(&harness, 0.53);
        harness.app.undo();
        assert_gain(&harness, 0.5);
    }
}

#[test]
fn two_taps_in_one_frame_are_two_undo_entries() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    focus(&mut harness, "Track 1 gain");
    one_frame_then_settle(
        &mut harness,
        vec![
            plain(Key::ArrowUp),
            release(Key::ArrowUp),
            plain(Key::ArrowUp),
            release(Key::ArrowUp),
        ],
    );
    assert_gain(&harness, 0.52);
    harness.app.undo();
    assert_gain(&harness, 0.51);
    harness.app.undo();
    assert_gain(&harness, 0.5);
}

#[test]
fn steps_end_exactly_where_counting_does() {
    let mut harness = shown_in_the_mixer(one_track());
    focus(&mut harness, "Track 1 gain");
    for percent in 51..=70 {
        harness.key(plain(Key::ArrowUp));
        let fader = harness.node("Track 1 gain").1;
        assert_eq!(fader.numeric_value(), Some(f64::from(percent)));
    }
}

#[test]
fn a_drags_last_move_arriving_with_its_release_is_kept_in_the_drags_one_entry() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    let start = on_the_rail(&harness, "Track 1 gain", 0.5);
    let middle = on_the_rail(&harness, "Track 1 gain", 0.9);
    let end = on_the_rail(&harness, "Track 1 gain", 0.2);
    harness.run(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
    harness.run(vec![egui::Event::PointerMoved(middle)]);
    harness.run(vec![egui::Event::PointerMoved(end), pointer(end, false)]);
    harness.run(vec![]);
    assert!((gain(&harness) - 0.2).abs() < 0.01, "{}", gain(&harness));
    harness.app.undo();
    assert_gain(&harness, 0.5);
    assert!(!harness.app.history.can_undo(), "the drag was one entry");
}

/// One frame of these keys, each tapped, then the frames the input it carries takes.
fn one_frame_then_settle(harness: &mut Harness, events: Vec<egui::Event>) {
    harness.run(events);
    for _ in 0..6 {
        harness.run(vec![]);
    }
}

#[test]
fn an_undo_after_an_up_in_one_frame_undoes_the_up() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    focus(&mut harness, "Track 1 gain");
    one_frame_then_settle(
        &mut harness,
        vec![plain(Key::ArrowUp), press(Key::Z, CONTROL)],
    );
    assert_gain(&harness, 0.5);
    assert_eq!(focused_name(&harness), "Track 1 gain");
    harness.app.redo();
    assert_gain(&harness, 0.51);
}

#[test]
fn up_undo_up_in_one_frame_ends_one_step_up_with_the_first_up_undone() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    focus(&mut harness, "Track 1 gain");
    one_frame_then_settle(
        &mut harness,
        vec![
            plain(Key::ArrowUp),
            press(Key::Z, CONTROL),
            plain(Key::ArrowUp),
        ],
    );
    assert_gain(&harness, 0.51);
    harness.app.undo();
    assert_gain(&harness, 0.5);
}

#[test]
fn a_save_after_an_up_in_one_frame_saves_the_up() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.project_path = Some(directory.path().join("song.evil"));
    focus(&mut harness, "Track 1 gain");
    one_frame_then_settle(
        &mut harness,
        vec![plain(Key::ArrowUp), press(Key::S, CONTROL)],
    );
    assert_gain(&harness, 0.51);
    assert!(!harness.app.dirty, "the saved file holds the Up");
}

#[test]
fn a_save_after_an_up_on_a_dial_the_focus_goes_back_to_saves_the_up() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("song.evil");
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.project_path = Some(path.clone());
    focus(&mut harness, "Track 1 mute");
    one_frame_then_settle(
        &mut harness,
        vec![
            press(Key::Tab, egui::Modifiers::SHIFT),
            plain(Key::ArrowUp),
            press(Key::S, CONTROL),
        ],
    );
    assert_gain(&harness, 0.51);
    let saved = Project::load(&path).unwrap();
    assert!((saved.instruments[0].gain - 0.51).abs() < 1e-6);
}

#[test]
fn text_typed_in_the_frame_of_a_shift_tab_to_a_field_replaces_its_value() {
    let mut harness = shown_in_the_mixer(one_track());
    focus(&mut harness, "Track 1 mute");
    harness.run(vec![
        press(Key::Tab, egui::Modifiers::SHIFT),
        egui::Event::Text("62".into()),
    ]);
    one_frame_then_settle(&mut harness, vec![plain(Key::Enter)]);
    assert_gain(&harness, 0.62);
}

#[test]
fn a_faders_and_a_dials_description_says_the_unit() {
    let controls = [
        ("Track 1 gain", "In percent."),
        ("Track 1 gain, value", "In percent."),
        ("Insert 2, Delay, delay time", "In seconds."),
        ("Track 1 pan", ""),
    ];
    let desktop = shown_in_the_mixer(three_inserts());
    let mut in_a_browser = browser(three_inserts());
    in_a_browser.app.select_view(View::Mixer);
    in_a_browser.run(vec![]);
    in_a_browser.run(vec![]);
    for (control, unit) in controls {
        let (_, node) = desktop.node(control);
        assert_eq!(node.description().unwrap_or_default(), unit, "{control}");
        // There the unit is said with the value, and nothing follows it.
        let (_, node) = in_a_browser.node(control);
        assert_eq!(node.description().unwrap_or_default(), "", "{control}");
    }
}

#[test]
fn input_kept_while_the_window_is_hidden_runs_in_the_order_it_came() {
    let mut project = one_track();
    project.instruments[0].gain = 0.95;
    let mut harness = shown_in_the_mixer(project);
    focus(&mut harness, "Track 1 gain");
    let release = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let mut kept = egui::RawInput {
        events: vec![
            plain(Key::PageUp),
            release(Key::PageUp),
            plain(Key::PageDown),
            release(Key::PageDown),
        ],
        ..Default::default()
    };
    // Hidden, eframe asks the hook and runs no pass, and gives it the same input again.
    let context = harness.context.clone();
    for _ in 0..2 {
        eframe::App::raw_input_hook(&mut harness.app, &context, &mut kept);
    }
    one_frame_then_settle(&mut harness, kept.events);
    assert_gain(&harness, 0.9);
}

#[test]
fn a_press_on_the_rail_and_a_release_a_little_further_on_are_one_edit() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    let start = on_the_rail(&harness, "Track 1 gain", 0.75);
    let end = start - egui::vec2(0.0, 3.0);
    harness.run(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
    let pressed = gain(&harness);
    harness.run(vec![egui::Event::PointerMoved(end)]);
    harness.run(vec![pointer(end, false)]);
    harness.run(vec![]);
    assert!(gain(&harness) > pressed);
    harness.app.undo();
    assert_gain(&harness, 0.5);
}

#[test]
fn an_up_after_a_save_in_one_frame_is_not_in_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("song.evil");
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.project_path = Some(path.clone());
    focus(&mut harness, "Track 1 gain");
    one_frame_then_settle(
        &mut harness,
        vec![
            plain(Key::ArrowUp),
            press(Key::S, CONTROL),
            plain(Key::ArrowUp),
        ],
    );
    assert_gain(&harness, 0.52);
    assert!(harness.app.dirty, "the second Up is not saved");
    let saved = Project::load(&path).unwrap();
    assert!((saved.instruments[0].gain - 0.51).abs() < 1e-6);
}

#[test]
fn a_typed_fields_control_z_after_its_left_is_the_fields_own_undo() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    focus(&mut harness, "Track 1 gain");
    harness.key(plain(Key::ArrowUp));
    focus(&mut harness, "Track 1 gain, value");
    harness.run(vec![egui::Event::Text("62".into())]);
    one_frame_then_settle(
        &mut harness,
        vec![plain(Key::ArrowLeft), press(Key::Z, CONTROL)],
    );
    assert_gain(&harness, 0.51);
    assert_eq!(focused_name(&harness), "Track 1 gain, value");
}

#[test]
fn an_up_after_a_tab_in_one_frame_reaches_the_control_tab_reached() {
    let mut harness = shown_in_the_mixer(one_track());
    focus(&mut harness, "Track 1 gain");
    one_frame_then_settle(
        &mut harness,
        vec![plain(Key::ArrowUp), plain(Key::Tab), plain(Key::ArrowUp)],
    );
    assert_eq!(focused_name(&harness), "Track 1 gain, value");
    assert_gain(&harness, 0.52);
}

#[test]
fn an_up_after_a_tab_from_a_button_in_one_frame_steps_the_control_tab_reached() {
    let mut harness = shown_in_the_mixer(one_track());
    focus(&mut harness, "Track 1, channel 1, show inserts");
    one_frame_then_settle(&mut harness, vec![plain(Key::Tab), plain(Key::ArrowUp)]);
    assert_eq!(focused_name(&harness), "Track 1 pan");
    assert!(
        harness.app.project.instruments[0].pan > 0.0,
        "{}",
        harness.app.project.instruments[0].pan
    );
}

#[test]
fn a_frame_of_plain_typing_in_a_text_field_is_not_cut() {
    let mut harness = shown_in_the_mixer(one_track());
    focus(&mut harness, "Track name");
    let typed = |key: Key, text: &str| [plain(key), egui::Event::Text(text.into())];
    let events = [typed(Key::X, "x"), typed(Key::Y, "y"), typed(Key::Z, "z")]
        .into_iter()
        .flatten()
        .collect();
    harness.run(events);
    assert!(harness.app.carried_input.is_empty());
    let field = harness.node("Track name").1;
    assert!(
        field.value().is_some_and(|value| value.ends_with("xyz")),
        "{:?}",
        field.value()
    );
}

#[test]
fn alt_page_down_is_not_the_faders_and_a_held_shift_up_is_one_edit() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    focus(&mut harness, "Track 1 gain");
    harness.key(press(Key::PageDown, egui::Modifiers::ALT));
    assert_gain(&harness, 0.5);
    focus(&mut harness, "Track 1 gain");
    let shift_up = |repeat: bool, pressed: bool| egui::Event::Key {
        key: Key::ArrowUp,
        physical_key: None,
        pressed,
        repeat,
        modifiers: egui::Modifiers::SHIFT,
    };
    harness.run_holding(vec![shift_up(false, true)]);
    harness.run_holding(vec![shift_up(true, true)]);
    harness.run_holding(vec![shift_up(true, true)]);
    harness.run(vec![shift_up(false, false)]);
    assert_gain(&harness, 0.53);
    harness.app.undo();
    assert_gain(&harness, 0.5);
}

fn pointer(position: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// A point on the fader's rail, `along` of the way up its slot.
fn on_the_rail(harness: &Harness, name: &str, along: f32) -> egui::Pos2 {
    let bounds = harness.node(name).1.bounds().unwrap();
    let (top, bottom) = (bounds.y0 as f32 + 7.0, bounds.y1 as f32 - 7.0);
    egui::pos2(
        (bounds.x0 + bounds.x1) as f32 / 2.0,
        bottom - along * (bottom - top),
    )
}

#[test]
fn a_click_on_the_rail_sets_the_level_and_a_drag_follows_the_pointer_as_one_edit() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.app.history.clear();
    let target = on_the_rail(&harness, "Track 1 gain", 0.75);
    harness.run(vec![
        egui::Event::PointerMoved(target),
        pointer(target, true),
    ]);
    harness.run(vec![pointer(target, false)]);
    harness.run(vec![]);
    assert!((gain(&harness) - 0.75).abs() < 0.01, "{}", gain(&harness));
    let start = on_the_rail(&harness, "Track 1 gain", 0.5);
    let middle = on_the_rail(&harness, "Track 1 gain", 0.9);
    let end = on_the_rail(&harness, "Track 1 gain", 0.2);
    harness.run(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
    assert!((gain(&harness) - 0.5).abs() < 0.01, "{}", gain(&harness));
    harness.run(vec![]);
    harness.run(vec![egui::Event::PointerMoved(middle)]);
    assert!((gain(&harness) - 0.9).abs() < 0.01, "{}", gain(&harness));
    harness.run(vec![egui::Event::PointerMoved(end)]);
    harness.run(vec![pointer(end, false)]);
    harness.run(vec![]);
    assert!((gain(&harness) - 0.2).abs() < 0.01, "{}", gain(&harness));
    harness.app.undo();
    assert!((gain(&harness) - 0.75).abs() < 0.01, "{}", gain(&harness));
}

#[test]
fn a_typed_percent_is_stored_as_a_fraction() {
    let mut harness = shown_in_the_mixer(one_track());
    focus(&mut harness, "Track 1 gain, value");
    harness.run(vec![egui::Event::Text("62".into())]);
    harness.run(vec![plain(Key::Enter)]);
    assert_gain(&harness, 0.62);
}

#[test]
fn every_control_of_the_view_has_a_name_no_other_control_has() {
    let mut project = project_with(&[&[note_at(60, 0, 480)], &[], &[]]);
    for (track, name) in project.tracks.iter_mut().zip(["Lead", "Lead", "Master"]) {
        track.name = name.to_owned();
    }
    project.tracks[1].instrument = 0;
    project.instruments[0].inserts = vec![
        InsertEffect::Delay(Delay::default()),
        InsertEffect::Delay(Delay::default()),
        InsertEffect::Bitcrush(Bitcrush::default()),
        InsertEffect::Reverb(Reverb::default()),
    ];
    for send in &mut project.send_buses {
        send.effect = Some(InsertEffect::Reverb(Reverb::default()));
    }
    let harness = shown_in_the_mixer(project);
    let focusable = [
        accesskit::Role::Button,
        accesskit::Role::Slider,
        accesskit::Role::ComboBox,
        accesskit::Role::CheckBox,
        accesskit::Role::SpinButton,
    ];
    let tree: std::collections::HashMap<accesskit::NodeId, accesskit::Node> = harness
        .output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter().cloned())
        .collect();
    let mut waiting = vec![harness.node("Editor").0];
    let mut names = Vec::new();
    while let Some(id) = waiting.pop() {
        let node = &tree[&id];
        if focusable.contains(&node.role())
            && let Some(name) = node.label()
        {
            names.push(name.to_owned());
        }
        waiting.extend(node.children().iter().copied());
    }
    let mut seen = std::collections::HashSet::new();
    for name in &names {
        assert!(seen.insert(name), "two controls are named {name:?}");
    }
    for expected in [
        "Lead, channel 1, gain",
        "Lead, channel 2, gain",
        "Master, channel 3, gain",
        "Lead, channel 1, send A",
        "Master gain",
        "Insert 1, Delay, wet mix",
        "Insert 2, Delay, wet mix",
        "Insert 2, Delay, mode",
        "Move insert 2, Delay, earlier",
        "Remove insert 1, Delay",
        "Send A, Reverb, room size",
        "Send B, Reverb, room size",
        "Send A effect",
        "Send B return",
        "Sample rate",
        "Add insert",
        "Lead, channel 1, show inserts",
    ] {
        assert!(names.iter().any(|name| name == expected), "{expected}");
    }
}

#[test]
fn a_moved_insert_keeps_focus_on_its_move_button_or_the_other_at_an_end() {
    let mut harness = shown_in_the_mixer(three_inserts());
    press_and_settle(&mut harness, "Move insert 2, Delay, earlier");
    assert_eq!(
        inserts(&harness),
        [EffectType::Delay, EffectType::Bitcrush, EffectType::Delay]
    );
    assert_eq!(focused_name(&harness), "Move insert 1, Delay, later");
    assert_eq!(harness.app.status, "Delay is now insert 1 of 3.");
    press_and_settle(&mut harness, "Move insert 2, Bitcrush, later");
    assert_eq!(focused_name(&harness), "Move insert 3, Bitcrush, earlier");
    press_and_settle(&mut harness, "Move insert 3, Bitcrush, earlier");
    assert_eq!(focused_name(&harness), "Move insert 2, Bitcrush, earlier");
}

#[test]
fn a_move_at_an_end_is_refused_and_says_why() {
    let harness = shown_in_the_mixer(three_inserts());
    let earlier = harness.node("Move insert 1, Bitcrush, earlier").1;
    assert_eq!(earlier.description(), Some("Already the first insert."));
    let later = harness.node("Move insert 3, Delay, later").1;
    assert_eq!(later.description(), Some("Already the last insert."));
}

#[test]
fn a_removal_sends_focus_to_the_insert_taking_the_slot_then_the_one_before_then_the_list() {
    let mut harness = shown_in_the_mixer(three_inserts());
    press_and_settle(&mut harness, "Remove insert 1, Bitcrush");
    assert_eq!(focused_name(&harness), "Remove insert 1, Delay");
    assert_eq!(
        harness.app.status,
        "Removed insert 1, Bitcrush. 2 inserts left."
    );
    press_and_settle(&mut harness, "Remove insert 2, Delay");
    assert_eq!(focused_name(&harness), "Remove insert 1, Delay");
    press_and_settle(&mut harness, "Remove insert 1, Delay");
    assert_eq!(focused_name(&harness), "Add insert");
    assert_eq!(
        harness.app.status,
        "Removed insert 1, Delay. No inserts left."
    );
}

#[test]
fn a_removal_focuses_a_folded_insert_only_once_it_is_shown() {
    let mut harness = shown_in_the_mixer(three_inserts());
    press_and_settle(&mut harness, "Insert 2, Delay, shown");
    press_and_settle(&mut harness, "Remove insert 1, Bitcrush");
    assert_eq!(focused_name(&harness), "Remove insert 1, Delay");
    harness.node("Insert 1, Delay, shown");
}

#[test]
fn an_undo_or_redo_that_changes_the_inserts_sends_focus_to_the_add_insert_list() {
    let mut harness = shown_in_the_mixer(three_inserts());
    harness.app.history.clear();
    press_and_settle(&mut harness, "Move insert 2, Delay, earlier");
    focus(&mut harness, "Insert 1, Delay, wet mix");
    harness.run(vec![press(Key::Z, CONTROL)]);
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        inserts(&harness),
        [EffectType::Bitcrush, EffectType::Delay, EffectType::Delay]
    );
    assert_eq!(focused_name(&harness), "Add insert");
    press_and_settle(&mut harness, "Remove insert 3, Delay");
    harness.run(vec![press(Key::Z, CONTROL)]);
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(inserts(&harness).len(), 3);
    assert_eq!(focused_name(&harness), "Add insert");
}

#[test]
fn an_insert_chosen_from_the_list_by_a_press_closes_it_says_so_and_keeps_focus() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.click("Add insert");
    harness.run(vec![]);
    press_and_settle(&mut harness, "Delay");
    assert_eq!(inserts(&harness), [EffectType::Delay]);
    assert!(!egui::Popup::is_any_open(&harness.context));
    assert_eq!(focused_name(&harness), "Add insert");
    assert_eq!(harness.app.status, "Added Delay as insert 1 of 1.");
}

#[test]
fn with_four_inserts_the_add_insert_list_is_there_and_refused() {
    let mut project = three_inserts();
    project.instruments[0]
        .inserts
        .push(InsertEffect::Reverb(Reverb::default()));
    let harness = shown_in_the_mixer(project);
    assert!(!harness.enabled("Add insert"));
    assert_eq!(
        harness.node("Add insert").1.description(),
        Some("All four insert slots are in use.")
    );
}

#[test]
fn the_fourth_addition_sends_focus_to_the_insert_added_where_the_refused_list_is_disabled() {
    let mut harness = shown_in_the_mixer(three_inserts());
    harness.click("Add insert");
    harness.run(vec![]);
    press_and_settle(&mut harness, "Reverb");
    assert_eq!(inserts(&harness).len(), 4);
    assert_eq!(focused_name(&harness), "Insert 4, Reverb, shown");

    let mut harness = shown_in_the_mixer(three_inserts());
    crate::platform::install(&harness.context, crate::platform::Platform::Browser);
    harness.run(vec![]);
    harness.click("Add insert");
    harness.run(vec![]);
    press_and_settle(&mut harness, "Reverb");
    assert_eq!(inserts(&harness).len(), 4);
    assert_eq!(focused_name(&harness), "Add insert");
}

fn four_inserts() -> Project {
    let mut project = three_inserts();
    project.instruments[0]
        .inserts
        .push(InsertEffect::Reverb(Reverb::default()));
    project
}

#[test]
fn undo_and_redo_of_a_move_with_four_inserts_send_focus_where_it_can_go() {
    for (platform, after_undo, after_redo) in [
        (
            crate::platform::Platform::Desktop,
            "Insert 1, Bitcrush, shown",
            "Insert 1, Delay, shown",
        ),
        (
            crate::platform::Platform::Browser,
            "Add insert",
            "Add insert",
        ),
    ] {
        let mut harness = shown_in_the_mixer(four_inserts());
        crate::platform::install(&harness.context, platform);
        harness.run(vec![]);
        harness.app.history.clear();
        press_and_settle(&mut harness, "Move insert 1, Bitcrush, later");
        assert_eq!(inserts(&harness)[1], EffectType::Bitcrush);
        harness.app.undo();
        harness.run(vec![]);
        harness.run(vec![]);
        assert_eq!(inserts(&harness)[0], EffectType::Bitcrush);
        assert_eq!(focused_name(&harness), after_undo, "{platform:?}");
        harness.app.redo();
        harness.run(vec![]);
        harness.run(vec![]);
        assert_eq!(inserts(&harness)[1], EffectType::Bitcrush);
        assert_eq!(focused_name(&harness), after_redo, "{platform:?}");
    }
}

#[test]
fn a_fold_says_its_state_and_tab_walks_past_a_hidden_insert() {
    let mut harness = shown_in_the_mixer(three_inserts());
    press_and_settle(&mut harness, "Insert 1, Bitcrush, shown");
    harness.node("Insert 1, Bitcrush, hidden");
    assert!(
        !harness
            .nodes()
            .iter()
            .any(|node| node.label() == Some("Insert 1, Bitcrush, bits"))
    );
    focus(&mut harness, "Insert 1, Bitcrush, hidden");
    harness.key(plain(Key::Tab));
    assert_eq!(focused_name(&harness), "Insert 2, Delay, shown");
}

fn automated_insert(id: u8) -> MixerAutomationEvent {
    MixerAutomationEvent {
        tick: 0,
        parameter: MixerParameter::Insert {
            slot: id,
            parameter: EffectParameter::BitcrushBits,
        },
        value: 8.0,
    }
}

#[test]
fn automation_follows_a_moved_insert_and_a_removal_says_its_own_drives_nothing() {
    let mut project = three_inserts();
    project.tracks[0].mixer_automation.push(automated_insert(0));
    let mut harness = shown_in_the_mixer(project);
    press_and_settle(&mut harness, "Move insert 1, Bitcrush, later");
    assert_eq!(harness.app.status, "Bitcrush is now insert 2 of 3.");
    let instrument = &harness.app.project.instruments[0];
    assert_eq!(instrument.insert_slot(0), Some(1));
    press_and_settle(&mut harness, "Remove insert 1, Delay");
    assert!(!harness.app.status.contains(ITS_AUTOMATION_DRIVES_NOTHING));
    press_and_settle(&mut harness, "Remove insert 1, Bitcrush");
    assert!(harness.app.status.ends_with(ITS_AUTOMATION_DRIVES_NOTHING));
    // The points left behind never drive an insert added later.
    harness.click("Add insert");
    harness.run(vec![]);
    press_and_settle(&mut harness, "Reverb");
    let instrument = &harness.app.project.instruments[0];
    assert_eq!(instrument.insert_slot(0), None);

    let mut project = three_inserts();
    let pattern = project
        .add_pattern(Pattern {
            mixer_automation: vec![automated_insert(2)],
            ..Pattern::default()
        })
        .unwrap();
    project
        .add_part(
            0,
            Part {
                pattern,
                start_tick: 1_920,
                length_ticks: 1_920,
            },
        )
        .unwrap();
    let mut harness = shown_in_the_mixer(project);
    press_and_settle(&mut harness, "Remove insert 1, Bitcrush");
    assert!(!harness.app.status.contains(ITS_AUTOMATION_DRIVES_NOTHING));
    press_and_settle(&mut harness, "Remove insert 2, Delay");
    assert!(harness.app.status.ends_with(ITS_AUTOMATION_DRIVES_NOTHING));
}

#[test]
fn a_fold_stays_with_its_insert_through_a_move_and_the_undo_of_it() {
    let mut harness = shown_in_the_mixer(three_inserts());
    press_and_settle(&mut harness, "Insert 1, Bitcrush, shown");
    press_and_settle(&mut harness, "Move insert 2, Delay, earlier");
    harness.node("Insert 1, Delay, shown");
    harness.node("Insert 2, Bitcrush, hidden");
    harness.app.undo();
    harness.run(vec![]);
    harness.run(vec![]);
    harness.node("Insert 1, Bitcrush, hidden");
    harness.node("Insert 2, Delay, shown");
}

#[test]
fn mute_and_a_chosen_channel_are_said() {
    let mut harness = shown_in_the_mixer(project_with(&[&[note_at(60, 0, 480)], &[]]));
    press_and_settle(&mut harness, "Track 1 mute");
    assert!(harness.app.project.tracks[0].muted);
    assert_eq!(harness.app.status, "Track 1 muted.");
    press_and_settle(&mut harness, "Track 2, channel 2, show inserts");
    assert_eq!(harness.app.roll.selected_track, 1);
    assert_eq!(harness.app.status, "Track 2, channel 2 of 2. No inserts.");
    assert!(
        harness
            .node("Track 2, channel 2, show inserts")
            .1
            .toggled()
            .is_some_and(|toggled| toggled == accesskit::Toggled::True)
    );
}

#[test]
fn f6_lands_on_the_selected_channels_name() {
    let mut harness = shown_in_the_mixer(project_with(&[&[note_at(60, 0, 480)], &[]]));
    harness.app.roll.selected_track = 1;
    harness.run(vec![]);
    for _ in 0..3 {
        if focused_name(&harness) == "Track 2, channel 2, show inserts" {
            break;
        }
        harness.key(plain(Key::F6));
    }
    assert_eq!(focused_name(&harness), "Track 2, channel 2, show inserts");
}

#[test]
fn a_sends_effect_and_the_sample_rate_chosen_are_said_and_focus_stays_on_the_list() {
    let mut harness = shown_in_the_mixer(one_track());
    harness.click("Send A effect");
    harness.run(vec![]);
    press_and_settle(&mut harness, "Reverb");
    assert_eq!(harness.app.status, "Send A effect: Reverb.");
    assert_eq!(focused_name(&harness), "Send A effect");
    harness.click("Sample rate");
    harness.run(vec![]);
    press_and_settle(&mut harness, "96000 Hz");
    assert_eq!(harness.app.project.sample_rate, 96_000);
    assert_eq!(harness.app.status, "Sample rate 96000 hertz.");
    assert_eq!(focused_name(&harness), "Sample rate");
}

fn levels_name(harness: &Harness, prefix: &str) -> String {
    harness
        .nodes()
        .into_iter()
        .filter_map(|node| node.label().map(str::to_owned))
        .find(|name| name.starts_with(prefix))
        .unwrap_or_else(|| panic!("no node named {prefix}…"))
}

#[test]
fn the_levels_read_nothing_then_the_last_render_then_nothing_once_the_tracks_change() {
    let mut harness = shown_in_the_mixer(project_with(&[&[note_at(60, 0, 480)], &[]]));
    assert_eq!(
        levels_name(&harness, "Track 1 levels"),
        "Track 1 levels: Nothing played yet."
    );
    let meter = |peak: f32, clipped_frames: usize| ChannelMeter {
        pre_sum_peak: [peak; 2],
        clipped_frames,
        meter_blocks: Vec::new(),
    };
    harness.app.mixer.rendered(
        MixAnalysis {
            pre_saturator_peak: [0.5, 0.5],
            clipped_frames: 0,
        },
        vec![(0, meter(0.5, 0)), (1, meter(1.2, 412))],
        harness.app.mixer.arrangement(),
    );
    harness.run(vec![]);
    assert_eq!(
        levels_name(&harness, "Track 1 levels"),
        "Track 1 levels: Peak \u{2212}6.0 decibels. No clipping in the last render."
    );
    assert_eq!(
        levels_name(&harness, "Track 2 levels"),
        "Track 2 levels: Peak +1.6 decibels. Clipped, 412 frames in the last render."
    );
    let name = levels_name(&harness, "Output levels");
    harness.click(&name);
    assert!(
        harness
            .announcements()
            .iter()
            .any(|said| said.contains("Peak \u{2212}6.0 decibels. No clipping in the last render.")),
        "{:?}",
        harness.announcements()
    );
    harness.app.begin_project_frame();
    harness.app.roll.selected_track = 0;
    harness.app.remove_selected_track();
    harness.app.record_pending_edit();
    harness.run(vec![]);
    assert_eq!(
        levels_name(&harness, "Track 2 levels"),
        "Track 2 levels: Nothing rendered since the tracks changed."
    );
    assert!(levels_name(&harness, "Output levels").contains("Peak"));
}

#[test]
fn a_list_chosen_from_by_a_press_closes_and_the_next_key_reaches_the_application() {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
    harness.click("Track whose sound is shown");
    harness.run(vec![]);
    press_and_settle(&mut harness, "02  Track 2");
    assert_eq!(harness.app.roll.selected_track, 1);
    assert!(!egui::Popup::is_any_open(&harness.context));
    assert_eq!(focused_name(&harness), "Track whose sound is shown");
    harness.key(plain(Key::F6));
    assert_ne!(focused_name(&harness), "Track whose sound is shown");
}

#[test]
fn the_browser_hears_a_dials_unit_in_its_value() {
    let mut harness = browser(one_track());
    spoken(&mut harness, vec![]);
    let dial = harness.node("Gain").0;
    let said = spoken(
        &mut harness,
        vec![egui::Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action: Action::Focus,
                target_tree: accesskit::TreeId::ROOT,
                target_node: dial,
                data: None,
            },
        )],
    );
    assert!(said.current.contains("50 percent"), "{}", said.current);
    assert!(!said.current.contains("(%)"), "{}", said.current);
}

#[test]
fn the_browser_draws_the_last_renders_levels_and_no_meter_that_would_never_move() {
    let shows = |platform, text: &str| {
        let mut harness = shown_in_the_mixer(one_track());
        crate::platform::install(&harness.context, platform);
        rendered_now(&mut harness);
        harness.run(vec![]);
        harness
            .nodes()
            .iter()
            .any(|node| node.label() == Some(text) || node.value() == Some(text))
    };
    use crate::platform::Platform;
    assert!(shows(Platform::Desktop, "OUTPUT METERS"));
    assert!(!shows(Platform::Browser, "OUTPUT METERS"));
    for platform in [Platform::Desktop, Platform::Browser] {
        assert!(
            shows(platform, "LAST RENDER · PRE-SATURATOR"),
            "{platform:?}"
        );
        assert!(shows(platform, "NO CLIPPING"), "{platform:?}");
    }
}

#[test]
fn the_native_gates_mixer_fixture_holds_every_name_its_rows_wait_on() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../coordination/web/probes/fixtures/mixer.evil"
    );
    let project = Project::load(path).unwrap();
    let harness = shown_in_the_mixer(project);
    for name in [
        "Lead, channel 1, show inserts",
        "Lead, channel 1, gain",
        "Lead, channel 1, gain, value",
        "Lead, channel 2, gain",
        "Master, channel 3, gain",
        "Lead, channel 1, mute",
        "Move insert 2, Delay, earlier",
        "Insert 1, Delay, shown",
        "Insert 1, Delay, mode",
        "Send A effect",
        "Send B effect",
        "Sample rate",
        "Add insert",
    ] {
        harness.node(name);
    }
    assert_eq!(
        harness.node("Lead, channel 1, gain").1.numeric_value(),
        Some(50.0)
    );
    assert!(
        harness
            .nodes()
            .iter()
            .any(|node| node.label() == Some("Lead, channel 1, levels: Nothing played yet."))
    );
}

fn two_tracks() -> Project {
    project_with(&[&[note_at(60, 0, 480)], &[note_at(64, 0, 480)]])
}

/// A render of every track at half level, asked for in `arrangement`.
fn rendered_for(harness: &mut Harness, arrangement: u64) {
    let channels = (0..harness.app.project.tracks.len())
        .map(|index| {
            (
                index,
                ChannelMeter {
                    pre_sum_peak: [0.5; 2],
                    clipped_frames: 0,
                    meter_blocks: Vec::new(),
                },
            )
        })
        .collect();
    harness.app.mixer.rendered(
        MixAnalysis {
            pre_saturator_peak: [0.5; 2],
            clipped_frames: 0,
        },
        channels,
        arrangement,
    );
    harness.run(vec![]);
}

/// A render asked for now.
fn rendered_now(harness: &mut Harness) {
    let arrangement = harness.app.mixer.arrangement();
    rendered_for(harness, arrangement);
}

/// A track edit made as a command makes it: inside a frame of the history's.
fn as_a_command(harness: &mut Harness, edit: impl FnOnce(&mut StudioApp)) {
    harness.app.begin_project_frame();
    edit(&mut harness.app);
    harness.app.record_pending_edit();
    harness.run(vec![]);
}

const STALE: &str = "Nothing rendered since the tracks changed.";

#[test]
fn a_render_before_a_deletion_says_nothing_once_the_deletion_is_undone_or_redone() {
    let mut harness = shown_in_the_mixer(two_tracks());
    harness.app.history.clear();
    rendered_now(&mut harness);
    as_a_command(&mut harness, |app| {
        app.roll.selected_track = 0;
        app.remove_selected_track();
    });
    rendered_now(&mut harness);
    assert!(levels_name(&harness, "Track 2 levels").contains("Peak"));
    harness.app.undo();
    harness.run(vec![]);
    assert_eq!(harness.app.project.tracks.len(), 2);
    assert!(levels_name(&harness, "Track 1 levels").ends_with(STALE));
    harness.app.redo();
    harness.run(vec![]);
    assert!(levels_name(&harness, "Track 2 levels").ends_with(STALE));
}

#[test]
fn a_render_asked_for_before_a_reorder_and_arriving_after_it_says_nothing() {
    let mut harness = shown_in_the_mixer(two_tracks());
    harness.app.history.clear();
    let asked_for = harness.app.mixer.arrangement();
    as_a_command(&mut harness, |app| {
        app.roll.selected_track = 0;
        app.move_selected_track(1);
    });
    rendered_for(&mut harness, asked_for);
    assert!(levels_name(&harness, "Track 1 levels").ends_with(STALE));
    harness.app.undo();
    harness.run(vec![]);
    assert!(levels_name(&harness, "Track 1 levels").ends_with(STALE));
    harness.app.redo();
    harness.run(vec![]);
    assert!(levels_name(&harness, "Track 1 levels").ends_with(STALE));
}

#[test]
fn twins_trading_places_leave_no_reading_until_the_next_render() {
    let mut project = two_tracks();
    project.tracks[1].instrument = project.tracks[0].instrument;
    for track in &mut project.tracks {
        track.name = "Twin".to_owned();
    }
    let mut harness = shown_in_the_mixer(project);
    rendered_now(&mut harness);
    assert!(levels_name(&harness, "Twin, channel 1, levels").contains("Peak"));
    as_a_command(&mut harness, |app| {
        app.roll.selected_track = 0;
        app.move_selected_track(1);
    });
    assert!(levels_name(&harness, "Twin, channel 1, levels").ends_with(STALE));
    assert!(levels_name(&harness, "Twin, channel 2, levels").ends_with(STALE));
    rendered_now(&mut harness);
    assert!(levels_name(&harness, "Twin, channel 1, levels").contains("Peak"));
}

#[test]
fn only_a_change_of_count_or_order_rearranges_the_tracks() {
    let tracks = two_tracks().tracks;
    let mut edited = tracks.clone();
    edited[0].muted = !edited[0].muted;
    let reversed: Vec<_> = tracks.iter().rev().cloned().collect();
    assert!(!crate::mixer::tracks_rearranged(&tracks, &tracks));
    assert!(!crate::mixer::tracks_rearranged(&tracks, &edited));
    assert!(crate::mixer::tracks_rearranged(&tracks, &reversed));
    assert!(crate::mixer::tracks_rearranged(&tracks, &tracks[..1]));
    let twins = vec![tracks[0].clone(), tracks[0].clone()];
    assert!(!crate::mixer::tracks_rearranged(&twins, &twins));
}

#[test]
fn a_pointer_moving_beside_a_held_key_carries_no_input_over() {
    let mut harness = shown_in_the_mixer(one_track());
    focus(&mut harness, "Track 1 gain");
    harness.run_holding(vec![plain(Key::ArrowUp)]);
    for step in 0..10 {
        let moved = egui::Event::PointerMoved(egui::pos2(step as f32, 5.0));
        harness.run_holding(vec![moved.clone(), repeat(Key::ArrowUp), moved]);
        assert!(harness.app.carried_input.is_empty(), "after repeat {step}");
    }
    assert_gain(&harness, 0.61);
}

#[test]
fn a_new_document_has_nothing_folded() {
    let mut harness = shown_in_the_mixer(three_inserts());
    press_and_settle(&mut harness, "Insert 1, Bitcrush, shown");
    harness.node("Insert 1, Bitcrush, hidden");
    harness.app.mixer.start_a_document();
    harness.run(vec![]);
    harness.node("Insert 1, Bitcrush, shown");
}

#[test]
fn every_typed_field_reached_by_tab_is_in_sight_and_ready_for_typing() {
    let mut harness = browser(three_inserts());
    harness.app.select_view(View::Mixer);
    spoken(&mut harness, vec![]);
    let mut fields = std::collections::BTreeSet::new();
    for _ in 0..200 {
        spoken(&mut harness, vec![plain(Key::Tab)]);
        let arrived = spoken(&mut harness, vec![]);
        let Some(control) = arrived
            .focused
            .filter(|control| control.name.ends_with(", value"))
        else {
            continue;
        };
        assert!(control.is_text_entry, "{} is out of sight", control.name);
        fields.insert(control.name);
    }
    for expected in [
        "Track 1 gain, value",
        "Insert 3, Delay, feedback, value",
        "Send B return, value",
        "Pan, value",
    ] {
        assert!(
            fields.contains(expected),
            "{expected} is not among {fields:?}"
        );
    }
}

#[test]
fn a_levels_button_keeps_the_focus_when_its_render_arrives() {
    for button in ["Track 1 levels", "Output levels"] {
        let mut harness = shown_in_the_mixer(one_track());
        let waiting = levels_name(&harness, button);
        focus(&mut harness, &waiting);
        let focused = harness.context.memory(|memory| memory.focused());
        assert!(focused.is_some());
        harness.app.mixer.rendered(
            MixAnalysis {
                pre_saturator_peak: [1.2, 1.2],
                clipped_frames: 412,
            },
            vec![(
                0,
                ChannelMeter {
                    pre_sum_peak: [1.2; 2],
                    clipped_frames: 412,
                    meter_blocks: Vec::new(),
                },
            )],
            harness.app.mixer.arrangement(),
        );
        harness.run(vec![]);
        harness.run(vec![]);
        assert_eq!(harness.context.memory(|memory| memory.focused()), focused);
        harness.key(plain(Key::Enter));
        assert!(levels_name(&harness, button).contains("Clipped, 412 frames"));
    }
}

#[test]
fn keys_past_an_end_in_one_frame_stop_there_as_they_do_one_at_a_time() {
    let mut project = one_track();
    project.instruments[0].gain = 0.95;
    let mut harness = shown_in_the_mixer(project);
    focus(&mut harness, "Track 1 gain");
    one_frame_then_settle(&mut harness, vec![plain(Key::PageUp), plain(Key::PageDown)]);
    assert_gain(&harness, 0.9);
}

#[test]
fn a_track_moved_while_the_song_plays_shows_no_other_channels_live_level() {
    let mut harness = shown_in_the_mixer(project_with(&[&[note_at(60, 0, 480)], &[]]));
    let loud = crate::preview_output::MeterSnapshot {
        level: [0.9; 2],
        peak: [0.9; 2],
    };
    let playing = [(0, loud)];
    harness.app.mixer.rendered(
        MixAnalysis {
            pre_saturator_peak: [0.9; 2],
            clipped_frames: 0,
        },
        Vec::new(),
        harness.app.mixer.arrangement(),
    );
    assert_eq!(harness.app.mixer.live_meter(&playing, 0), Some(loud));
    assert_eq!(harness.app.mixer.live_meter(&playing, 1), None);
    harness.app.begin_project_frame();
    harness.app.roll.selected_track = 0;
    harness.app.move_selected_track(1);
    harness.app.record_pending_edit();
    harness.run(vec![]);
    assert_eq!(harness.app.mixer.live_meter(&playing, 0), None);
    assert_eq!(harness.app.mixer.live_meter(&playing, 1), None);
}

#[test]
fn a_key_that_is_not_a_dials_leaves_a_saved_value_outside_its_range_alone() {
    let mut project = one_track();
    let instrument = project.tracks[0].instrument;
    project.instruments[instrument].inserts = vec![InsertEffect::Delay(Delay {
        time_seconds: 0.000_25,
        ..Delay::default()
    })];
    let mut harness = shown_in_the_mixer(project);
    let time = |harness: &Harness| match &harness.app.project.instruments[instrument].inserts[0] {
        InsertEffect::Delay(delay) => delay.time_seconds,
        other => panic!("the delay became {other:?}"),
    };
    focus(&mut harness, "Insert 1, Delay, delay time");
    one_frame_then_settle(&mut harness, vec![plain(Key::X)]);
    assert_eq!(time(&harness), 0.000_25);
    one_frame_then_settle(&mut harness, vec![plain(Key::ArrowUp)]);
    assert!(time(&harness) > 0.000_25);
}

#[test]
fn a_frame_that_carries_input_over_says_so_until_it_is_taken() {
    let mut harness = shown_in_the_mixer(one_track());
    let tab_and_up = vec![plain(Key::Tab), plain(Key::ArrowUp)];
    assert!(super::front_end_tests::spoken_holding(&mut harness, tab_and_up).input_waiting);
    let mut frames = 0;
    while super::front_end_tests::spoken_holding(&mut harness, vec![]).input_waiting {
        frames += 1;
        assert!(frames < 4, "the input is never taken");
    }
}
