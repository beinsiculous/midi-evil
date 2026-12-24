//! What a device left moved and the view put back, in the sound and in the take; and a page left
//! between two frames.

use super::*;
use evil_project::{InstrumentSource, Track};

const PEDAL_DOWN: [u8; 3] = [0xb0, 64, 127];
const BENT: [u8; 3] = [0xe0, 0, 96];
/// Of a take: 480 ticks a beat at 120 beats a minute.
const TICKS_A_SECOND: f64 = 960.0;

/// Events of one kind, each its tick and its value.
type Events = Vec<(u64, i16)>;

/// The pedal's events and the bend's in a take.
fn moved_in(track: &Track) -> (Events, Events) {
    let pedal = track.controllers.iter();
    let pedal = pedal.filter(|event| event.controller == 64);
    let bends = track.pitch_bends.iter();
    (
        pedal
            .map(|event| (event.tick, i16::from(event.value)))
            .collect(),
        bends.map(|bend| (bend.tick, bend.value)).collect(),
    )
}

/// A take in which the device put its pedal down in the first second and bent, a letter struck
/// besides so that an instrument plays.
fn left_moved_in_a_take() -> (Harness, ScriptedLive, ScriptedMidi, Instant) {
    let (mut harness, live, midi) = with_a_device();
    let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
    let one = started_at + Duration::from_secs(1);
    midi.send_at("a", &PEDAL_DOWN, one);
    midi.send_at("a", &BENT, one);
    midi.send_at("a", &[0x90, 60, 80], one);
    settle(&mut harness);
    assert!(live.0.borrow().sustain && live.0.borrow().bend > 0.4);
    (harness, live, midi, started_at)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    TheDeviceGone,
    AllSoundOff,
    AllNotesOff,
    Escape,
    TheButton,
    TheFocusLost,
    ThePageLeft,
    TheSustainSwitch,
    TheWheelsCenter,
    TheWheelsKeys,
    ThePointerLettingGo,
    TheInstrumentFailing,
    TheInstrumentAsleep,
    ThePatchGone,
    AnotherSoundUnderTheSameName,
}

impl Cause {
    /// Which of the pedal and the bend it puts back.
    fn puts_back(self) -> (bool, bool) {
        match self {
            Self::TheDeviceGone
            | Self::AllSoundOff
            | Self::AllNotesOff
            | Self::TheSustainSwitch => (true, false),
            Self::TheWheelsCenter | Self::TheWheelsKeys | Self::ThePointerLettingGo => {
                (false, true)
            }
            _ => (true, true),
        }
    }

    /// Brings it about, and gives its time where it carries one of its own.
    fn come(
        self,
        harness: &mut Harness,
        live: &ScriptedLive,
        midi: &ScriptedMidi,
        three: Instant,
    ) -> Option<Instant> {
        match self {
            Self::TheDeviceGone => midi.set_ports(vec![]),
            Self::AllSoundOff => midi.send_at("a", &[0xb0, 120, 0], three),
            Self::AllNotesOff => midi.send_at("a", &[0xb0, 123, 0], three),
            Self::Escape => harness.run(vec![plain(Key::Escape)]),
            Self::TheButton => harness.click("All notes off"),
            Self::TheFocusLost => unfocused_frame(harness),
            Self::ThePageLeft => live.0.borrow_mut().left_at = Some(three),
            Self::TheSustainSwitch => harness.click("Sustain"),
            Self::TheWheelsCenter => harness.click("Center pitch bend"),
            Self::TheWheelsKeys => {
                focus(harness, "Pitch bend");
                // Half of the wheel's way, in tenths.
                for _ in 0..5 {
                    harness.key(plain(Key::PageDown));
                }
            }
            Self::ThePointerLettingGo => {
                let position = up_the_wheel(harness);
                harness.run_holding(vec![
                    egui::Event::PointerMoved(position),
                    pointer(position, true),
                ]);
                harness.run_holding(vec![pointer(position, false)]);
            }
            Self::TheInstrumentFailing => {
                live.0.borrow_mut().state = Some(LiveState::Failed("it stopped".to_owned()));
            }
            Self::TheInstrumentAsleep => {
                live.0.borrow_mut().state = Some(LiveState::Suspended);
            }
            Self::ThePatchGone => {
                harness.app.keyboard_binding = None;
                harness.app.project.instruments[0].source = InstrumentSource::Synth {
                    patch: "gone.json".into(),
                };
            }
            Self::AnotherSoundUnderTheSameName => harness.app.keyboard_binding = None,
        }
        matches!(
            self,
            Self::AllSoundOff | Self::AllNotesOff | Self::ThePageLeft
        )
        .then_some(three)
    }
}

/// The take is given the reset of what this puts back, once, and when it did.
fn expect_the_resets_of(cause: Cause) {
    let (mut harness, live, midi, started_at) = left_moved_in_a_take();
    let ticks = |at: Instant| (at - started_at).as_secs_f64() * TICKS_A_SECOND;
    let before = Instant::now();
    let own_time = cause.come(
        &mut harness,
        &live,
        &midi,
        started_at + Duration::from_secs(3),
    );
    settle(&mut harness);
    let after = Instant::now();
    assert_eq!(harness.app.view(), View::Keyboard, "{cause:?}");
    let (pedal_back, bend_back) = cause.puts_back();
    assert_eq!(harness.app.keyboard.sustain(), !pedal_back, "{cause:?}");
    assert_eq!(harness.app.keyboard.bend() == 0.0, bend_back, "{cause:?}");
    settle(&mut harness);
    harness.app.finish_recording();
    let (pedal, bends) = moved_in(&harness.app.project.tracks[0]);
    let expect = |events: &[(u64, i16)], first: (u64, i16), put_back: bool| {
        assert_eq!(events[0], first, "{cause:?}");
        let resets = &events[1..];
        assert_eq!(resets.len(), usize::from(put_back), "{cause:?}: {events:?}");
        for &(tick, value) in resets {
            assert_eq!(value, 0, "{cause:?}");
            let earliest = ticks(own_time.unwrap_or(before)) - 2.0;
            let latest = ticks(own_time.unwrap_or(after)) + 2.0;
            assert!(
                (earliest..=latest).contains(&(tick as f64)),
                "{cause:?}: at {tick}, not from {earliest} to {latest}"
            );
        }
    };
    expect(&pedal, (960, 127), pedal_back);
    expect(&bends, (960, 4096), bend_back);
}

macro_rules! each_cause {
    ($($name:ident: $cause:ident,)*) => {
        mod what_is_put_back_is_in_the_take_once_by {
            use super::*;
            $(
                #[test]
                fn $name() {
                    expect_the_resets_of(Cause::$cause);
                }
            )*
        }
    };
}

each_cause! {
    the_device_gone: TheDeviceGone,
    all_sound_off: AllSoundOff,
    all_notes_off: AllNotesOff,
    escape: Escape,
    the_button: TheButton,
    the_focus_lost: TheFocusLost,
    the_page_left: ThePageLeft,
    the_sustain_switch: TheSustainSwitch,
    the_wheels_center: TheWheelsCenter,
    the_wheels_keys: TheWheelsKeys,
    the_pointer_letting_go: ThePointerLettingGo,
    the_instrument_failing: TheInstrumentFailing,
    the_instrument_asleep: TheInstrumentAsleep,
    the_patch_gone: ThePatchGone,
    another_sound_under_the_same_name: AnotherSoundUnderTheSameName,
}

#[test]
fn a_pedal_and_a_wheel_the_device_puts_back_itself_are_in_the_take_once() {
    let (mut harness, _, midi, started_at) = left_moved_in_a_take();
    let three = started_at + Duration::from_secs(3);
    midi.send_at("a", &[0xb0, 64, 0], three);
    midi.send_at("a", &[0xe0, 0, 64], three);
    settle(&mut harness);
    harness.app.finish_recording();
    let (pedal, bends) = moved_in(&harness.app.project.tracks[0]);
    assert_eq!(pedal, [(960, 127), (2880, 0)]);
    assert_eq!(bends, [(960, 4096), (2880, 0)]);
}

#[test]
fn what_the_view_alone_moves_and_puts_back_is_in_no_take() {
    let (mut harness, _) = shown_in(View::Keyboard);
    begin_a_take(&mut harness, Duration::from_secs(8));
    harness.click("Sustain");
    focus(&mut harness, "Pitch bend");
    harness.run(vec![plain(Key::PageUp)]);
    assert!(harness.app.keyboard.sustain() && harness.app.keyboard.bend() > 0.0);
    harness.run(vec![plain(Key::Escape)]);
    settle(&mut harness);
    assert!(harness.app.keyboard.is_still());
    harness.app.finish_recording();
    let (pedal, bends) = moved_in(&harness.app.project.tracks[0]);
    assert_eq!((pedal, bends), (vec![], vec![]));
}

#[test]
fn a_view_left_with_the_pedal_down_gives_the_take_nothing() {
    let (mut harness, _, midi, started_at) = left_moved_in_a_take();
    harness.app.select_view(View::Notes);
    settle(&mut harness);
    assert!(harness.app.keyboard.is_still());
    // The device's own release, heard where no keyboard is shown, is the take's next word.
    midi.send_at("a", &[0xb0, 64, 0], started_at + Duration::from_secs(5));
    settle(&mut harness);
    harness.app.finish_recording();
    let (pedal, bends) = moved_in(&harness.app.project.tracks[0]);
    assert_eq!(pedal, [(960, 127), (4800, 0)]);
    assert_eq!(bends, [(960, 4096)]);
}

/// The device's notes end live as it goes, so in the take its pedal does not hold them on.
#[test]
fn the_views_own_sustain_stays_on_and_the_takes_pedal_comes_up_as_the_device_goes() {
    type Goes = fn(&ScriptedMidi, Instant);
    let ways: [Goes; 3] = [
        |midi, _| midi.set_ports(vec![]),
        |midi, at| midi.send_at("a", &[0xb0, 120, 0], at),
        |midi, at| midi.send_at("a", &[0xb0, 123, 0], at),
    ];
    for goes in ways {
        let (mut harness, live, midi) = with_a_device();
        let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
        let at = |seconds| started_at + Duration::from_secs(seconds);
        let ticks = |at: Instant| (at - started_at).as_secs_f64() * TICKS_A_SECOND;
        harness.click("Sustain");
        midi.send_at("a", &PEDAL_DOWN, at(1));
        midi.send_at("a", &[0x90, 60, 80], at(1));
        midi.send_at("a", &[0x80, 60, 0], at(2));
        settle(&mut harness);
        live.take_notes();
        goes(&midi, at(3));
        settle(&mut harness);
        assert_eq!(live.take_notes(), [NoteEvent::ReleaseSustained(60)]);
        assert!(harness.app.keyboard.sustain() && live.0.borrow().sustain);
        let gone_by = Instant::now();
        harness.click("Sustain");
        settle(&mut harness);
        harness.app.finish_recording();
        let (pedal, _) = moved_in(&harness.app.project.tracks[0]);
        assert_eq!(pedal.len(), 2, "{pedal:?}");
        assert_eq!((pedal[0], pedal[1].1), ((960, 127), 0));
        assert!(pedal[1].0 as f64 <= ticks(gone_by) + 2.0, "{pedal:?}");
    }
}

#[test]
fn letters_played_after_the_device_went_are_under_no_pedal_in_the_exported_file() {
    let (mut harness, _, midi, _) = left_moved_in_a_take();
    midi.set_ports(vec![]);
    settle(&mut harness);
    harness.run_holding(vec![plain(Key::S)]);
    harness.run(vec![release(Key::S)]);
    harness.app.finish_recording();
    let project = &harness.app.project;
    let exported = evil_exports::export_native_project(project, harness.app.patch_base()).unwrap();
    let read = evil_imports::import_midi(&exported.data).unwrap();
    let track = read
        .tracks
        .iter()
        .find(|track| !track.notes.is_empty())
        .unwrap();
    let letter = track.notes.iter().find(|note| note.note == 50).unwrap();
    let pedal: Vec<_> = track
        .controllers
        .iter()
        .filter(|event| event.controller == 64)
        .collect();
    let last = pedal.last().unwrap();
    assert_eq!((pedal.len(), last.value), (2, 0), "{pedal:?}");
    assert!(last.tick <= letter.start_tick, "{last:?} {letter:?}");
}

#[test]
fn a_page_left_and_come_back_to_between_two_frames_is_silenced_at_the_leaving() {
    let (mut harness, live, midi) = with_a_device();
    let started_at = begin_a_take(&mut harness, Duration::from_secs(8));
    let at = |seconds| started_at + Duration::from_secs(seconds);
    harness.click("Sustain");
    midi.send_at("a", &[0x90, 60, 80], at(1));
    settle(&mut harness);
    live.take_notes();
    // What the device plays after the leaving, and before the frame that hears of it, is heard.
    midi.send_at("a", &[0x90, 62, 80], at(2));
    live.0.borrow_mut().left_at = Some(at(3));
    midi.send_at("a", &PEDAL_DOWN, at(4));
    midi.send_at("a", &[0x90, 64, 80], at(4));
    settle(&mut harness);
    assert_eq!(
        live.take_notes(),
        [
            NoteEvent::On(62, 80),
            NoteEvent::Panic,
            NoteEvent::On(64, 80)
        ]
    );
    assert!(live.0.borrow().sustain, "the device's, after it");
    assert!(harness.app.keyboard.holds(64));
    assert!(!harness.app.keyboard.holds(60) && !harness.app.keyboard.holds(62));
    midi.send_at("a", &[0x80, 64, 0], at(5));
    midi.send_at("a", &[0xb0, 64, 0], at(5));
    settle(&mut harness);
    harness.app.finish_recording();
    let notes = harness.notes(0);
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert_lasts(&notes[0], 1, 3);
    assert_lasts(&notes[1], 2, 3);
    assert_lasts(&notes[2], 4, 5);
    let (pedal, _) = moved_in(&harness.app.project.tracks[0]);
    assert_eq!(pedal, [(3840, 127), (4800, 0)]);
}

#[test]
fn a_leaving_the_frame_sees_as_well_silences_once() {
    let (mut harness, live, midi) = with_a_device();
    midi.send("a", &[0x90, 60, 80]);
    settle(&mut harness);
    live.take_notes();
    live.0.borrow_mut().left_at = Some(Instant::now());
    for _ in 0..3 {
        unfocused_frame(&mut harness);
    }
    assert_eq!(live.take_notes(), [NoteEvent::Panic]);
    // The next one is another.
    settle(&mut harness);
    unfocused_frame(&mut harness);
    assert_eq!(live.take_notes(), [NoteEvent::Panic]);
}

#[test]
fn a_page_left_under_the_pointer_on_the_wheel_centers_it_until_it_lets_go() {
    let (mut harness, live) = shown_in(View::Keyboard);
    harness.run_holding(vec![plain(Key::A)]);
    let position = up_the_wheel(&harness);
    harness.run_holding(vec![
        egui::Event::PointerMoved(position),
        pointer(position, true),
    ]);
    assert!(live.0.borrow().bend > 0.5);
    live.0.borrow_mut().left_at = Some(Instant::now());
    for _ in 0..3 {
        harness.run_holding(vec![]);
        assert_eq!(live.0.borrow().bend, 0.0);
    }
}

#[test]
fn a_page_left_while_no_keyboard_is_shown_is_forgotten() {
    let (mut harness, live, midi) = with_a_device();
    harness.app.select_view(View::Notes);
    settle(&mut harness);
    live.0.borrow_mut().left_at = Some(Instant::now());
    settle(&mut harness);
    assert_eq!(live.0.borrow().left_at, None);
    harness.app.select_view(View::Keyboard);
    settle(&mut harness);
    midi.send("a", &[0x90, 60, 80]);
    settle(&mut harness);
    assert_eq!(live.take_notes(), [NoteEvent::On(60, 80)]);
}
