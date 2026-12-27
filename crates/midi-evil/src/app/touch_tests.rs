//! With a finger in use, everything on every view that is pressed is large enough for one; and
//! turning the screen, which changes the form, leaves the focus where it was.

use std::collections::BTreeMap;

use eframe::egui::accesskit::{Action, Role};

use super::test_harness::*;
use super::*;
use crate::layout::TOUCH_TARGET;

/// What is pressed in the frame last drawn and is under a finger's size, by its role and name.
fn too_small(harness: &Harness) -> BTreeMap<String, String> {
    harness
        .nodes()
        .into_iter()
        .filter(|node| node.supports_action(Action::Click) || node.supports_action(Action::Focus))
        // Not a finger's to press: an editor's canvas is painted content with rules of its own; a
        // finger scrolls without the bar; the side panel's edge is the mouse's; text is only
        // selected; and the readout is read again by a screen reader, which aims at nothing.
        .filter(|node| {
            !matches!(
                node.role(),
                Role::Canvas
                    | Role::ScrollBar
                    | Role::Window
                    | Role::Splitter
                    | Role::Label
                    | Role::Status
            )
        })
        .filter_map(|node| {
            let bounds = node.bounds()?;
            let least = f64::from(TOUCH_TARGET) - 0.5;
            (bounds.width() < least || bounds.height() < least).then(|| {
                (
                    format!("{:?} {}", node.role(), node.label().unwrap_or_default()),
                    format!("{:.0} by {:.0}", bounds.width(), bounds.height()),
                )
            })
        })
        .collect()
}

#[test]
fn what_a_finger_presses_is_large_enough_on_every_view() {
    let mut found = BTreeMap::new();
    for (width, height) in [(1_280.0, 720.0), (820.0, 1_018.0)] {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
        crate::layout::main_pointer_is_a_finger(&harness.context);
        (harness.width, harness.height) = (width, height);
        for (view, name) in View::ALL.map(|(view, _)| (view, view.name())) {
            harness.app.select_view(view);
            for _ in 0..4 {
                harness.run(vec![]);
            }
            for (what, size) in too_small(&harness) {
                found.insert(format!("{name}, {width}: {what}"), size);
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn nothing_under_the_xy_pads_reaches_into_the_piano() {
    for (width, height) in [(1_440.0, 1_100.0), (1_280.0, 720.0), (820.0, 1_018.0)] {
        for touch in [false, true] {
            let mut harness = Harness::new(project_with(&[&[]]));
            if touch {
                crate::layout::main_pointer_is_a_finger(&harness.context);
            }
            (harness.width, harness.height) = (width, height);
            harness.app.select_view(View::Keyboard);
            for _ in 0..4 {
                harness.run(vec![]);
            }
            let bounds = |wanted: &dyn Fn(&str) -> bool| {
                harness
                    .nodes()
                    .into_iter()
                    .filter(|node| node.label().is_some_and(wanted))
                    .filter_map(|node| node.bounds())
                    .collect::<Vec<_>>()
            };
            let centers = bounds(&|name| name.starts_with("Center XY"));
            assert_eq!(centers.len(), 2, "{width} wide");
            let piano = harness.app.keyboard.piano_drawn_on().unwrap();
            let least = if width >= 1_120.0 { 170.0 } else { 124.0 };
            assert!(
                piano.height() >= least && piano.bottom() <= height,
                "{width} wide, touch {touch}: the piano is at {piano}"
            );
            for center in centers {
                assert!(
                    center.y1 <= f64::from(piano.top()),
                    "{width} wide, touch {touch}: Center ends at {} and the piano begins at {}",
                    center.y1,
                    piano.top()
                );
            }
        }
    }
}

/// What has the focus, as a screen reader says it.
fn focused_name(harness: &Harness) -> Option<String> {
    let node = harness.node_of(harness.focused()?)?;
    Some(node.label().unwrap_or_default().to_owned())
}

#[test]
fn the_focus_stays_on_its_control_when_the_form_changes() {
    let mut moved = Vec::new();
    let mut gone = std::collections::BTreeSet::new();
    for (view, name) in View::ALL.map(|(view, _)| (view, view.name())) {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
        harness.app.select_view(view);
        for _ in 0..4 {
            harness.run(vec![]);
        }
        let mut stops = Vec::new();
        for _ in 0..200 {
            harness.key(plain(egui::Key::Tab));
            let Some(stop) = harness.focused() else {
                continue;
            };
            if stops.contains(&stop) {
                break;
            }
            stops.push(stop);
        }
        assert!(stops.len() > 20, "{name} has {} stops", stops.len());
        for stop in stops {
            harness
                .context
                .memory_mut(|memory| memory.request_focus(stop));
            harness.run(vec![]);
            let before = focused_name(&harness);
            for width in [900.0, 1_440.0] {
                harness.width = width;
                harness.run(vec![]);
                harness.run(vec![]);
                let after = focused_name(&harness);
                // What the narrower bars leave off is in a panel, closed: the view's tab has it.
                let left_off = width < 1_000.0 && after.as_deref() == Some(name);
                if left_off {
                    gone.insert(before.clone().unwrap_or_default());
                    harness.width = 1_440.0;
                    harness.run(vec![]);
                    break;
                }
                // The roll's own row folds these into its Edit menu, and gives the focus back.
                if width < 1_000.0 && view == View::Notes && after.as_deref() == Some("Edit") {
                    continue;
                }
                if after != before {
                    moved.push(format!("{name}, to {width}: {before:?} became {after:?}"));
                }
            }
        }
    }
    assert!(moved.is_empty(), "{moved:#?}");
    let views = View::ALL.map(|(view, _)| view.name().to_owned());
    gone.retain(|control| !views.contains(control));
    let left_off = [
        // The rack's, which the Track panel has.
        "+ Add track",
        "01   Track 1",
        "02   Track 2",
        "Gain",
        "Load files…",
        "Mute track",
        "Pan",
        "Performance",
        "Side panel width, dragged with a pointer",
        "Track actions",
        // The roll's, which its Edit menu has.
        // The bars', which the More panel has; About is in the Project menu too.
        "About MIDI Evil",
        "MIDI input port",
        "Quantize recording to 1/16",
        "Refresh MIDI inputs",
        "Repeat section",
    ];
    assert_eq!(gone, left_off.map(str::to_owned).into());
}

#[test]
fn a_menu_open_when_the_form_changes_closes_and_gives_the_focus_to_its_button() {
    let mut harness = Harness::new(project_with(&[&[]]));
    let menu = harness.node("Project").0;
    harness.action(menu, Action::Click, None);
    harness.run(vec![]);
    harness.key(plain(egui::Key::ArrowDown));
    let inside = focused_name(&harness);
    assert_ne!(inside.as_deref(), Some("Project"), "the menu has the focus");
    harness.width = 900.0;
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(focused_name(&harness).as_deref(), Some("Project"));
    assert!(!egui::Popup::is_any_open(&harness.context));
}

fn pointer(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Drags this control a little, turns the screen under the still pointer, moves on and lets go.
/// Gives its value before the drag, before the turn and at the end.
fn turned_under_a_drag(view: View, control: &str) -> [Option<f64>; 3] {
    let value = |harness: &Harness| harness.node(control).1.numeric_value();
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
    harness.app.select_view(view);
    for _ in 0..4 {
        harness.run(vec![]);
    }
    let bounds = harness.node(control).1.bounds().expect("it is drawn");
    let middle = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    let untouched = value(&harness);
    let dragged = middle + egui::vec2(9.0, 12.0);
    harness.run(vec![egui::Event::PointerMoved(middle)]);
    harness.run(vec![pointer(middle, true)]);
    harness.run(vec![egui::Event::PointerMoved(dragged)]);
    let before = value(&harness);
    harness.width = 900.0;
    harness.run(vec![]);
    harness.run(vec![egui::Event::PointerMoved(
        dragged + egui::vec2(20.0, 25.0),
    )]);
    harness.run(vec![pointer(dragged + egui::vec2(20.0, 25.0), false)]);
    harness.run(vec![]);
    harness.run(vec![]);
    [untouched, before, value(&harness)]
}

#[test]
fn a_screen_turned_under_a_drag_leaves_the_value_the_drag_had_reached() {
    for (view, what) in [
        (View::Mixer, "Track 1 gain"),
        (View::Mixer, "Track 1 pan"),
        (View::Mixer, "Master gain"),
        (View::Keyboard, "Velocity"),
    ] {
        let [untouched, before, after] = turned_under_a_drag(view, what);
        assert_ne!(untouched, before, "{what} was dragged");
        assert_eq!(before, after, "{what} moved with the screen");
    }
}
