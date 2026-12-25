use super::*;
use egui::accesskit;

/// The keyboard under the Synth view, drawn alone.
struct Alone {
    context: egui::Context,
    state: KeyboardState,
    announcer: Announcer,
    behind_a_popup: bool,
    output: egui::FullOutput,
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
        };
        alone.frame(vec![], true);
        alone
    }

    /// One frame: the notes it made, and what it said.
    fn frame(&mut self, events: Vec<egui::Event>, focused: bool) -> (Vec<NoteEvent>, String) {
        let mut said = None;
        let Self {
            context,
            state,
            announcer,
            behind_a_popup,
            ..
        } = self;
        self.output = crate::headless_frame::run(
            context,
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 220.0))),
                events,
                focused,
                ..Default::default()
            },
            |ui| {
                let unplayed = show_compact(
                    ui,
                    state,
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
    let keys = key_geometry(Rect::from_min_size(Pos2::ZERO, vec2(840.0, 240.0)), 48);
    for key in &keys {
        let point = if key.black {
            key.rect.center()
        } else {
            key.rect.center_bottom() - vec2(0.0, 12.0)
        };
        assert_eq!(key_at(&keys, point), Some(key.pitch));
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
