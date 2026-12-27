use super::*;
use egui::accesskit;

/// The keyboard under the Synth view, drawn alone.
struct Alone {
    context: egui::Context,
    state: KeyboardState,
    announcer: Announcer,
    behind_a_popup: bool,
    output: egui::FullOutput,
    time: f64,
    /// Drawn as the application is behind a question.
    disabled: bool,
}

impl Alone {
    fn on(platform: Platform) -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        theme::install(&context);
        crate::platform::install(&context, platform);
        let mut alone = Self {
            context,
            state: KeyboardState::default(),
            announcer: Announcer::default(),
            behind_a_popup: false,
            output: Default::default(),
            time: 0.0,
            disabled: false,
        };
        alone.frame(vec![], true);
        alone
    }

    /// One frame: the notes it made, and what it said.
    fn frame(&mut self, events: Vec<egui::Event>, focused: bool) -> (Vec<NoteEvent>, String) {
        self.time += 0.016;
        let mut said = None;
        let Self {
            context,
            state,
            announcer,
            behind_a_popup,
            time,
            disabled,
            ..
        } = self;
        self.output = crate::headless_frame::run(
            context,
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 220.0))),
                time: Some(*time),
                events,
                focused,
                ..Default::default()
            },
            |ui| {
                fingers::begin_frame(ui.ctx());
                if *disabled {
                    ui.disable();
                }
                let unplayed = show_compact(
                    ui,
                    state,
                    true,
                    Surroundings {
                        announcer,
                        behind_a_popup: *behind_a_popup,
                        behind_a_question: false,
                    },
                );
                said = unplayed.play(ui, state);
            },
        );
        let notes = self
            .state
            .take_made()
            .into_iter()
            .filter_map(|(made, _)| match made {
                Made::Note(note) => Some(note),
                Made::ForTheTake(_) | Made::CameToRest(_) => None,
            })
            .collect();
        (notes, said.unwrap_or_default())
    }

    fn notes(&mut self, events: Vec<egui::Event>) -> Vec<NoteEvent> {
        self.frame(events, true).0
    }

    /// A key tapped, and what is said.
    fn tap(&mut self, tapped: Key) -> String {
        self.frame(vec![key(tapped, true), key(tapped, false)], true)
            .1
    }

    fn focused_node(&self) -> Option<accesskit::NodeId> {
        self.output
            .platform_output
            .accesskit_update
            .as_ref()
            .map(|update| update.focus)
    }

    fn node(&self, name: &str) -> accesskit::NodeId {
        self.output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| &update.nodes)
            .find(|(_, node)| node.label() == Some(name))
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("no node named {name:?}"))
    }

    fn act(&mut self, name: &str, action: accesskit::Action) -> (Vec<NoteEvent>, String) {
        let request = accesskit::ActionRequest {
            action,
            target_tree: accesskit::TreeId::ROOT,
            target_node: self.node(name),
            data: None,
        };
        self.frame(vec![egui::Event::AccessKitActionRequest(request)], true)
    }
}

fn key(key: Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn compact_keyboard_plays_chords_and_silences_once_on_focus_loss() {
    let mut alone = Alone::on(Platform::Desktop);
    assert_eq!(
        alone.notes(vec![key(Key::A, true), key(Key::D, true)]),
        [NoteEvent::On(48, 100), NoteEvent::On(52, 100)]
    );
    assert!(alone.notes(vec![]).is_empty());
    assert_eq!(alone.notes(vec![key(Key::A, false)]), [NoteEvent::Off(48)]);
    assert_eq!(alone.frame(vec![], false).0, [NoteEvent::Panic]);
    assert!(
        alone.frame(vec![], false).0.is_empty(),
        "a device plays on while another window has the focus"
    );
}

#[test]
fn black_keys_win_overlap_and_all_keys_are_reachable() {
    let keys = key_geometry(
        Rect::from_min_size(Pos2::ZERO, vec2(840.0, 240.0)),
        48,
        OCTAVES,
    );
    for key in &keys {
        let point = if key.black {
            key.rect.center()
        } else {
            key.rect.center_bottom() - vec2(0.0, 12.0)
        };
        assert_eq!(
            key_at(&keys, point).map(|(_, pitch)| pitch),
            Some(key.pitch)
        );
    }
    assert_eq!(key_at(&keys, pos2(-1.0, 100.0)), None);
}

#[test]
fn the_apostrophe_plays_on_the_desktop_and_is_the_browsers_own() {
    let mut desktop = Alone::on(Platform::Desktop);
    assert_eq!(
        desktop.notes(vec![key(Key::Quote, true)]),
        [NoteEvent::On(65, 100)]
    );
    let mut browser = Alone::on(Platform::Browser);
    assert!(browser.notes(vec![key(Key::Quote, true)]).is_empty());
    assert_eq!(
        browser.notes(vec![key(Key::Semicolon, true)]),
        [NoteEvent::On(64, 100)],
        "the seventeenth still plays"
    );
    browser.notes(vec![key(Key::Semicolon, false)]);
    browser.tap(Key::X);
    assert_eq!(
        browser.notes(vec![key(Key::F, true)]),
        [NoteEvent::On(65, 100)],
        "the apostrophe's pitch is an octave up, on the letter F"
    );
}

#[test]
fn with_the_switch_off_no_letter_octave_key_or_escape_is_the_keyboards() {
    let mut alone = Alone::on(Platform::Desktop);
    alone.notes(vec![key(Key::A, true)]);
    let (pressed, _) = alone.act(speech::LETTER_KEYS_PLAY, accesskit::Action::Click);
    let after = alone.notes(vec![]);
    assert_eq!(
        [pressed, after].concat(),
        [NoteEvent::Off(48)],
        "a letter held as the switch goes off is let go"
    );
    alone.notes(vec![key(Key::A, false)]);
    let everything: Vec<_> = KEY_MAP
        .iter()
        .map(|(letter, _)| *letter)
        .chain([Key::Z, Key::X])
        .map(|letter| key(letter, true))
        .collect();
    assert_eq!(alone.frame(everything, true), (vec![], String::new()));
    assert_eq!(alone.state.base, 48);
    alone.state.midi_sustained(true, Instant::now());
    assert_eq!(
        alone.frame(vec![key(Key::Escape, true)], true),
        (vec![], String::new())
    );
    assert!(alone.state.sustain());
    let _ = alone.state.reset();
    assert!(!alone.state.letters_play, "kept through another instrument");
}

#[test]
fn each_octave_press_says_the_range_and_an_end_says_it_is_one() {
    let mut alone = Alone::on(Platform::Desktop);
    assert_eq!(alone.tap(Key::X), "C4 to B6.");
    assert_eq!(alone.tap(Key::X), "C5 to B7.");
    assert_eq!(alone.tap(Key::X), "C6 to B8.");
    assert_eq!(alone.tap(Key::X), "Already the highest octave.");
    let click = accesskit::Action::Click;
    assert_eq!(
        alone.act(speech::OCTAVE_UP, click).1,
        "Already the highest octave."
    );
    assert_eq!(alone.act(speech::OCTAVE_DOWN, click).1, "C5 to B7.");
    for _ in 0..5 {
        alone.tap(Key::Z);
    }
    assert_eq!(alone.state.base, 12);
    assert_eq!(alone.tap(Key::Z), "C minus 1 to B1.");
    assert_eq!(alone.tap(Key::Z), "Already the lowest octave.");
}

#[test]
fn escape_silences_each_source_until_it_lets_go_and_says_so_only_when_something_was_heard() {
    let mut alone = Alone::on(Platform::Desktop);
    let escape = || vec![key(Key::Escape, true), key(Key::Escape, false)];
    let now = Instant::now();
    assert_eq!(
        alone.frame(escape(), true),
        (vec![NoteEvent::Panic], String::new()),
        "a tail is ended, and nothing said of it"
    );
    alone.notes(vec![key(Key::A, true)]);
    alone.state.midi_pressed(60, 80, now);
    alone.state.midi_sustained(true, Instant::now());
    alone.state.midi_bent(0.5, Instant::now());
    alone.notes(vec![]);
    assert_eq!(
        alone.frame(escape(), true),
        (vec![NoteEvent::Panic], "All notes off.".to_owned())
    );
    assert!(alone.state.is_still());
    assert!(alone.notes(vec![]).is_empty(), "nothing strikes again");
    alone.state.midi_pressed(60, 80, now);
    assert!(alone.notes(vec![]).is_empty(), "nor does the device's key");
    alone.notes(vec![key(Key::A, false)]);
    alone.state.midi_released(60, now);
    alone.state.midi_pressed(60, 80, now);
    assert_eq!(
        alone.notes(vec![key(Key::A, true)]),
        [NoteEvent::On(60, 80), NoteEvent::On(48, 100)]
    );
    // Each of the three alone is something to stop.
    let mut alone = Alone::on(Platform::Desktop);
    alone.state.midi_sustained(true, Instant::now());
    assert_eq!(alone.frame(escape(), true).1, "All notes off.");
    alone.state.midi_bent(-0.1, Instant::now());
    assert_eq!(alone.frame(escape(), true).1, "All notes off.");
    // The button says it whatever was heard.
    assert_eq!(
        alone.act(speech::ALL_NOTES_OFF, accesskit::Action::Click),
        (vec![NoteEvent::Panic], "All notes off.".to_owned())
    );
}

#[test]
fn a_letter_pressed_in_the_frame_that_silences_is_not_struck() {
    let mut alone = Alone::on(Platform::Desktop);
    assert_eq!(
        alone.notes(vec![key(Key::A, true), key(Key::Escape, true)]),
        [NoteEvent::Panic]
    );
    assert!(alone.notes(vec![]).is_empty());
}

#[test]
fn escape_leaves_the_focus_where_it_was() {
    let mut alone = Alone::on(Platform::Desktop);
    alone.act(speech::VELOCITY, accesskit::Action::Focus);
    alone.frame(vec![], true);
    let velocity = alone.node(speech::VELOCITY);
    assert_eq!(alone.focused_node(), Some(velocity));
    alone.tap(Key::Escape);
    assert_eq!(alone.focused_node(), Some(velocity));
    alone.frame(vec![], true);
    assert_eq!(alone.focused_node(), Some(velocity));
}

#[test]
fn escape_is_the_popups_or_the_fields_while_one_is_open() {
    let mut alone = Alone::on(Platform::Desktop);
    alone.state.midi_sustained(true, Instant::now());
    alone.behind_a_popup = true;
    assert_eq!(alone.tap(Key::Escape), "");
    assert!(alone.state.sustain());
    alone.behind_a_popup = false;
    alone.act("Velocity, value", accesskit::Action::Focus);
    alone.frame(vec![], true);
    assert!(alone.context.text_edit_focused());
    assert_eq!(
        alone.tap(Key::Escape),
        "",
        "it ends the edit, and stops nothing"
    );
    assert!(alone.state.sustain());
}

#[test]
fn a_field_being_typed_in_keeps_the_letters_and_one_reached_lets_them_go() {
    let mut alone = Alone::on(Platform::Desktop);
    alone.notes(vec![key(Key::A, true)]);
    let (first, _) = alone.act("Velocity, value", accesskit::Action::Focus);
    let second = alone.notes(vec![]);
    let notes: Vec<_> = first.into_iter().chain(second).collect();
    assert_eq!(notes, [NoteEvent::Off(48)]);
    assert!(alone.notes(vec![key(Key::S, true)]).is_empty());
}

#[test]
fn a_device_emptied_ends_the_sustain_it_set_and_not_the_views_own() {
    let now = Instant::now();
    let mut state = KeyboardState::default();
    state.midi_sustained(true, Instant::now());
    state.midi_emptied(now);
    assert!(!state.sustain());

    let mut alone = Alone::on(Platform::Desktop);
    alone.act(speech::SUSTAIN, accesskit::Action::Click);
    assert!(alone.state.sustain());
    // The pedal finds the sustain on, and moves nothing.
    alone.state.midi_sustained(true, Instant::now());
    alone.state.midi_emptied(now);
    assert!(alone.state.sustain());
    // The pedal is the last to move it.
    alone.state.midi_sustained(false, Instant::now());
    alone.state.midi_sustained(true, Instant::now());
    alone.state.midi_emptied(now);
    assert!(!alone.state.sustain());
}

/// A finger on the piano's key of this place, from its left end, black keys not counted.
fn white_key(alone: &Alone, place: usize) -> Pos2 {
    let piano = alone.state.touched.drawn_on().unwrap();
    pos2(
        piano.left() + (place as f32 + 0.5) * piano.width() / 21.0,
        piano.bottom() - 10.0,
    )
}

use crate::fingers::FingerPhase::{Cancelled, Lifted, Moved, Pressed};

fn finger(alone: &Alone, finger: i32, phase: crate::fingers::FingerPhase, at: Pos2) {
    fingers::feed(&alone.context).finger(finger, phase, at);
}

fn played(alone: &mut Alone) -> Vec<NoteEvent> {
    alone.notes(vec![])
}

use NoteEvent::{Off, On, Panic};

#[test]
fn every_finger_holds_its_own_key_and_a_slide_plays_the_next() {
    let mut alone = Alone::on(Platform::Browser);
    let keys: Vec<_> = (0..10).map(|place| white_key(&alone, place)).collect();
    for (id, at) in keys.iter().enumerate() {
        finger(&alone, id as i32, Pressed, *at);
    }
    let struck: Vec<_> = [48, 50, 52, 53, 55, 57, 59, 60, 62, 64]
        .map(|pitch| On(pitch, 100))
        .into();
    assert_eq!(played(&mut alone), struck);
    for _ in 0..3 {
        assert!(played(&mut alone).is_empty(), "all ten held");
    }
    finger(&alone, 0, Lifted, keys[0]);
    assert_eq!(played(&mut alone), [Off(48)], "the others hold on");
    finger(&alone, 9, Moved, white_key(&alone, 10));
    assert_eq!(played(&mut alone), [Off(64), On(65, 100)]);
    // The browser took one away, which no lift follows.
    finger(&alone, 1, Cancelled, keys[1]);
    assert_eq!(played(&mut alone), [Off(50)]);
}

#[test]
fn a_tap_within_one_frame_is_let_go_later_and_each_one_after_it_is_struck_again() {
    let mut alone = Alone::on(Platform::Browser);
    let (held, at) = (white_key(&alone, 0), white_key(&alone, 2));
    finger(&alone, 1, Pressed, held);
    finger(&alone, 2, Pressed, at);
    finger(&alone, 2, Lifted, at);
    for id in [3, 4] {
        finger(&alone, id, Pressed, at);
        finger(&alone, id, Lifted, at);
    }
    let mut frames = Vec::new();
    for _ in 0..16 {
        frames.push(played(&mut alone));
    }
    assert_eq!(frames[0], [On(48, 100), On(52, 100)]);
    assert!(frames[1].is_empty(), "too soon to let go: {frames:?}");
    assert_eq!(
        frames.concat()[2..],
        [Off(52), On(52, 100), Off(52), On(52, 100), Off(52)],
        "three taps are three strikes"
    );
}

#[test]
fn what_waits_to_be_struck_again_is_dropped_by_silence_and_a_new_hold_outlasts_an_old_tap() {
    let mut alone = Alone::on(Platform::Browser);
    let at = white_key(&alone, 0);
    for id in [1, 2, 5] {
        finger(&alone, id, Pressed, at);
        finger(&alone, id, Lifted, at);
    }
    assert_eq!(played(&mut alone), [On(48, 100)]);
    alone.act(speech::ALL_NOTES_OFF, accesskit::Action::Click);
    for _ in 0..6 {
        assert!(played(&mut alone).is_empty(), "nothing after the silence");
    }
    finger(&alone, 3, Pressed, at);
    finger(&alone, 3, Lifted, at);
    assert_eq!(played(&mut alone), [On(48, 100)]);
    alone.notes(vec![key(Key::A, true)]);
    for _ in 0..6 {
        assert!(played(&mut alone).is_empty(), "the letter has the note now");
    }
    assert_eq!(alone.notes(vec![key(Key::A, false)]), [Off(48)]);
}

#[test]
fn a_finger_silenced_plays_nothing_until_it_has_lifted() {
    let mut alone = Alone::on(Platform::Browser);
    let at = white_key(&alone, 0);
    finger(&alone, 1, Pressed, at);
    assert_eq!(played(&mut alone), [On(48, 100)]);
    alone.act(speech::ALL_NOTES_OFF, accesskit::Action::Click);
    finger(&alone, 1, Moved, white_key(&alone, 1));
    assert!(played(&mut alone).is_empty());
    finger(&alone, 1, Lifted, at);
    finger(&alone, 2, Pressed, at);
    assert_eq!(played(&mut alone), [On(48, 100)]);
}

fn button_center(alone: &Alone, name: &str) -> Pos2 {
    let update = alone.output.platform_output.accesskit_update.as_ref();
    let bounds = update
        .unwrap()
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(name))
        .and_then(|(_, node)| node.bounds())
        .unwrap();
    pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    )
}

#[test]
fn a_second_finger_works_the_buttons_and_a_finger_that_slides_off_one_does_not() {
    let mut alone = Alone::on(Platform::Browser);
    finger(&alone, 1, Pressed, white_key(&alone, 0));
    assert_eq!(played(&mut alone), [On(48, 100)]);
    let sustain = button_center(&alone, speech::SUSTAIN);
    finger(&alone, 2, Pressed, sustain);
    assert!(played(&mut alone).is_empty());
    assert!(!alone.state.sustain(), "it acts as the finger lifts");
    finger(&alone, 2, Lifted, sustain);
    assert!(played(&mut alone).is_empty(), "the key is held through it");
    assert!(alone.state.sustain());
    finger(&alone, 2, Pressed, sustain);
    finger(&alone, 2, Lifted, sustain + vec2(0.0, 300.0));
    played(&mut alone);
    assert!(alone.state.sustain(), "it slid off before it lifted");
    finger(&alone, 2, Pressed, sustain);
    finger(&alone, 2, Moved, sustain + vec2(0.0, 12.0));
    finger(&alone, 2, Lifted, sustain);
    played(&mut alone);
    assert!(alone.state.sustain(), "it scrolled the view and came back");
    for _ in 0..2 {
        finger(&alone, 2, Pressed, sustain);
        finger(&alone, 2, Moved, sustain + vec2(3.0, 3.0));
        finger(&alone, 2, Lifted, sustain + vec2(3.0, 3.0));
    }
    finger(&alone, 2, Pressed, sustain);
    finger(&alone, 2, Lifted, sustain + vec2(0.0, 2.0));
    played(&mut alone);
    assert!(!alone.state.sustain(), "three presses that trembled");
    // A tap just beside a button is the button's, as a mouse's is, and one further off is the key's
    // that it lands on.
    let below = |alone: &Alone, by: f32| {
        let silence = alone.node(speech::ALL_NOTES_OFF);
        let update = alone.output.platform_output.accesskit_update.as_ref();
        let (_, node) = update
            .unwrap()
            .nodes
            .iter()
            .find(|(id, _)| *id == silence)
            .unwrap();
        let bounds = node.bounds().unwrap();
        pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            bounds.y1 as f32 + by,
        )
    };
    for (by, expected) in [(3.0, vec![Panic]), (12.0, vec![On(75, 100)])] {
        let at = below(&alone, by);
        finger(&alone, 3, Pressed, at);
        finger(&alone, 3, Lifted, at + vec2(0.0, 1.0));
        assert_eq!(played(&mut alone), expected, "{by} below All notes off");
    }
    finger(&alone, 1, Lifted, white_key(&alone, 0));
    finger(&alone, 1, Pressed, white_key(&alone, 0));
    assert_eq!(played(&mut alone), [On(48, 100)]);
    let up = button_center(&alone, speech::OCTAVE_UP);
    finger(&alone, 2, Pressed, up);
    finger(&alone, 2, Lifted, up);
    played(&mut alone);
    assert_eq!(alone.state.base(), 60);
    // A finger that trembles on its key keeps the note it struck.
    finger(&alone, 1, Moved, white_key(&alone, 0) + vec2(1.0, 0.0));
    assert!(played(&mut alone).is_empty());
    let silence = button_center(&alone, speech::ALL_NOTES_OFF);
    finger(&alone, 2, Pressed, silence);
    finger(&alone, 2, Lifted, silence);
    assert_eq!(played(&mut alone), [Panic]);
}

fn pointer(at: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn the_pointer_a_finger_moves_plays_nothing_and_a_mouse_pressed_later_plays() {
    let mut alone = Alone::on(Platform::Browser);
    let (at, other) = (white_key(&alone, 0), white_key(&alone, 4));
    // eframe tells of each finger by the one pointer as well, and lets it go when either lifts.
    finger(&alone, 1, Pressed, at);
    assert_eq!(
        alone.notes(vec![egui::Event::PointerMoved(at), pointer(at, true)]),
        [On(48, 100)]
    );
    finger(&alone, 2, Pressed, other);
    assert_eq!(alone.notes(vec![pointer(other, true)]), [On(55, 100)]);
    finger(&alone, 2, Lifted, other);
    let mut let_go = alone.notes(vec![pointer(other, false), egui::Event::PointerGone]);
    for _ in 0..4 {
        let_go.extend(played(&mut alone));
    }
    assert_eq!(let_go, [Off(55)], "the first finger holds its key");
    finger(&alone, 1, Lifted, at);
    assert_eq!(played(&mut alone), [Off(48)]);
    fingers::feed(&alone.context).another_pointer_pressed();
    alone.notes(vec![egui::Event::PointerMoved(at)]);
    assert_eq!(alone.notes(vec![pointer(at, true)]), [On(48, 100)]);
    // A finger takes the instruments from it.
    finger(&alone, 3, Pressed, other);
    assert_eq!(played(&mut alone), [Off(48), On(55, 100)]);
}

#[test]
fn the_first_tap_waits_for_the_focus_it_brings_and_a_lost_focus_lets_every_finger_go() {
    let mut alone = Alone::on(Platform::Browser);
    let at = white_key(&alone, 0);
    alone.frame(vec![], false);
    finger(&alone, 1, Pressed, at);
    assert!(alone.frame(vec![], false).0.is_empty());
    finger(&alone, 1, Lifted, at);
    assert_eq!(played(&mut alone), [On(48, 100)]);
    for _ in 0..4 {
        played(&mut alone);
    }
    finger(&alone, 2, Pressed, at);
    assert_eq!(played(&mut alone), [On(48, 100)]);
    assert_eq!(alone.frame(vec![], false).0, [Panic]);
    finger(&alone, 2, Moved, white_key(&alone, 1));
    assert!(played(&mut alone).is_empty(), "it has not lifted since");
    // One nobody gave the focus is forgotten and not played late.
    alone.frame(vec![], false);
    finger(&alone, 3, Pressed, at);
    for _ in 0..40 {
        alone.frame(vec![], false);
    }
    assert!(played(&mut alone).is_empty());
    assert!(
        !fingers::of(&alone.context).lead(),
        "the button under it is the pointer's to press"
    );
}

#[test]
fn a_finger_held_as_a_question_opens_lets_go_and_plays_nothing_behind_it_or_after() {
    let mut alone = Alone::on(Platform::Browser);
    let at = white_key(&alone, 0);
    finger(&alone, 1, Pressed, at);
    assert_eq!(played(&mut alone), [On(48, 100)]);
    alone.disabled = true;
    assert_eq!(played(&mut alone), [Off(48)]);
    finger(&alone, 1, Moved, white_key(&alone, 1));
    finger(&alone, 2, Pressed, white_key(&alone, 2));
    assert!(played(&mut alone).is_empty());
    alone.disabled = false;
    finger(&alone, 1, Moved, white_key(&alone, 3));
    finger(&alone, 2, Moved, white_key(&alone, 4));
    assert!(played(&mut alone).is_empty(), "neither has lifted since");
}

#[test]
fn a_fresh_finger_plays_the_frame_after_a_silence_though_another_is_still_on_its_key() {
    let mut alone = Alone::on(Platform::Browser);
    let at = white_key(&alone, 0);
    finger(&alone, 1, Pressed, at);
    assert_eq!(played(&mut alone), [On(48, 100)]);
    alone.state.silence();
    finger(&alone, 2, Pressed, at);
    assert_eq!(played(&mut alone), [Panic, On(48, 100)]);
    finger(&alone, 1, Lifted, at);
    assert!(played(&mut alone).is_empty(), "the fresh one holds it");
}

#[test]
fn taps_that_wait_are_dropped_with_a_strike_nothing_played() {
    let mut alone = Alone::on(Platform::Browser);
    let at = white_key(&alone, 0);
    for id in [1, 2, 3] {
        finger(&alone, id, Pressed, at);
        finger(&alone, id, Lifted, at);
    }
    let struck = played(&mut alone);
    assert_eq!(struck, [On(48, 100)]);
    let made: Vec<_> = struck
        .into_iter()
        .map(|note| (Made::Note(note), Instant::now()))
        .collect();
    alone.state.were_not_heard(&made);
    for _ in 0..10 {
        assert!(played(&mut alone).is_empty());
    }
    finger(&alone, 4, Pressed, at);
    assert_eq!(played(&mut alone), [On(48, 100)]);
}

#[test]
fn a_finger_has_a_white_key_to_itself_at_every_width_and_reaches_every_octave() {
    for (width, octaves) in [
        (320.0, 1),
        (390.0, 1),
        (664.0, 2),
        (820.0, 2),
        (900.0, 2),
        (940.0, 3),
    ] {
        let context = egui::Context::default();
        crate::layout::main_pointer_is_a_finger(&context);
        let mut state = KeyboardState::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0))),
            ..Default::default()
        };
        let _ = crate::headless_frame::run(&context, input, |ui| {
            crate::layout::begin_frame(ui);
            state.fit_the_octaves(ui, ui.available_width());
        });
        assert_eq!(state.octaves, octaves, "{width}");
        while state.octave(true) != speech::HIGHEST_OCTAVE {}
        let place = Rect::from_min_size(Pos2::ZERO, vec2(width - 2.0 * PIANO_EDGE, 120.0));
        let keys = key_geometry(place, state.base, octaves);
        assert_eq!(keys.iter().map(|key| key.pitch).max(), Some(119), "{width}");
        for key in keys.iter().filter(|key| !key.black) {
            assert!(key.rect.width() >= 44.0, "{width}: {}", key.rect.width());
            // Under the black keys the whole of it is its own.
            let under = Rect::from_min_max(
                pos2(key.rect.left(), key.rect.bottom() - 44.0),
                key.rect.max,
            )
            .shrink(0.1);
            for corner in [under.min, under.max, under.right_top(), under.left_bottom()] {
                let played = key_at(&keys, corner).map(|(_, pitch)| pitch);
                assert_eq!(played, Some(key.pitch), "{width}, {corner}");
            }
        }
    }
}
