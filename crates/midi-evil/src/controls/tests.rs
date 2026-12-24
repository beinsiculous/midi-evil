use super::*;
use egui::{
    Event, Key, Modifiers, Pos2, RawInput, Rect, Response,
    accesskit::{self, Action, ActionData},
    emath::Numeric,
    vec2,
};

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}
fn action(id: accesskit::NodeId, action: Action, data: Option<ActionData>) -> Event {
    Event::AccessKitActionRequest(accesskit::ActionRequest {
        action,
        target_tree: accesskit::TreeId::ROOT,
        target_node: id,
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
struct Harness<Number> {
    context: egui::Context,
    value: Number,
    range: std::ops::RangeInclusive<Number>,
    step: f64,
    owner: usize,
    sibling: bool,
    enabled: bool,
    compact: bool,
    response: Option<Response>,
    output: egui::FullOutput,
}
impl<Number: Numeric + std::fmt::Display> Harness<Number> {
    fn new(value: Number, range: std::ops::RangeInclusive<Number>, step: f64) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        crate::theme::install(&context);
        let mut harness = Self {
            context,
            value,
            range,
            step,
            owner: 0,
            sibling: false,
            enabled: true,
            compact: false,
            response: None,
            output: Default::default(),
        };
        harness.run(vec![], false);
        harness
    }
    fn run(&mut self, mut events: Vec<Event>, shift: bool) {
        let releases: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                Event::Key { key, .. } => Some(Event::Key {
                    key: *key,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }),
                _ => None,
            })
            .collect();
        events.extend(releases);
        events.insert(
            0,
            Event::ModifiersChanged(Modifiers {
                shift,
                ..Modifiers::NONE
            }),
        );
        self.output = crate::headless_frame::run(
            &self.context,
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                events,
                ..Default::default()
            },
            |ui| {
                begin_frame(ui.ctx(), 1);
                owner(ui, self.owner, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if self.sibling {
                            ui.label("Conditional sibling");
                        }
                        let mut knob = Knob::new(
                            &mut self.value,
                            self.range.clone(),
                            "parameter",
                            "LEVEL",
                            "Test level",
                        )
                        .step(self.step);
                        if self.compact {
                            knob = knob.compact();
                        }
                        self.response = Some(ui.add_enabled(self.enabled, knob));
                    });
                });
            },
        );
    }
    fn node(&self, name: &str) -> (accesskit::NodeId, &accesskit::Node) {
        let (node_id, node) = self
            .output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(name))
            .unwrap_or_else(|| panic!("missing {name}"));
        (*node_id, node)
    }
    fn dial(&self) -> accesskit::NodeId {
        self.node("Test level").0
    }
    fn field(&self) -> accesskit::NodeId {
        self.node("Test level, value").0
    }
    fn changed(&self) -> bool {
        self.response.as_ref().unwrap().changed()
    }
    fn focus(&mut self, id: accesskit::NodeId) {
        self.run(vec![action(id, Action::Focus, None)], false);
    }
}

#[test]
fn compact_send_dials_fit_one_channel_without_overlapping() {
    let context = egui::Context::default();
    crate::theme::install(&context);
    let mut values = [0.37_f32, 0.83];
    let mut rectangles = Vec::new();
    let _ = crate::headless_frame::run(&context, RawInput::default(), |ui| {
        let channel = ui.allocate_ui_with_layout(
            vec2(112.0, 110.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, value) in values.iter_mut().enumerate() {
                        rectangles.push(
                            ui.add(Knob::new(value, 0.0..=1.0, index, "SEND", "Send").compact())
                                .rect,
                        );
                    }
                });
            },
        );
        assert!(channel.response.rect.width() <= 112.1);
    });
    assert_eq!(rectangles[0].top(), rectangles[1].top());
    assert!(rectangles[0].right() <= rectangles[1].left());
}

#[test]
fn compact_readout_fits_and_focus_without_typing_preserves_full_precision() {
    let original = 0.803_333_333_333_333_3_f64;
    let mut harness = Harness::new(original, 0.0..=1.0, 0.01);
    harness.compact = true;
    harness.run(vec![], false);
    assert!(harness.response.as_ref().unwrap().rect.width() <= 52.1);
    let field = harness.field();
    harness.focus(field);
    assert_eq!(harness.value, original);
    harness.run(vec![key(Key::Enter)], false);
    assert_eq!(harness.value, original);
    assert!(!harness.changed());
    harness.focus(field);
    harness.focus(harness.dial());
    assert_eq!(harness.value, original);
    assert!(!harness.changed());
    let mut near_zero = Harness::new(-0.001_f32, -1.0..=1.0, 0.01);
    assert_eq!(near_zero.node("Test level, value").1.value(), Some("0"));
    near_zero.focus(near_zero.field());
    near_zero.run(vec![key(Key::Enter)], false);
    assert_eq!(near_zero.value, -0.001);
    assert!(!near_zero.changed());
}

#[test]
fn rocker_pointer_keyboard_accesskit_and_disabled_state() {
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut value = false;
    let mut response = None;
    let mut run = |events: Vec<Event>, enabled| {
        let output = crate::headless_frame::run(
            &context,
            RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    response = Some(switch(ui, "test", &mut value, "LOOP", "Repeat section"))
                });
            },
        );
        (value, response.clone().unwrap(), output)
    };
    let (_, response, _) = run(vec![], true);
    let center = response.rect.center();
    run(
        vec![Event::PointerMoved(center), pointer(center, true)],
        true,
    );
    let (value, response, _) = run(vec![pointer(center, false)], true);
    assert!(value && response.changed());
    let (value, _, _) = run(vec![key(Key::Space)], true);
    assert!(!value);
    run(
        vec![Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        true,
    );
    let (value, _, _) = run(vec![key(Key::Enter)], true);
    assert!(value);
    let (value, _, _) = run(
        vec![action(response.id.accesskit_id(), Action::Click, None)],
        true,
    );
    assert!(!value);
    let (value, response, output) = run(
        vec![action(response.id.accesskit_id(), Action::Click, None)],
        false,
    );
    assert!(!value && !response.changed());
    let node = &output
        .platform_output
        .accesskit_update
        .unwrap()
        .nodes
        .into_iter()
        .find(|(id, _)| *id == response.id.accesskit_id())
        .unwrap()
        .1;
    assert_eq!(node.role(), accesskit::Role::CheckBox);
    assert_eq!(node.toggled(), Some(accesskit::Toggled::False));
    assert!(node.is_disabled());
}

#[test]
fn idle_and_shrinking_ranges_preserve_saved_values_and_ids_survive_siblings() {
    let mut harness = Harness::new(30_000_f32, 1.0..=40_000.0, 1.0);
    let id = harness.dial();
    let field = harness.field();
    harness.range = 1.0..=8_000.0;
    harness.sibling = true;
    harness.run(vec![], false);
    assert_eq!(harness.value, 30_000.0);
    assert!(!harness.changed());
    assert_eq!(harness.dial(), id);
    assert_eq!(harness.field(), field);
    assert_eq!(
        harness.node("Test level").1.max_numeric_value(),
        Some(8_000.0)
    );
    harness.focus(field);
    harness.focus(id);
    assert_eq!(harness.value, 30_000.0);
    assert!(!harness.changed());
    harness.value = 30_000.1;
    harness.run(vec![], false);
    harness.focus(field);
    harness.run(vec![key(Key::Enter)], false);
    assert_eq!(harness.value, 30_000.1);
    assert!(!harness.changed());
    harness.owner = 1;
    harness.run(vec![], false);
    assert_ne!(harness.dial(), id);
    for saved_value in ["1234.56", "0.7071", "120.333", "30000.05"] {
        let original: f32 = saved_value.parse().unwrap();
        let mut precise = Harness::new(original, 0.0..=8_000.0, 0.01);
        precise.focus(precise.field());
        precise.focus(precise.dial());
        assert_eq!(precise.value, original);
        assert!(!precise.changed());
        precise.focus(precise.field());
        precise.run(vec![key(Key::Enter)], false);
        assert_eq!(precise.value, original);
        assert!(!precise.changed());
    }
}

#[test]
fn arrows_endpoints_integer_rounding_and_accessibility_both_edit_one_value() {
    let mut typed = Harness::new(3_u32, 0..=16, 1.0);
    typed.focus(typed.field());
    typed.run(vec![Event::Text("3.6".into())], false);
    typed.run(vec![key(Key::Enter)], false);
    assert_eq!(typed.value, 4);
    typed.value = 17;
    typed.run(vec![], false);
    typed.focus(typed.field());
    typed.run(vec![Event::Text("16.6".into())], false);
    typed.run(vec![key(Key::Enter)], false);
    assert_eq!(typed.value, 16);
    let mut harness = Harness::new(3_u32, 0..=16, 1.0);
    let dial = harness.dial();
    harness.focus(dial);
    harness.run(vec![key(Key::ArrowRight)], false);
    assert_eq!(harness.value, 4);
    assert!(harness.changed());
    harness.run(vec![key(Key::End)], false);
    assert_eq!(harness.value, 16);
    harness.run(vec![key(Key::Home)], false);
    assert_eq!(harness.value, 0);
    harness.run(
        vec![action(
            dial,
            Action::SetValue,
            Some(ActionData::NumericValue(3.6)),
        )],
        false,
    );
    assert_eq!(harness.value, 4);
    harness.run(
        vec![action(
            dial,
            Action::SetValue,
            Some(ActionData::NumericValue(4.2)),
        )],
        false,
    );
    assert!(!harness.changed());
    let field = harness.field();
    harness.focus(field);
    harness.run(vec![action(field, Action::Increment, None)], false);
    assert_eq!(harness.value, 5);
    harness.run(
        vec![action(
            field,
            Action::SetValue,
            Some(ActionData::NumericValue(f64::NAN)),
        )],
        false,
    );
    assert_eq!(harness.value, 5);
    harness.enabled = false;
    harness.run(
        vec![
            action(dial, Action::SetValue, Some(ActionData::NumericValue(15.0))),
            action(field, Action::Increment, None),
        ],
        false,
    );
    assert_eq!(harness.value, 5);
    assert!(!harness.changed());
}

#[test]
fn exact_entry_is_one_commit_invalid_empty_escape_and_external_edits_do_not_commit() {
    let mut harness = Harness::new(0.5_f32, 0.0..=1.0, 0.01);
    let field = harness.field();
    harness.focus(field);
    harness.run(vec![Event::Text("0".into())], false);
    assert_eq!(harness.value, 0.5);
    assert!(!harness.changed());
    harness.run(vec![Event::Text(".27".into())], false);
    assert_eq!(harness.value, 0.5);
    assert!(!harness.changed());
    harness.run(vec![key(Key::Enter)], false);
    assert_eq!(harness.value, 0.27);
    assert!(harness.changed());
    for text in ["", "invalid", "NaN", "inf"] {
        harness.focus(field);
        harness.run(vec![key(Key::Backspace), Event::Text(text.into())], false);
        harness.run(vec![key(Key::Enter)], false);
        assert_eq!(harness.value, 0.27);
        assert!(!harness.changed());
    }
    harness.focus(field);
    harness.run(vec![Event::Text("0.9".into())], false);
    harness.run(vec![key(Key::Escape)], false);
    assert_eq!(harness.value, 0.27);
    harness.focus(field);
    harness.run(vec![Event::Text("0.9".into())], false);
    harness.value = 0.6;
    harness.run(vec![key(Key::Enter)], false);
    assert_eq!(harness.value, 0.6);
    harness.focus(field);
    harness.run(vec![Event::Text("0.9".into())], false);
    harness.owner = 2;
    harness.value = 0.3;
    harness.run(vec![key(Key::Enter)], false);
    assert_eq!(harness.value, 0.3);
}

#[test]
fn relative_drag_has_no_click_jump_accumulates_and_shift_changes_only_future_motion() {
    let mut harness = Harness::new(0.5_f64, -1.0..=1.0, 0.01);
    let center = harness.response.as_ref().unwrap().rect.min + vec2(12.0, 30.0);
    harness.run(
        vec![Event::PointerMoved(center), pointer(center, true)],
        false,
    );
    harness.run(vec![pointer(center, false)], false);
    assert_eq!(harness.value, 0.5);
    harness.run(vec![pointer(center, true)], false);
    harness.run(vec![Event::PointerMoved(center + vec2(8.0, 0.0))], false);
    assert!((harness.value - 0.58).abs() < 1e-8);
    harness.run(vec![Event::PointerMoved(center + vec2(9.0, 0.0))], false);
    assert!((harness.value - 0.59).abs() < 1e-8);
    harness.run(vec![Event::PointerMoved(center + vec2(19.0, 0.0))], true);
    assert!((harness.value - 0.60).abs() < 1e-8);
    harness.run(vec![Event::PointerMoved(center + vec2(20.0, 0.0))], false);
    assert!((harness.value - 0.61).abs() < 1e-8);
    harness.run(vec![pointer(center + vec2(20.0, 0.0), false)], false);
}

#[test]
fn envelope_steps_and_fine_drag_preserve_millisecond_precision_and_wheel_is_ignored() {
    let mut harness = Harness::new(0.02_f32, 0.0..=60.0, 0.001);
    let dial = harness.dial();
    harness.focus(dial);
    harness.run(vec![key(Key::ArrowUp)], false);
    assert!((harness.value - 0.021).abs() < 1e-7);
    let center = harness.response.as_ref().unwrap().rect.min + vec2(40.0, 40.0);
    harness.run(
        vec![Event::PointerMoved(center), pointer(center, true)],
        true,
    );
    harness.run(vec![Event::PointerMoved(center + vec2(10.0, 0.0))], true);
    assert!((harness.value - 0.022).abs() < 1e-7);
    harness.run(vec![pointer(center + vec2(10.0, 0.0), false)], false);
    harness.run(
        vec![Event::MouseWheel {
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 100.0),
            modifiers: Modifiers::NONE,
        }],
        false,
    );
    assert!((harness.value - 0.022).abs() < 1e-7);
    assert!(!harness.changed());
}
