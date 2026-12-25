use super::{
    front_end_tests::{browser, spoken, spoken_click, three_notes},
    test_harness::*,
    *,
};
use egui::{
    Event, Key, Modifiers, Pos2,
    accesskit::{Action, ActionData, ActionRequest, NodeId, Role, TreeId},
};

fn event(node: NodeId, action: Action, data: Option<ActionData>) -> Event {
    Event::AccessKitActionRequest(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: node,
        data,
    })
}
fn pointer(position: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn toolbar_switch_space_never_starts_transport_and_browser_actions_are_announced_once() {
    let mut harness = browser(three_notes());
    let node = harness.node("Repeat section").0;
    spoken(&mut harness, vec![event(node, Action::Focus, None)]);
    let before = harness.app.transport.repeat;
    harness.app.report("Control action.");
    let said = spoken(&mut harness, vec![plain(Key::Space)]);
    assert_eq!(harness.output.platform_output.num_completed_passes, 2);
    assert_eq!(
        said.announcement
            .as_deref()
            .unwrap()
            .matches("Control action.")
            .count(),
        1
    );
    assert_eq!(harness.app.transport.repeat, !before);
    assert!(harness.app.preview.is_none());
    assert_eq!(harness.node("Repeat section").1.role(), Role::CheckBox);
    assert!(said.current.contains("Repeat section"), "{}", said.current);
    assert!(
        said.current.contains("checked") || said.current.contains("unchecked"),
        "{}",
        said.current
    );
    assert!(spoken(&mut harness, vec![]).announcement.is_none());
    harness.app.report("Control action.");
    let said = spoken_click(&mut harness, "Repeat section");
    assert_eq!(harness.output.platform_output.num_completed_passes, 2);
    assert_eq!(
        said.announcement
            .as_deref()
            .unwrap()
            .matches("Control action.")
            .count(),
        1
    );
    assert_eq!(harness.app.transport.repeat, before);
    assert!(spoken(&mut harness, vec![]).announcement.is_none());
}

#[test]
fn browser_knob_and_named_readout_actions_update_once_and_follow_focus() {
    let mut harness = browser(three_notes());
    harness.app.project.instruments[0].gain = 0.5;
    spoken(&mut harness, vec![]);
    let dial = harness.node("Gain").0;
    spoken(&mut harness, vec![event(dial, Action::Focus, None)]);
    for (action, data, expected) in [
        (Action::Increment, None, 0.51),
        (Action::Decrement, None, 0.5),
        // A gain is a percent: its slider's number is the readout's, 72 for 0.72.
        (Action::SetValue, Some(ActionData::NumericValue(72.0)), 0.72),
    ] {
        harness.app.report("Control action.");
        let said = spoken(&mut harness, vec![event(dial, action, data)]);
        assert_eq!(harness.output.platform_output.num_completed_passes, 2);
        assert_eq!(
            said.announcement
                .as_deref()
                .unwrap()
                .matches("Control action.")
                .count(),
            1
        );
        assert!((harness.app.project.instruments[0].gain - expected).abs() < 1e-6);
        assert!(said.current.contains("Gain"), "{}", said.current);
        assert_eq!(harness.node("Gain").1.role(), Role::Slider);
        assert!(harness.app.dirty);
        assert!(spoken(&mut harness, vec![]).announcement.is_none());
    }
    let field = harness.node("Gain, value").0;
    spoken(&mut harness, vec![event(field, Action::Focus, None)]);
    let said = spoken(
        &mut harness,
        vec![event(
            field,
            Action::SetValue,
            Some(ActionData::NumericValue(31.0)),
        )],
    );
    assert!((harness.app.project.instruments[0].gain - 0.31).abs() < 1e-6);
    assert!(said.current.contains("Gain, value"), "{}", said.current);
    assert!(spoken(&mut harness, vec![]).announcement.is_none());
}

#[test]
fn multiframe_project_dial_drag_including_pause_and_shift_is_one_undo_and_unrelated_edit_stays_separate()
 {
    let mut harness = Harness::new(three_notes());
    harness.app.project.instruments[0].gain = 0.5;
    harness.app.history.clear();
    harness.run(vec![]);
    let bounds = harness.node("Gain").1.bounds().unwrap();
    let start = egui::pos2(
        (bounds.x0 + bounds.x1) as f32 / 2.0,
        (bounds.y0 + bounds.y1) as f32 / 2.0,
    );
    harness.run(vec![Event::PointerMoved(start), pointer(start, true)]);
    harness.run(vec![Event::PointerMoved(start + egui::vec2(10.0, 0.0))]);
    harness.run(vec![]);
    harness.run(vec![plain(Key::ShiftLeft)]);
    harness.run(vec![Event::PointerMoved(start + egui::vec2(20.0, 0.0))]);
    harness.run(vec![pointer(start + egui::vec2(20.0, 0.0), false)]);
    let endpoint = harness.app.project.instruments[0].gain;
    assert!((endpoint - 0.6).abs() < 1e-6, "{endpoint}");
    harness.app.undo();
    assert_eq!(harness.app.project.instruments[0].gain, 0.5);
    assert!(!harness.app.history.can_undo());
    harness.app.redo();
    assert_eq!(harness.app.project.instruments[0].gain, endpoint);
    harness.run(vec![]);
    let mute = harness.node("Mute track").0;
    harness.run(vec![event(mute, Action::Click, None)]);
    assert!(harness.app.project.tracks[0].muted);
    harness.app.undo();
    assert!(!harness.app.project.tracks[0].muted);
    assert_eq!(harness.app.project.instruments[0].gain, endpoint);
}

#[test]
fn mixer_readouts_discard_drafts_after_external_actions_and_document_replacement() {
    let mut harness = Harness::new(three_notes());
    harness.app.select_view(View::Mixer);
    for name in ["Track 1 gain", "Master gain"] {
        harness.app.project.instruments[0].gain = 0.5;
        harness.app.project.master_gain = 0.5;
        harness.run(vec![]);
        let field_name = format!("{name}, value");
        let field = harness.node(&field_name).0;
        let fader = harness.node(name).0;
        harness.run(vec![event(field, Action::Focus, None)]);
        // A gain is a percent: typed and set as 90 and 60, stored as 0.9 and 0.6.
        harness.run(vec![Event::Text("90".into())]);
        harness.run(vec![event(
            fader,
            Action::SetValue,
            Some(ActionData::NumericValue(60.0)),
        )]);
        harness.run(vec![plain(Key::Enter)]);
        let gain = |harness: &Harness| {
            if name == "Master gain" {
                harness.app.project.master_gain
            } else {
                harness.app.project.instruments[0].gain
            }
        };
        assert_eq!(gain(&harness), 0.6);
        harness.run(vec![event(field, Action::Focus, None)]);
        harness.run(vec![Event::Text("80".into())]);
        harness.app.reset_history();
        harness.run(vec![plain(Key::Enter)]);
        assert_ne!(harness.node(&field_name).0, field);
        assert_eq!(gain(&harness), 0.6);
    }
}

#[test]
fn numeric_readout_drag_is_one_project_undo() {
    let mut harness = Harness::new(three_notes());
    harness.app.project.instruments[0].gain = 0.5;
    harness.app.history.clear();
    harness.run(vec![]);
    let bounds = harness.node("Gain, value").1.bounds().unwrap();
    let start = egui::pos2(
        (bounds.x0 + bounds.x1) as f32 / 2.0,
        (bounds.y0 + bounds.y1) as f32 / 2.0,
    );
    harness.run(vec![Event::PointerMoved(start), pointer(start, true)]);
    harness.run(vec![Event::PointerMoved(start + egui::vec2(10.0, 0.0))]);
    harness.run(vec![Event::PointerMoved(start + egui::vec2(20.0, 0.0))]);
    harness.run(vec![pointer(start + egui::vec2(20.0, 0.0), false)]);
    assert!(harness.app.project.instruments[0].gain > 0.5);
    harness.app.undo();
    assert_eq!(harness.app.project.instruments[0].gain, 0.5);
    assert!(!harness.app.history.can_undo());
}

#[test]
fn synth_actions_and_tabs_stay_visible_when_parameters_scroll_at_both_sizes() {
    for size in [egui::vec2(900.0, 600.0), egui::vec2(1440.0, 900.0)] {
        let mut harness = Harness::new(three_notes());
        harness.app.select_view(View::Synth);
        let context = harness.context.clone();
        let run = |harness: &mut Harness, events| {
            harness.time += 0.1;
            harness.output = crate::headless_frame::run(
                &context,
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
                    time: Some(harness.time),
                    events,
                    ..Default::default()
                },
                |ui| eframe::App::ui(&mut harness.app, ui, &mut harness.frame),
            );
        };
        run(&mut harness, vec![]);
        run(&mut harness, vec![]);
        let names = [
            "Compare",
            "Save & assign…",
            "Voice and filter page",
            "Insert effects page",
        ];
        let positions: Vec<_> = names
            .iter()
            .map(|name| harness.node(name).1.bounds().unwrap())
            .collect();
        run(
            &mut harness,
            vec![
                Event::PointerMoved(egui::pos2(size.x - 100.0, size.y - 250.0)),
                Event::MouseWheel {
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -1000.0),
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        for (name, before) in names.into_iter().zip(positions) {
            assert_eq!(harness.node(name).1.bounds().unwrap(), before);
            assert!(before.y1 < f64::from(size.y - 160.0));
        }
        let effects = harness.node("Insert effects page").0;
        run(&mut harness, vec![event(effects, Action::Click, None)]);
        assert_eq!(
            harness.app.patch_lab.as_ref().unwrap().page,
            patch_lab::PatchPage::Effects
        );
        if size.y == 600.0 {
            let original_gain = harness.app.patch_lab.as_ref().unwrap().patch.gain;
            harness.app.patch_lab.as_mut().unwrap().patch.gain = original_gain * 0.5;
            let menu = harness.node("Patch").0;
            run(&mut harness, vec![event(menu, Action::Click, None)]);
            // egui measures a new menu for one frame before its items are there to be pressed.
            run(&mut harness, vec![]);
            let reset = harness.node("Reset").0;
            run(&mut harness, vec![event(reset, Action::Click, None)]);
            assert_eq!(
                harness.app.patch_lab.as_ref().unwrap().patch.gain,
                original_gain
            );
        } else {
            assert!(
                harness
                    .output
                    .platform_output
                    .accesskit_update
                    .as_ref()
                    .unwrap()
                    .nodes
                    .iter()
                    .all(|(_, node)| node.label() != Some("Patch"))
            );
        }
    }
}
