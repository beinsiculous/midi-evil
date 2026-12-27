//! The MIDI input in the browser's build, through whole frames of the application, run natively
//! against ports a test plays the browser's part for: nothing is asked until Refresh, the control
//! says where things stand, a port is chosen by keys, and a take records what it sends — with
//! the preview or without it, by the take's own clock, saying why.

use super::front_end_browser_tests::{frames_until_rendered, over_the_limit};
use super::front_end_tests::*;
use super::test_harness::*;
use super::*;
use crate::midi_input::scripted::{ScriptedMidi, port};
use crate::midi_ports::MidiStanding;
use crate::spoken::SpokenFrame;

const NOT_ASKED: &str = "Press Refresh MIDI inputs to look for a MIDI input.";
const WAITING: &str = "Waiting for the browser's permission for MIDI.";

/// The browser's build with its MIDI read from `midi`.
pub(super) fn browser_reading(project: Project, midi: &ScriptedMidi) -> Harness {
    let mut harness = browser(project);
    harness.read_midi_from(midi);
    harness.run(vec![]);
    harness
}

pub(super) fn granted(ports: &[(&str, &str)]) -> ScriptedMidi {
    let midi = ScriptedMidi::new(MidiStanding::Granted, MidiStanding::Granted);
    midi.set_ports(ports.iter().map(|(id, name)| port(id, name)).collect());
    midi
}

fn description_of(harness: &Harness, name: &str) -> Option<String> {
    harness.node(name).1.description().map(str::to_owned)
}

/// Tab until the focused control is `name`.
fn tab_to(harness: &mut Harness, name: &str) -> SpokenFrame {
    for _ in 0..80 {
        let frame = spoken(harness, vec![plain(egui::Key::Tab)]);
        if frame
            .focused
            .as_ref()
            .is_some_and(|control| control.name == name)
        {
            return frame;
        }
    }
    panic!("Tab never reached {name}");
}

/// The port list opened by Enter, Tab to the port called `name`, and Enter on it.
pub(super) fn choose_by_keys(harness: &mut Harness, name: &str) -> Vec<String> {
    tab_to(harness, "MIDI input port");
    spoken(harness, vec![plain(egui::Key::Enter)]);
    let item = if name == "Off" {
        name.to_owned()
    } else {
        format!("{name}, MIDI input")
    };
    let mut said = Vec::new();
    for _ in 0..6 {
        let frame = spoken(harness, vec![plain(egui::Key::Tab)]);
        said.extend(frame.announcement);
        if frame
            .focused
            .as_ref()
            .is_some_and(|control| control.name == item)
        {
            let chosen = spoken(harness, vec![plain(egui::Key::Enter)]);
            said.extend(chosen.announcement);
            said.extend(spoken(harness, vec![]).announcement);
            return said;
        }
    }
    panic!("Tab in the open list never reached {name}");
}

pub(super) fn send_note(midi: &ScriptedMidi, port: &str, pitch: u8) {
    midi.send(port, &[0x90, pitch, 100]);
}

pub(super) fn release_note(midi: &ScriptedMidi, port: &str, pitch: u8) {
    midi.send(port, &[0x80, pitch, 0]);
}

/// Frames for about `seconds` of the harness's clock, and what they said.
pub(super) fn frames_for(harness: &mut Harness, seconds: f64) -> Vec<String> {
    let mut said = Vec::new();
    let until = harness.time + seconds;
    while harness.time < until {
        said.extend(spoken(harness, vec![]).announcement);
    }
    said
}

#[test]
fn a_page_that_was_played_and_edited_has_asked_for_nothing_and_says_how_to() {
    let midi = ScriptedMidi::new(MidiStanding::NotAsked, MidiStanding::Asking);
    let mut harness = browser_reading(three_notes(), &midi);
    harness.play_on_a_scripted_output();
    focus_roll_in_the_browser(&mut harness);
    spoken(&mut harness, vec![plain(egui::Key::Enter)]);
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    frames_until_rendered(&mut harness);
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    for _ in 0..10 {
        spoken(&mut harness, vec![]);
    }
    assert_eq!(midi.asks(), 0);
    assert_eq!(
        description_of(&harness, "Refresh MIDI inputs").as_deref(),
        Some(NOT_ASKED)
    );
    assert_eq!(
        description_of(&harness, "MIDI input port").as_deref(),
        Some(NOT_ASKED)
    );
    let refresh = tab_to(&mut harness, "Refresh MIDI inputs");
    assert!(refresh.current.contains(NOT_ASKED), "{}", refresh.current);
    let pressed = spoken(&mut harness, vec![plain(egui::Key::Enter)]);
    assert_eq!(midi.asks(), 1);
    assert_eq!(pressed.happened.outcome.as_deref(), Some(WAITING));
}

#[test]
fn the_browser_answering_later_is_said_with_nothing_pressed() {
    let midi = ScriptedMidi::new(MidiStanding::NotAsked, MidiStanding::Asking);
    let mut harness = browser_reading(three_notes(), &midi);
    harness.click("Refresh MIDI inputs");
    spoken(&mut harness, vec![]);
    midi.set_ports(vec![port("a", "Keys"), port("b", "Pads")]);
    midi.set_standing(MidiStanding::Granted);
    let answered = spoken(&mut harness, vec![]);
    assert_eq!(answered.announcement.as_deref(), Some("MIDI inputs: 2."));
    assert_eq!(
        description_of(&harness, "Refresh MIDI inputs").as_deref(),
        Some("MIDI inputs: 2.")
    );
    assert!(frames_for(&mut harness, 1.0).is_empty());
}

#[test]
fn a_port_is_chosen_by_keys_and_said_when_it_opens() {
    for in_the_more_panel in [false, true] {
        let midi = granted(&[("a", "Keys"), ("b", "Pads")]);
        let mut harness = browser_reading(three_notes(), &midi);
        if in_the_more_panel {
            harness.width = 900.0;
            harness.run(vec![]);
            harness.click("More");
            harness.run(vec![]);
        }
        let said = choose_by_keys(&mut harness, "Pads");
        // Said, then the control focus comes back to, which reads the port chosen.
        assert!(
            said.iter()
                .any(|sentence| sentence
                    == "Recording MIDI from Pads MIDI input port, combo box, Pads"),
            "in the More panel {in_the_more_panel}: {said:?}"
        );
        assert_eq!(midi.listeners("b"), 1);
        assert_eq!(midi.listeners("a"), 0);
    }
}

#[test]
fn a_take_records_the_notes_bend_and_controller_the_chosen_port_sends_as_one_undo_entry() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(project_with(&[&[]]), &midi);
    harness.play_on_a_scripted_output();
    choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    frames_until_rendered(&mut harness);
    assert!(harness.app.recorder.is_some());
    // A take is stamped by the clock on the wall, not the frames' own.
    send_note(&midi, "a", 60);
    spoken(&mut harness, vec![]);
    std::thread::sleep(std::time::Duration::from_millis(300));
    release_note(&midi, "a", 60);
    midi.send("a", &[0xe0, 0, 0x50]);
    midi.send("a", &[0xb0, 1, 90]);
    spoken(&mut harness, vec![]);
    std::thread::sleep(std::time::Duration::from_millis(700));
    send_note(&midi, "a", 64);
    spoken(&mut harness, vec![]);
    std::thread::sleep(std::time::Duration::from_millis(200));
    release_note(&midi, "a", 64);
    spoken(&mut harness, vec![]);
    harness.click("Stop take");
    spoken(&mut harness, vec![]);
    let notes = harness.notes(0).to_vec();
    assert_eq!(notes.len(), 2, "{notes:?}");
    let track = &harness.app.project.tracks[0];
    assert_eq!(track.pitch_bends.len(), 1);
    assert_eq!(track.controllers.len(), 1);
    // One second at 120 beats a minute is 960 ticks; the take is quantized to sixteenths.
    let apart = notes[1].start_tick - notes[0].start_tick;
    assert!((720..=1_200).contains(&apart), "{notes:?}");
    harness.app.undo();
    assert!(harness.notes(0).is_empty(), "the take is one undo entry");
}

#[test]
fn record_over_the_limit_goes_on_by_its_own_clock_and_says_why_there_is_no_sound() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(over_the_limit(), &midi);
    let output = harness.play_on_a_scripted_output();
    // A take repeats its section; this one is the whole song and a bar more.
    harness.app.transport.set_bars(1, 212, 1_920);
    choose_by_keys(&mut harness, "Keys");
    let pressed = spoken_click(&mut harness, "Record");
    assert_eq!(
        pressed.happened.outcome.as_deref(),
        Some(
            "Recording with the independent clock; audio preview unavailable: \
             Too much to play in the browser build yet."
        )
    );
    assert!(harness.app.render_job.is_none());
    assert!(harness.app.recorder.is_some());
    expect_a_note_in_the_take(&mut harness, &midi);
    assert_eq!(output.plays(), 0);
}

#[test]
fn record_with_a_device_that_cannot_open_goes_on_and_says_why() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(three_notes(), &midi);
    let output = harness.play_on_a_scripted_output();
    output.refuse_with(Some("the browser made no audio context: no device"));
    choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    let said = frames_until_rendered(&mut harness);
    assert_eq!(
        said,
        [
            "Recording with the independent clock; audio preview unavailable: \
          the browser made no audio context: no device"
        ]
    );
    assert!(harness.app.recorder.is_some());
    expect_a_note_in_the_take(&mut harness, &midi);
}

#[test]
fn record_with_a_device_that_never_runs_goes_on_and_says_why_three_seconds_on() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(three_notes(), &midi);
    let output = harness.play_on_a_scripted_output();
    output.set_device_running(false);
    choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    frames_until_rendered(&mut harness);
    assert!(harness.app.preview.is_some());
    let said = frames_for(&mut harness, 3.5);
    assert_eq!(
        said,
        [
            "Recording with the independent clock; audio preview unavailable: \
          the browser is not playing the sound."
        ]
    );
    assert!(harness.app.preview.is_none());
    assert!(harness.app.recorder.is_some(), "the take goes on");
    expect_a_note_in_the_take(&mut harness, &midi);
}

#[test]
fn a_render_that_fails_during_a_take_says_the_take_goes_on_through_the_same_sentence() {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Track 1", "patches/lead.json");
    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(project, &midi);
    harness.play_on_a_scripted_output();
    let mut said: Vec<String> = spoken_click(&mut harness, "Record")
        .announcement
        .into_iter()
        .collect();
    said.extend(frames_until_rendered(&mut harness));
    // Record says the take waits for its song, and the render's failure then that the take goes
    // on without it.
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[0], "Rendering; the take begins when the song does.");
    assert!(
        said[1].starts_with(
            "Recording with the independent clock; audio preview unavailable: could not resolve"
        ),
        "{said:?}"
    );
    assert!(harness.app.recorder.is_some());
    harness.app.stop_preview();
}

#[test]
fn the_chosen_port_removed_with_a_note_held_is_said_once_and_the_note_ends_with_the_take() {
    let midi = granted(&[("a", "Keys"), ("b", "Pads")]);
    let mut harness = browser_reading(project_with(&[&[]]), &midi);
    harness.play_on_a_scripted_output();
    choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    frames_until_rendered(&mut harness);
    send_note(&midi, "a", 60);
    spoken(&mut harness, vec![]);
    midi.set_ports(vec![port("b", "Pads")]);
    let said = frames_for(&mut harness, 0.5);
    // The focused list's own value changes with it, and is read after.
    assert_eq!(
        said,
        ["The selected MIDI input is no longer available. MIDI input: off"]
    );
    frames_for(&mut harness, 0.5);
    harness.click("Stop take");
    spoken(&mut harness, vec![]);
    let notes = harness.notes(0);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].duration_ticks > 0);
}

#[test]
fn one_poll_records_a_second_of_midi_at_the_event_times() {
    use std::time::Duration;

    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(project_with(&[&[]]), &midi);
    harness.play_on_a_scripted_output();
    harness.app.record_quantize = false;
    choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    frames_until_rendered(&mut harness);
    assert!(harness.app.recording_started_at.is_some());

    let started_at = web_time::Instant::now() - Duration::from_secs(2);
    harness.app.recording_started_at = Some(started_at);
    midi.send_at("a", &[0x90, 59, 100], started_at - Duration::from_millis(1));
    midi.send_at("a", &[0x90, 60, 100], started_at);
    midi.send_at("a", &[0x80, 60, 0], started_at + Duration::from_millis(250));
    midi.send_at("a", &[0x90, 62, 100], started_at + Duration::from_secs(1));
    midi.send_at(
        "a",
        &[0x80, 62, 0],
        started_at + Duration::from_millis(1250),
    );
    spoken(&mut harness, vec![]);
    harness.click("Stop take");

    let notes = harness.notes(0);
    let quarter = u64::from(harness.app.project.ticks_per_quarter);
    assert_eq!(notes.len(), 2);
    assert_eq!(
        (notes[0].pitch, notes[0].start_tick, notes[0].duration_ticks),
        (60, 0, quarter / 2)
    );
    assert_eq!(
        (notes[1].pitch, notes[1].start_tick, notes[1].duration_ticks),
        (62, 2 * quarter, quarter / 2)
    );
}

#[test]
fn a_refresh_during_a_take_asks_nothing_and_the_take_keeps_its_one_listener() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(project_with(&[&[]]), &midi);
    harness.play_on_a_scripted_output();
    choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    frames_until_rendered(&mut harness);
    let asked = midi.asks();
    harness.click("Refresh MIDI inputs");
    spoken(&mut harness, vec![]);
    assert!(harness.app.recorder.is_some());
    assert_eq!(midi.openings(), 1);
    assert_eq!(midi.listeners("a"), 1);
    // The scripted side counts the ask; it is the browser's own that asks nothing once access
    // is had, which the web gate's row shows.
    assert_eq!(midi.asks(), asked + 1);
    expect_a_note_in_the_take(&mut harness, &midi);
}

/// A note sent from the chosen port, then Stop take: the take holds it.
fn expect_a_note_in_the_take(harness: &mut Harness, midi: &ScriptedMidi) {
    let before = harness.notes(0).len();
    send_note(midi, "a", 72);
    frames_for(harness, 0.3);
    release_note(midi, "a", 72);
    spoken(harness, vec![]);
    harness.click("Stop take");
    spoken(harness, vec![]);
    assert!(harness.app.recorder.is_none());
    assert_eq!(
        harness.notes(0).len(),
        before + 1,
        "the note sent is in the take"
    );
}

/// A take with no preview, over the browser's limit, with a note sent into it.
fn a_take_over_the_limit(midi: &ScriptedMidi) -> Harness {
    let mut harness = browser_reading(over_the_limit(), midi);
    harness.play_on_a_scripted_output();
    harness.app.transport.set_bars(1, 212, 1_920);
    choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    spoken(&mut harness, vec![]);
    assert!(harness.app.recorder.is_some() && harness.app.preview.is_none());
    send_note(midi, "a", 72);
    frames_for(&mut harness, 0.2);
    release_note(midi, "a", 72);
    spoken(&mut harness, vec![]);
    harness
}

#[test]
fn a_play_refused_during_a_take_with_no_preview_changes_nothing_of_the_take() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = a_take_over_the_limit(&midi);
    let before = harness.app.project.clone();
    let pending = harness.app.recorder.as_ref().unwrap().pending_events();
    harness.app.play(crate::platform::Platform::Browser);
    assert_eq!(
        harness.app.status,
        "Too much to play in the browser build yet."
    );
    assert!(
        harness.app.recorder.is_some(),
        "the refused Play ended the take"
    );
    assert_eq!(
        harness.app.recorder.as_ref().unwrap().pending_events(),
        pending
    );
    assert_eq!(
        harness.app.project, before,
        "the refused Play committed the take"
    );
    assert!(harness.app.recording_commit_status.is_none());
    assert!(harness.app.render_job.is_none() && harness.app.preview.is_none());
}

#[test]
fn space_ends_a_take_that_has_no_preview_and_keeps_its_note() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = a_take_over_the_limit(&midi);
    // The port list chosen from has focus, and takes Space for itself; the roll leaves it free.
    focus_roll_in_the_browser(&mut harness);
    let ended = spoken(&mut harness, vec![plain(egui::Key::Space)]);
    assert_eq!(
        ended.happened.outcome.as_deref(),
        Some("Recorded 1 note and 0 controller events; Undo removes the take.")
    );
    assert!(harness.app.recorder.is_none());
    assert!(harness.app.render_job.is_none() && harness.app.preview.is_none());
}

#[test]
fn the_transport_button_of_a_take_with_no_preview_reads_stop_and_ends_it() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = a_take_over_the_limit(&midi);
    assert!(
        harness
            .nodes()
            .iter()
            .any(|node| node.label() == Some("Stop")),
        "the transport button does not read STOP during a take"
    );
    let does = description_of(&harness, "Stop").unwrap_or_default();
    assert!(does.starts_with("End the take"), "{does}");
    let ended = spoken_click(&mut harness, "Stop");
    assert_eq!(
        ended.happened.outcome.as_deref(),
        Some("Recorded 1 note and 0 controller events; Undo removes the take.")
    );
    assert!(harness.app.recorder.is_none());
}

#[test]
fn record_over_the_limit_stops_the_preview_that_was_playing() {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(over_the_limit(), &midi);
    let output = harness.play_on_a_scripted_output();
    harness.app.transport.repeat = true;
    harness.app.transport.set_bars(1, 3, 1_920);
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    frames_until_rendered(&mut harness);
    assert!(harness.app.preview.is_some(), "{}", harness.app.status);
    harness.app.transport.set_bars(1, 212, 1_920);
    let pressed = spoken_click(&mut harness, "Record");
    assert_eq!(
        pressed.happened.outcome.as_deref(),
        Some(
            "Recording with the independent clock; audio preview unavailable: \
             Too much to play in the browser build yet."
        )
    );
    assert!(harness.app.preview.is_none(), "the preview still plays");
    assert!(harness.app.render_job.is_none());
    assert!(harness.app.recorder.is_some());
    assert_eq!(output.plays(), 1);
    harness.app.stop_preview();
}
