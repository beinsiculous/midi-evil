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
        } = self;
        let _ = crate::headless_frame::run(
            context,
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0))),
                time: Some(*time),
                events,
                focused,
                ..Default::default()
            },
            |ui| {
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
