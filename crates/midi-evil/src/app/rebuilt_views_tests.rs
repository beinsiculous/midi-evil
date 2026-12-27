//! Every view but Song in a wide and a compact window, with a mouse and with a finger:
//! what is played or edited is in sight, nothing lies over anything else, and a finger's drag
//! either moves a slot or scrolls the view.

use eframe::egui::accesskit::Action;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

use super::test_harness::*;
use super::touch_tests::PHONES;
use super::*;
use crate::fingers::{FingerPhase, feed};
use crate::platform::Platform;

/// Windows of the desktop's, and what the browser's page leaves of the same two.
const WIDE: [(f32, f32); 4] = [
    (1_440.0, 900.0),
    (1_280.0, 720.0),
    (1_440.0, 738.0),
    (1_280.0, 558.0),
];
const COMPACT: [(f32, f32); 3] = [(900.0, 600.0), (900.0, 438.0), (820.0, 1_018.0)];

fn shown_at(project: Project, view: View, (width, height): (f32, f32), touch: bool) -> Harness {
    let mut harness = Harness::new(project);
    if touch {
        crate::layout::main_pointer_is_a_finger(&harness.context);
    }
    (harness.width, harness.height) = (width, height);
    harness.app.select_view(view);
    settle(&mut harness);
    harness
}

fn settle(harness: &mut Harness) {
    for _ in 0..4 {
        harness.run(vec![]);
    }
}

fn bounds(harness: &Harness, name: &str) -> Rect {
    let bounds = harness.node(name).1.bounds().unwrap();
    let [left, top, right, bottom] =
        [bounds.x0, bounds.y0, bounds.x1, bounds.y1].map(|edge| edge as f32);
    Rect::from_min_max(pos2(left, top), pos2(right, bottom))
}

/// Everything under the views that takes a press, as much of it as is in sight.
fn pressed_places(harness: &Harness) -> Vec<(egui::Id, Rect)> {
    harness.context.viewport(|viewport| {
        let widgets = &viewport.prev_pass.widgets;
        widgets
            .layers()
            .flat_map(|(_, widgets)| widgets)
            .filter(|widget| widget.sense.senses_click() && widget.interact_rect.is_positive())
            .map(|widget| (widget.id, widget.interact_rect))
            .collect()
    })
}

#[test]
fn nothing_that_is_pressed_lies_over_anything_else_that_is() {
    let mut found = Vec::new();
    for (view, name) in View::ALL {
        if view == View::Song {
            continue;
        }
        for size in WIDE.into_iter().chain(COMPACT).chain(PHONES) {
            for touch in [false, true] {
                let project = project_with(&[&[note_at(60, 0, 480)], &[]]);
                let mut harness = shown_at(project, view, size, touch);
                if view == View::Notes {
                    // The note bar has its fields while a note is selected.
                    harness.focus_roll();
                    harness.key(plain(egui::Key::ArrowRight));
                    settle(&mut harness);
                }
                let places = pressed_places(&harness);
                let least = if PHONES.contains(&size) { 8 } else { 20 };
                assert!(places.len() > least, "{name}: {}", places.len());
                for (index, (id, place)) in places.iter().enumerate() {
                    for (other, over) in &places[..index] {
                        let shared = place.intersect(*over);
                        let is_a_scroll_bar = |id: &egui::Id| {
                            let node = harness.node_of(*id);
                            node.and_then(|node| {
                                node.label().map(|name| name.contains("scroll bar"))
                            }) == Some(true)
                        };
                        // The roll's scroll bars float over it, as over every view's content, and
                        // a view in a window as small as a phone scrolls.
                        let scrolls = view == View::Notes || PHONES.contains(&size);
                        if scrolls && (is_a_scroll_bar(id) || is_a_scroll_bar(other)) {
                            continue;
                        }
                        if shared.width() > 1.0 && shared.height() > 1.0 {
                            let name_of = |id: &egui::Id| {
                                let node = harness.node_of(*id);
                                node.and_then(|node| node.label().map(str::to_owned))
                            };
                            found.push(format!(
                                "{name} at {size:?}, touch {touch}: {:?} {place} and {:?} {over}",
                                name_of(id),
                                name_of(other)
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn every_strips_fader_mute_and_knobs_are_in_sight_in_a_wide_window() {
    for size in WIDE {
        for touch in [false, true] {
            let project = project_with(&[&[note_at(60, 0, 480)], &[]]);
            let harness = shown_at(project, View::Mixer, size, touch);
            // The status line is under the view.
            let foot = size.1 - 24.0;
            for channel in ["Track 1", "Track 2"] {
                // The lowest window a finger has is a tablet's and not a laptop's.
                let last = if touch && size.1 < 600.0 {
                    "mute"
                } else {
                    "send B"
                };
                for control in ["gain", "mute", last] {
                    let name = format!("{channel} {control}");
                    let bottom = bounds(&harness, &name).bottom();
                    assert!(
                        bottom <= foot,
                        "{size:?}, touch {touch}: {name} ends at {bottom} of {foot}"
                    );
                }
            }
            if !touch {
                let heading = harness
                    .nodes()
                    .into_iter()
                    .find(|node| node.value() == Some("CHANNEL INSERTS"))
                    .and_then(|node| node.bounds())
                    .unwrap();
                // Clear of the shade over the view's last points.
                let clear = foot - 30.0;
                assert!(
                    heading.y1 <= f64::from(clear),
                    "{size:?}: the inserts begin at {} of {clear}",
                    heading.y1
                );
            }
        }
    }
}

/// The part of the window the strips are seen in, right of the rack.
fn is_in_sight(harness: &Harness, name: &str) -> bool {
    let place = bounds(harness, name);
    place.left() >= 200.0 && place.right() <= harness.width
}

#[test]
fn the_strips_of_eleven_tracks_are_reached_by_tab_and_the_track_chosen_brings_its_own() {
    let mut harness = shown_at(
        project_with(&[&[] as &[evil_project::Note]; 11]),
        View::Mixer,
        (1_280.0, 720.0),
        false,
    );
    assert!(is_in_sight(&harness, "Track 1 gain"));
    assert!(!is_in_sight(&harness, "Track 11 gain"));
    for track in [10, 5, 0] {
        assert!(harness.app.select_sound_track(track));
        settle(&mut harness);
        let name = format!("Track {} gain", track + 1);
        assert!(is_in_sight(&harness, &name), "{name} after it was chosen");
    }
    for name in [
        "Track 6 gain",
        "Track 11 send B",
        "Master gain",
        "Track 1 mute",
    ] {
        let node = harness.node(name).0;
        harness.action(node, Action::Focus, None);
        settle(&mut harness);
        assert!(is_in_sight(&harness, name), "{name} with the focus");
    }
}

fn primary(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn press_down(harness: &mut Harness, from: Pos2) {
    feed(&harness.context).finger(1, FingerPhase::Pressed, from);
    harness.run(vec![egui::Event::PointerMoved(from), primary(from, true)]);
}

/// A finger that comes down here and goes this far in steps, and stays down.
fn drag(harness: &mut Harness, from: Pos2, by: Vec2) {
    press_down(harness, from);
    let fingers = feed(&harness.context);
    for step in 1..=10 {
        let at = from + by * (step as f32 / 10.0);
        fingers.finger(1, FingerPhase::Moved, at);
        harness.run(vec![egui::Event::PointerMoved(at)]);
    }
}

fn lift(harness: &mut Harness, at: Pos2) {
    feed(&harness.context).finger(1, FingerPhase::Lifted, at);
    harness.run(vec![primary(at, false)]);
    settle(harness);
}

#[test]
fn a_finger_along_a_fader_moves_it_and_one_across_it_scrolls_the_strips() {
    let size = (1_280.0, 900.0);
    let mut harness = shown_at(
        project_with(&[&[] as &[evil_project::Note]; 11]),
        View::Mixer,
        size,
        true,
    );
    let gain = |harness: &Harness| harness.app.project.instruments[2].gain;
    let before = gain(&harness);
    let slot = bounds(&harness, "Track 3 gain");
    let handle_side = slot.center() + vec2(0.0, slot.height() * 0.3);

    // Too short a way to choose by.
    drag(&mut harness, handle_side, vec2(0.0, -7.0));
    assert_eq!(gain(&harness), before, "undecided");
    lift(&mut harness, handle_side + vec2(0.0, -7.0));
    assert_eq!(gain(&harness), before, "and let go undecided");

    drag(&mut harness, handle_side, vec2(-120.0, 0.0));
    lift(&mut harness, handle_side + vec2(-120.0, 0.0));
    assert_eq!(gain(&harness), before, "across");
    let moved = bounds(&harness, "Track 3 gain").left() - slot.left();
    assert!((moved + 120.0).abs() < 2.0, "the strips went {moved}");

    let slot = bounds(&harness, "Track 3 gain");
    drag(&mut harness, slot.center(), vec2(0.0, 40.0));
    let along = gain(&harness);
    assert!(along < before && along < 0.5, "along: {along}");
    lift(&mut harness, slot.center() + vec2(0.0, 40.0));
    assert_eq!(gain(&harness), along);
    assert_eq!(bounds(&harness, "Track 3 gain"), slot, "nothing scrolled");

    // A tap sets it where it lands.
    press_down(&mut harness, slot.center());
    assert_eq!(gain(&harness), along, "until it lifts");
    lift(&mut harness, slot.center());
    assert!((gain(&harness) - 0.5).abs() < 0.05, "{}", gain(&harness));
}

#[test]
fn a_finger_across_a_rail_scrolls_the_pads_controls_and_one_along_it_moves_it() {
    let mut harness = Harness::new(Project::new("Pads"));
    harness.app.add_drum_track();
    crate::layout::main_pointer_is_a_finger(&harness.context);
    (harness.width, harness.height) = (900.0, 600.0);
    harness.app.select_view(View::Pads);
    settle(&mut harness);
    let velocity = |harness: &Harness| harness.node("Velocity").1.numeric_value();
    let before = velocity(&harness);
    let node = harness.node("Velocity").0;
    harness.action(node, Action::Focus, None);
    settle(&mut harness);
    let slot = bounds(&harness, "Velocity");
    let from = slot.center() - vec2(slot.width() * 0.3, 0.0);
    drag(&mut harness, from, vec2(0.0, -40.0));
    lift(&mut harness, from - vec2(0.0, 40.0));
    assert_eq!(velocity(&harness), before);
    assert!(bounds(&harness, "Velocity").top() < slot.top() - 30.0);

    let slot = bounds(&harness, "Velocity");
    drag(&mut harness, slot.center(), vec2(-20.0, 0.0));
    lift(&mut harness, slot.center() - vec2(20.0, 0.0));
    assert!(velocity(&harness) < before);
}

#[test]
fn a_flick_that_is_over_before_the_next_frame_moves_or_scrolls_as_a_slow_one_does() {
    let eleven = || project_with(&[&[] as &[evil_project::Note]; 11]);
    for together in [false, true] {
        let mut harness = shown_at(eleven(), View::Mixer, (1_280.0, 900.0), true);
        let gain = |harness: &Harness| harness.app.project.instruments[2].gain;
        let slot = bounds(&harness, "Track 3 gain");
        let flick = |harness: &mut Harness, from: Pos2, by: Vec2| {
            let fingers = feed(&harness.context);
            fingers.finger(1, FingerPhase::Pressed, from);
            let mut events = vec![egui::Event::PointerMoved(from), primary(from, true)];
            if !together {
                harness.run(std::mem::take(&mut events));
            }
            fingers.finger(1, FingerPhase::Moved, from + by);
            fingers.finger(1, FingerPhase::Lifted, from + by);
            events.extend([
                egui::Event::PointerMoved(from + by * 0.3),
                egui::Event::PointerMoved(from + by),
                primary(from + by, false),
            ]);
            harness.run(events);
            settle(harness);
        };
        let before = gain(&harness);
        flick(&mut harness, slot.center(), vec2(-90.0, 0.0));
        assert_eq!(gain(&harness), before, "across, together {together}");
        let moved = bounds(&harness, "Track 3 gain").left() - slot.left();
        assert!((moved + 90.0).abs() < 2.0, "together {together}: {moved}");
        let slot = bounds(&harness, "Track 3 gain");
        flick(&mut harness, slot.center(), vec2(0.0, 40.0));
        assert!(gain(&harness) < 0.5, "along, together {together}");
        // One that turns after it chose goes on as it chose.
        let before = gain(&harness);
        drag(&mut harness, slot.center(), vec2(-20.0, 0.0));
        let turned = slot.center() + vec2(-20.0, -60.0);
        harness.run(vec![egui::Event::PointerMoved(turned)]);
        lift(&mut harness, turned);
        assert_eq!(gain(&harness), before, "turned, together {together}");
    }
}

#[test]
fn the_desktops_own_touches_choose_and_its_mouse_moves_a_slot_at_once() {
    let eleven = project_with(&[&[] as &[evil_project::Note]; 11]);
    let mut harness = shown_at(eleven, View::Mixer, (1_280.0, 900.0), true);
    let gain = |harness: &Harness| harness.app.project.instruments[2].gain;
    let touch = |phase, pos| egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase,
        pos,
        force: None,
    };
    let before = gain(&harness);
    let slot = bounds(&harness, "Track 3 gain");
    let from = slot.center();
    harness.run(vec![
        touch(egui::TouchPhase::Start, from),
        egui::Event::PointerMoved(from),
        primary(from, true),
    ]);
    assert_eq!(gain(&harness), before, "the finger came down");
    for step in 1..=5 {
        let at = from - vec2(12.0 * step as f32, 0.0);
        harness.run(vec![
            touch(egui::TouchPhase::Move, at),
            egui::Event::PointerMoved(at),
        ]);
    }
    let at = from - vec2(60.0, 0.0);
    harness.run(vec![
        touch(egui::TouchPhase::End, at),
        primary(at, false),
        egui::Event::PointerGone,
    ]);
    settle(&mut harness);
    assert_eq!(gain(&harness), before, "across");
    let slot = bounds(&harness, "Track 3 gain");
    assert!((from.x - slot.center().x - 60.0).abs() < 2.0, "{slot}");
    let press = slot.center();
    harness.run(vec![egui::Event::PointerMoved(press), primary(press, true)]);
    assert!((gain(&harness) - 0.5).abs() < 0.05, "the mouse came down");
}

#[test]
fn a_track_chosen_while_the_strips_are_scrolled_away_brings_its_strip_back_both_ways() {
    let eleven = project_with(&[&[] as &[evil_project::Note]; 11]);
    let mut harness = shown_at(eleven, View::Mixer, (1_280.0, 720.0), false);
    let node = harness.node("Send B return").0;
    harness.action(node, Action::Focus, None);
    settle(&mut harness);
    assert!(
        bounds(&harness, "Track 1 mute").bottom() < 96.0,
        "scrolled away"
    );
    assert!(harness.app.select_sound_track(9));
    settle(&mut harness);
    let name = "Track 10 mute";
    assert!(is_in_sight(&harness, name), "{}", bounds(&harness, name));
    let place = bounds(&harness, name);
    assert!(place.top() > 96.0 && place.bottom() < 720.0, "{place}");
    // Chosen again after the view was scrolled away from it, it comes back again.
    harness.action(harness.node(name).0, Action::Focus, None);
    settle(&mut harness);
    harness.action(node, Action::Focus, None);
    settle(&mut harness);
    assert!(bounds(&harness, name).bottom() < 96.0, "scrolled away");
    assert!(harness.app.select_sound_track(9));
    settle(&mut harness);
    let place = bounds(&harness, name);
    assert!(place.top() > 96.0 && place.bottom() < 720.0, "{place}");
}

#[test]
fn an_xy_pad_can_be_played_in_the_narrowest_compact_window() {
    for width in [600.0, 760.0, 820.0, 900.0] {
        for touch in [false, true] {
            let harness = shown_at(project_with(&[&[]]), View::Keyboard, (width, 600.0), touch);
            let piano = harness.app.keyboard.piano_drawn_on().unwrap();
            // Played with a pointer alone, so they are no screen reader's nodes.
            let pads: Vec<_> = pressed_places(&harness)
                .into_iter()
                .filter(|(id, place)| {
                    let is_a_node = harness.node_of(*id).is_some();
                    !is_a_node && place.height() > 60.0 && place.top() < piano.top()
                })
                .map(|(_, place)| place)
                .collect();
            assert!(
                pads.iter().filter(|pad| pad.width() >= 80.0).count() == 2,
                "{width}, touch {touch}: {pads:?}"
            );
        }
    }
}

#[test]
fn a_finger_that_scrolled_or_was_taken_away_leaves_the_slot_to_the_next_press() {
    let eleven = || project_with(&[&[] as &[evil_project::Note]; 11]);
    let shown = || shown_at(eleven(), View::Mixer, (1_280.0, 900.0), true);
    let gain = |harness: &Harness| harness.app.project.instruments[2].gain;
    let moved = |pos| egui::Event::PointerMoved(pos);
    let touch = |phase, pos| egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase,
        pos,
        force: None,
    };

    // The system takes a scrolling finger away, and a mouse then crosses the window.
    let mut harness = shown();
    let before = gain(&harness);
    let from = bounds(&harness, "Track 3 gain").center();
    harness.run(vec![
        touch(egui::TouchPhase::Start, from),
        moved(from),
        primary(from, true),
    ]);
    let across = from - vec2(30.0, 0.0);
    harness.run(vec![touch(egui::TouchPhase::Move, across), moved(across)]);
    harness.run(vec![
        touch(egui::TouchPhase::Cancel, across),
        egui::Event::PointerGone,
    ]);
    for step in 0..4 {
        harness.run(vec![moved(from + vec2(0.0, 15.0 * step as f32))]);
    }
    assert_eq!(gain(&harness), before, "after it was taken away");
    let press = bounds(&harness, "Track 3 gain").center();
    let below = press + vec2(0.0, 60.0);
    harness.run(vec![moved(below), primary(below, false)]);
    settle(&mut harness);
    assert_eq!(gain(&harness), before, "after the button came up");
    let elsewhere = pos2(press.x, 700.0);
    harness.run(vec![moved(elsewhere), primary(elsewhere, true)]);
    harness.run(vec![primary(elsewhere, false)]);
    settle(&mut harness);
    assert_eq!(gain(&harness), before, "after a click elsewhere");
    harness.run(vec![moved(press), primary(press, true)]);
    assert!((gain(&harness) - before).abs() > 0.1, "a mouse's own press");

    // A lift further across than a click goes, with no move told before it.
    let mut harness = shown();
    let from = bounds(&harness, "Track 3 gain").center();
    press_down(&mut harness, from);
    feed(&harness.context).finger(1, FingerPhase::Lifted, from + vec2(12.0, 0.0));
    harness.run(vec![primary(from + vec2(12.0, 0.0), false)]);
    settle(&mut harness);
    assert_eq!(gain(&harness), before, "after the lift across");

    // The same, and another finger comes down elsewhere before the next frame.
    let mut harness = shown();
    let from = bounds(&harness, "Track 3 gain").center();
    press_down(&mut harness, from);
    let fingers = feed(&harness.context);
    fingers.finger(1, FingerPhase::Lifted, from + vec2(12.0, 0.0));
    let second = from + vec2(300.0, 40.0);
    fingers.finger(2, FingerPhase::Pressed, second);
    harness.run(vec![
        primary(from + vec2(12.0, 0.0), false),
        egui::Event::PointerMoved(second),
        primary(second, true),
    ]);
    assert_eq!(gain(&harness), before, "after the second finger");

    // The finger lifts while the view is another, and a mouse comes back to it.
    let mut harness = shown();
    let from = bounds(&harness, "Track 3 gain").center();
    press_down(&mut harness, from);
    harness.app.select_view(View::Song);
    harness.run(vec![]);
    lift(&mut harness, from);
    harness.app.select_view(View::Mixer);
    for step in 1..5 {
        harness.run(vec![moved(from + vec2(0.0, 15.0 * step as f32))]);
    }
    assert_eq!(gain(&harness), before, "after the view came back");
}

/// How many semitones of the roll are in sight, under its ruler.
fn semitones_in_sight(harness: &Harness) -> f32 {
    let roll = harness.app.roll.widget_id.unwrap();
    let seen = harness.context.viewport(|viewport| {
        let widgets = &viewport.prev_pass.widgets;
        widgets.get(roll).unwrap().interact_rect
    });
    crate::piano_roll::semitones_in(seen.height())
}

#[test]
fn the_roll_is_the_largest_thing_in_its_view() {
    for (size, touch, least) in [
        ((1_440.0, 900.0), false, 24.0),
        ((1_280.0, 720.0), false, 24.0),
        ((1_280.0, 720.0), true, 20.0),
        // What the browser's page leaves of the same window.
        ((1_280.0, 558.0), false, 12.0),
        ((900.0, 600.0), false, 12.0),
        ((820.0, 1_018.0), true, 24.0),
    ] {
        let project = project_with(&[&[note_at(60, 0, 480)], &[]]);
        let harness = shown_at(project, View::Notes, size, touch);
        let seen = semitones_in_sight(&harness);
        assert!(seen >= least, "{size:?}, touch {touch}: {seen} semitones");
    }
}

#[test]
fn every_control_beside_the_roll_is_in_sight_and_takes_a_finger() {
    let mut small = Vec::new();
    for size in WIDE.into_iter().chain(COMPACT) {
        for touch in [false, true] {
            let project = project_with(&[&[note_at(60, 0, 480)], &[]]);
            let mut harness = shown_at(project, View::Notes, size, touch);
            harness.focus_roll();
            harness.key(plain(egui::Key::ArrowRight));
            settle(&mut harness);
            let wide = harness
                .nodes()
                .iter()
                .any(|node| node.label() == Some("Transpose"));
            let mut names = vec!["Add", "Select all", "Add to selection", "Automation"];
            names.extend(if wide {
                &["Quantize", "Transpose", "Clean overlaps", "Copy", "Paste"][..]
            } else {
                &["Edit"]
            });
            names.extend(["Mark", "Earlier", "Later", "Shorter", "Longer", "Delete"]);
            let in_a_row = harness
                .nodes()
                .iter()
                .any(|node| node.label() == Some("Pitch"));
            names.extend(if in_a_row {
                &["Pitch", "Velocity", "Start in ticks", "Length in ticks"][..]
            } else {
                &["Note"]
            });
            for name in names {
                let place = bounds(&harness, name);
                assert!(
                    place.right() <= size.0 && place.bottom() <= size.1,
                    "{size:?}, touch {touch}: {name} is at {place}"
                );
                if touch && (place.width() < 43.9 || place.height() < 43.9) {
                    small.push(format!("{size:?}: {name} is {}", place.size()));
                }
            }
        }
    }
    assert!(small.is_empty(), "{small:#?}");
}

#[test]
fn a_transposition_is_pressed_again_and_again_in_its_menu_and_a_copy_closes_it() {
    let project = || project_with(&[&[note_at(60, 0, 480)], &[]]);
    let mut harness = shown_at(project(), View::Notes, (900.0, 600.0), false);
    harness.click("Edit");
    settle(&mut harness);
    for pitch in [61, 62, 74] {
        harness.click(if pitch == 74 { "+12" } else { "+1" });
        settle(&mut harness);
        assert_eq!(harness.notes(0)[0].pitch, pitch);
    }
    harness.click("Copy");
    settle(&mut harness);
    assert!(!egui::Popup::is_any_open(&harness.context));
    let focused = harness.focused().and_then(|id| harness.node_of(id));
    assert_eq!(
        focused
            .and_then(|node| node.label().map(str::to_owned))
            .as_deref(),
        Some("Edit")
    );
}

#[test]
fn a_long_name_pushes_nothing_and_is_spoken_whole() {
    let names = [
        "A name of sixty letters that no strip or button could show it",
        "夜明けのシンセサイザーと長い名前のトラック",
        "Lead synthesizer, the left hand",
        "Lead synthesizer, the right hand",
    ];
    let places = |named: bool| {
        let notes = [note_at(60, 0, 480)];
        let mut project = project_with(&[&notes[..]; 4]);
        for (index, track) in project.tracks.iter_mut().enumerate() {
            track.name = if named { names[index] } else { "a" }.to_owned();
        }
        let mut harness = Harness::new(project);
        harness.app.select_view(View::Mixer);
        harness.run(vec![]);
        harness.run(vec![]);
        if named {
            let said: Vec<String> = (harness.nodes().iter())
                .filter_map(|node| node.label().map(str::to_owned))
                .collect();
            for name in names {
                assert!(said.iter().any(|label| label.contains(name)), "{name}");
            }
        }
        ["Gain", "Add track", "Track name", "Undo", "Record"]
            .into_iter()
            .chain(["Track actions"])
            .filter_map(|name| {
                let nodes = harness.nodes();
                let node = nodes.iter().find(|node| {
                    node.label().is_some_and(|label| label.contains(name))
                        && node.bounds().is_some()
                })?;
                node.bounds().map(|bounds| (name, format!("{bounds:?}")))
            })
            .collect::<Vec<_>>()
    };
    let short = places(false);
    assert!(short.len() >= 4, "{short:?}");
    assert_eq!(places(true), short);
}

/// What a control is for is in its description where neither its name nor its value says it, and
/// in both halves of one that has two.
#[test]
fn a_switchs_and_a_rails_help_are_in_their_descriptions_on_both_platforms() {
    for platform in [Platform::Desktop, Platform::Browser] {
        let mut harness = match platform {
            Platform::Desktop => Harness::new(project_with(&[&[]])),
            Platform::Browser => super::front_end_tests::browser(project_with(&[&[]])),
        };
        let described = |harness: &Harness, name: &str, help: &str| {
            let halves: Vec<_> = (harness.nodes().iter())
                .filter(|node| node.label().is_some_and(|label| label.starts_with(name)))
                .map(|node| node.description().unwrap_or_default().to_owned())
                .collect();
            assert!(!halves.is_empty(), "{platform:?}: no {name}");
            for description in &halves {
                assert!(description.contains(help), "{name}: {halves:?}");
            }
            halves.len()
        };
        harness.app.select_view(View::Keyboard);
        at_width(&mut harness, 1_440.0);
        described(&harness, "Sustain", "Hold released notes");
        harness.app.select_view(View::Synth);
        at_width(&mut harness, 1_440.0);
        harness.click("Preset and output, hidden");
        at_width(&mut harness, 1_440.0);
        let halves = described(&harness, "Patch bend range", "Standalone patch default");
        assert_eq!(halves, 2, "the slider and its number");
    }
}

/// Draws at `width` until what follows the size has settled.
fn at_width(harness: &mut Harness, width: f32) {
    harness.width = width;
    settle(harness);
}

fn focused_label(harness: &Harness) -> Option<String> {
    let node = harness.node_of(harness.focused()?)?;
    node.label().map(str::to_owned)
}

#[test]
fn the_focus_goes_with_a_control_that_folds_into_a_menu_and_comes_out_of_it() {
    // The form is Compact at each of these widths.
    let bar = |width| {
        let mut harness = shown_at(
            project_with(&[&[note_at(60, 0, 480)]]),
            View::Notes,
            (width, 800.0),
            false,
        );
        harness.focus_roll();
        harness.run(vec![press(egui::Key::Home, egui::Modifiers::NONE)]);
        harness
    };
    let mut harness = bar(1_100.0);
    let velocity = harness.node("Velocity").0;
    harness.action(velocity, Action::Focus, None);
    at_width(&mut harness, 700.0);
    assert_eq!(focused_label(&harness).as_deref(), Some("Note"));
    at_width(&mut harness, 1_100.0);
    assert_eq!(focused_label(&harness).as_deref(), Some("Velocity"));

    // From inside the open menu to the same field in the row.
    at_width(&mut harness, 700.0);
    harness.run(vec![press(egui::Key::Enter, egui::Modifiers::NONE)]);
    settle(&mut harness);
    let length = harness.node("Length in ticks").0;
    harness.action(length, Action::Focus, None);
    harness.run(vec![]);
    at_width(&mut harness, 1_100.0);
    assert_eq!(focused_label(&harness).as_deref(), Some("Length in ticks"));
}

#[test]
fn an_edit_from_the_note_bar_says_so_in_the_status() {
    let mut harness = shown_at(
        project_with(&[&[note_at(60, 480, 480)]]),
        View::Notes,
        (1_440.0, 900.0),
        false,
    );
    harness.focus_roll();
    harness.run(vec![press(egui::Key::Home, egui::Modifiers::NONE)]);
    let later = harness.node("Later").0;
    harness.action(later, Action::Click, None);
    harness.run(vec![]);
    assert_eq!(harness.app.status, "Unique timeline notes edited");
}

#[test]
fn a_row_that_folds_takes_no_focus_that_has_gone_elsewhere() {
    let mut harness = shown_at(
        project_with(&[&[note_at(60, 0, 480)]]),
        View::Notes,
        (1_440.0, 900.0),
        false,
    );
    let copy = harness.node("Copy").0;
    harness.action(copy, Action::Focus, None);
    harness.run(vec![]);
    harness.app.select_view(View::Song);
    settle(&mut harness);
    at_width(&mut harness, 900.0);
    let play = harness.node("Play").0;
    harness.action(play, Action::Focus, None);
    harness.run(vec![]);
    harness.app.select_view(View::Notes);
    settle(&mut harness);
    assert_eq!(focused_label(&harness).as_deref(), Some("Play"));
}

#[test]
fn copy_beside_the_open_transpose_menu_closes_it_without_a_pointer() {
    let mut harness = shown_at(
        project_with(&[&[note_at(60, 0, 480)]]),
        View::Notes,
        (1_440.0, 900.0),
        false,
    );
    let transpose = harness.node("Transpose").0;
    harness.action(transpose, Action::Click, None);
    settle(&mut harness);
    assert!(egui::Popup::is_any_open(&harness.context));
    let copy = harness.node("Copy").0;
    harness.action(copy, Action::Click, None);
    settle(&mut harness);
    assert!(!egui::Popup::is_any_open(&harness.context));
}
