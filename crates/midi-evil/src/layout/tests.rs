use super::*;
use crate::fingers::{self, FingerPhase};
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};

fn form(width: f32, height: f32) -> (Form, bool) {
    let layout = pick(vec2(width, height), false);
    (layout.form, layout.sideways)
}

#[test]
fn the_form_follows_the_space() {
    for (width, height, expected) in [
        (1_920.0, 918.0, (Form::Wide, false)),
        (1_280.0, 558.0, (Form::Wide, false)),
        (1_120.0, 700.0, (Form::Wide, false)),
        (1_119.0, 700.0, (Form::Compact, false)),
        (820.0, 1_018.0, (Form::Compact, false)),
        (900.0, 600.0, (Form::Compact, false)),
        // The desktop's smallest window, inside the site's page.
        (900.0, 438.0, (Form::Compact, false)),
        (600.0, 432.0, (Form::Compact, false)),
        (599.0, 900.0, (Form::Phone, false)),
        (390.0, 572.0, (Form::Phone, false)),
        (320.0, 476.0, (Form::Phone, false)),
        (664.0, 298.0, (Form::Phone, true)),
        (932.0, 430.0, (Form::Phone, true)),
        (568.0, 228.0, (Form::Phone, true)),
    ] {
        assert_eq!(form(width, height), expected, "{width} by {height}");
    }
}

/// The page around the editor takes less of a small window, which gives the editor more room at
/// the very height where the form could change back.
#[test]
fn a_page_that_takes_less_of_a_small_window_never_makes_the_form_go_to_and_fro() {
    let editor = |width: f32, window: f32| {
        let small = width <= 599.0 || window <= 480.0;
        form(width, window - if small { 92.0 } else { 162.0 }).0
    };
    for width in [320.0, 390.0, 664.0, 900.0, 1_280.0] {
        let forms: Vec<Form> = (300..=700)
            .map(|height| editor(width, height as f32))
            .collect();
        let changes = forms.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(
            changes <= 1,
            "{changes} changes of form in a window {width} wide"
        );
    }
}

#[test]
fn the_layout_is_picked_without_asking_which_build_this_is() {
    let source = include_str!("../layout.rs");
    assert!(!source.contains("platform") && !source.contains("target_arch"));
}

struct Window {
    context: egui::Context,
    size: Vec2,
}

impl Window {
    fn new(width: f32, height: f32) -> Self {
        let context = egui::Context::default();
        crate::theme::install(&context);
        Self {
            context,
            size: vec2(width, height),
        }
    }

    fn frame(&self, events: Vec<Event>) -> Layout {
        self.frame_of(events, |_| {})
    }

    fn frame_of(&self, events: Vec<Event>, mut body: impl FnMut(&mut egui::Ui)) -> Layout {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            focused: true,
            events,
            ..Default::default()
        };
        crate::headless_frame::run(&self.context, input, |ui| {
            fingers::begin_frame(ui.ctx());
            begin_frame(ui);
            body(ui);
        });
        of(&self.context)
    }

    fn finger(&self, phase: FingerPhase) {
        fingers::feed(&self.context).finger(1, phase, pos2(50.0, 50.0));
    }
}

fn button(pressed: bool) -> Event {
    Event::PointerButton {
        pos: pos2(50.0, 50.0),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_new_form_waits_until_the_hand_is_off_the_screen() {
    let mut window = Window::new(1_280.0, 720.0);
    assert_eq!(window.frame(vec![]).form, Form::Wide);
    window.frame(vec![Event::PointerMoved(pos2(50.0, 50.0)), button(true)]);
    window.size = vec2(820.0, 1_180.0);
    assert_eq!(window.frame(vec![]).form, Form::Wide);
    // In the frame of the release its click still lands on what was under it.
    assert_eq!(window.frame(vec![button(false)]).form, Form::Wide);
    assert_eq!(window.frame(vec![]).form, Form::Compact);
}

#[test]
fn a_new_form_waits_until_a_name_is_typed() {
    let mut window = Window::new(820.0, 1_180.0);
    let mut name = String::from("Bach");
    let field = egui::Id::unique("a name");
    let mut draw = |ui: &mut egui::Ui| {
        ui.add(egui::TextEdit::singleline(&mut name).id(field));
    };
    window.frame_of(vec![], &mut draw);
    window
        .context
        .memory_mut(|memory| memory.request_focus(field));
    window.frame_of(vec![], &mut draw);
    // The keyboard a phone shows takes most of the height.
    window.size = vec2(820.0, 400.0);
    assert_eq!(window.frame_of(vec![], &mut draw).form, Form::Compact);
    window
        .context
        .memory_mut(|memory| memory.surrender_focus(field));
    window.frame_of(vec![], &mut draw);
    assert_eq!(window.frame_of(vec![], &mut draw).form, Form::Phone);
}

#[test]
fn a_fingers_sizes_come_after_the_first_tap_and_stay() {
    let window = Window::new(1_280.0, 720.0);
    assert!(!window.frame(vec![]).touch);
    window.finger(FingerPhase::Pressed);
    assert!(!window.frame(vec![]).touch);
    window.finger(FingerPhase::Lifted);
    assert!(!window.frame(vec![]).touch, "the tap lands where it aimed");
    assert!(window.frame(vec![]).touch);
    let height = || window.context.global_style().spacing.interact_size.y;
    assert_eq!(height(), TOUCH_TARGET);
    fingers::feed(&window.context).another_pointer_pressed();
    assert!(window.frame(vec![]).touch);
    assert_eq!(height(), TOUCH_TARGET);
}

#[test]
fn a_main_pointer_known_to_be_a_finger_has_its_sizes_from_the_start() {
    let window = Window::new(390.0, 572.0);
    main_pointer_is_a_finger(&window.context);
    let layout = window.frame(vec![]);
    assert!(layout.touch && layout.form == Form::Phone);
}

#[test]
fn insets_are_taken_off_the_space_and_nothing_is_drawn_under_them() {
    let window = Window::new(700.0, 460.0);
    let mut drawn = Rect::NOTHING;
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, window.size)),
        safe_area_insets: Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
            left: 47.0,
            right: 47.0,
            top: 0.0,
            bottom: 34.0,
        })),
        ..Default::default()
    };
    crate::headless_frame::run(&window.context, input, |ui| {
        begin_frame(ui);
        within_the_safe_area(ui, |ui| drawn = ui.max_rect());
    });
    assert_eq!(of(&window.context).form, Form::Phone);
    let safe = Rect::from_min_max(pos2(47.0, 0.0), pos2(653.0, 426.0));
    assert!(safe.contains_rect(drawn), "{drawn:?}");
}

#[test]
fn a_window_that_changes_size_ends_the_drag_in_it() {
    let mut window = Window::new(1_280.0, 720.0);
    let area = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
    let mut dragged = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        let id = egui::Id::unique("a fader");
        dragged.push(ui.interact(area, id, egui::Sense::drag()).dragged());
    };
    window.frame_of(vec![Event::PointerMoved(pos2(50.0, 50.0))], &mut draw);
    window.frame_of(vec![button(true)], &mut draw);
    window.frame_of(vec![Event::PointerMoved(pos2(50.0, 80.0))], &mut draw);
    window.size = vec2(720.0, 1_280.0);
    window.frame_of(vec![], &mut draw);
    window.frame_of(vec![Event::PointerMoved(pos2(50.0, 120.0))], &mut draw);
    assert_eq!(dragged[2..], [true, false, false]);
}

#[test]
fn a_touch_egui_is_told_of_itself_counts_as_a_finger() {
    let window = Window::new(1_280.0, 720.0);
    let touch = |phase| Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(7),
        phase,
        pos: pos2(50.0, 50.0),
        force: None,
    };
    window.frame(vec![]);
    assert!(!window.frame(vec![touch(egui::TouchPhase::Start)]).touch);
    window.frame(vec![touch(egui::TouchPhase::End)]);
    assert!(window.frame(vec![]).touch);
}

#[test]
fn the_first_frame_of_a_fingers_sizes_is_drawn_in_them() {
    let window = Window::new(1_280.0, 720.0);
    window.frame(vec![]);
    main_pointer_is_a_finger(&window.context);
    let mut height = 0.0;
    window.frame_of(vec![], |ui| height = ui.button("Play").rect.height());
    assert_eq!(height, TOUCH_TARGET);
}

#[test]
fn a_touch_that_begins_and_ends_in_one_frame_counts_too() {
    let window = Window::new(1_280.0, 720.0);
    let touch = |phase| Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(7),
        phase,
        pos: pos2(50.0, 50.0),
        force: None,
    };
    window.frame(vec![]);
    window.frame(vec![
        touch(egui::TouchPhase::Start),
        touch(egui::TouchPhase::End),
    ]);
    assert!(window.frame(vec![]).touch);
}

#[test]
fn a_press_cut_by_a_resize_is_over_with_its_release_and_not_the_press_after() {
    let mut window = Window::new(1_280.0, 720.0);
    let cut = |window: &Window| press_is_cut(&window.context);
    window.frame(vec![Event::PointerMoved(pos2(50.0, 50.0))]);
    window.frame(vec![button(true)]);
    assert!(!cut(&window));
    window.size = vec2(1_200.0, 720.0);
    window.frame(vec![]);
    assert!(cut(&window));
    window.frame(vec![button(false)]);
    assert!(
        cut(&window),
        "what lets go is still told where the pointer is"
    );
    window.frame(vec![button(true)]);
    assert!(!cut(&window));
}

#[test]
fn a_second_button_does_not_bring_a_cut_press_back() {
    let mut window = Window::new(1_280.0, 720.0);
    window.frame(vec![Event::PointerMoved(pos2(50.0, 50.0))]);
    window.frame(vec![button(true)]);
    window.size = vec2(1_200.0, 720.0);
    window.frame(vec![]);
    window.frame(vec![Event::PointerButton {
        pos: pos2(50.0, 50.0),
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(press_is_cut(&window.context));
}
