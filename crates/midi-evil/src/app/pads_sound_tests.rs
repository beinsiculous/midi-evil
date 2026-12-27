//! The Pads view over a player that comes up by itself, takes a while over it and may fail, be
//! refused a bank or be put to sleep, as the browser's is: what a person is told, what is struck,
//! and what a take is given.

use std::{cell::RefCell, rc::Rc, time::Duration};

use evil_beats::{DrumKit, PadInput};
use evil_synth::{LiveControls, Patch};
use web_time::Instant;

use super::test_harness::*;
use super::*;
use crate::beats::tests::clicks;
use crate::live_output::{
    LiveInstrument, LiveOutput, LivePads, LiveRefusal, LiveState, PadStrike, RepeatHit,
};
use crate::midi_input::scripted::{ScriptedMidi, port};
use crate::midi_ports::MidiStanding;
use egui::Key;

#[derive(Default)]
struct Played {
    starts: usize,
    state: Option<LiveState>,
    refused_change: Option<LiveRefusal>,
    left_at: Option<Instant>,
    strikes: Vec<usize>,
    held: u16,
    silences: usize,
    /// Repeats the player has told of, and those it would only be told of later.
    told: Vec<RepeatHit>,
    due: Vec<RepeatHit>,
}

#[derive(Clone, Default)]
struct ScriptedPads(Rc<RefCell<Played>>);

impl ScriptedPads {
    fn say(&self, state: LiveState) {
        self.0.borrow_mut().state = Some(state);
    }

    fn take_strikes(&self) -> Vec<usize> {
        std::mem::take(&mut self.0.borrow_mut().strikes)
    }
}

impl LiveOutput for ScriptedPads {
    fn starts_with_the_view(&self) -> bool {
        true
    }

    fn take_leaving(&mut self) -> Option<Instant> {
        self.0.borrow_mut().left_at.take()
    }

    fn start(
        &mut self,
        _patch: &Patch,
        _controls: &LiveControls,
    ) -> Result<Box<dyn LiveInstrument>, String> {
        Err("this script plays no keyboard".to_owned())
    }

    fn start_pads(&mut self, _kit: &DrumKit) -> Result<Box<dyn LivePads>, String> {
        self.0.borrow_mut().starts += 1;
        Ok(Box::new(self.clone()))
    }
}

impl LivePads for ScriptedPads {
    fn state(&self) -> LiveState {
        self.0.borrow().state.clone().unwrap_or(LiveState::Ready)
    }

    fn take_refused_change(&mut self) -> Option<LiveRefusal> {
        self.0.borrow_mut().refused_change.take()
    }

    fn update(&mut self, _kit: &DrumKit) -> Result<(), String> {
        Ok(())
    }

    fn play(&mut self, strikes: &[PadStrike], then: PadInput) {
        let mut played = self.0.borrow_mut();
        played
            .strikes
            .extend(strikes.iter().map(|strike| strike.slot));
        played.held = then.held;
    }

    fn repeated_hits(&mut self) -> Vec<RepeatHit> {
        std::mem::take(&mut self.0.borrow_mut().told)
    }

    fn finish_the_take(&mut self) -> Vec<RepeatHit> {
        let mut hits = self.repeated_hits();
        hits.append(&mut self.0.borrow_mut().due);
        hits
    }

    fn silence(&mut self) {
        let mut played = self.0.borrow_mut();
        played.silences += 1;
        played.held = 0;
    }
}

fn shown() -> (Harness, ScriptedPads) {
    let mut project = project_with(&[&[]]);
    let instrument = project
        .add_instrument(Instrument::drum_kit("Drums", "maxwell"))
        .unwrap();
    project.tracks[0].instrument = instrument;
    let mut harness = Harness::new(project);
    let pads = ScriptedPads::default();
    harness.app.live_output = Box::new(pads.clone());
    harness.app.select_view(View::Pads);
    harness.run(vec![]);
    *harness.app.beats.kit() = clicks();
    harness.run(vec![]);
    (harness, pads)
}

fn said(harness: &mut Harness, events: Vec<egui::Event>) -> Vec<String> {
    harness.run(events);
    harness.announcements()
}

#[test]
fn a_pad_pressed_while_the_player_loads_strikes_nothing_then_or_later() {
    let (mut harness, pads) = shown();
    assert_eq!(pads.0.borrow().starts, 1, "it starts with the view");
    pads.say(LiveState::Loading);
    begin_a_take(&mut harness, Duration::from_secs(2));
    harness.run_holding(vec![plain(Key::Z)]);
    let loading = harness.announcements();
    assert_eq!(loading.last().unwrap(), "Pads sound is loading.");
    pads.say(LiveState::Ready);
    let ready = said(&mut harness, vec![]);
    assert_eq!(ready.last().unwrap(), "Pads sound is ready.");
    assert_eq!(pads.take_strikes(), [0; 0]);
    assert_eq!(
        pads.0.borrow().held,
        0,
        "the key still down strikes nothing"
    );
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 0);
    harness.run(vec![release(Key::Z)]);
    harness.run(vec![plain(Key::Z)]);
    assert_eq!(pads.take_strikes(), [0]);
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 1);
}

#[test]
fn a_player_that_ended_says_why_at_each_press_and_starts_again_only_at_retry() {
    const WHY: &str = "Could not start the pads' audio: it stopped";
    let (mut harness, pads) = shown();
    pads.say(LiveState::Failed("it stopped".to_owned()));
    assert_eq!(said(&mut harness, vec![]).last().unwrap(), WHY);
    harness.run(vec![release(Key::Z)]);
    assert_eq!(said(&mut harness, vec![plain(Key::Z)]).last().unwrap(), WHY);
    harness.app.select_view(View::Mixer);
    harness.run(vec![]);
    harness.app.select_view(View::Pads);
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(pads.0.borrow().starts, 1);
    pads.say(LiveState::Loading);
    harness.click("Retry instrument");
    assert_eq!(
        harness.announcements().last().unwrap(),
        "Pads sound is loading."
    );
    harness.run(vec![]);
    assert_eq!(pads.0.borrow().starts, 2);
    assert_eq!(harness.focused(), harness.app.beats.widget_id);
    pads.say(LiveState::Ready);
    let ready = said(&mut harness, vec![]);
    assert_eq!(ready.last().unwrap(), "Pads sound is ready.");
}

#[test]
fn a_bank_the_player_refuses_is_said_and_a_refused_change_once() {
    let (mut harness, pads) = shown();
    pads.0.borrow_mut().refused_change = Some(LiveRefusal::SamplesTooLarge);
    let large = "This bank's samples are too large to play from the pads here. It still plays in \
                 the song.";
    assert_eq!(said(&mut harness, vec![]).last().unwrap(), large);
    pads.0.borrow_mut().refused_change = Some(LiveRefusal::Because("no room".to_owned()));
    let said_then = said(&mut harness, vec![]);
    assert_eq!(
        said_then.last().unwrap(),
        "Could not update the pads' audio: no room"
    );
    harness.run(vec![plain(Key::Z)]);
    assert_eq!(pads.take_strikes(), [0], "the pads go on as they were");
}

fn a_repeat(at: Instant) -> RepeatHit {
    RepeatHit {
        slot: 0,
        velocity: 90,
        at,
    }
}

#[test]
fn a_take_that_ends_is_given_the_repeats_due_and_none_from_before_it_began() {
    let (mut harness, pads) = shown();
    let began = begin_a_take(&mut harness, Duration::from_secs(2));
    pads.0.borrow_mut().told = vec![
        a_repeat(began - Duration::from_millis(50)),
        a_repeat(began + Duration::from_millis(500)),
    ];
    harness.run(vec![]);
    pads.0.borrow_mut().told = vec![a_repeat(began + Duration::from_millis(1_000))];
    pads.0.borrow_mut().due = vec![a_repeat(began + Duration::from_millis(1_500))];
    harness.app.finish_recording();
    let starts: Vec<_> = harness
        .notes(0)
        .iter()
        .map(|note| (note.start_tick + 24) / 480)
        .collect();
    assert_eq!(starts, [1, 2, 3], "in halves of a second");
}

/// Crop, Normalize, a new bank: each lets the player go, and a roll's last repeats with it.
#[test]
fn a_command_during_a_roll_leaves_a_take_the_repeats_it_had() {
    let (mut harness, pads) = shown();
    let began = begin_a_take(&mut harness, Duration::from_secs(2));
    pads.0.borrow_mut().due = vec![a_repeat(began + Duration::from_millis(500))];
    harness.app.beats.stop();
    harness.app.finish_recording();
    assert_eq!(harness.notes(0).len(), 1);
}

#[test]
fn what_was_held_as_the_page_was_left_is_let_go_and_only_what_came_after_strikes() {
    let (mut harness, pads) = shown();
    let midi = ScriptedMidi::new(MidiStanding::Granted, MidiStanding::Granted);
    midi.set_ports(vec![port("a", "Keys")]);
    harness.read_midi_from(&midi);
    harness.run(vec![]);
    let list = harness.node("MIDI input port").0;
    harness.action(list, egui::accesskit::Action::Click, None);
    harness.run(vec![]);
    harness.click("Keys, MIDI input");
    harness.run(vec![]);
    harness.run(vec![]);
    harness.run_holding(vec![plain(Key::Z)]);
    assert_eq!((pads.take_strikes(), pads.0.borrow().held), (vec![0], 1));
    let left_at = Instant::now();
    midi.send_at("a", &[0x90, 37, 90], left_at - Duration::from_millis(5));
    midi.send_at("a", &[0x90, 38, 90], left_at + Duration::from_millis(5));
    pads.0.borrow_mut().left_at = Some(left_at);
    harness.run(vec![]);
    assert_eq!(pads.take_strikes(), [2]);
    assert_eq!(pads.0.borrow().held, 0b100);
}

#[test]
fn a_device_that_strikes_a_sleeping_player_is_told_what_wakes_it() {
    let (mut harness, pads) = shown();
    pads.say(LiveState::Suspended);
    harness.app.beats.midi_input(0, true, 90);
    let asleep = said(&mut harness, vec![]);
    assert_eq!(
        asleep.last().unwrap(),
        "Press any key to turn the sound on."
    );
    pads.say(LiveState::Ready);
    harness.run(vec![]);
    assert_eq!(pads.take_strikes(), [0; 0], "it does not strike late");
}
