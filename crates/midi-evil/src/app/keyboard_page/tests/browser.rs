//! The Keyboard view as the browser's build shows it, run natively: an instrument that starts with
//! the view and takes a while to come up, and a patch read out of a loaded file.

use super::super::super::files_elsewhere_tests::elsewhere;
use super::super::super::front_end_tests::{browser, spoken, spoken_holding};
use super::*;
use crate::files_elsewhere::{HeldFile, Inspected, LIVE_PATCH_LIMIT_BYTES, ReadAnswer};
use crate::platform::Platform;
use evil_project::{Instrument, InstrumentSource};

const LOADING: &str = "Keyboard sound is loading.";
const READY: &str = "Keyboard sound is ready.";
const TOO_LARGE: &str = "This sound's samples are too large to play from the keyboard here. It still plays in the song.";

/// An instrument that starts with the view, and is at first in `state`.
fn coming_up(harness: &mut Harness, state: LiveState) -> ScriptedLive {
    let live = ScriptedLive::default();
    live.0.borrow_mut().starts_with_the_view = true;
    live.0.borrow_mut().state = Some(state);
    harness.app.live_output = Box::new(live.clone());
    live
}

fn shown(state: LiveState) -> (Harness, ScriptedLive) {
    let mut harness = browser(project_with(&[&[]]));
    let live = coming_up(&mut harness, state);
    harness.app.select_view(View::Keyboard);
    settle(&mut harness);
    (harness, live)
}

fn come_to(live: &ScriptedLive, state: LiveState) {
    live.0.borrow_mut().state = Some(state);
}

/// Everything the page is told to say over these frames, the first given `events`.
fn heard_after(harness: &mut Harness, events: Vec<egui::Event>) -> Vec<String> {
    let mut heard: Vec<_> = spoken(harness, events).announcement.into_iter().collect();
    for _ in 0..4 {
        heard.extend(spoken(harness, vec![]).announcement);
    }
    heard
}

/// The same as a letter is struck, held for the frames and let go: a key pressed and let go within
/// one frame is not held in any.
fn heard_as_struck(harness: &mut Harness, key: Key) -> Vec<String> {
    let mut events = vec![plain(key)];
    let mut heard = Vec::new();
    for _ in 0..4 {
        heard.extend(spoken_holding(harness, std::mem::take(&mut events)).announcement);
    }
    let let_go = egui::Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    heard.extend(spoken_holding(harness, vec![let_go]).announcement);
    heard
}

fn drawn(harness: &Harness, text: &str) -> bool {
    harness
        .nodes()
        .iter()
        .any(|node| node.value() == Some(text) || node.label() == Some(text))
}

#[test]
fn a_note_struck_while_the_instrument_loads_is_neither_played_nor_recorded_and_it_is_said_once() {
    let (mut harness, live) = shown(LiveState::Loading);
    assert_eq!(live.0.borrow().starts, 1, "it starts with the view");
    begin_a_take(&mut harness, Duration::from_secs(4));
    assert_eq!(heard_after(&mut harness, vec![]), Vec::<String>::new());
    assert_eq!(heard_as_struck(&mut harness, Key::A), [LOADING]);
    assert!(drawn(&harness, LOADING));
    let sustain = harness.node("Sustain").0;
    let mut heard = heard_as_struck(&mut harness, Key::D);
    heard.extend(heard_after(&mut harness, vec![click(sustain)]));
    assert!(
        !heard.iter().any(|said| said.contains(LOADING)),
        "{heard:?}"
    );
    assert!(live.0.borrow().sustain, "a control goes on being sent");
    // A key still down as it comes up is not struck by that.
    harness.run_holding(vec![plain(Key::G)]);
    come_to(&live, LiveState::Ready);
    let heard: Vec<_> = (0..4)
        .filter_map(|_| spoken_holding(&mut harness, vec![]).announcement)
        .collect();
    assert_eq!(heard, [READY]);
    assert!(!drawn(&harness, LOADING));
    assert_eq!(live.take_notes(), []);
    harness.run_holding(vec![plain(Key::H)]);
    assert_eq!(live.take_notes(), [NoteEvent::On(57, 100)]);
    stop_with_space(&mut harness);
    let pitches: Vec<_> = harness.app.project.tracks[0]
        .notes
        .iter()
        .map(|note| note.pitch)
        .collect();
    assert_eq!(pitches, [57], "a take holds what was heard");
}

#[test]
fn a_failure_is_kept_until_retry_whatever_is_pressed_and_wherever_a_person_goes() {
    let (mut harness, live) = shown(LiveState::Loading);
    come_to(&live, LiveState::Failed("it did not load".to_owned()));
    let why = "Could not start keyboard audio: it did not load";
    assert_eq!(heard_after(&mut harness, vec![]), [why]);
    assert!(drawn(&harness, why));
    assert_eq!(heard_as_struck(&mut harness, Key::A), [why]);
    harness.app.select_view(View::Song);
    settle(&mut harness);
    harness.app.select_view(View::Keyboard);
    settle(&mut harness);
    assert!(drawn(&harness, why));
    assert_eq!(
        live.0.borrow().starts,
        1,
        "nothing but Retry starts another"
    );
    come_to(&live, LiveState::Loading);
    let retry = harness.node("Retry instrument").0;
    harness.action(retry, Action::Focus, None);
    let heard = heard_after(&mut harness, vec![click(retry)]);
    assert_eq!(
        heard,
        [format!(
            "{LOADING} Piano: C3 to B5. Holding nothing. Sustain off., button"
        )]
    );
    assert!(focused_name(&harness).starts_with("Piano: "));
    assert_eq!(live.0.borrow().starts, 2);
    come_to(&live, LiveState::Ready);
    assert_eq!(heard_after(&mut harness, vec![]), [READY]);
}

#[test]
fn the_lines_above_the_controls_leave_the_focus_where_it_was() {
    let (mut harness, live) = shown(LiveState::Ready);
    for name in ["Octave down", "Center XY 1"] {
        focus(&mut harness, name);
        for state in [
            LiveState::Refused(LiveRefusal::SamplesTooLarge),
            LiveState::Ready,
        ] {
            come_to(&live, state);
            settle(&mut harness);
            assert_eq!(focused_name(&harness), name);
        }
    }
}

#[test]
fn a_refused_track_plays_and_records_nothing_and_says_why() {
    let (mut harness, live) = shown(LiveState::Refused(LiveRefusal::SamplesTooLarge));
    assert!(drawn(&harness, TOO_LARGE));
    begin_a_take(&mut harness, Duration::from_secs(4));
    assert_eq!(heard_as_struck(&mut harness, Key::A), [TOO_LARGE]);
    assert_eq!(live.take_notes(), []);
    let retries = harness
        .nodes()
        .iter()
        .any(|node| node.label() == Some("Retry instrument"));
    assert!(!retries, "another try would be refused again");
    stop_with_space(&mut harness);
    assert!(harness.app.project.tracks[0].notes.is_empty());
}

#[test]
fn a_refused_change_is_said_once_and_the_sound_goes_on() {
    let (mut harness, live) = shown(LiveState::Ready);
    live.0.borrow_mut().refused_change = Some(LiveRefusal::SamplesTooLarge);
    assert_eq!(heard_after(&mut harness, vec![]), [TOO_LARGE]);
    live.0.borrow_mut().refused_change = Some(LiveRefusal::Because("no room".to_owned()));
    assert_eq!(
        heard_after(&mut harness, vec![]),
        ["Could not update keyboard audio: no room"]
    );
    harness.run_holding(vec![plain(Key::A)]);
    assert_eq!(live.take_notes(), [NoteEvent::On(48, 100)]);
}

#[test]
fn a_sound_the_browser_put_to_sleep_lets_go_what_was_held_and_does_not_strike_it_again() {
    let (mut harness, live) = shown(LiveState::Ready);
    begin_a_take(&mut harness, Duration::from_secs(4));
    harness.run_holding(vec![plain(Key::A)]);
    assert_eq!(live.take_notes(), [NoteEvent::On(48, 100)]);
    come_to(&live, LiveState::Suspended);
    for _ in 0..3 {
        harness.run_holding(vec![]);
    }
    assert_eq!(live.take_notes(), [NoteEvent::Panic], "once");
    come_to(&live, LiveState::Ready);
    for _ in 0..3 {
        harness.run_holding(vec![]);
    }
    assert_eq!(live.take_notes(), []);
}

#[test]
fn a_heavy_sound_says_how_many_notes_it_plays() {
    let (mut harness, live) = shown(LiveState::Ready);
    let line = "This sound plays 16 notes at once here.";
    assert!(!drawn(&harness, line));
    live.0.borrow_mut().notes_at_once = Some(16);
    settle(&mut harness);
    assert!(drawn(&harness, line));
}

#[test]
fn moving_a_pad_is_an_unsaved_patch_as_on_the_desktop() {
    let (mut harness, _) = shown(LiveState::Ready);
    assert!(!spoken(&mut harness, vec![]).unsaved);
    focus(&mut harness, XY_1_X);
    harness.key(plain(Key::End));
    assert_eq!(values(&harness)[0], 1.0);
    assert!(spoken(&mut harness, vec![]).unsaved);
    assert!(
        !harness
            .app
            .can_replace_sound(crate::app::draft_loss::LosesADraft::DeleteTrack),
        "a question stands before another sound"
    );
}

#[test]
fn the_page_keeps_the_letters_for_the_keyboard_only_while_it_plays_them() {
    let (mut harness, _) = shown(LiveState::Ready);
    let holds = |harness: &mut Harness, key| {
        spoken(harness, vec![])
            .keys
            .holds(key, egui::Modifiers::NONE)
    };
    for key in [Key::A, Key::P, Key::Semicolon, Key::Z, Key::X, Key::Escape] {
        assert!(holds(&mut harness, key), "{key:?}");
    }
    assert!(!holds(&mut harness, Key::Quote), "Firefox finds with it");
    harness.click("Letter keys play notes");
    assert!(!holds(&mut harness, Key::A), "the switch is off");
    harness.click("Letter keys play notes");
    assert!(holds(&mut harness, Key::A));
    harness.app.select_view(View::Song);
    assert!(!holds(&mut harness, Key::A), "another view is shown");
}

/// A patch of one sample, named `name`, as its file has it.
fn sampled(name: &str) -> Vec<u8> {
    let mut patch = Patch {
        name: name.to_owned(),
        ..Patch::default()
    };
    patch.oscillators[0].waveform = evil_synth::Waveform::Sample;
    patch.oscillators[0].sample = Some(evil_synth::SampleOscillator::new(vec![0.5; 100], 48_000));
    patch.to_json_pretty().unwrap().into_bytes()
}

fn give(harness: &mut Harness, number: u64, name: &str, size: u64) {
    harness.app.hold_loaded(
        evil_render::SourceKind::Patch,
        HeldFile {
            number,
            name: name.to_owned(),
            size,
        },
        Inspected {
            name: name.to_owned(),
            midi_program: None,
            send_gains: [0.0; evil_synth::SEND_COUNT],
            crc: 0,
            costs: crate::platform::NO_COSTS,
        },
    );
}

/// Two synth tracks, the first playing a loaded file held as number seven, and `size` bytes.
fn playing_a_loaded_file(size: u64) -> (Harness, ScriptedFiles, ScriptedLive) {
    let mut project = project_with(&[&[], &[]]);
    project.instruments[0] = Instrument::synth("Sampled", "patches/sampled.json");
    project.tracks[0].instrument = 0;
    let second = project
        .add_instrument(Instrument::synth("Second", "bass"))
        .unwrap();
    project.tracks[1].instrument = second;
    let (mut harness, files) = elsewhere(project, true);
    let live = coming_up(&mut harness, LiveState::Ready);
    give(&mut harness, 7, "sampled.json", size);
    harness.app.select_sound_track(0);
    harness.app.select_view(View::Keyboard);
    settle(&mut harness);
    (harness, files, live)
}

#[test]
fn a_loaded_patch_is_read_and_played_and_until_then_the_sound_is_loading() {
    let text = sampled("Sampled");
    let (mut harness, files, live) = playing_a_loaded_file(text.len() as u64);
    assert_eq!(files.script().reads.len(), 1);
    assert_eq!(files.script().reads[0].0.number, 7);
    assert_eq!(live.0.borrow().starts, 0);
    assert_eq!(heard_as_struck(&mut harness, Key::A), [LOADING]);
    harness.click("Sustain");
    files.answer_read(ReadAnswer::Read(text));
    assert_eq!(heard_after(&mut harness, vec![]), [READY]);
    assert_eq!(live.0.borrow().patch, "Sampled");
    assert!(
        live.0.borrow().sustain,
        "the pedal pressed meanwhile is down"
    );
    harness.run_holding(vec![plain(Key::A)]);
    assert_eq!(live.take_notes(), [NoteEvent::On(48, 100)]);
    settle(&mut harness);
    assert_eq!(files.script().reads.len(), 1, "it is read once");
}

#[test]
fn a_reading_that_ends_after_the_track_or_the_file_changed_changes_nothing() {
    let text = sampled("Sampled");
    let (mut harness, files, live) = playing_a_loaded_file(text.len() as u64);
    harness.app.select_sound_track(1);
    settle(&mut harness);
    assert!(!files.read_held(), "the reading was let go");
    let playing = live.0.borrow().patch.clone();
    assert_ne!(playing, "Sampled");
    harness.app.select_sound_track(0);
    settle(&mut harness);
    assert_eq!(files.script().reads.len(), 2);
    let newer = sampled("Newer");
    give(&mut harness, 8, "sampled.json", newer.len() as u64);
    settle(&mut harness);
    assert_eq!(files.script().reads.len(), 3);
    assert_eq!(files.script().reads[2].0.number, 8);
    files.answer_read(ReadAnswer::Read(newer));
    settle(&mut harness);
    assert_eq!(live.0.borrow().patch, "Newer");
}

#[test]
fn a_loaded_patch_is_kept_for_its_track_only_while_it_is_edited() {
    let text = sampled("Sampled");
    let (mut harness, files, _) = playing_a_loaded_file(text.len() as u64);
    files.answer_read(ReadAnswer::Read(text.clone()));
    settle(&mut harness);
    harness.app.select_sound_track(1);
    settle(&mut harness);
    assert!(
        harness.app.drafts.keeps_no_synth(),
        "its samples are let go"
    );
    harness.app.select_sound_track(0);
    settle(&mut harness);
    assert_eq!(files.script().reads.len(), 2, "it is read again");
    files.answer_read(ReadAnswer::Read(text));
    settle(&mut harness);
    focus(&mut harness, XY_1_X);
    harness.key(plain(Key::End));
    harness.app.select_sound_track(1);
    settle(&mut harness);
    assert!(!harness.app.drafts.keeps_no_synth());
    harness.app.select_sound_track(0);
    settle(&mut harness);
    assert_eq!(files.script().reads.len(), 2, "the draft is what it was");
    assert_eq!(values(&harness)[0], 1.0);
}

#[test]
fn a_track_keeps_its_moved_pads_while_a_loaded_patch_is_played() {
    let text = sampled("Sampled");
    let (mut harness, files, live) = playing_a_loaded_file(text.len() as u64);
    harness.app.select_sound_track(1);
    settle(&mut harness);
    focus(&mut harness, XY_1_X);
    harness.key(plain(Key::End));
    assert_eq!(values(&harness)[0], 1.0);
    harness.app.select_sound_track(0);
    settle(&mut harness);
    files.answer_read(ReadAnswer::Read(text));
    settle(&mut harness);
    assert_eq!(live.0.borrow().patch, "Sampled");
    harness.app.select_sound_track(1);
    settle(&mut harness);
    assert_ne!(live.0.borrow().patch, "Sampled");
    assert_eq!(values(&harness)[0], 1.0);
}

#[test]
fn a_loaded_patch_that_cannot_be_played_says_why_and_retry_reads_it_again() {
    let text = sampled("Sampled");
    let size = text.len() as u64;
    let unread = "Could not load synth patch: sampled.json could not be read, or has changed; \
                  load it again with Load files….";
    for (answer, said) in [
        (ReadAnswer::Failed("gone".to_owned()), unread.to_owned()),
        (
            ReadAnswer::Read(text[..text.len() - 1].to_vec()),
            unread.to_owned(),
        ),
        (
            ReadAnswer::Read(vec![b'x'; text.len()]),
            "Could not load synth patch: ".to_owned(),
        ),
    ] {
        let (mut harness, files, live) = playing_a_loaded_file(size);
        files.answer_read(answer);
        let heard = heard_after(&mut harness, vec![]);
        assert!(heard.len() == 1 && heard[0].starts_with(&said), "{heard:?}");
        assert!(drawn(&harness, &heard[0]));
        assert_eq!(live.0.borrow().starts, 0);
        let retry = harness.node("Retry instrument").0;
        heard_after(&mut harness, vec![click(retry)]);
        assert_eq!(files.script().reads.len(), 2);
        assert!(focused_name(&harness).starts_with("Piano: "));
        files.answer_read(ReadAnswer::Read(text.clone()));
        assert_eq!(
            heard_after(&mut harness, vec![]),
            ["Instrument loaded: Sampled."]
        );
        assert_eq!(live.0.borrow().patch, "Sampled");
        assert!(focused_name(&harness).starts_with("Piano: "));
    }
}

#[test]
fn a_loaded_patch_over_the_limit_is_never_read() {
    let (mut harness, files, live) = playing_a_loaded_file(LIVE_PATCH_LIMIT_BYTES + 1);
    assert!(files.script().reads.is_empty());
    assert!(drawn(&harness, TOO_LARGE));
    assert_eq!(harness.app.status, TOO_LARGE);
    harness.run_holding(vec![plain(Key::A)]);
    assert_eq!(live.0.borrow().starts, 0);
}

#[test]
fn a_patch_whose_file_was_not_given_says_what_gives_it_and_plays_once_it_is() {
    let mut project = project_with(&[&[]]);
    project.instruments[0].source = InstrumentSource::Synth {
        patch: "patches/sampled.json".to_owned(),
    };
    let (mut harness, files) = elsewhere(project, true);
    assert_eq!(harness.app.platform(), Platform::Browser);
    let live = coming_up(&mut harness, LiveState::Ready);
    harness.app.select_view(View::Keyboard);
    settle(&mut harness);
    let said = harness.app.status.clone();
    assert!(
        said.starts_with("Could not load synth patch: ")
            && said.ends_with(
                "patches/sampled.json is not among the files given; Load files… gives it."
            ),
        "{said}"
    );
    let text = sampled("Sampled");
    give(&mut harness, 7, "sampled.json", text.len() as u64);
    settle(&mut harness);
    files.answer_read(ReadAnswer::Read(text));
    settle(&mut harness);
    assert_eq!(live.0.borrow().patch, "Sampled");
}
