//! The MIDI input's rules, against ports a test plays the system's part for: what it says and
//! when, which port stays chosen as the list changes, and that a choice that has ended keeps no
//! listener.

use super::scripted::{ScriptedMidi, port};
use super::*;

fn input(standing: MidiStanding, answer: MidiStanding) -> (MidiInput, ScriptedMidi) {
    let midi = ScriptedMidi::new(standing, answer);
    (MidiInput::new(Box::new(midi.clone())), midi)
}

fn granted_with(ports: Vec<MidiPort>) -> (MidiInput, ScriptedMidi) {
    let midi = ScriptedMidi::new(MidiStanding::Granted, MidiStanding::Granted);
    midi.set_ports(ports);
    let input = MidiInput::new(Box::new(midi.clone()));
    // The system's word that the list changed was for the first reading, which has happened.
    let _ = midi.clone().list_changed();
    (input, midi)
}

fn received(input: &MidiInput) -> Vec<MidiReceived> {
    input.poll().into_iter().map(|(event, _)| event).collect()
}

fn note_on(pitch: u8) -> [u8; 3] {
    [0x90, pitch, 100]
}

#[test]
fn the_first_reading_says_nothing_and_a_granted_one_describes_nothing() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys")]);
    assert_eq!(midi.asks(), 0);
    assert!(input.take_sentences().is_empty());
    assert_eq!(input.description, None);
    assert_eq!(input.message, "No MIDI input connected");
    input.wake();
    assert!(input.take_sentences().is_empty());
}

#[test]
fn before_anyone_asks_the_control_says_how_to_and_nothing_is_asked() {
    let (mut input, midi) = input(MidiStanding::NotAsked, MidiStanding::Asking);
    input.wake();
    assert_eq!(midi.asks(), 0);
    assert!(input.take_sentences().is_empty());
    assert_eq!(
        input.description.as_deref(),
        Some("Press Refresh MIDI inputs to look for a MIDI input.")
    );
}

#[test]
fn refresh_asks_says_it_waits_and_says_the_answer_when_it_comes() {
    let (mut input, midi) = input(MidiStanding::NotAsked, MidiStanding::Asking);
    input.refresh();
    assert_eq!(midi.asks(), 1);
    assert_eq!(
        input.take_sentences(),
        ["Waiting for the browser's permission for MIDI."]
    );
    input.refresh();
    assert_eq!(
        input.take_sentences(),
        ["Waiting for the browser's permission for MIDI."]
    );
    input.wake();
    assert!(input.take_sentences().is_empty());
    midi.set_ports(vec![port("a", "Keys"), port("b", "Pads")]);
    midi.set_standing(MidiStanding::Granted);
    input.wake();
    assert_eq!(input.take_sentences(), ["MIDI inputs: 2."]);
    assert_eq!(input.description.as_deref(), Some("MIDI inputs: 2."));
    input.wake();
    assert!(input.take_sentences().is_empty());
}

#[test]
fn granted_with_no_input_says_none_was_found() {
    let (mut input, midi) = input(MidiStanding::NotAsked, MidiStanding::Granted);
    input.refresh();
    assert_eq!(input.take_sentences(), ["No MIDI input found."]);
    midi.set_ports(vec![port("a", "Keys")]);
    input.wake();
    assert_eq!(input.take_sentences(), ["MIDI inputs: 1."]);
}

#[test]
fn a_refusal_is_said_and_a_second_refresh_asks_again_and_says_what_comes_back() {
    let (mut input, midi) = input(MidiStanding::NotAsked, MidiStanding::Asking);
    input.refresh();
    midi.set_standing(MidiStanding::Refused);
    input.wake();
    let refused =
        "The browser refused MIDI input; allow it in the browser's settings for this page.";
    assert_eq!(
        input.take_sentences(),
        ["Waiting for the browser's permission for MIDI.", refused]
    );
    midi.answer_asks_with(MidiStanding::Refused);
    input.refresh();
    assert_eq!(midi.asks(), 2);
    assert_eq!(input.take_sentences(), [refused]);
}

#[test]
fn where_there_is_no_midi_the_control_says_so_from_the_start_and_on_refresh() {
    let (mut input, _) = input(MidiStanding::Unsupported, MidiStanding::Unsupported);
    assert_eq!(
        input.description.as_deref(),
        Some("This browser has no MIDI input.")
    );
    assert!(input.take_sentences().is_empty());
    input.refresh();
    assert_eq!(input.take_sentences(), ["This browser has no MIDI input."]);
}

#[test]
fn a_failed_reading_is_said_and_leaves_the_list_and_the_choice_as_they_were() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys")]);
    midi.asks_change_nothing();
    input.choose(Some(port("a", "Keys")));
    input.take_sentences();
    midi.fail_readings_with(Some("ALSA is gone"));
    input.refresh();
    assert_eq!(input.take_sentences(), ["ALSA is gone"]);
    assert_eq!(input.ports, [port("a", "Keys")]);
    assert_eq!(midi.listeners("a"), 1);
}

#[test]
fn refresh_after_a_failed_reading_reads_again_and_says_what_it_finds_once_the_fault_has_gone() {
    // The desktop's: asking changes nothing, and only a reading can show the fault has gone.
    let midi = ScriptedMidi::new(MidiStanding::Granted, MidiStanding::Granted);
    midi.asks_change_nothing();
    midi.fail_readings_with(Some("MIDI support could not be initialized"));
    let mut input = MidiInput::new(Box::new(midi.clone()));
    assert_eq!(input.message, "MIDI support could not be initialized");
    input.refresh();
    assert_eq!(
        input.take_sentences(),
        ["MIDI support could not be initialized"]
    );
    midi.fail_readings_with(None);
    midi.set_ports(vec![port("a", "Keys"), port("b", "Pads")]);
    input.refresh();
    assert_eq!(input.take_sentences(), ["MIDI inputs: 2."]);
    assert_eq!(input.standing, MidiStanding::Granted);
    assert_eq!(input.ports.len(), 2);
}

#[test]
fn the_chosen_port_is_said_when_it_opens_and_its_messages_reach_the_take() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys"), port("b", "Pads")]);
    input.choose(Some(port("b", "Pads")));
    assert_eq!(input.take_sentences(), ["Recording MIDI from Pads"]);
    midi.send("b", &note_on(60));
    midi.send("a", &note_on(61));
    assert_eq!(
        input
            .poll()
            .into_iter()
            .map(|(event, _)| event)
            .collect::<Vec<_>>(),
        [MidiReceived::Event(InputEvent::NoteOn {
            pitch: 60,
            velocity: 100
        })]
    );
}

#[test]
fn the_chosen_port_stays_chosen_and_connected_as_the_list_changes_around_it() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys"), port("b", "Pads")]);
    input.choose(Some(port("b", "Pads")));
    input.take_sentences();
    // The first of two removed while the second is chosen.
    midi.set_ports(vec![port("b", "Pads")]);
    input.wake();
    assert_eq!(input.take_sentences(), ["MIDI inputs: 1."]);
    assert_eq!(input.chosen, Some(port("b", "Pads")));
    // One added ahead of it, and one of the same name.
    midi.set_ports(vec![
        port("c", "Pads"),
        port("b", "Pads"),
        port("d", "Drums"),
    ]);
    input.wake();
    assert_eq!(input.take_sentences(), ["MIDI inputs: 3."]);
    assert_eq!(input.chosen, Some(port("b", "Pads")));
    assert_eq!(midi.openings(), 1);
    assert_eq!(midi.listeners("b"), 1);
    midi.send("b", &note_on(60));
    midi.send("c", &note_on(61));
    assert_eq!(input.poll().len(), 1);
}

#[test]
fn a_refresh_that_reads_the_list_again_keeps_the_chosen_port_by_its_identity() {
    // The desktop reads its list when Refresh is pressed, and is never told it changed.
    let (mut input, midi) = granted_with(vec![port("1:0", "Keys"), port("2:0", "Pads")]);
    input.choose(Some(port("2:0", "Pads")));
    input.take_sentences();
    midi.set_ports(vec![port("2:0", "Pads")]);
    let _ = midi.clone().list_changed();
    input.refresh();
    assert_eq!(input.take_sentences(), ["MIDI inputs: 1."]);
    assert_eq!(input.chosen, Some(port("2:0", "Pads")));
    assert_eq!(midi.listeners("2:0"), 1);
}

#[test]
fn the_chosen_port_going_is_said_once_and_leaves_nothing_chosen() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys"), port("b", "Pads")]);
    input.choose(Some(port("a", "Keys")));
    input.take_sentences();
    midi.set_ports(vec![port("b", "Pads")]);
    input.wake();
    assert_eq!(
        input.take_sentences(),
        ["The selected MIDI input is no longer available."]
    );
    assert_eq!(input.chosen, None);
    assert_eq!(midi.listeners("a"), 0);
    input.wake();
    assert!(input.take_sentences().is_empty());
    expect_the_going_is_what_the_control_says(&input);
}

#[test]
fn the_chosen_port_found_gone_by_refresh_is_said_alone_and_stays_what_the_control_says() {
    // The desktop's: the list is read when Refresh is pressed, and nothing says it changed.
    let (mut input, midi) = granted_with(vec![port("1:0", "Keys"), port("2:0", "Pads")]);
    input.choose(Some(port("1:0", "Keys")));
    input.take_sentences();
    midi.set_ports(vec![port("2:0", "Pads")]);
    let _ = midi.clone().list_changed();
    input.refresh();
    assert_eq!(
        input.take_sentences(),
        ["The selected MIDI input is no longer available."]
    );
    expect_the_going_is_what_the_control_says(&input);
}

fn expect_the_going_is_what_the_control_says(input: &MidiInput) {
    let gone = "The selected MIDI input is no longer available.";
    assert_eq!(input.message, gone);
    assert_eq!(input.description.as_deref(), Some(gone));
}

#[test]
fn a_port_that_will_not_open_is_said_and_nothing_is_chosen() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys")]);
    midi.answer_openings_with(MidiConnectionState::Failed("the device is busy".to_owned()));
    input.choose(Some(port("a", "Keys")));
    assert_eq!(
        input.take_sentences(),
        ["Could not open the MIDI input: the device is busy"]
    );
    assert_eq!(input.chosen, None);
    assert!(input.connection.is_none());
}

#[test]
fn a_port_still_opening_is_not_said_to_record_until_it_opens() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys")]);
    midi.answer_openings_with(MidiConnectionState::Opening);
    input.choose(Some(port("a", "Keys")));
    input.wake();
    assert!(input.take_sentences().is_empty());
    assert_eq!(midi.listeners("a"), 0);
    midi.answer_opening(0, MidiConnectionState::Open);
    input.wake();
    assert_eq!(input.take_sentences(), ["Recording MIDI from Keys"]);
    assert_eq!(midi.listeners("a"), 1);
    midi.send("a", &note_on(60));
    assert_eq!(input.poll().len(), 1);
}

#[test]
fn off_takes_the_listener_off_and_a_message_after_reaches_nothing() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys"), port("b", "Pads")]);
    input.choose(Some(port("a", "Keys")));
    input.choose(None);
    assert_eq!(midi.listeners("a"), 0);
    midi.send("a", &note_on(60));
    assert_eq!(received(&input), [MidiReceived::Gone]);
    assert_eq!(input.message, "No MIDI input connected");
    input.choose(Some(port("a", "Keys")));
    input.choose(Some(port("b", "Pads")));
    assert_eq!(midi.listeners("a"), 0);
    assert_eq!(midi.listeners("b"), 1);
}

#[test]
fn the_same_port_again_while_it_opens_has_one_listener_whichever_answer_comes_first() {
    for order in [[0, 1], [1, 0]] {
        let (mut input, midi) = granted_with(vec![port("a", "Keys")]);
        midi.answer_openings_with(MidiConnectionState::Opening);
        input.choose(Some(port("a", "Keys")));
        input.choose(None);
        input.choose(Some(port("a", "Keys")));
        assert_eq!(midi.openings(), 2);
        for opening in order {
            midi.answer_opening(opening, MidiConnectionState::Open);
            input.wake();
        }
        assert_eq!(midi.listeners("a"), 1, "answered in the order {order:?}");
        midi.send("a", &note_on(60));
        assert_eq!(input.poll().len(), 1);
        assert_eq!(input.take_sentences(), ["Recording MIDI from Keys"]);
    }
}

#[test]
fn an_opening_answered_after_off_changes_nothing_and_sets_no_listener() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys")]);
    midi.answer_openings_with(MidiConnectionState::Opening);
    input.choose(Some(port("a", "Keys")));
    input.choose(None);
    midi.answer_opening(0, MidiConnectionState::Open);
    input.wake();
    assert_eq!(midi.listeners("a"), 0);
    assert!(input.take_sentences().is_empty());
    assert_eq!(input.chosen, None);
}

#[test]
fn a_refresh_with_access_had_reads_the_list_and_changes_no_connection() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys")]);
    input.choose(Some(port("a", "Keys")));
    input.take_sentences();
    input.refresh();
    assert_eq!(input.take_sentences(), ["MIDI inputs: 1."]);
    assert_eq!(midi.openings(), 1);
    assert_eq!(midi.listeners("a"), 1);
}

#[test]
fn parses_notes_controllers_pressure_and_signed_bend() {
    assert_eq!(
        parse_message(&[0x90, 60, 100]),
        Some(InputEvent::NoteOn {
            pitch: 60,
            velocity: 100
        })
    );
    assert_eq!(
        parse_message(&[0x90, 60, 0]),
        Some(InputEvent::NoteOn {
            pitch: 60,
            velocity: 0
        })
    );
    assert_eq!(
        parse_message(&[0xb0, 1, 90]),
        Some(InputEvent::Controller {
            controller: 1,
            value: 90
        })
    );
    assert_eq!(
        parse_message(&[0xd0, 70]),
        Some(InputEvent::Aftertouch {
            note: None,
            value: 70
        })
    );
    assert_eq!(
        parse_message(&[0xe0, 0, 0]),
        Some(InputEvent::PitchBend { value: -8192 })
    );
    assert_eq!(parse_message(&[0xf8]), None);
}

#[test]
fn a_port_that_ends_says_so_after_its_own_messages_and_before_the_next_ports() {
    let (mut input, midi) = granted_with(vec![port("a", "Keys"), port("b", "Pads")]);
    let struck = |pitch| {
        MidiReceived::Event(InputEvent::NoteOn {
            pitch,
            velocity: 100,
        })
    };
    input.choose(Some(port("a", "Keys")));
    midi.send("a", &note_on(60));
    input.choose(Some(port("b", "Pads")));
    midi.send("b", &note_on(64));
    assert_eq!(
        received(&input),
        [struck(60), MidiReceived::Gone, struck(64)]
    );
    // The device pulled out.
    midi.set_ports(vec![port("a", "Keys")]);
    input.wake();
    assert_eq!(received(&input), [MidiReceived::Gone]);
    // With nothing chosen, nothing ends.
    input.choose(None);
    assert!(received(&input).is_empty());
}
