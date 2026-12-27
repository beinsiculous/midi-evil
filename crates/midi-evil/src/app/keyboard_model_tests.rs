//! The keyboard model through whole frames of the application: the key dispatch, the roll, the
//! announcer, the regions and undo together, read back from the accessibility tree egui builds.

use eframe::egui::accesskit;

use super::test_harness::*;
use super::*;
use crate::recording::{Recorder, RecordingTarget};

#[test]
fn an_inspector_edit_over_several_frames_keeps_the_cursor_off_the_twin() {
    let twin = note_at(60, 0, 480);
    let mut harness = Harness::new(project_with(&[&[twin, twin]]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    assert_eq!(harness.cursor(), Some(0));
    for velocity in [99, 98, 97] {
        let velocity_box = harness.node_with_value(f64::from(velocity + 1));
        harness.action(
            velocity_box,
            accesskit::Action::SetValue,
            Some(accesskit::ActionData::NumericValue(f64::from(velocity))),
        );
        harness.run(vec![]);
        assert_eq!(harness.cursor(), Some(0), "the drag went on editing note 0");
        assert_eq!(harness.notes(0)[0].velocity, velocity);
        assert_eq!(
            harness.notes(0)[1].velocity,
            100,
            "the twin was never touched"
        );
    }
}

#[test]
fn an_arrow_in_the_frame_after_f6_moves_the_cursor_and_focus_stays() {
    let mut harness = Harness::new(project_with(&[&[
        note_at(60, 0, 480),
        note_at(62, 480, 480),
    ]]));
    harness.run(vec![plain(egui::Key::F6)]);
    harness.run(vec![plain(egui::Key::F6)]);
    harness.run(vec![plain(egui::Key::F6), plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![]);
    assert!(
        harness.roll_focused(),
        "the arrow must not carry focus off the roll"
    );
    assert_eq!(harness.cursor(), Some(1));
}

#[test]
fn f6_from_a_bass_part_reaches_the_toolbar_and_shift_f6_returns() {
    let bass = [note_at(36, 0, 480), note_at(31, 480, 480)];
    let mut harness = Harness::new(project_with(&[&bass]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::F6)]);
    let focused = harness.focused();
    assert!(focused.is_some() && !harness.roll_focused());
    assert_eq!(
        focused.and_then(|widget| crate::regions::region_of(&harness.context, widget)),
        Some(crate::regions::Region::Toolbar)
    );
    harness.run(vec![press(egui::Key::F6, egui::Modifiers::SHIFT)]);
    assert!(harness.roll_focused());
}

#[test]
fn delete_then_tab_away_and_back_leaves_no_outcome_in_the_name() {
    let mut harness = Harness::new(project_with(&[&[
        note_at(60, 0, 480),
        note_at(62, 480, 480),
    ]]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::Delete)]);
    assert!(harness.announcements().contains(&"Removed.".to_owned()));
    harness.run(vec![]);
    assert_eq!(
        harness.roll_name(),
        "Piano roll, D 4, bar 1 beat 2, 1 beat, velocity 100"
    );
    harness.run(vec![plain(egui::Key::Tab)]);
    harness.run(vec![press(egui::Key::Tab, egui::Modifiers::SHIFT)]);
    let name = harness.roll_name().to_lowercase();
    assert!(
        !name.contains("deleted") && !name.contains("removed"),
        "{name}"
    );
}

#[test]
fn undoing_the_add_that_made_the_cursors_note_says_the_selection_was_reset() {
    let mut harness = Harness::new(project_with(&[&[]]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::Enter)]);
    assert_eq!(harness.cursor(), Some(0));
    harness.run(vec![press(egui::Key::Z, CONTROL)]);
    assert!(harness.notes(0).is_empty());
    assert_eq!(harness.cursor(), None);
    assert!(
        harness
            .announcements()
            .contains(&"The selection was reset.".to_owned())
    );
}

#[test]
fn a_held_arrow_publishes_one_name_at_rest_and_a_held_outcome_once_per_hold() {
    let notes: Vec<_> = (0..25).map(|index| note_at(60, index * 120, 120)).collect();
    let mut harness = Harness::new(project_with(&[&notes]));
    harness.focus_roll();
    let right = egui::Key::ArrowRight;
    harness.run_holding(vec![plain(right)]);
    let first = harness.roll_name();
    assert!(first.contains("bar 1 beat 1,"), "{first}");
    for _ in 0..19 {
        harness.run(vec![repeat(right)]);
        assert_eq!(
            harness.roll_name(),
            first,
            "a held key must not republish the name"
        );
    }
    assert_eq!(harness.cursor(), Some(19));
    harness.run(vec![release(right)]);
    assert!(
        harness.roll_name().contains("bar 2 beat 1.75,"),
        "{}",
        harness.roll_name()
    );

    for _ in 0..6 {
        harness.run(vec![press(egui::Key::ArrowUp, egui::Modifiers::SHIFT)]);
    }
    assert_eq!(harness.notes(0)[19].pitch, 127);
    let up = egui::Key::ArrowUp;
    let mut heard = Vec::new();
    for event in [
        plain(up),
        repeat(up),
        repeat(up),
        repeat(up),
        release(up),
        plain(up),
    ] {
        harness.run_holding(vec![event]);
        heard.extend(harness.announcements());
    }
    let refusals = heard
        .iter()
        .filter(|text| *text == "Cannot go higher.")
        .count();
    assert_eq!(refusals, 2, "once in the hold and once after it: {heard:?}");
}

#[test]
fn with_the_last_track_deleted_f6s_editor_stop_is_the_add_a_track_button() {
    let mut harness = Harness::new(project_with(&[
        &[note_at(60, 0, 480)],
        &[note_at(62, 0, 480)],
    ]));
    harness.focus_roll();
    harness.app.remove_selected_track();
    harness.run(vec![]);
    harness.app.remove_selected_track();
    harness.run(vec![]);
    harness.run(vec![]);
    harness.run(vec![press(egui::Key::F6, egui::Modifiers::SHIFT)]);
    let add = harness.node("+ Add a track to begin composing").0;
    assert_eq!(
        harness.focused().map(|widget| widget.accesskit_id()),
        Some(add)
    );
}

#[test]
fn undoing_a_twins_addition_puts_the_cursor_back_on_the_first_twin() {
    let twin = note_at(60, 0, 480);
    let mut harness = Harness::new(project_with(&[&[twin, twin]]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    assert_eq!(harness.cursor(), Some(0));
    harness.run(vec![plain(egui::Key::Enter)]);
    assert_eq!(harness.cursor(), Some(2));
    harness.run(vec![press(egui::Key::Z, CONTROL)]);
    assert_eq!(harness.notes(0).len(), 2);
    assert_eq!(
        harness.cursor(),
        Some(0),
        "back on the first twin, not on either by value"
    );
}

#[test]
fn the_one_note_buttons_edit_the_cursors_note_and_are_disabled_without_one() {
    let notes = [
        note_at(60, 0, 120),
        note_at(62, 120, 120),
        note_at(64, 960, 120),
    ];
    let mut harness = Harness::new(project_with(&[&notes]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.click("Later");
    harness.click("Later");
    assert_eq!(harness.cursor(), Some(0), "the same note moves twice");
    assert_eq!(
        harness.notes(0)[0].start_tick,
        240,
        "past its neighbour at 120"
    );
    harness.click("Longer");
    assert_eq!(harness.notes(0)[0].duration_ticks, 240);
    harness.click("Shorter");
    harness.click("Earlier");
    assert_eq!(harness.notes(0)[0], note_at(60, 120, 120));
    harness.click("Delete");
    assert_eq!(harness.notes(0).len(), 2);
    assert!(harness.announcements().contains(&"Removed.".to_owned()));
    harness.run(vec![plain(egui::Key::Escape)]);
    harness.run(vec![]);
    for label in ["Earlier", "Later", "Shorter", "Longer", "Delete"] {
        assert!(!harness.enabled(label), "{label} acts on no note");
    }
    assert!(harness.enabled("Add"));
}

#[test]
fn undoing_a_duplicated_track_never_leaves_the_cursor_on_another_tracks_note() {
    let mut harness = Harness::new(project_with(&[
        &[note_at(60, 0, 480)],
        &[note_at(64, 0, 480)],
    ]));
    harness.click("Track actions");
    // A new window or list is measured for one frame before it is there to be pressed.
    harness.run(vec![]);
    harness.click("Duplicate track");
    assert_eq!(harness.app.roll.selected_track, 1);
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    assert_eq!(harness.cursor(), Some(0));
    harness.run(vec![press(egui::Key::Z, CONTROL)]);
    assert_eq!(harness.app.project.tracks.len(), 2);
    assert_eq!(harness.app.roll.selected_track, 0);
    assert_eq!(harness.cursor(), None);
    harness.run(vec![plain(egui::Key::Delete)]);
    assert_eq!(harness.notes(1), &[note_at(64, 0, 480)]);
}

#[test]
fn undoing_a_move_past_a_neighbour_puts_the_cursor_on_the_moved_note() {
    let notes = [
        note_at(60, 0, 240),
        note_at(62, 60, 240),
        note_at(64, 960, 240),
    ];
    let mut harness = Harness::new(project_with(&[&notes]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![press(egui::Key::ArrowRight, CONTROL)]);
    assert_eq!(harness.notes(0)[0].start_tick, 120);
    harness.run(vec![press(egui::Key::Z, CONTROL)]);
    assert_eq!(harness.notes(0)[0].start_tick, 0);
    assert_eq!(harness.cursor(), Some(0));
    harness.run(vec![]);
    assert!(
        harness
            .roll_name()
            .starts_with("Piano roll, C 4, bar 1 beat 1,")
    );
}

#[test]
fn clean_overlaps_carries_the_cursor_with_its_note_through_a_re_sort_and_a_shortening() {
    let notes = [note_at(72, 192, 96), note_at(71, 288, 96)];
    let mut harness = Harness::new(project_with(&[&notes]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![press(egui::Key::ArrowLeft, CONTROL)]);
    harness.run(vec![press(egui::Key::ArrowLeft, CONTROL)]);
    assert_eq!(harness.cursor(), Some(1));
    harness.click("Clean overlaps");
    assert_eq!(harness.notes(0)[0].pitch, 71, "the clean re-sorted the two");
    assert_eq!(harness.cursor(), Some(0), "the cursor followed B 4");

    let overlap = [note_at(60, 0, 960), note_at(60, 480, 480)];
    let mut harness = Harness::new(project_with(&[&overlap]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.click("Clean overlaps");
    assert_eq!(harness.notes(0)[0].duration_ticks, 480);
    assert_eq!(harness.cursor(), Some(0), "followed by start and pitch");
}

#[test]
fn two_keys_in_one_frame_act_in_the_order_they_arrived() {
    let notes = [
        note_at(60, 0, 480),
        note_at(62, 480, 480),
        note_at(64, 960, 480),
    ];
    let mut harness = Harness::new(project_with(&[&notes]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::Delete), press(egui::Key::Z, CONTROL)]);
    assert_eq!(harness.notes(0).len(), 3, "the delete was undone");
    assert_eq!(harness.cursor(), Some(0));
    harness.run(vec![plain(egui::Key::ArrowUp)]);
    harness.run(vec![press(egui::Key::Z, CONTROL), plain(egui::Key::Delete)]);
    assert_eq!(
        harness.notes(0),
        &notes[1..],
        "the pitch was undone, then the note deleted"
    );
    harness.run(vec![plain(egui::Key::ArrowRight), plain(egui::Key::Delete)]);
    assert_eq!(
        harness.notes(0),
        &[notes[1]],
        "the note moved to was deleted"
    );
}

#[test]
fn escape_clears_the_cursor_so_quantize_reaches_every_note_and_again_leaves() {
    let notes = [note_at(60, 10, 470), note_at(62, 500, 470)];
    let mut harness = Harness::new(project_with(&[&notes]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::Escape)]);
    assert_eq!(harness.cursor(), None);
    assert!(
        harness.roll_focused(),
        "with a cursor, Escape is the roll's"
    );
    assert!(harness.announcements().contains(
        &"No note selected; Quantize, transpose and Copy apply to all notes.".to_owned()
    ));
    harness.click("Quantize");
    assert_eq!(
        harness.notes(0),
        &[note_at(60, 0, 480), note_at(62, 480, 480)]
    );
    harness.run(vec![plain(egui::Key::Escape)]);
    assert_eq!(
        harness.focused(),
        None,
        "without a cursor, Escape is egui's"
    );
}

#[test]
fn undo_during_a_take_restores_the_cursor_from_when_the_take_began() {
    let notes = [note_at(60, 0, 480), note_at(62, 480, 480)];
    let mut harness = Harness::new(project_with(&[&notes]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.app.recording_snapshot = Some(harness.app.editor_snapshot());
    harness.app.recorder = Some(Recorder::new(RecordingTarget::Track(0), 0, 1_920, None));
    harness.app.recording_started_at = Some(std::time::Instant::now());
    harness.run(vec![plain(egui::Key::ArrowLeft)]);
    assert_eq!(harness.cursor(), Some(0));
    harness.run(vec![press(egui::Key::Z, CONTROL)]);
    assert!(harness.app.recorder.is_none());
    assert_eq!(
        harness.cursor(),
        Some(1),
        "where it was when the take began"
    );
}

const EXTEND: egui::Modifiers = egui::Modifiers {
    shift: true,
    ..CONTROL
};

/// Four notes a beat apart: C, D, E and F.
fn four_notes() -> [evil_project::Note; 4] {
    [
        note_at(60, 0, 480),
        note_at(62, 480, 480),
        note_at(64, 960, 480),
        note_at(65, 1_440, 480),
    ]
}

fn pitches(harness: &Harness) -> Vec<u8> {
    harness.notes(0).iter().map(|note| note.pitch).collect()
}

#[test]
fn an_extended_selection_moves_together_and_one_undo_puts_back_the_notes_and_the_selection() {
    let mut harness = Harness::new(project_with(&[&four_notes()]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![press(egui::Key::ArrowRight, EXTEND)]);
    harness.key(press(egui::Key::ArrowRight, EXTEND));
    assert_eq!(harness.selected(), [0, 1, 2]);
    assert_eq!(harness.cursor(), Some(2));
    assert_eq!(
        harness.roll_name(),
        "Piano roll, E 4, bar 1 beat 3, 1 beat, velocity 100, 3 notes selected"
    );

    harness.key(plain(egui::Key::ArrowUp));
    assert_eq!(pitches(&harness), [61, 63, 65, 65]);
    assert_eq!(harness.selected(), [0, 1, 2], "an edit keeps the selection");
    assert!(
        harness.roll_name().contains("F 4,"),
        "the cursor's note moved with the others, so the name says the edit: {}",
        harness.roll_name()
    );

    harness.key(press(egui::Key::Z, CONTROL));
    assert_eq!(pitches(&harness), [60, 62, 64, 65]);
    assert_eq!(harness.selected(), [0, 1, 2]);
    assert_eq!(harness.cursor(), Some(2));

    harness.key(press(egui::Key::ArrowLeft, EXTEND));
    assert_eq!(
        harness.selected(),
        [0, 1],
        "the run shrinks back toward its start"
    );
    harness.key(plain(egui::Key::ArrowRight));
    assert_eq!(harness.selected(), [2], "a plain move is one note again");
    assert!(!harness.roll_name().contains("selected"));
}

#[test]
fn a_held_extension_repeats_and_is_one_name_at_rest() {
    let mut harness = Harness::new(project_with(&[&four_notes()]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run_holding(vec![press(egui::Key::ArrowRight, EXTEND)]);
    for _ in 0..2 {
        harness.run_holding(vec![egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: EXTEND,
        }]);
    }
    assert_eq!(harness.selected(), [0, 1, 2, 3]);
    harness.run(vec![egui::Event::Key {
        key: egui::Key::ArrowRight,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: EXTEND,
    }]);
    harness.run(vec![]);
    assert!(
        harness.roll_name().ends_with(", 4 notes selected"),
        "{}",
        harness.roll_name()
    );
}

#[test]
fn select_all_then_delete_empties_the_track_and_says_how_many_went() {
    let mut harness = Harness::new(project_with(&[&four_notes()]));
    harness.focus_roll();
    harness.key(press(egui::Key::A, CONTROL));
    assert_eq!(harness.selected(), [0, 1, 2, 3]);
    assert!(harness.roll_name().ends_with(", 4 notes selected"));
    harness.run(vec![press(egui::Key::A, CONTROL)]);
    assert!(
        harness
            .announcements()
            .contains(&"Every note is selected already.".to_owned())
    );
    harness.run(vec![plain(egui::Key::Delete)]);
    assert!(
        harness
            .announcements()
            .contains(&"Removed 4 notes.".to_owned())
    );
    assert!(harness.notes(0).is_empty());
    harness.key(press(egui::Key::Z, CONTROL));
    assert_eq!(harness.notes(0).len(), 4);
    assert_eq!(
        harness.selected(),
        [0, 1, 2, 3],
        "undo puts back what was selected"
    );
}

#[test]
fn the_toolbar_and_the_note_bar_act_on_the_selected_notes_and_say_how_many() {
    let mut harness = Harness::new(project_with(&[&[
        note_at(60, 10, 470),
        note_at(62, 490, 470),
        note_at(64, 970, 470),
    ]]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.key(press(egui::Key::ArrowRight, EXTEND));
    let heard_after = |harness: &mut Harness, button: &str| {
        harness.click(button);
        let mut announced = harness.announcements();
        harness.run(vec![]);
        announced.extend(harness.announcements());
        announced
    };
    assert!(
        heard_after(&mut harness, "Quantize")
            .contains(&"Quantized the 2 selected notes.".to_owned())
    );
    let starts: Vec<u64> = harness
        .notes(0)
        .iter()
        .map(|note| note.start_tick)
        .collect();
    assert_eq!(starts, [0, 480, 970], "the third note was not selected");
    harness.click("Transpose");
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(
        heard_after(&mut harness, "+1")
            .contains(&"Moved the 2 selected notes a semitone up.".to_owned())
    );
    assert_eq!(pitches(&harness), [61, 63, 64]);
    assert_eq!(harness.selected(), [0, 1]);

    assert!(heard_after(&mut harness, "Copy").contains(&"Copied 2 notes.".to_owned()));
    harness.click("Paste");
    harness.run(vec![]);
    assert_eq!(harness.notes(0).len(), 5);
    assert_eq!(
        harness.selected(),
        [3, 4],
        "the pasted notes are the selection"
    );

    harness.click("Delete");
    harness.run(vec![]);
    assert_eq!(pitches(&harness), [61, 63, 64]);
}

#[test]
fn the_select_all_button_does_what_its_chord_does() {
    let mut harness = Harness::new(project_with(&[&four_notes()]));
    harness.run(vec![]);
    harness.click("Select all");
    harness.run(vec![]);
    assert_eq!(harness.selected(), [0, 1, 2, 3]);
}

#[test]
fn the_add_to_selection_toggle_is_a_named_control_that_says_whether_it_is_on() {
    let mut harness = Harness::new(project_with(&[&four_notes()]));
    harness.run(vec![]);
    let toggled = |harness: &Harness| harness.node("Add to selection").1.toggled();
    assert_eq!(toggled(&harness), Some(accesskit::Toggled::False));
    harness.click("Add to selection");
    harness.run(vec![]);
    assert_eq!(toggled(&harness), Some(accesskit::Toggled::True));
    assert_eq!(pitches(&harness), [60, 62, 64, 65], "it edits no note");
}

#[test]
fn clean_overlaps_re_sorts_the_notes_and_the_selection_follows_every_one_of_them() {
    let mut harness = Harness::new(project_with(&[&[
        note_at(60, 0, 960),
        note_at(60, 480, 480),
        note_at(62, 0, 480),
    ]]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.key(press(egui::Key::ArrowRight, EXTEND));
    assert_eq!(
        harness.selected(),
        [0, 2],
        "the two notes that start the bar"
    );
    harness.click("Clean overlaps");
    harness.run(vec![]);
    assert_eq!(
        harness.notes(0),
        [
            note_at(60, 0, 480),
            note_at(62, 0, 480),
            note_at(60, 480, 480)
        ]
    );
    assert_eq!(
        harness.selected(),
        [0, 1],
        "the same two notes, where the re-sort put them"
    );
    assert_eq!(harness.cursor(), Some(1));
}

#[test]
fn a_selection_narrowed_to_the_cursors_note_by_a_re_sort_is_announced() {
    // Two notes no value can tell apart, and a third: after Clean overlaps the twin cannot be
    // proved the same note, and the cursor's can.
    let mut harness = Harness::new(project_with(&[&[
        note_at(60, 0, 480),
        note_at(60, 0, 480),
        note_at(62, 240, 480),
        note_at(62, 480, 480),
    ]]));
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.key(press(egui::Key::ArrowRight, EXTEND));
    assert_eq!(harness.selected(), [1, 2]);
    harness.click("Clean overlaps");
    assert!(
        harness
            .announcements()
            .contains(&"Only the cursor's note is still selected.".to_owned())
    );
    assert_eq!(harness.selected(), [2]);
    assert_eq!(harness.notes(0)[2], note_at(62, 240, 240));
}

#[test]
fn m_keeps_a_note_selected_while_the_arrows_pass_another_and_copy_takes_both() {
    let mut harness = Harness::new(project_with(&[&four_notes()]));
    harness.focus_roll();
    harness.key(plain(egui::Key::Home));
    harness.run(vec![plain(egui::Key::M)]);
    assert!(
        harness
            .announcements()
            .contains(&"Marked 1 note.".to_owned())
    );
    harness.run(vec![]);
    assert!(harness.roll_name().ends_with(", marked"));
    harness.key(plain(egui::Key::ArrowRight));
    harness.key(plain(egui::Key::ArrowRight));
    assert_eq!(harness.selected(), [0, 2]);
    assert!(
        harness.roll_name().ends_with(", 2 notes selected"),
        "{}",
        harness.roll_name()
    );
    assert!(!harness.roll_name().contains("marked"));
    harness.click("Copy");
    let mut heard = harness.announcements();
    harness.run(vec![]);
    heard.extend(harness.announcements());
    assert!(heard.contains(&"Copied 2 notes.".to_owned()), "{heard:?}");
}
