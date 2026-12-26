//! The view drawn alone, played by its letters, a device and the pointer, with the sound pulled
//! out of its player and no audio device opened.

use egui::{Event, Modifiers, Pos2, accesskit};
use evil_beats::{DrumPad, KitPad};

use super::*;

impl BeatsPage {
    /// Whether a pad is held or the player is running: what `stop` silences.
    pub(crate) fn is_sounding(&self) -> bool {
        self.player.is_some() || self.holds.held() != 0
    }

    /// Whether a pad is held, or was struck since the pads were last silenced.
    pub(crate) fn was_played(&self) -> bool {
        self.holds.held() != 0 || self.struck_since_silence
    }

    pub(crate) fn kit(&mut self) -> &mut DrumKit {
        &mut self.kit
    }

    pub(crate) fn choose_effect(&mut self, effect: crate::effect_ui::EffectType) {
        self.sample_effect = effect.default_effect();
    }

    pub(crate) fn chosen(&self) -> usize {
        self.selected
    }

    /// The next `frames` frames of the sound, the louder channel of each; silence where no pad
    /// was struck since the player was last let go.
    pub(crate) fn pull(&mut self, frames: usize) -> Vec<f32> {
        self.player
            .as_mut()
            .map_or_else(|| vec![0.0; frames], |player| player.pull(frames))
    }

    /// How many strikes the next `frames` frames hold, of a kit of `clicks`: some few frames more,
    /// since the player hears what is struck only every sixty-fourth.
    pub(crate) fn onsets(&mut self, frames: usize) -> usize {
        self.pull(frames.next_multiple_of(64))
            .iter()
            .filter(|sample| **sample > 0.1)
            .count()
    }
}

/// A kit whose every pad is one full frame and nothing after it, so each strike can be counted.
pub(crate) fn clicks() -> DrumKit {
    let mut kit = DrumKit::empty("Clicks");
    for (slot, pad) in kit.pads.iter_mut().enumerate() {
        let mut voice = DrumPad::new(vec![1.0], 48_000);
        voice.name = format!("Click {}", slot + 1);
        voice.envelope.release_seconds = 0.0;
        *pad = Some(KitPad::new(voice));
    }
    kit
}

/// At 120 beats a minute a sixteenth is this many frames of the sound.
const SIXTEENTH: usize = 6_000;

struct Alone {
    context: egui::Context,
    page: BeatsPage,
    announcer: Announcer,
    dialogs: crate::dialogs::DesktopDialogs,
    output: Box<dyn LiveOutput>,
    time: f64,
    /// Drawn as the application is behind a question.
    disabled: bool,
    drawn: egui::FullOutput,
}

impl Alone {
    fn new() -> Self {
        let context = egui::Context::default();
        context.enable_accesskit();
        theme::install(&context);
        let mut page = BeatsPage::new(&context);
        page.kit = clicks();
        let mut alone = Self {
            context,
            page,
            announcer: Announcer::default(),
            dialogs: crate::dialogs::DesktopDialogs,
            output: Box::new(crate::live_player::DeviceLiveOutput),
            time: 0.0,
            disabled: false,
            drawn: Default::default(),
        };
        alone.frame(vec![]);
        alone
    }

    fn frame(&mut self, events: Vec<Event>) -> Outcome {
        self.frame_in_a_window(events, true)
    }

    fn frame_in_a_window(&mut self, events: Vec<Event>, focused: bool) -> Outcome {
        self.time += 0.1;
        let mut outcome = None;
        let Self {
            context,
            page,
            announcer,
            dialogs,
            output,
            time,
            disabled,
            drawn,
        } = self;
        *drawn = crate::headless_frame::run(
            context,
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))),
                time: Some(*time),
                events,
                focused,
                ..Default::default()
            },
            |ui| {
                crate::fingers::begin_frame(ui.ctx());
                if *disabled {
                    ui.disable();
                }
                crate::controls::begin_frame(ui.ctx(), 1);
                outcome = Some(page.show(
                    ui,
                    Surroundings {
                        tempo: 120.0,
                        dialogs,
                        announcer,
                        behind_a_popup: false,
                        output: output.as_mut(),
                    },
                ));
                announcer.end_frame(ui.ctx());
            },
        );
        outcome.expect("the view was drawn")
    }

    /// The slots of the hits a take would be given.
    fn hits(&mut self, events: Vec<Event>) -> Vec<u8> {
        self.frame(events).hits.iter().map(|hit| hit.slot).collect()
    }

    /// A control's node and its middle.
    fn control(&mut self, name: &str) -> (egui::accesskit::NodeId, Pos2) {
        self.context.enable_accesskit();
        self.frame(vec![]);
        let update = self.drawn.platform_output.accesskit_update.as_ref();
        let nodes = &update.unwrap().nodes;
        let (id, node) = nodes
            .iter()
            .find(|(_, node)| node.label() == Some(name))
            .unwrap_or_else(|| panic!("no control named {name:?}"));
        let bounds = node.bounds().unwrap();
        let middle = Pos2::new(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        (*id, middle)
    }

    fn middle_of(&self, slot: usize) -> Pos2 {
        let pads = self
            .context
            .read_response(self.page.widget_id.unwrap())
            .unwrap();
        pad_rect(pads.rect, slot).center()
    }
}

fn key(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn button(position: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_letter_held_strikes_once_and_a_tap_within_one_frame_strikes() {
    let mut alone = Alone::new();
    assert_eq!(alone.hits(vec![key(Key::A, true)]), [4]);
    // egui marks what the keyboard repeats while the key is down.
    assert!(alone.hits(vec![key(Key::A, true)]).is_empty());
    assert_eq!(alone.page.onsets(SIXTEENTH * 3), 1);
    alone.frame(vec![key(Key::A, false)]);
    assert_eq!(alone.hits(vec![key(Key::Z, true), key(Key::Z, false)]), [0]);
    assert_eq!(alone.page.onsets(SIXTEENTH * 3), 1);
}

#[test]
fn a_second_press_within_one_frame_is_a_second_strike() {
    let mut alone = Alone::new();
    alone.frame(vec![key(Key::C, true), key(Key::C, false)]);
    let one = alone.page.pull(64)[0];
    let taps = vec![
        key(Key::Z, true),
        key(Key::Z, false),
        key(Key::Z, true),
        key(Key::X, true),
    ];
    assert_eq!(alone.hits(taps), [0, 0, 1]);
    let all_three = alone.page.pull(1)[0];
    assert!(all_three > one * 1.9, "{all_three} against {one} of one");
}

#[test]
fn letting_go_ends_the_repeats_and_never_the_sound() {
    let mut alone = Alone::new();
    alone.page.repeat = true;
    let mut long = DrumPad::new(vec![0.5; SIXTEENTH / 2], 48_000);
    long.envelope.release_seconds = 0.0;
    alone.page.kit.pads[1] = Some(KitPad::new(long));
    alone.frame(vec![key(Key::Z, true)]);
    assert_eq!(alone.page.onsets(SIXTEENTH * 2 + 1), 3);
    alone.frame(vec![key(Key::Z, false)]);
    assert_eq!(alone.page.onsets(SIXTEENTH * 2), 0);

    alone.page.repeat = false;
    alone.frame(vec![key(Key::X, true)]);
    alone.page.pull(100);
    alone.frame(vec![key(Key::X, false)]);
    assert!(alone.page.pull(100).iter().all(|sample| *sample > 0.1));
}

#[test]
fn what_a_letter_and_a_device_hold_is_let_go_with_the_window_and_the_roll_ends() {
    let mut alone = Alone::new();
    alone.page.repeat = true;
    alone.page.midi_input(2, true, 90);
    alone.frame(vec![key(Key::Z, true)]);
    assert_eq!(alone.page.holds.held(), 0b101);
    alone.frame_in_a_window(vec![], false);
    assert_eq!(alone.page.holds.held(), 0);
    assert_eq!(alone.page.onsets(SIXTEENTH * 3), 0, "the roll ended");
    // The key is still down as the window comes back, and says so by repeating.
    assert!(alone.hits(vec![key(Key::Z, true)]).is_empty());
    assert_eq!(alone.page.onsets(SIXTEENTH * 3), 0);
}

#[test]
fn a_pad_two_sources_hold_is_struck_once_and_rolls_until_both_let_go() {
    let mut alone = Alone::new();
    alone.page.repeat = true;
    alone.frame(vec![key(Key::Z, true)]);
    alone.page.midi_input(0, true, 90);
    alone.frame(vec![]);
    assert_eq!(alone.page.onsets(1), 1);
    alone.frame(vec![key(Key::Z, false)]);
    assert_eq!(alone.page.onsets(SIXTEENTH * 2), 2, "the device holds it");
    alone.page.midi_input(0, false, 0);
    alone.frame(vec![]);
    assert_eq!(alone.page.onsets(SIXTEENTH * 2), 0);
}

#[test]
fn a_device_sounds_and_a_take_is_not_given_its_strikes_twice() {
    let mut alone = Alone::new();
    alone.page.midi_input(3, true, 127);
    alone.page.midi_input(3, false, 0);
    assert!(alone.hits(vec![]).is_empty());
    assert_eq!(alone.page.onsets(10), 1, "a tap between two frames sounds");
    assert_eq!(alone.page.chosen(), 3);
}

#[test]
fn the_pointer_plays_a_pad_and_each_one_it_slides_onto() {
    let mut alone = Alone::new();
    let (first, second) = (alone.middle_of(5), alone.middle_of(6));
    alone.frame(vec![Event::PointerMoved(first)]);
    assert_eq!(alone.hits(vec![button(first, true)]), [5]);
    assert_eq!(alone.hits(vec![Event::PointerMoved(second)]), [6]);
    assert!(alone.hits(vec![button(second, false)]).is_empty());
    assert_eq!(alone.page.holds.held(), 0);
    assert_eq!(
        alone.hits(vec![
            Event::PointerMoved(first),
            button(first, true),
            button(first, false)
        ]),
        [5],
        "down and up within one frame"
    );
    assert_eq!(
        alone.context.memory(|memory| memory.focused()),
        alone.page.widget_id,
        "the cursor's keys go on from the pad pressed"
    );
}

#[test]
fn a_pad_silenced_under_the_pointer_waits_for_a_new_press() {
    let mut alone = Alone::new();
    let middle = alone.middle_of(5);
    alone.frame(vec![Event::PointerMoved(middle), button(middle, true)]);
    let said = alone.frame(vec![key(Key::Escape, true)]).said;
    assert_eq!(said.as_deref(), Some("All pads silenced."));
    alone.frame(vec![key(Key::Escape, false)]);
    assert!(alone.hits(vec![]).is_empty());
    assert_eq!(alone.page.holds.held(), 0);
    alone.frame(vec![button(middle, false)]);
    assert_eq!(alone.hits(vec![button(middle, true)]), [5]);
}

#[test]
fn a_device_that_cannot_sound_says_so_and_strikes_nothing_late() {
    let mut alone = Alone::new();
    alone.page.kit.gain = 2.0;
    let said = alone.frame(vec![key(Key::Z, true)]).said.unwrap();
    assert!(
        said.starts_with("Could not start the pads' audio: "),
        "{said}"
    );
    alone.page.kit.gain = 1.0;
    let outcome = alone.frame(vec![]);
    assert!(outcome.said.is_none() && outcome.hits.is_empty());
    assert!(!alone.page.is_sounding());
}

#[test]
fn an_assistive_technologys_press_strikes_the_chosen_pad_once() {
    let mut alone = Alone::new();
    alone.page.repeat = true;
    alone.page.choose(9);
    let press = Event::AccessKitActionRequest(accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: alone.page.widget_id.unwrap().accesskit_id(),
        data: None,
    });
    assert_eq!(alone.hits(vec![press]), [9]);
    assert_eq!(alone.page.onsets(SIXTEENTH * 3), 1);
}

fn finger(alone: &Alone, finger: i32, phase: FingerPhase, at: Pos2) {
    crate::fingers::feed(&alone.context).finger(finger, phase, at);
}

#[test]
fn every_finger_strikes_its_pad_and_two_on_one_pad_play_a_roll() {
    let mut alone = Alone::new();
    let [first, second] = [5, 10].map(|slot| alone.middle_of(slot));
    finger(&alone, 1, FingerPhase::Pressed, first);
    finger(&alone, 2, FingerPhase::Pressed, second);
    assert_eq!(alone.hits(vec![]), [5, 10]);
    assert_eq!(alone.page.holds.held(), 1 << 5 | 1 << 10);
    // The second finger's whole tap between two frames, and its next, while the first stays.
    for _ in 0..2 {
        finger(&alone, 3, FingerPhase::Pressed, first);
        finger(&alone, 3, FingerPhase::Lifted, first);
    }
    assert_eq!(alone.hits(vec![]), [5, 5]);
    assert_eq!(alone.page.holds.held(), 1 << 5 | 1 << 10);
    finger(&alone, 2, FingerPhase::Moved, alone.middle_of(11));
    assert_eq!(alone.hits(vec![]), [11], "a slide strikes the next pad");
    assert_eq!((alone.page.selected, alone.page.cursor_slot), (11, 11));
    finger(&alone, 1, FingerPhase::Moved, first + vec2(1.0, 1.0));
    alone.hits(vec![]);
    assert_eq!(alone.page.cursor_slot, 11, "one that stays on its pad");
    finger(&alone, 1, FingerPhase::Lifted, first);
    finger(&alone, 2, FingerPhase::Cancelled, second);
    assert!(alone.hits(vec![]).is_empty());
    assert_eq!(alone.page.holds.held(), 0);
}

#[test]
fn two_quick_taps_play_and_do_not_open_the_pads_page_and_the_pointer_strikes_nothing_more() {
    let mut alone = Alone::new();
    let at = alone.middle_of(5);
    for _ in 0..2 {
        finger(&alone, 1, FingerPhase::Pressed, at);
        assert_eq!(
            alone.hits(vec![Event::PointerMoved(at), button(at, true)]),
            [5]
        );
        finger(&alone, 1, FingerPhase::Lifted, at);
        assert!(alone.hits(vec![button(at, false)]).is_empty());
    }
    assert!(alone.page.page == Page::Play);
    assert_eq!(alone.page.selected, 5);
}

#[test]
fn a_finger_silenced_or_come_from_elsewhere_strikes_nothing_until_it_lifts() {
    let mut alone = Alone::new();
    let at = alone.middle_of(5);
    finger(&alone, 1, FingerPhase::Pressed, at);
    assert_eq!(alone.hits(vec![]), [5]);
    alone.page.silence();
    finger(&alone, 1, FingerPhase::Moved, alone.middle_of(6));
    assert!(alone.hits(vec![]).is_empty());
    finger(&alone, 2, FingerPhase::Pressed, Pos2::new(2.0, 890.0));
    finger(&alone, 2, FingerPhase::Moved, at);
    assert!(alone.hits(vec![]).is_empty());
    // One held as a question opens slides behind it, and on once it is answered.
    finger(&alone, 3, FingerPhase::Pressed, at);
    assert_eq!(alone.hits(vec![]), [5]);
    for (disabled, slot) in [(true, 6), (false, 7)] {
        alone.disabled = disabled;
        finger(&alone, 3, FingerPhase::Moved, alone.middle_of(slot));
        assert!(alone.hits(vec![]).is_empty());
    }
}

#[test]
fn silence_all_answers_a_second_finger() {
    let mut alone = Alone::new();
    finger(&alone, 1, FingerPhase::Pressed, alone.middle_of(5));
    assert_eq!(alone.hits(vec![]), [5]);
    let button = alone.control(speech::SILENCE_ALL).1;
    finger(&alone, 2, FingerPhase::Pressed, button);
    finger(&alone, 2, FingerPhase::Lifted, button);
    assert!(alone.hits(vec![]).is_empty());
    finger(&alone, 1, FingerPhase::Moved, alone.middle_of(6));
    assert!(alone.hits(vec![]).is_empty(), "the held finger was let go");
}

#[test]
fn a_finger_between_two_pads_holds_neither_and_strikes_the_one_it_comes_back_to() {
    let mut alone = Alone::new();
    let [five, six] = [5, 6].map(|slot| alone.middle_of(slot));
    finger(&alone, 1, FingerPhase::Pressed, five);
    assert_eq!(alone.hits(vec![]), [5]);
    for aside in [five + (six - five) / 2.0, Pos2::new(2.0, 2.0)] {
        finger(&alone, 1, FingerPhase::Moved, aside);
        assert!(alone.hits(vec![]).is_empty());
        assert_eq!(alone.page.holds.held(), 0, "at {aside}");
        finger(&alone, 1, FingerPhase::Moved, five);
        assert_eq!(alone.hits(vec![]), [5]);
    }
}

#[test]
fn a_finger_sliding_as_a_pad_is_cleared_leaves_the_edit_on_its_pad() {
    let mut alone = Alone::new();
    finger(&alone, 1, FingerPhase::Pressed, alone.middle_of(0));
    assert_eq!(alone.hits(vec![]), [0]);
    alone.page.page = Page::Edit;
    let clear = alone.control("Clear pad").0;
    assert!(alone.page.kit.pads[0].is_some() && alone.page.kit.pads[1].is_some());
    finger(&alone, 1, FingerPhase::Moved, alone.middle_of(1));
    alone.frame(vec![Event::AccessKitActionRequest(
        egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: clear,
            data: None,
        },
    )]);
    assert!(alone.page.kit.pads[0].is_none(), "the pad it was asked for");
    assert!(alone.page.kit.pads[1].is_some());
}
