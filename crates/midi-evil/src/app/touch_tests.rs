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

/// What the page leaves the editor of a phone, upright and on its side, and of the narrowest.
pub(super) const PHONES: [(f32, f32); 5] = [
    (390.0, 572.0),
    (320.0, 476.0),
    (664.0, 298.0),
    (568.0, 228.0),
    // A low window wider than any phone.
    (1_200.0, 400.0),
];

/// What is pressed or read and reaches beyond the window's sides, by its role and name. What
/// scrolls sideways is not that: its own frame cuts it.
fn off_the_sides(harness: &Harness) -> BTreeMap<String, String> {
    let window =
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(harness.width, harness.height));
    harness.context.viewport(|viewport| {
        let widgets = &viewport.prev_pass.widgets;
        widgets
            .layers()
            .flat_map(|(_, widgets)| widgets)
            .filter(|widget| widget.sense.interactive() && widget.interact_rect.is_positive())
            .filter(|widget| {
                let cut = widget.rect.intersect(window);
                (cut.width() - widget.rect.width()).abs() > 1.0
                    && (widget.interact_rect.width() - cut.width()).abs() < 1.0
            })
            .map(|widget| {
                let node = harness.node_of(widget.id);
                let name = node
                    .and_then(|node| node.label().map(str::to_owned))
                    .unwrap_or_default();
                (
                    format!("{name} {:?}", widget.id),
                    format!("{:?}", widget.rect),
                )
            })
            .collect()
    })
}

#[test]
fn nothing_on_a_phone_runs_off_its_sides() {
    let mut found = BTreeMap::new();
    for (width, height) in PHONES {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
        crate::layout::main_pointer_is_a_finger(&harness.context);
        (harness.width, harness.height) = (width, height);
        for (view, name) in View::ALL.map(|(view, _)| (view, view.name())) {
            harness.app.select_view(view);
            for _ in 0..4 {
                harness.run(vec![]);
            }
            for (what, place) in off_the_sides(&harness) {
                found.insert(format!("{name}, {width} by {height}: {what}"), place);
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_keys_beside_the_deck_are_a_fingers_width_and_the_deck_stays_off_them() {
    for (width, height) in PHONES {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
        crate::layout::main_pointer_is_a_finger(&harness.context);
        (harness.width, harness.height) = (width, height);
        harness.app.select_view(View::Keyboard);
        for _ in 0..4 {
            harness.run(vec![]);
        }
        let octave = |harness: &Harness| {
            let keys = harness.app.keyboard.piano_drawn_on().unwrap();
            (keys.left(), keys.width(), keys.top(), keys.height())
        };
        let (_, alone, _, tall) = octave(&harness);
        assert!(
            alone >= 7.0 * 44.0 && tall >= 100.0,
            "{width}: {alone} by {tall}"
        );
        harness.click("XY & bend");
        for _ in 0..4 {
            harness.run(vec![]);
        }
        let pad = harness
            .node("XY 2 X, Delay time (seconds)")
            .1
            .bounds()
            .unwrap();
        let (right, under) = (pad.x1 as f32, pad.y1 as f32);
        assert!(right <= width, "{width}: {pad:?}");
        if height > 500.0 || width > 500.0 {
            let (left, beside, top, tall) = octave(&harness);
            assert!(beside >= 7.0 * 44.0, "{width}: {beside}");
            assert!(tall >= 100.0, "{width}: {tall}");
            assert!(
                right <= left || under <= top || width < 520.0,
                "{width}: {pad:?}"
            );
        }
    }
}

#[test]
fn a_bars_buttons_stand_level_and_a_pad_is_a_fingers_height() {
    for (width, height) in PHONES
        .into_iter()
        .chain([(1_440.0, 900.0), (820.0, 1_018.0)])
    {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
        crate::layout::main_pointer_is_a_finger(&harness.context);
        (harness.width, harness.height) = (width, height);
        for _ in 0..4 {
            harness.run(vec![]);
        }
        let [play, record, undo] =
            ["Play", "Record", "Undo"].map(|name| harness.node(name).1.bounds().unwrap());
        assert!(
            (play.y0 - record.y0).abs() < 0.1
                && (width > 600.0 && height > 432.0 || (play.y0 - undo.y0).abs() < 0.1),
            "{width} by {height}: {play:?}, {record:?}, {undo:?}"
        );
        harness.app.add_drum_track();
        harness.app.select_view(View::Pads);
        for _ in 0..4 {
            harness.run(vec![]);
        }
        let nodes = harness.nodes();
        let pads = nodes
            .iter()
            .filter(|node| node.role() == Role::Canvas)
            .filter_map(|node| node.bounds())
            .next()
            .expect("the pads are drawn");
        let pad = (pads.height() - 3.0) / 4.0;
        assert!(pad >= 44.0, "{width} by {height}: {pad}");
    }
}

#[test]
fn a_phone_opens_on_the_keys_and_a_desktop_on_the_song_it_had() {
    let project = || project_with(&[&[note_at(60, 0, 480)]]);
    let mut phone = Harness::unopened(project());
    (phone.width, phone.height) = PHONES[0];
    phone.run(vec![]);
    assert_eq!(phone.app.view(), View::Keyboard);
    let mut desktop = Harness::unopened(project());
    desktop.run(vec![]);
    assert_eq!(desktop.app.view(), View::default());
    // Turned small later, it stays on what is shown.
    (desktop.width, desktop.height) = PHONES[0];
    desktop.run(vec![]);
    assert_eq!(desktop.app.view(), View::default());
}

#[test]
fn what_a_finger_presses_is_large_enough_on_every_view() {
    let mut found = BTreeMap::new();
    let tablets = [(1_280.0, 720.0), (820.0, 1_018.0)];
    for (width, height) in tablets.into_iter().chain(PHONES) {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
        crate::layout::main_pointer_is_a_finger(&harness.context);
        (harness.width, harness.height) = (width, height);
        for (view, name) in View::ALL.map(|(view, _)| (view, view.name())) {
            harness.app.select_view(view);
            for _ in 0..4 {
                harness.run(vec![]);
            }
            for (what, size) in too_small(&harness) {
                found.insert(format!("{name}, {width} by {height}: {what}"), size);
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

/// Every menu a phone has, at its lowest: opened, it is inside the screen, and a press on its bar
/// brings its last item into sight.
#[test]
fn a_menu_is_never_beyond_a_phones_screen() {
    let menus = [
        (View::Keyboard, "View: Keyboard", "Pads"),
        (View::Synth, "Keys", "Piano"),
        (View::Notes, "Edit", "Paste"),
        (View::Notes, "Note", "Longer"),
        (View::Synth, "Patch", crate::speech::synth::UNDO_RESET),
    ];
    for (view, opener, last) in menus {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
        crate::layout::main_pointer_is_a_finger(&harness.context);
        (harness.width, harness.height) = (568.0, 228.0);
        harness.app.select_view(view);
        for _ in 0..4 {
            harness.run(vec![]);
        }
        let node = harness.node(opener).0;
        harness.action(node, Action::Click, None);
        for _ in 0..4 {
            harness.run(vec![]);
        }
        let popup = harness.context.viewport(|viewport| {
            let widgets = &viewport.prev_pass.widgets;
            let layers = widgets
                .layers()
                .filter(|(layer, _)| layer.order == egui::Order::Foreground);
            layers
                .flat_map(|(_, widgets)| widgets.iter())
                .map(|widget| widget.interact_rect)
                .filter(egui::Rect::is_positive)
                .reduce(egui::Rect::union)
                .expect("the menu is drawn")
        });
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(568.0, 228.0));
        assert!(
            screen.expand(1.0).contains_rect(popup),
            "{opener}: {popup:?}"
        );
        // A press on the bar that scrolls it goes to the end, and leaves the menu open.
        let menu = opener.split(':').next().unwrap_or(opener);
        let bar = format!("{menu} menu, vertical scroll bar");
        let bar = (harness.nodes().into_iter())
            .find(|node| node.label() == Some(bar.as_str()))
            .and_then(|bar| bar.bounds());
        // The note's fields and commands stand in two columns, which fit.
        assert_eq!(bar.is_some(), opener != "Note", "{opener}");
        if let Some(bar) = bar {
            let end = egui::pos2(((bar.x0 + bar.x1) / 2.0) as f32, bar.y1 as f32 - 2.0);
            for held in [true, false] {
                harness.run(vec![egui::Event::PointerMoved(end), pointer(end, held)]);
            }
        }
        for _ in 0..60 {
            harness.run(vec![]);
        }
        // The Piano button's name goes on with what sounds.
        let nodes = harness.nodes();
        let named = |node: &&_| {
            let node: &egui::accesskit::Node = node;
            node.role() == Role::Button && node.label().is_some_and(|name| name.starts_with(last))
        };
        let last_one = nodes.iter().find(named);
        let bounds = last_one
            .unwrap_or_else(|| panic!("{opener}: no {last}, so the menu closed"))
            .bounds()
            .expect("it is drawn");
        assert!(
            bounds.y0 as f32 >= popup.top() - 1.0 && bounds.y1 as f32 <= popup.bottom() + 1.0,
            "{opener}, {last}: {bounds:?} in {popup:?}"
        );
    }
}

#[test]
fn a_view_tab_keeps_the_focus_or_gives_it_to_the_list_it_went_into() {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
    harness.app.select_view(View::Song);
    let mut goes = |from: (f32, f32), on: &str, to: (f32, f32)| {
        (harness.width, harness.height) = from;
        for _ in 0..3 {
            harness.run(vec![]);
        }
        let node = harness.node(on).0;
        harness.action(node, Action::Focus, None);
        harness.run(vec![]);
        (harness.width, harness.height) = to;
        for _ in 0..3 {
            harness.run(vec![]);
        }
        focused_name(&harness).unwrap_or_else(|| format!("{:?}", harness.focused()))
    };
    let (compact, upright, sideways) = ((900.0, 700.0), (390.0, 572.0), (664.0, 298.0));
    assert_eq!(goes(compact, "Mixer", upright), "Workstation: Song");
    assert_eq!(goes(compact, "Keyboard", upright), "Keyboard");
    assert_eq!(goes(upright, "Keyboard", compact), "Keyboard");
    assert_eq!(goes(upright, "Pads", sideways), "View: Song");
    assert_eq!(goes(sideways, "View: Song", upright), "Workstation: Song");
    assert_eq!(goes(upright, "Workstation: Song", compact), "Song");
}

#[test]
fn as_many_octaves_as_leave_a_key_a_fingers_width_at_every_width() {
    let mut harness = Harness::new(project_with(&[&[]]));
    crate::layout::main_pointer_is_a_finger(&harness.context);
    harness.app.select_view(View::Keyboard);
    let mut narrow = Vec::new();
    for width in (520..1_100).step_by(4) {
        (harness.width, harness.height) = (width as f32, 300.0);
        harness.run(vec![]);
        harness.run(vec![]);
        let drawn = harness.app.keyboard.piano_drawn_on().expect("the piano");
        let key = drawn.width() / (7.0 * f32::from(harness.app.keyboard.octaves));
        if key < TOUCH_TARGET - 0.5 {
            narrow.push((width, key));
        }
    }
    assert!(narrow.is_empty(), "{narrow:?}");
}

#[test]
fn a_part_that_goes_by_its_own_menu_leaves_the_focus_on_the_song() {
    // Deleted, a part leaves the menu's button with the one beside it, but for the last; merged, it
    // takes both.
    parts_go_by_their_menu(&[
        ("Delete part", true),
        ("Delete part", false),
        ("Delete part", true),
    ]);
    parts_go_by_their_menu(&[("Delete part", false)]);
    parts_go_by_their_menu(&[("Merge to timeline", true)]);
}

// As many parts as there are commands, each taken away by its command, pressed or not by a pointer.
fn parts_go_by_their_menu(commands: &[(&str, bool)]) {
    let mut harness = Harness::new(project_with(&[&[]]));
    (harness.width, harness.height) = (390.0, 572.0);
    harness.app.select_view(View::Song);
    harness.run(vec![]);
    harness.run(vec![]);
    for _ in commands {
        harness.click("+ Pattern part");
        harness.run(vec![]);
    }
    for (taken, &(command, by_pointer)) in commands.iter().enumerate() {
        let left = commands.len() - taken - 1;
        harness.click("Part");
        harness.run(vec![]);
        let (node, drawn) = harness.node(command);
        let bounds = drawn.bounds().expect("it is drawn");
        harness.action(node, Action::Focus, None);
        harness.run(vec![]);
        if by_pointer {
            let at = egui::pos2(
                ((bounds.x0 + bounds.x1) / 2.0) as f32,
                ((bounds.y0 + bounds.y1) / 2.0) as f32,
            );
            harness.run(vec![egui::Event::PointerMoved(at)]);
            harness.run(vec![pointer(at, true)]);
            harness.run(vec![pointer(at, false)]);
        } else {
            harness.action(node, Action::Click, None);
        }
        for _ in 0..3 {
            harness.run(vec![]);
        }
        assert_eq!(harness.app.project.tracks[0].parts.len(), left, "{command}");
        assert!(!egui::Popup::is_any_open(&harness.context));
        assert_eq!(harness.focused(), harness.app.song.widget_id, "{command}");
        assert!(harness.focused().is_some());
    }
}

#[test]
fn the_welcome_window_is_as_high_as_what_it_holds() {
    let mut harness = Harness::new(project_with(&[&[]]));
    harness.app.show_about = true;
    for _ in 0..4 {
        harness.run(vec![]);
    }
    let window = harness
        .context
        .memory(|memory| memory.area_rect(egui::Id::unique("about")))
        .expect("the window is drawn");
    assert!((400.0..620.0).contains(&window.height()), "{window:?}");
}
