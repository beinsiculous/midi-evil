//! The lists the application's combo boxes open, through whole frames, on the desktop and in the
//! browser: closed by Escape, by a choice made with keys or by a screen reader's press, each gives
//! the focus back to the combo box that opened it, and what the browser's current element says is
//! that combo box.

use eframe::egui::accesskit;
use evil_project::MixerParameter;

use super::front_end_tests::{browser, spoken, spoken_click};
use super::test_harness::*;
use super::*;
use crate::lane::LaneKind;
use crate::midi_input::scripted::{ScriptedMidi, port};
use crate::midi_ports::MidiStanding;
use crate::platform::Platform;
use crate::spoken::SpokenFrame;

/// A list: the name of the combo box that opens it, the item a choice takes, and what shows the
/// combo box.
struct List {
    control: &'static str,
    item: &'static str,
    shown_by: fn(&mut Harness),
}

const LISTS: [List; 5] = [
    List {
        control: "Automation lane kind",
        item: "Channel aftertouch",
        shown_by: |harness| harness.app.automation.choose(LaneKind::PitchBend),
    },
    List {
        control: "Controller",
        item: "CC 11 · Expression · rendered",
        shown_by: |harness| {
            harness
                .app
                .automation
                .choose(LaneKind::Controller { number: 1 })
        },
    },
    List {
        control: "Ramp grid",
        item: "1/8",
        shown_by: |harness| {
            harness
                .app
                .automation
                .choose(LaneKind::Controller { number: 1 })
        },
    },
    List {
        control: "Mixer parameter",
        item: "Channel pan",
        shown_by: |harness| {
            harness
                .app
                .automation
                .choose(LaneKind::Mixer(MixerParameter::Gain))
        },
    },
    List {
        control: "MIDI input port",
        item: "Pads, MIDI input",
        shown_by: |harness| {
            let midi = ScriptedMidi::new(MidiStanding::Granted, MidiStanding::Granted);
            midi.set_ports(vec![port("a", "Keys"), port("b", "Pads")]);
            harness.read_midi_from(&midi);
        },
    },
];

#[derive(Debug, Clone, Copy)]
enum Closing {
    Escape,
    ChoiceByKeys,
    ChoiceByPress,
}

/// Two tracks, the Notes view and its Automation panel, and the list's combo box shown.
fn showing(platform: Platform, list: &List) -> Harness {
    let project = project_with(&[&[note_at(60, 0, 480)], &[note_at(62, 0, 480)]]);
    let mut harness = match platform {
        Platform::Desktop => Harness::new(project),
        Platform::Browser => browser(project),
    };
    harness.app.show_automation = true;
    (list.shown_by)(&mut harness);
    harness.run(vec![]);
    harness.run(vec![]);
    harness
}

fn focused_name(harness: &Harness) -> Option<String> {
    let node = harness.node_of(harness.focused()?)?;
    node.label().map(str::to_owned)
}

fn list_open(harness: &Harness) -> bool {
    egui::Popup::is_any_open(&harness.context)
}

/// The combo box focused and its list opened with Enter, then Tab to the item `item`.
fn tab_to_the_item(harness: &mut Harness, control: accesskit::NodeId, item: &str) {
    harness.action(control, accesskit::Action::Focus, None);
    spoken(harness, vec![plain(egui::Key::Enter)]);
    assert!(list_open(harness), "Enter opens the list");
    for _ in 0..6 {
        spoken(harness, vec![plain(egui::Key::Tab)]);
        if focused_name(harness).as_deref() == Some(item) {
            return;
        }
    }
    panic!("Tab in the open list never reached {item}");
}

/// The list opened and closed as `closing` says; what the frame after the closing said.
fn open_and_close(harness: &mut Harness, list: &List, closing: Closing) -> SpokenFrame {
    let control = harness.node(list.control).0;
    match closing {
        Closing::Escape => {
            tab_to_the_item(harness, control, list.item);
            spoken(harness, vec![plain(egui::Key::Escape)]);
        }
        Closing::ChoiceByKeys => {
            tab_to_the_item(harness, control, list.item);
            spoken(harness, vec![plain(egui::Key::Enter)]);
        }
        Closing::ChoiceByPress => {
            spoken_click(harness, list.control);
            assert!(list_open(harness), "the press opens the list");
            // egui measures a new list for one frame before its items are there to be pressed.
            spoken(harness, vec![]);
            spoken_click(harness, list.item);
        }
    }
    spoken(harness, vec![])
}

/// A device called as a view is: the two are told apart by name, and the device's choice leaves the
/// view as it was.
#[test]
fn a_midi_input_named_as_a_view_is_told_from_it() {
    let list = (LISTS.iter())
        .find(|list| list.control == "MIDI input port")
        .unwrap();
    let mut harness = showing(Platform::Desktop, list);
    spoken_click(&mut harness, list.control);
    spoken(&mut harness, vec![]);
    harness.node("Pads");
    spoken_click(&mut harness, list.item);
    assert_eq!(harness.app.view(), View::Notes);
}

#[test]
fn every_list_closed_by_escape_or_a_choice_gives_the_focus_back_to_its_combo_box() {
    for platform in [Platform::Desktop, Platform::Browser] {
        for list in &LISTS {
            for closing in [
                Closing::Escape,
                Closing::ChoiceByKeys,
                Closing::ChoiceByPress,
            ] {
                let mut harness = showing(platform, list);
                let (control, before) = harness.node(list.control);
                let said = open_and_close(&mut harness, list, closing);
                let case = format!("{platform:?}, {}, {closing:?}", list.control);
                assert!(!list_open(&harness), "{case}: the list stayed open");
                assert_eq!(
                    harness.focused().map(|widget| widget.accesskit_id()),
                    Some(control),
                    "{case}: the focus is on {:?}",
                    focused_name(&harness)
                );
                assert!(
                    said.current.starts_with(list.control),
                    "{case}: the current element says {:?}",
                    said.current
                );
                let chosen = harness.node(list.control).1.value() != before.value();
                assert_eq!(
                    chosen,
                    !matches!(closing, Closing::Escape),
                    "{case}: the combo box reads {:?}",
                    harness.node(list.control).1.value()
                );
            }
        }
    }
}

/// The Mixer view of one track, and the insert list's combo box focused.
fn mixer_harness() -> Harness {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
    harness.app.select_view(View::Mixer);
    harness.run(vec![]);
    harness.run(vec![]);
    harness
}

fn inserts(harness: &Harness) -> usize {
    harness.app.project.instruments[0].inserts.len()
}

#[test]
fn the_insert_that_fills_the_last_slot_takes_the_focus_its_combo_box_can_no_longer_hold() {
    for closing in [Closing::ChoiceByKeys, Closing::ChoiceByPress] {
        let mut harness = mixer_harness();
        let list = List {
            control: "Add insert",
            item: "Delay",
            shown_by: |_| {},
        };
        for added in 1..=evil_synth::INSERT_LIMIT {
            open_and_close(&mut harness, &list, closing);
            harness.run(vec![]);
            assert_eq!(inserts(&harness), added, "{closing:?}");
            let expected = if added < evil_synth::INSERT_LIMIT {
                "Add insert"
            } else {
                "Insert 4, Delay, shown"
            };
            assert_eq!(
                focused_name(&harness).as_deref(),
                Some(expected),
                "{closing:?}, insert {added}"
            );
        }
        // Said once: the focus is the person's to move after that.
        harness.run(vec![plain(egui::Key::Tab)]);
        harness.run(vec![]);
        assert_ne!(
            focused_name(&harness).as_deref(),
            Some("Insert 4, Delay, shown")
        );
    }
}

#[test]
fn moving_or_removing_an_insert_in_the_mixer_keeps_each_lane_on_its_effect() {
    let mut project = project_with(&[&[note_at(60, 0, 480)]]);
    project.add_insert(0, crate::effect_ui::EffectType::Delay.default_effect());
    project.add_insert(0, crate::effect_ui::EffectType::Reverb.default_effect());
    let titles = |harness: &Harness| -> Vec<(MixerParameter, String)> {
        crate::mixer_automation::targets(&harness.app.project, 0)
            .into_iter()
            .filter(|target| target.title.ends_with("Wet mix"))
            .map(|target| (target.parameter, target.title))
            .collect()
    };
    let mut harness = Harness::new(project);
    harness.app.select_view(View::Mixer);
    harness.run(vec![]);
    harness.run(vec![]);
    let before = titles(&harness);
    assert!(before[0].1.starts_with("Insert 1 · Delay"), "{before:?}");

    harness.click("Move insert 1, Delay, later");
    let moved = titles(&harness);
    assert_eq!(moved[1].0, before[0].0);
    assert!(moved[1].1.starts_with("Insert 2 · Delay"), "{moved:?}");
    assert_eq!(moved[0].0, before[1].0);

    harness.run(vec![]);
    harness.click("Remove insert 1, Reverb");
    let left = titles(&harness);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0, before[0].0);
    assert!(left[0].1.starts_with("Insert 1 · Delay"), "{left:?}");
}
