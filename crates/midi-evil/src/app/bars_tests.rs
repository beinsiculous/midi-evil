//! The bars above a view, and the two panels a narrower window opens from them.

use eframe::egui::{Key, Pos2, pos2};

use super::bars::SidePanel;
use super::test_harness::*;
use super::*;
use crate::fingers::FingerPhase;

const BARS_IN_ALL: f32 = 112.0;

fn shown(view: View, width: f32, height: f32) -> Harness {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]]));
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

fn focused_name(harness: &Harness) -> String {
    harness
        .focused()
        .and_then(|widget| harness.node_of(widget))
        .and_then(|node| node.label().map(str::to_owned))
        .unwrap_or_default()
}

fn is_drawn(harness: &Harness, name: &str) -> bool {
    harness
        .nodes()
        .iter()
        .any(|node| node.label() == Some(name))
}

/// Everything in the toolbar that can be reached, by name, and where it is.
fn in_the_bars(harness: &Harness) -> Vec<(String, egui::accesskit::Rect)> {
    let ids = harness.context.viewport(|viewport| {
        viewport
            .prev_pass
            .widgets
            .get_layer(egui::LayerId::background())
            .map(|widget| widget.id)
            .collect::<Vec<_>>()
    });
    ids.into_iter()
        .filter(|id| crate::regions::region_of(&harness.context, *id) == Some(Region::Toolbar))
        .filter_map(|id| harness.node_of(id))
        .filter_map(|node| Some((node.label()?.to_owned(), node.bounds()?)))
        .collect()
}

#[test]
fn the_bars_leave_the_view_its_height_and_nothing_in_them_overlaps_or_is_cut_off() {
    for touch in [false, true] {
        for (width, height) in [
            (1_920.0, 1_080.0),
            (1_440.0, 900.0),
            (1_280.0, 720.0),
            (1_120.0, 700.0),
            (1_119.0, 700.0),
            (900.0, 600.0),
            (820.0, 1_018.0),
            (600.0, 700.0),
        ] {
            let mut harness = shown(View::Song, width, height);
            if touch {
                crate::layout::main_pointer_is_a_finger(&harness.context);
                settle(&mut harness);
            }
            let size = format!("{width}x{height}, touch {touch}");
            let bars = in_the_bars(&harness);
            assert!(bars.len() > 12, "{size}: {bars:?}");
            let foot = bars.iter().map(|(_, at)| at.y1).fold(0.0, f64::max);
            if width >= 1_120.0 {
                assert!(
                    foot <= f64::from(BARS_IN_ALL),
                    "{size}: the bars end at {foot}"
                );
            }
            for (index, (name, at)) in bars.iter().enumerate() {
                assert!(
                    at.x0 >= 0.0 && at.x1 <= f64::from(width),
                    "{size}: {name} is from {} to {}",
                    at.x0,
                    at.x1
                );
                for (other, beside) in &bars[index + 1..] {
                    let apart = at.x1 <= beside.x0 + 0.5
                        || beside.x1 <= at.x0 + 0.5
                        || at.y1 <= beside.y0 + 0.5
                        || beside.y1 <= at.y0 + 0.5;
                    assert!(apart, "{size}: {name} is over {other}: {at:?}, {beside:?}");
                }
            }
        }
    }
}

#[test]
fn a_panel_opens_beside_a_view_with_room_and_else_in_its_place() {
    for (width, beside) in [(1_000.0, true), (820.0, false)] {
        for (button, inside) in [("Track: Track 1", "Track name"), ("More", "Repeat section")] {
            let mut harness = shown(View::Song, width, 800.0);
            assert!(!is_drawn(&harness, inside), "{inside} before");
            harness.click(button);
            settle(&mut harness);
            assert!(is_drawn(&harness, inside), "{width}: {inside}");
            assert_eq!(
                is_drawn(&harness, "+ Pattern part"),
                beside,
                "{width}: the view"
            );
            assert_eq!(focused_name(&harness), button);
            if beside {
                let widgets = harness.context.viewport(|viewport| {
                    let widgets = &viewport.prev_pass.widgets;
                    let layer = widgets.get_layer(egui::LayerId::background());
                    layer
                        .map(|widget| (widget.id, widget.rect))
                        .collect::<Vec<_>>()
                });
                let (from, to) = if button == "More" {
                    (width - 264.0, width)
                } else {
                    (0.0, 264.0)
                };
                for (id, at) in widgets {
                    if crate::regions::region_of(&harness.context, id) == Some(Region::SidePanel) {
                        assert!(
                            at.left() >= from && at.right() <= to,
                            "{button}: {at:?} is outside the panel, {from} to {to}"
                        );
                    }
                }
            }
            harness.key(plain(Key::F6));
            let reached = harness.focused().expect("F6 reaches the panel");
            assert_eq!(
                crate::regions::region_of(&harness.context, reached),
                Some(Region::SidePanel)
            );
            if harness.context.text_edit_focused() {
                harness.key(plain(Key::Escape));
                assert!(harness.app.side_panel.is_some(), "the edit's own Escape");
            }
            harness.key(plain(Key::Escape));
            settle(&mut harness);
            assert_eq!(harness.app.side_panel, None, "Escape closes it");
            assert_eq!(focused_name(&harness), button);
            assert!(is_drawn(&harness, "+ Pattern part"));
        }
    }
}

#[test]
fn one_panel_is_open_at_a_time_and_none_in_a_wide_window() {
    let mut harness = shown(View::Song, 1_000.0, 800.0);
    harness.click("Track: Track 1");
    settle(&mut harness);
    harness.click("More");
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, Some(SidePanel::More));
    assert!(!is_drawn(&harness, "Track name"));
    harness.width = 1_440.0;
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, None);
    harness.width = 1_000.0;
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, None);
}

#[test]
fn an_escape_from_a_field_of_a_panel_ends_the_edit_and_leaves_the_panel() {
    let mut harness = shown(View::Song, 820.0, 800.0);
    harness.click("Track: Track 1");
    settle(&mut harness);
    let field = harness.node("Track name").0;
    harness.action(field, egui::accesskit::Action::Focus, None);
    settle(&mut harness);
    harness.key(plain(Key::Escape));
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, Some(SidePanel::Track));
}

/// Puts a finger down at the first place from the foot of the view up where `holds` says it plays.
fn finger_on(harness: &mut Harness, holds: impl Fn(&StudioApp) -> bool) -> Pos2 {
    for up in 1..60 {
        for along in 1..12 {
            let at = pos2(
                harness.width * along as f32 / 12.0,
                harness.height - 10.0 * up as f32,
            );
            crate::fingers::feed(&harness.context).finger(1, FingerPhase::Pressed, at);
            harness.run(vec![]);
            if holds(&harness.app) {
                return at;
            }
            crate::fingers::feed(&harness.context).finger(1, FingerPhase::Lifted, at);
            harness.run(vec![]);
        }
    }
    panic!("no place a finger plays");
}

fn a_key_is_held(app: &StudioApp) -> bool {
    (48..84).any(|pitch| app.keyboard.holds(pitch))
}

#[test]
fn a_panel_over_the_piano_lets_the_finger_go_and_a_device_plays_on() {
    for view in [View::Keyboard, View::Synth] {
        for button in ["Track: Track 1", "More"] {
            let mut harness = shown(view, 820.0, 1_000.0);
            finger_on(&mut harness, a_key_is_held);
            harness
                .app
                .keyboard
                .midi_pressed(30, 90, web_time::Instant::now());
            harness.click(button);
            settle(&mut harness);
            assert!(!a_key_is_held(&harness.app), "{view:?}: the finger's");
            assert!(harness.app.keyboard.holds(30), "{view:?}: the device's");
            harness.click(button);
            settle(&mut harness);
            assert!(
                !a_key_is_held(&harness.app),
                "a finger lifts before it plays again"
            );
            assert!(harness.app.keyboard.holds(30));
        }
    }
}

#[test]
fn letters_play_under_a_panel_that_covers_the_instrument() {
    let mut harness = shown(View::Keyboard, 820.0, 1_000.0);
    harness.click("More");
    settle(&mut harness);
    harness.run_holding(vec![plain(Key::A)]);
    assert!(harness.app.keyboard.holds(48));
    harness.run(vec![release(Key::A)]);
    assert!(!harness.app.keyboard.holds(48));

    let mut harness = shown(View::Pads, 820.0, 1_000.0);
    harness.click("More");
    settle(&mut harness);
    harness.run_holding(vec![plain(Key::Z)]);
    assert!(harness.app.beats.holds(0));
    harness.run(vec![release(Key::Z)]);
    assert!(!harness.app.beats.holds(0));
}

#[test]
fn a_panel_over_the_pads_lets_the_finger_go() {
    let mut harness = shown(View::Pads, 820.0, 1_000.0);
    let a_pad_is_held = |app: &StudioApp| (0..16).any(|slot| app.beats.holds(slot));
    finger_on(&mut harness, a_pad_is_held);
    harness.click("More");
    settle(&mut harness);
    assert!(!a_pad_is_held(&harness.app));
}

#[test]
fn a_moved_command_acts_on_the_second_of_two_tracks_with_one_name() {
    for width in [1_440.0, 900.0] {
        let mut harness = shown(View::Song, width, 800.0);
        for track in &mut harness.app.project.tracks {
            track.name = "same".into();
        }
        harness.app.select_sound_track(1);
        settle(&mut harness);
        let sound = |harness: &Harness, track: usize| {
            let instrument = harness.app.project.tracks[track].instrument;
            harness.app.project.instruments[instrument].source.clone()
        };
        let before = (sound(&harness, 0), sound(&harness, 1));
        harness.click("Next sound");
        settle(&mut harness);
        assert_eq!(sound(&harness, 0), before.0, "{width}");
        assert_ne!(sound(&harness, 1), before.1, "{width}");
        if width < 1_000.0 {
            harness.click("Track: same");
            settle(&mut harness);
        }
        harness.click("Mute track");
        settle(&mut harness);
        let muted: Vec<_> = harness
            .app
            .project
            .tracks
            .iter()
            .map(|track| track.muted)
            .collect();
        assert_eq!(muted, [false, true], "{width}");
        harness.click("Track actions");
        settle(&mut harness);
        harness.click("Delete track");
        settle(&mut harness);
        assert_eq!(harness.app.project.tracks.len(), 1);
        assert!(!harness.app.project.tracks[0].muted, "the first is left");
    }
}

#[test]
fn a_view_asked_for_by_name_takes_the_place_of_the_panel_over_it() {
    let mut harness = shown(View::Song, 820.0, 1_000.0);
    harness.click("Track: Track 1");
    settle(&mut harness);
    let tab = harness.node("KEYBOARD").0;
    harness.action(tab, egui::accesskit::Action::Focus, None);
    harness.key(plain(Key::Enter));
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, None);
    assert!(is_drawn(&harness, "Octave up"));
    assert_eq!(focused_name(&harness), "KEYBOARD");

    // Beside the view there is nothing to uncover.
    let mut harness = shown(View::Song, 1_000.0, 1_000.0);
    harness.click("Track: Track 1");
    settle(&mut harness);
    harness.click("KEYBOARD");
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, Some(SidePanel::Track));
    assert!(is_drawn(&harness, "Octave up"));
}

#[test]
fn an_escape_held_after_it_closed_a_panel_silences_nothing() {
    for view in [View::Keyboard, View::Pads, View::Song] {
        let mut harness = shown(view, 820.0, 1_000.0);
        let now = web_time::Instant::now();
        harness.app.keyboard.midi_sustained(true, now);
        harness.app.keyboard.midi_pressed(30, 90, now);
        harness.click("More");
        settle(&mut harness);
        for _ in 0..8 {
            harness.run_holding(vec![plain(Key::Escape)]);
        }
        assert_eq!(harness.app.side_panel, None);
        assert!(
            !harness.app.status.contains("ilence"),
            "{}",
            harness.app.status
        );
        assert_eq!(focused_name(&harness), "More");
        if view == View::Keyboard {
            assert!(harness.app.keyboard.sustain());
            assert!(harness.app.keyboard.holds(30));
        }
        harness.run(vec![release(Key::Escape)]);
        // The next one is the instrument's.
        harness.key(plain(Key::Escape));
        if view == View::Keyboard {
            assert!(!harness.app.keyboard.holds(30));
        }
    }
}

#[test]
fn a_device_with_a_long_name_pushes_nothing_off_its_bar() {
    const NAME: &str = "USB MIDI Interface 8x8 — Port 1 — External Keyboard Controller";
    for (width, touch) in [
        (1_120.0, false),
        (1_120.0, true),
        (1_440.0, true),
        (1_000.0, true),
    ] {
        let mut harness = shown(View::Song, width, 800.0);
        harness.app.midi_input.pretend_chosen(NAME);
        if touch {
            crate::layout::main_pointer_is_a_finger(&harness.context);
        }
        settle(&mut harness);
        if width < 1_120.0 {
            harness.click("More");
            settle(&mut harness);
        }
        for name in ["MIDI input port", "Refresh MIDI inputs", "Undo", "Redo"] {
            let at = harness.node(name).1.bounds().unwrap();
            assert!(
                at.x1 <= f64::from(width),
                "{width}, {touch}: {name} ends at {}",
                at.x1
            );
        }
        assert_eq!(harness.node("MIDI input port").1.value(), Some(NAME));
    }
}

#[test]
fn a_mouse_held_through_a_panel_over_the_instrument_strikes_nothing_again() {
    for view in [View::Keyboard, View::Pads] {
        let mut harness = shown(view, 820.0, 1_000.0);
        let is_held =
            |app: &StudioApp| a_key_is_held(app) || (0..16).any(|slot| app.beats.holds(slot));
        let at = finger_on(&mut harness, is_held);
        crate::fingers::feed(&harness.context).finger(1, FingerPhase::Lifted, at);
        settle(&mut harness);
        crate::fingers::feed(&harness.context).another_pointer_pressed();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        harness.run_holding(vec![egui::Event::PointerMoved(at), button(true)]);
        harness.run_holding(vec![]);
        assert!(is_held(&harness.app), "{view:?}: the mouse plays");
        let more = harness.node("More").0;
        harness.action(more, egui::accesskit::Action::Click, None);
        for _ in 0..3 {
            harness.run_holding(vec![]);
        }
        assert_eq!(harness.app.side_panel, Some(SidePanel::More));
        assert!(!is_held(&harness.app), "{view:?}: under the panel");
        harness.run_holding(vec![plain(Key::Escape)]);
        for _ in 0..3 {
            harness.run_holding(vec![]);
            assert!(!is_held(&harness.app), "{view:?}: the panel gone");
        }
        assert_eq!(harness.app.side_panel, None);
        harness.run_holding(vec![button(false), release(Key::Escape)]);
        harness.run_holding(vec![button(true)]);
        harness.run_holding(vec![]);
        assert!(is_held(&harness.app), "{view:?}: a press of its own");
        harness.run(vec![button(false)]);
    }
}

/// The main button pressed where the test says, and held.
fn hold_the_mouse(harness: &mut Harness, at: egui::Pos2) {
    harness.run_holding(vec![egui::Event::PointerMoved(at), main_button(at, true)]);
    harness.run_holding(vec![]);
}

fn main_button(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn a_mouse_held_as_a_panel_comes_beside_the_piano_strikes_no_other_key() {
    for button in ["More", "Track: Track 1"] {
        let mut harness = shown(View::Keyboard, 1_000.0, 1_000.0);
        let at = finger_on(&mut harness, a_key_is_held);
        crate::fingers::feed(&harness.context).finger(1, FingerPhase::Lifted, at);
        settle(&mut harness);
        crate::fingers::feed(&harness.context).another_pointer_pressed();
        hold_the_mouse(&mut harness, at);
        let held = |app: &StudioApp| {
            (0..128)
                .filter(|pitch| app.keyboard.holds(*pitch))
                .collect()
        };
        let before: Vec<u8> = held(&harness.app);
        assert_eq!(before.len(), 1);
        let opener = harness.node(button).0;
        harness.action(opener, egui::accesskit::Action::Click, None);
        for _ in 0..4 {
            harness.run_holding(vec![]);
            let now: Vec<u8> = held(&harness.app);
            assert!(now.is_empty() || now == before, "{button}: {now:?}");
        }
        assert!(harness.app.side_panel.is_some() && !harness.app.side_panel_covers);
        harness.run(vec![main_button(at, false)]);
    }
}

#[test]
fn a_mouse_let_go_as_a_panel_comes_beside_an_xy_pad_moves_it_no_more() {
    let mut harness = shown(View::Keyboard, 1_000.0, 1_000.0);
    // The pad is over its first axis's rail, and as wide.
    let rail = |harness: &Harness| {
        let nodes = harness.nodes();
        let node = nodes.iter().find(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("XY 1 X"))
        });
        let node = node.expect("the rail of XY 1's first axis");
        (node.bounds().unwrap(), node.numeric_value().unwrap())
    };
    let (under, rest) = rail(&harness);
    let at = pos2(
        (under.x0 + (under.x1 - under.x0) * 0.7) as f32,
        under.y0 as f32 - 120.0,
    );
    hold_the_mouse(&mut harness, at);
    let before = rail(&harness).1;
    assert_ne!(before, rest, "the mouse moves the pad");
    let track = harness.node("Track: Track 1").0;
    harness.run_holding(vec![
        main_button(at, false),
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: track,
            data: None,
        }),
    ]);
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, Some(SidePanel::Track));
    assert_eq!(rail(&harness).1, before);
}

#[test]
fn a_mouse_on_a_rail_as_a_panel_comes_beside_it_moves_it_no_more() {
    let mut harness = shown(View::Keyboard, 1_000.0, 1_000.0);
    let rail = |harness: &Harness| {
        let nodes = harness.nodes();
        let node = nodes.iter().find(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("XY 1 X"))
        });
        let node = node.expect("the rail of XY 1's first axis");
        (node.bounds().unwrap(), node.numeric_value().unwrap())
    };
    let (bounds, rest) = rail(&harness);
    let at = pos2(
        (bounds.x0 + (bounds.x1 - bounds.x0) * 0.8) as f32,
        (bounds.y0 + bounds.y1) as f32 / 2.0,
    );
    hold_the_mouse(&mut harness, at);
    harness.run_holding(vec![egui::Event::PointerMoved(at + egui::vec2(8.0, 0.0))]);
    let before = rail(&harness).1;
    assert_ne!(before, rest, "the mouse moves the rail");
    let track = harness.node("Track: Track 1").0;
    harness.action(track, egui::accesskit::Action::Click, None);
    for _ in 0..3 {
        harness.run_holding(vec![]);
        assert_eq!(rail(&harness).1, before, "held");
    }
    assert_eq!(harness.app.side_panel, Some(SidePanel::Track));
    harness.run_holding(vec![main_button(at, false)]);
    harness.run_holding(vec![]);
    assert_eq!(rail(&harness).1, before, "let go");
}

#[test]
fn a_tap_as_a_panel_comes_beside_the_pads_strikes_no_other_pad() {
    let mut harness = shown(View::Pads, 1_000.0, 1_000.0);
    let grid = harness.app.beats.widget_id.expect("the pads are drawn");
    let grid = harness
        .context
        .viewport(|viewport| viewport.prev_pass.widgets.get(grid).unwrap().rect);
    let chosen = harness.app.beats.pad_under_the_cursor();
    let at = pos2(grid.center().x + 30.0, grid.top() + 40.0);
    let track = harness.node("Track: Track 1").0;
    harness.run_holding(vec![
        egui::Event::PointerMoved(at),
        main_button(at, true),
        main_button(at, false),
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: track,
            data: None,
        }),
    ]);
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, Some(SidePanel::Track));
    assert_eq!(harness.app.beats.pad_under_the_cursor(), chosen);
}

#[test]
fn an_escape_still_held_leaves_the_focus_where_it_was_moved_since() {
    let mut harness = shown(View::Song, 820.0, 800.0);
    harness.click("More");
    settle(&mut harness);
    harness.run_holding(vec![plain(Key::Escape)]);
    harness.run_holding(vec![]);
    assert_eq!(harness.app.side_panel, None);
    assert_eq!(focused_name(&harness), "More");
    harness.run_holding(vec![plain(Key::Tab), release(Key::Tab)]);
    harness.run_holding(vec![]);
    let moved_to = focused_name(&harness);
    assert_ne!(moved_to, "More");
    harness.run_holding(vec![plain(Key::Escape)]);
    harness.run_holding(vec![]);
    assert_eq!(focused_name(&harness), moved_to);
    harness.run(vec![release(Key::Escape)]);
}

#[test]
fn a_mouse_that_held_the_wheel_under_a_panel_does_not_have_it_again() {
    let mut harness = shown(View::Keyboard, 820.0, 1_000.0);
    let wheel = harness.node("Pitch bend").1.bounds().unwrap();
    let at = pos2(
        (wheel.x0 + wheel.x1) as f32 / 2.0,
        wheel.y0 as f32 + (wheel.y1 - wheel.y0) as f32 * 0.2,
    );
    hold_the_mouse(&mut harness, at);
    assert!(harness.app.keyboard.bend() > 0.1, "the mouse bends");
    let more = harness.node("More").0;
    harness.action(more, egui::accesskit::Action::Click, None);
    for _ in 0..3 {
        harness.run_holding(vec![]);
    }
    assert_eq!(harness.app.keyboard.bend(), 0.0, "under the panel");
    harness.run_holding(vec![plain(Key::Escape)]);
    harness.run_holding(vec![release(Key::Escape)]);
    assert_eq!(harness.app.side_panel, None);
    let nearer = at + egui::vec2(0.0, 6.0);
    harness.run_holding(vec![egui::Event::PointerMoved(nearer)]);
    assert_eq!(harness.app.keyboard.bend(), 0.0, "still held from before");
    harness
        .app
        .keyboard
        .midi_bent(0.5, web_time::Instant::now());
    harness.run_holding(vec![]);
    harness.run_holding(vec![main_button(nearer, false)]);
    harness.run_holding(vec![]);
    assert_eq!(harness.app.keyboard.bend(), 0.5, "the device's bend stays");
    hold_the_mouse(&mut harness, at);
    assert!(harness.app.keyboard.bend() > 0.1, "a press of its own");
    harness.run(vec![main_button(at, false)]);
}

#[test]
fn an_escape_struck_anew_after_a_repeat_in_one_frame_is_the_instruments() {
    let mut harness = shown(View::Keyboard, 820.0, 1_000.0);
    let now = web_time::Instant::now();
    harness.app.keyboard.midi_sustained(true, now);
    harness.app.keyboard.midi_pressed(30, 90, now);
    harness.click("More");
    settle(&mut harness);
    harness.run_holding(vec![plain(Key::Escape)]);
    harness.run_holding(vec![plain(Key::Escape)]);
    assert_eq!(harness.app.side_panel, None);
    assert!(harness.app.keyboard.holds(30), "a repeat silences nothing");
    harness.run_holding(vec![
        plain(Key::Escape),
        release(Key::Escape),
        plain(Key::Escape),
    ]);
    harness.run_holding(vec![]);
    assert!(!harness.app.keyboard.holds(30));
    harness.run(vec![release(Key::Escape)]);
}

#[test]
fn two_escapes_in_one_frame_end_the_edit_and_close_the_panel() {
    let mut harness = shown(View::Song, 820.0, 800.0);
    harness.click("Track: Track 1");
    settle(&mut harness);
    let field = harness.node("Track name").0;
    harness.action(field, egui::accesskit::Action::Focus, None);
    settle(&mut harness);
    harness.run(vec![
        plain(Key::Escape),
        release(Key::Escape),
        plain(Key::Escape),
    ]);
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, None);
}

#[test]
fn a_track_renamed_in_the_panel_is_said_however_the_panel_goes() {
    for leave in ["More", "Track: Renamed", "wide"] {
        let mut harness = shown(View::Song, 1_000.0, 800.0);
        harness.click("Track: Track 1");
        settle(&mut harness);
        let field = harness.node("Track name").0;
        harness.action(field, egui::accesskit::Action::Focus, None);
        settle(&mut harness);
        let select_all = egui::Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        harness.run(vec![select_all]);
        harness.run(vec![egui::Event::Text("Renamed".into())]);
        settle(&mut harness);
        assert_eq!(harness.app.project.tracks[0].name, "Renamed");
        if leave == "wide" {
            // The same field, still being typed in: the rename is over when it is left.
            harness.width = 1_440.0;
            settle(&mut harness);
            harness.run(vec![plain(Key::Tab)]);
        } else {
            let button = harness.node(leave).0;
            harness.action(button, egui::accesskit::Action::Click, None);
        }
        let mut said = harness.announcements().join(" ");
        for _ in 0..4 {
            harness.run(vec![]);
            said += &harness.announcements().join(" ");
        }
        assert!(
            said.contains("Renamed Track 1 to Renamed."),
            "{leave}: {said}"
        );
    }
}

#[test]
fn an_escape_held_after_it_ended_a_fields_edit_silences_nothing() {
    for (view, button, field) in [
        (View::Keyboard, "Track: Track 1", "Track name"),
        (View::Keyboard, "More", "Project name"),
        (View::Pads, "More", "Project name"),
    ] {
        let mut harness = shown(view, 820.0, 1_000.0);
        let now = web_time::Instant::now();
        harness.app.keyboard.midi_sustained(true, now);
        harness.app.keyboard.midi_pressed(30, 90, now);
        harness.click(button);
        settle(&mut harness);
        let field = harness.node(field).0;
        harness.action(field, egui::accesskit::Action::Focus, None);
        settle(&mut harness);
        for _ in 0..8 {
            harness.run_holding(vec![plain(Key::Escape)]);
        }
        assert!(harness.app.side_panel.is_some(), "one Escape, one thing");
        assert!(
            !harness.app.status.contains("ilence"),
            "{}",
            harness.app.status
        );
        if view == View::Keyboard {
            assert!(harness.app.keyboard.sustain() && harness.app.keyboard.holds(30));
        }
        harness.run(vec![release(Key::Escape)]);
        harness.key(plain(Key::Escape));
        assert_eq!(harness.app.side_panel, None, "the next is the panel's");
    }
}

#[test]
fn a_second_escape_in_the_frame_that_closes_a_panel_is_the_instruments() {
    let mut harness = shown(View::Keyboard, 820.0, 1_000.0);
    let now = web_time::Instant::now();
    harness.app.keyboard.midi_sustained(true, now);
    harness.app.keyboard.midi_pressed(30, 90, now);
    harness.click("More");
    settle(&mut harness);
    harness.run(vec![
        plain(Key::Escape),
        release(Key::Escape),
        plain(Key::Escape),
    ]);
    settle(&mut harness);
    assert_eq!(harness.app.side_panel, None);
    assert!(!harness.app.keyboard.holds(30));
    assert!(!harness.app.keyboard.sustain());
}

#[test]
fn the_focus_is_kept_as_a_panel_comes_over_the_view_and_leaves_it() {
    let mut harness = shown(View::Song, 1_000.0, 800.0);
    harness.click("Track: Track 1");
    settle(&mut harness);
    harness.focus_song();
    harness.width = 820.0;
    settle(&mut harness);
    assert_eq!(focused_name(&harness), "Track: Track 1");

    let inside = harness.node("Track actions").0;
    harness.action(inside, egui::accesskit::Action::Focus, None);
    settle(&mut harness);
    harness.width = 1_000.0;
    settle(&mut harness);
    assert_eq!(focused_name(&harness), "Track actions");
}

#[test]
fn all_of_the_readouts_box_answers_a_finger() {
    for (width, below) in [(1_280.0, 14.0), (820.0, 14.0)] {
        for from_the_middle in [-below, below] {
            let mut harness = shown(View::Song, width, 800.0);
            crate::layout::main_pointer_is_a_finger(&harness.context);
            settle(&mut harness);
            let at = in_the_bars(&harness)
                .into_iter()
                .find(|(name, _)| name.starts_with("Transport,"))
                .unwrap()
                .1;
            assert!(at.y1 - at.y0 >= 41.0, "{width}: {at:?}");
            let press = pos2(
                at.x0 as f32 + 40.0,
                (at.y0 + at.y1) as f32 / 2.0 + from_the_middle,
            );
            let button = |pressed| egui::Event::PointerButton {
                pos: press,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            harness.run(vec![egui::Event::PointerMoved(press), button(true)]);
            harness.run(vec![button(false)]);
            settle(&mut harness);
            assert!(
                focused_name(&harness).starts_with("Transport,"),
                "{width}, {from_the_middle}: {}",
                focused_name(&harness)
            );
        }
    }
}

#[test]
fn a_take_says_how_much_it_caught_with_a_finger_too() {
    for (width, touch) in [(1_440.0, false), (1_440.0, true), (1_000.0, true)] {
        let mut harness = shown(View::Song, width, 800.0);
        if touch {
            crate::layout::main_pointer_is_a_finger(&harness.context);
        }
        harness.click("Record");
        settle(&mut harness);
        assert!(harness.app.recorder.is_some());
        assert!(
            harness
                .nodes()
                .iter()
                .any(|node| [node.label(), node.value()]
                    .into_iter()
                    .flatten()
                    .any(|words| words.contains("EVENTS IN TAKE"))),
            "{width}, touch {touch}"
        );
    }
}
