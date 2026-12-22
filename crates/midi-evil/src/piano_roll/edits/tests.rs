use super::*;

const GRID: EditGrid = EditGrid {
    snap: 120,
    beat: 480,
    pattern_length: None,
};

/// `apply` on one selected note, or none: the form every test of the one-note model uses.
fn apply(
    notes: &mut Vec<Note>,
    cursor: Option<usize>,
    command: RollCommand,
    grid: EditGrid,
) -> Edited {
    super::apply(notes, &Selection::of_cursor(cursor), command, grid)
}

fn note_at(pitch: u8, start_tick: u64, duration_ticks: u64) -> Note {
    Note {
        pitch,
        velocity: 100,
        start_tick,
        duration_ticks,
    }
}

#[test]
fn the_cursor_walks_by_start_then_pitch_then_index() {
    let mut notes = vec![
        note_at(64, 480, 120),
        note_at(60, 0, 120),
        note_at(62, 0, 120),
    ];
    assert_eq!(walk_order(&notes), vec![1, 2, 0]);
    let first = apply(&mut notes, None, RollCommand::Next, GRID);
    assert_eq!(first, Edited::new(Some(1), Outcome::Moved));
    assert_eq!(
        apply(&mut notes, first.cursor(), RollCommand::Next, GRID).cursor(),
        Some(2)
    );
    assert_eq!(
        apply(&mut notes, None, RollCommand::Previous, GRID).cursor(),
        Some(0)
    );
    assert_eq!(
        apply(&mut notes, Some(1), RollCommand::Last, GRID).cursor(),
        Some(0)
    );
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::First, GRID).cursor(),
        Some(1)
    );
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::Next, GRID),
        Edited::new(Some(0), Outcome::AlreadyLast)
    );
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::Last, GRID),
        Edited::new(Some(0), Outcome::AlreadyLast)
    );
    assert_eq!(
        apply(&mut notes, Some(1), RollCommand::Previous, GRID),
        Edited::new(Some(1), Outcome::AlreadyFirst)
    );
    assert_eq!(
        apply(&mut notes, Some(1), RollCommand::First, GRID),
        Edited::new(Some(1), Outcome::AlreadyFirst)
    );
}

#[test]
fn pitch_is_clamped_at_127_and_at_0() {
    let mut notes = vec![note_at(120, 0, 120)];
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::OctaveUp, GRID).outcome,
        Outcome::Edited
    );
    assert_eq!(notes[0].pitch, MAX_PITCH);
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::PitchUp, GRID),
        Edited::new(Some(0), Outcome::AlreadyHighest)
    );
    assert_eq!(notes[0].pitch, MAX_PITCH);
    notes[0].pitch = 5;
    apply(&mut notes, Some(0), RollCommand::OctaveDown, GRID);
    assert_eq!(notes[0].pitch, 0);
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::PitchDown, GRID).outcome,
        Outcome::AlreadyLowest
    );
}

#[test]
fn a_move_saturates_at_tick_0_and_at_the_patterns_last_snap() {
    let mut notes = vec![note_at(60, 60, 120)];
    apply(&mut notes, Some(0), RollCommand::Earlier, GRID);
    assert_eq!(notes[0].start_tick, 0);
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::Earlier, GRID).outcome,
        Outcome::AlreadyAtStart
    );
    let pattern = EditGrid {
        pattern_length: Some(480),
        ..GRID
    };
    notes[0].start_tick = 240;
    apply(&mut notes, Some(0), RollCommand::Later, pattern);
    assert_eq!(notes[0].start_tick, 360);
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::Later, pattern).outcome,
        Outcome::AlreadyAtEnd
    );
    assert_eq!(notes[0].start_tick, 360);
}

#[test]
fn a_note_is_never_shorter_than_one_snap() {
    let mut notes = vec![note_at(60, 0, 250)];
    apply(&mut notes, Some(0), RollCommand::Shorter, GRID);
    assert_eq!(notes[0].duration_ticks, 130);
    apply(&mut notes, Some(0), RollCommand::Shorter, GRID);
    assert_eq!(notes[0].duration_ticks, 120);
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::Shorter, GRID).outcome,
        Outcome::AlreadyShortest
    );
    apply(&mut notes, Some(0), RollCommand::Longer, GRID);
    assert_eq!(notes[0].duration_ticks, 240);
}

#[test]
fn enter_adds_a_beat_after_the_cursor_or_middle_c_at_tick_0() {
    let mut notes = Vec::new();
    let added = apply(&mut notes, None, RollCommand::Add, GRID);
    assert_eq!(added, Edited::new(Some(0), Outcome::Added));
    assert_eq!(notes[0], note_at(MIDDLE_C, 0, 480));
    notes[0].pitch = 64;
    let after = apply(&mut notes, Some(0), RollCommand::Add, GRID);
    assert_eq!(after, Edited::new(Some(1), Outcome::Added));
    assert_eq!(notes[1], note_at(64, 480, 480));
}

#[test]
fn enter_with_no_room_in_a_shared_pattern_adds_nothing() {
    let pattern = EditGrid {
        pattern_length: Some(1_920),
        ..GRID
    };
    let mut notes = vec![note_at(60, 1_440, 480)];
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::Add, pattern),
        Edited::new(Some(0), Outcome::NoRoom)
    );
    assert_eq!(notes.len(), 1);
}

#[test]
fn delete_moves_to_the_next_note_else_the_previous_else_none() {
    let mut notes = vec![
        note_at(60, 0, 120),
        note_at(62, 480, 120),
        note_at(64, 960, 120),
    ];
    assert_eq!(
        apply(&mut notes, Some(1), RollCommand::Delete, GRID),
        Edited::new(Some(1), Outcome::Deleted { count: 1 })
    );
    assert_eq!(notes[1].pitch, 64);
    assert_eq!(
        apply(&mut notes, Some(1), RollCommand::Delete, GRID).cursor(),
        Some(0)
    );
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::Delete, GRID),
        Edited::new(None, Outcome::Deleted { count: 1 })
    );
    assert_eq!(
        apply(&mut notes, None, RollCommand::Delete, GRID),
        Edited::new(None, Outcome::Empty)
    );
}

#[test]
fn an_edit_with_no_cursor_says_so_and_changes_nothing() {
    let mut notes = vec![note_at(60, 0, 120)];
    let before = notes.clone();
    for command in [
        RollCommand::PitchUp,
        RollCommand::Earlier,
        RollCommand::Later,
        RollCommand::Shorter,
        RollCommand::Longer,
        RollCommand::Delete,
        RollCommand::ClearSelection,
    ] {
        assert_eq!(
            apply(&mut notes, None, command, GRID),
            Edited::new(None, Outcome::NoSelection),
            "{command:?}"
        );
    }
    assert_eq!(notes, before);
    assert_eq!(
        apply(&mut notes, Some(0), RollCommand::ClearSelection, GRID),
        Edited::new(None, Outcome::Cleared)
    );
}

#[test]
fn chords_are_told_apart_by_their_modifiers() {
    let command = egui::Modifiers::COMMAND;
    let shift = egui::Modifiers::SHIFT;
    let none = egui::Modifiers::NONE;
    let right = egui::Key::ArrowRight;
    assert_eq!(RollCommand::from_key(right, none), Some(RollCommand::Next));
    assert_eq!(
        RollCommand::from_key(right, command),
        Some(RollCommand::Later)
    );
    assert_eq!(
        RollCommand::from_key(right, shift),
        Some(RollCommand::Longer)
    );
    assert_eq!(RollCommand::from_key(right, egui::Modifiers::ALT), None);
    assert_eq!(RollCommand::from_key(egui::Key::Tab, none), None);
    assert_eq!(RollCommand::from_key(egui::Key::Z, command), None);
    for command in RollCommand::ALL {
        let (modifier, key) = command.chord();
        let modifiers = match modifier {
            ChordModifier::None => none,
            ChordModifier::Shift => shift,
            ChordModifier::Command => egui::Modifiers::COMMAND,
            ChordModifier::CommandShift => egui::Modifiers::COMMAND | shift,
            ChordModifier::Alt => unreachable!("the roll binds no Alt chord"),
        };
        assert_eq!(RollCommand::from_key(key, modifiers), Some(command));
    }
}

#[test]
fn the_pointer_edits_stay_inside_a_pattern_and_keep_a_snap_of_length() {
    let pattern = EditGrid {
        pattern_length: Some(1_920),
        ..GRID
    };
    let mut notes = Vec::new();
    assert_eq!(
        add_at(&mut notes, 60, 5_000, pattern),
        Edited::new(Some(0), Outcome::Added)
    );
    assert_eq!(notes[0].start_tick, 1_800);
    assert_eq!(
        move_selection_to(&mut notes, &Selection::one(0), 0, 62, 9_999, pattern).outcome,
        Outcome::Edited
    );
    assert_eq!((notes[0].pitch, notes[0].start_tick), (62, 1_800));
    assert_eq!(
        resize_selection_to(&mut notes, &Selection::one(0), 0, 0, pattern).outcome,
        Outcome::Edited
    );
    assert_eq!(notes[0].duration_ticks, 120);
    assert_eq!(select(&notes, Some(3)).cursor(), None);
}

/// Five notes a beat apart, a semitone apart, in list order.
fn scale() -> Vec<Note> {
    (0..5)
        .map(|step| note_at(60 + step, u64::from(step) * 480, 480))
        .collect()
}

fn selected(cursor: usize, notes: &[usize]) -> Selection {
    Selection::of(cursor, notes.iter().copied())
}

#[test]
fn an_extension_grows_from_where_it_began_shrinks_back_through_it_and_grows_the_other_way() {
    let mut notes = scale();
    let mut selection = Selection::one(2);
    for (command, cursor, expected) in [
        (RollCommand::ExtendNext, 3, &[2, 3][..]),
        (RollCommand::ExtendNext, 4, &[2, 3, 4]),
        (RollCommand::ExtendPrevious, 3, &[2, 3]),
        (RollCommand::ExtendPrevious, 2, &[2]),
        (RollCommand::ExtendPrevious, 1, &[1, 2]),
        (RollCommand::ExtendFirst, 0, &[0, 1, 2]),
        (RollCommand::ExtendLast, 4, &[2, 3, 4]),
    ] {
        let result = super::apply(&mut notes, &selection, command, GRID);
        assert_eq!(result.outcome, Outcome::Moved, "{command:?}");
        assert_eq!(result.cursor(), Some(cursor), "{command:?}");
        assert_eq!(result.selection.notes(), expected, "{command:?}");
        selection = result.selection;
    }
    let refused = super::apply(&mut notes, &selection, RollCommand::ExtendNext, GRID);
    assert_eq!(refused.outcome, Outcome::AlreadyLast);
    assert_eq!(
        refused.selection, selection,
        "a refusal changes no selection"
    );
    assert_eq!(notes, scale(), "selecting changes no note");
}

#[test]
fn an_extension_follows_the_walk_not_the_list() {
    // In walk order: index 2 (tick 0), index 0 (tick 480), index 1 (tick 960).
    let mut notes = vec![
        note_at(60, 480, 120),
        note_at(62, 960, 120),
        note_at(64, 0, 120),
    ];
    let extended = super::apply(
        &mut notes,
        &Selection::one(2),
        RollCommand::ExtendNext,
        GRID,
    );
    assert_eq!(extended.selection.notes(), [0, 2]);
    assert_eq!(extended.cursor(), Some(0));
}

#[test]
fn an_extension_with_nothing_selected_is_the_plain_move() {
    let mut notes = scale();
    let none = Selection::none();
    for (command, cursor) in [
        (RollCommand::ExtendNext, 0),
        (RollCommand::ExtendFirst, 0),
        (RollCommand::ExtendPrevious, 4),
        (RollCommand::ExtendLast, 4),
    ] {
        assert_eq!(
            super::apply(&mut notes, &none, command, GRID),
            Edited::new(Some(cursor), Outcome::Moved),
            "{command:?}"
        );
    }
}

#[test]
fn a_plain_move_goes_back_to_one_note_and_a_refused_one_changes_nothing() {
    let mut notes = scale();
    assert_eq!(
        super::apply(
            &mut notes,
            &selected(3, &[1, 2, 3]),
            RollCommand::Next,
            GRID
        ),
        Edited::new(Some(4), Outcome::Moved)
    );
    let at_the_end = selected(4, &[3, 4]);
    let refused = super::apply(&mut notes, &at_the_end, RollCommand::Next, GRID);
    assert_eq!(refused.outcome, Outcome::AlreadyLast);
    assert_eq!(refused.selection, at_the_end);
}

#[test]
fn select_all_takes_every_note_keeps_the_cursor_and_says_when_there_is_nothing_more() {
    let mut notes = scale();
    let all = super::apply(&mut notes, &Selection::one(2), RollCommand::SelectAll, GRID);
    assert_eq!(all.outcome, Outcome::Moved);
    assert_eq!(all.cursor(), Some(2));
    assert_eq!(all.selection.notes(), [0, 1, 2, 3, 4]);
    assert_eq!(
        super::apply(&mut notes, &all.selection, RollCommand::SelectAll, GRID).outcome,
        Outcome::AlreadyAllSelected
    );
    let mut unsorted = vec![note_at(60, 480, 120), note_at(62, 0, 120)];
    let from_nothing = super::apply(
        &mut unsorted,
        &Selection::none(),
        RollCommand::SelectAll,
        GRID,
    );
    assert_eq!(
        from_nothing.cursor(),
        Some(1),
        "the cursor goes to the first note of the walk"
    );
    assert_eq!(
        super::apply(
            &mut Vec::new(),
            &Selection::none(),
            RollCommand::SelectAll,
            GRID
        ),
        Edited::new(None, Outcome::Empty)
    );
}

#[test]
fn several_notes_move_as_one_by_the_whole_step_or_not_at_all() {
    let mut notes = scale();
    let middle = selected(2, &[1, 2, 3]);
    let up = super::apply(&mut notes, &middle, RollCommand::PitchUp, GRID);
    assert_eq!(up.outcome, Outcome::Edited);
    assert_eq!(up.selection, middle, "an edit keeps the selection");
    let pitches = |notes: &[Note]| notes.iter().map(|note| note.pitch).collect::<Vec<_>>();
    assert_eq!(pitches(&notes), [60, 62, 63, 64, 64]);
    super::apply(&mut notes, &middle, RollCommand::OctaveUp, GRID);
    assert_eq!(pitches(&notes), [60, 74, 75, 76, 64]);

    // The highest note has seven semitones of room: an octave asked for is an octave or nothing.
    notes[3].pitch = 120;
    let before = notes.clone();
    assert_eq!(
        super::apply(&mut notes, &middle, RollCommand::OctaveUp, GRID).outcome,
        Outcome::AlreadyHighest
    );
    assert_eq!(notes, before, "a refusal changes no note");
    assert_eq!(
        super::apply(&mut notes, &middle, RollCommand::PitchUp, GRID).outcome,
        Outcome::Edited,
        "a semitone still fits"
    );
    // One note alone still stops at the limit, as it always did.
    super::apply(&mut notes, &Selection::one(3), RollCommand::OctaveUp, GRID);
    assert_eq!(notes[3].pitch, 127);

    notes[1].pitch = 5;
    assert_eq!(
        super::apply(&mut notes, &middle, RollCommand::OctaveDown, GRID).outcome,
        Outcome::AlreadyLowest
    );
    assert_eq!(notes[1].pitch, 5);
}

#[test]
fn several_notes_keep_their_distances_in_time_and_stay_on_the_grid_they_were_on() {
    let starts = |notes: &[Note]| notes.iter().map(|note| note.start_tick).collect::<Vec<_>>();
    let mut notes = vec![
        note_at(60, 180, 120),
        note_at(62, 480, 120),
        note_at(64, 960, 120),
    ];
    let first_two = selected(0, &[0, 1]);
    assert_eq!(
        super::apply(&mut notes, &first_two, RollCommand::Earlier, GRID).outcome,
        Outcome::Edited
    );
    assert_eq!(starts(&notes), [60, 360, 960]);
    // Sixty ticks of room before the start: less than a snap, so neither note moves.
    assert_eq!(
        super::apply(&mut notes, &first_two, RollCommand::Earlier, GRID).outcome,
        Outcome::AlreadyAtStart
    );
    assert_eq!(starts(&notes), [60, 360, 960]);

    let pattern = EditGrid {
        pattern_length: Some(1_920),
        ..GRID
    };
    let mut notes = vec![note_at(60, 1_200, 120), note_at(62, 1_620, 120)];
    let both = selected(0, &[0, 1]);
    super::apply(&mut notes, &both, RollCommand::Later, pattern);
    assert_eq!(starts(&notes), [1_320, 1_740]);
    // The pattern's last start is 1,800: sixty ticks of room for the later note.
    assert_eq!(
        super::apply(&mut notes, &both, RollCommand::Later, pattern).outcome,
        Outcome::AlreadyAtEnd
    );
    assert_eq!(starts(&notes), [1_320, 1_740]);
}

#[test]
fn several_notes_change_length_by_one_snap_or_not_at_all() {
    let lengths = |notes: &[Note]| {
        notes
            .iter()
            .map(|note| note.duration_ticks)
            .collect::<Vec<_>>()
    };
    let mut notes = vec![
        note_at(60, 0, 480),
        note_at(62, 480, 300),
        note_at(64, 960, 480),
    ];
    let first_two = selected(1, &[0, 1]);
    super::apply(&mut notes, &first_two, RollCommand::Shorter, GRID);
    assert_eq!(lengths(&notes), [360, 180, 480]);
    assert_eq!(
        super::apply(&mut notes, &first_two, RollCommand::Shorter, GRID).outcome,
        Outcome::AlreadyShortest,
        "one note with less than a snap to lose holds the others, and the refusal says so"
    );
    assert_eq!(lengths(&notes), [360, 180, 480]);
    super::apply(&mut notes, &first_two, RollCommand::Longer, GRID);
    assert_eq!(lengths(&notes), [480, 300, 480]);
    notes[0].duration_ticks = u64::MAX - 100;
    assert_eq!(
        super::apply(&mut notes, &first_two, RollCommand::Longer, GRID).outcome,
        Outcome::AlreadyLongest
    );
    assert_eq!(notes[1].duration_ticks, 300);
}

#[test]
fn delete_removes_every_selected_note_and_leaves_the_cursor_on_the_nearest_survivor() {
    let pitches = |notes: &[Note]| notes.iter().map(|note| note.pitch).collect::<Vec<_>>();
    let mut notes = scale();
    let deleted = super::apply(&mut notes, &selected(1, &[1, 2]), RollCommand::Delete, GRID);
    assert_eq!(deleted, Edited::new(Some(1), Outcome::Deleted { count: 2 }));
    assert_eq!(pitches(&notes), [60, 63, 64]);

    // Both ends of the walk selected: a note between them survives, and the cursor finds it.
    let mut notes = scale();
    let from_the_last = super::apply(&mut notes, &selected(4, &[0, 4]), RollCommand::Delete, GRID);
    assert_eq!(from_the_last.cursor(), Some(2));
    assert_eq!(notes[2].pitch, 63, "the last survivor before the cursor");
    let mut notes = scale();
    let from_the_first = super::apply(&mut notes, &selected(0, &[0, 4]), RollCommand::Delete, GRID);
    assert_eq!(from_the_first.cursor(), Some(0));
    assert_eq!(notes[0].pitch, 61, "the first survivor after the cursor");

    let mut notes = scale();
    let everything = super::apply(
        &mut notes,
        &selected(2, &[0, 1, 2, 3, 4]),
        RollCommand::Delete,
        GRID,
    );
    assert_eq!(everything, Edited::new(None, Outcome::Deleted { count: 5 }));
    assert!(notes.is_empty());
}

#[test]
fn enter_adds_after_the_cursors_note_and_selects_the_new_note_alone() {
    let mut notes = scale();
    let added = super::apply(&mut notes, &selected(1, &[0, 1]), RollCommand::Add, GRID);
    assert_eq!(added, Edited::new(Some(5), Outcome::Added));
    assert_eq!((notes[5].pitch, notes[5].start_tick), (61, 960));
}

#[test]
fn a_selection_made_for_other_notes_is_no_selection() {
    let mut notes = scale();
    let stale = selected(1, &[1, 9]);
    assert_eq!(
        super::apply(&mut notes, &stale, RollCommand::PitchUp, GRID),
        Edited::new(None, Outcome::NoSelection)
    );
    assert_eq!(notes, scale());
    assert_eq!(
        super::apply(&mut notes, &stale, RollCommand::Next, GRID),
        Edited::new(Some(0), Outcome::Moved)
    );
}

#[test]
fn a_selection_holds_its_cursor_and_its_anchor_sorted_and_once() {
    let selection = Selection::extended(7, 2, [5, 2, 5]);
    assert_eq!(selection.notes(), [2, 5, 7]);
    assert_eq!((selection.cursor(), selection.anchor()), (Some(2), Some(7)));
    assert!(selection.holds(5) && !selection.holds(3));
    assert!(Selection::none().is_empty());
    assert_eq!(Selection::of_cursor(Some(3)), Selection::one(3));
}

#[test]
fn a_press_on_a_note_keeps_a_selection_that_holds_it_and_replaces_one_that_does_not() {
    let notes = scale();
    let held = selected(1, &[1, 2, 3]);
    assert_eq!(
        grab(&notes, &held, 3, false).selection,
        selected(3, &[1, 2, 3]),
        "the cursor goes to the note under the pointer"
    );
    assert_eq!(grab(&notes, &held, 0, false).selection, Selection::one(0));
    assert_eq!(
        grab(&notes, &held, 0, true).selection,
        selected(0, &[0, 1, 2, 3]),
        "adding, it joins them"
    );
    assert_eq!(grab(&notes, &held, 9, true).selection, Selection::none());
    assert_eq!(
        grab(&notes, &selected(1, &[1, 9]), 2, true).selection,
        Selection::one(2),
        "a selection made for other notes is none"
    );
}

#[test]
fn a_toggled_note_joins_or_leaves_and_the_cursor_is_never_left_on_a_note_taken_out() {
    // Walk order is 1, 2, 0: the first note listed starts last.
    let notes = vec![
        note_at(64, 480, 120),
        note_at(60, 0, 120),
        note_at(62, 0, 120),
    ];
    let joined = toggle(&notes, &Selection::one(0), 2).selection;
    assert_eq!(joined, selected(2, &[0, 2]));
    let all = toggle(&notes, &joined, 1).selection;
    assert_eq!(all, selected(1, &[0, 1, 2]));
    assert_eq!(
        toggle(&notes, &all, 1).selection,
        selected(2, &[0, 2]),
        "the cursor's note taken out: the first left in walk order, not in the list"
    );
    assert_eq!(
        toggle(&notes, &all, 0).selection,
        selected(1, &[1, 2]),
        "another note taken out leaves the cursor where it was"
    );
    let extended = Selection::extended(0, 2, [0, 1, 2]);
    assert_eq!(
        toggle(&notes, &extended, 0).selection.anchor(),
        Some(2),
        "an anchor taken out is the cursor's note"
    );
    assert_eq!(
        toggle(&notes, &Selection::one(1), 1).selection,
        Selection::none()
    );
    assert_eq!(
        toggle(&notes, &Selection::none(), 1).selection,
        Selection::one(1)
    );
    assert_eq!(toggle(&notes, &joined, 7).selection, joined);
}

#[test]
fn the_notes_a_rectangle_touched_replace_the_selection_or_join_it() {
    let notes = vec![
        note_at(64, 480, 120),
        note_at(60, 0, 120),
        note_at(62, 0, 120),
    ];
    let held = selected(0, &[0, 1]);
    assert_eq!(
        select_touched(&notes, &held, &[2, 0], false).selection,
        selected(0, &[0, 2]),
        "the cursor stays on a note still selected"
    );
    assert_eq!(
        select_touched(&notes, &held, &[2, 1], false).selection,
        selected(1, &[1, 2]),
        "and goes to the first in walk order when its note is not"
    );
    assert_eq!(
        select_touched(&notes, &held, &[2], true).selection,
        selected(0, &[0, 1, 2])
    );
    assert_eq!(
        select_touched(&notes, &held, &[], true).selection,
        held,
        "adding nothing changes nothing"
    );
    assert_eq!(
        select_touched(&notes, &held, &[], false).selection,
        Selection::none()
    );
    assert_eq!(
        select_touched(&notes, &selected(0, &[0, 8]), &[2, 5], true).selection,
        Selection::one(2),
        "neither a stale selection nor a stale touch names a note"
    );
}

#[test]
fn a_dragged_note_takes_the_selection_with_it_and_every_note_keeps_its_place_against_it() {
    let places = |notes: &[Note]| {
        notes
            .iter()
            .map(|note| (note.pitch, note.start_tick))
            .collect::<Vec<_>>()
    };
    let mut notes = vec![
        note_at(60, 240, 120),
        note_at(64, 480, 120),
        note_at(67, 960, 120),
        note_at(72, 1_440, 120),
    ];
    let chord = selected(0, &[0, 1, 2]);
    let moved = move_selection_to(&mut notes, &chord, 1, 66, 720, GRID);
    assert_eq!(moved.outcome, Outcome::Edited);
    assert_eq!(moved.selection, selected(1, &[0, 1, 2]));
    assert_eq!(
        places(&notes),
        [(62, 480), (66, 720), (69, 1_200), (72, 1_440)],
        "the note outside the selection stays"
    );
    assert_eq!(
        move_selection_to(&mut notes, &chord, 1, 66, 720, GRID).outcome,
        Outcome::Moved,
        "a pointer that has not left the note's place changes nothing"
    );

    // The earliest note has four snaps before it: the held note stops four snaps back, on a
    // grid line, not at the tick the pointer asked for and not short of it by a part of a snap.
    move_selection_to(&mut notes, &chord, 1, 66, 0, GRID);
    assert_eq!(places(&notes)[..3], [(62, 0), (66, 240), (69, 720)]);
    notes[0].start_tick = 60;
    move_selection_to(&mut notes, &chord, 1, 66, 0, GRID);
    assert_eq!(
        places(&notes)[..3],
        [(62, 60), (66, 240), (69, 720)],
        "sixty ticks of room is less than a snap, so nothing moves"
    );
    move_selection_to(&mut notes, &chord, 1, 66, 60, GRID);
    assert_eq!(
        places(&notes)[..3],
        [(62, 0), (66, 180), (69, 660)],
        "a place the pointer asked for and every note can reach is taken as it is"
    );

    // In pitch the selection goes as far as its highest and lowest notes have room for.
    move_selection_to(&mut notes, &chord, 1, 127, 180, GRID);
    assert_eq!(places(&notes)[..3], [(120, 0), (124, 180), (127, 660)]);
    move_selection_to(&mut notes, &chord, 1, 0, 180, GRID);
    assert_eq!(places(&notes)[..3], [(0, 0), (4, 180), (7, 660)]);

    // A note outside the selection, or one selected alone, is dragged alone.
    let alone = move_selection_to(&mut notes, &chord, 3, 70, 1_200, GRID);
    assert_eq!(alone.selection, Selection::one(3));
    assert_eq!(places(&notes), [(0, 0), (4, 180), (7, 660), (70, 1_200)]);
    assert_eq!(
        move_selection_to(&mut notes, &chord, 9, 70, 1_200, GRID).outcome,
        Outcome::NoSelection
    );
}

#[test]
fn a_dragged_selection_stops_together_at_a_patterns_last_start() {
    let pattern = EditGrid {
        pattern_length: Some(1_920),
        ..GRID
    };
    let mut notes = vec![
        note_at(60, 480, 120),
        note_at(62, 960, 120),
        note_at(64, 1_440, 120),
    ];
    let all = selected(0, &[0, 1, 2]);
    // The last note has three snaps before the pattern's last start, 1,800.
    let moved = move_selection_to(&mut notes, &all, 0, 60, 5_040, pattern);
    assert_eq!(moved.outcome, Outcome::Edited);
    assert_eq!(
        notes.iter().map(|note| note.start_tick).collect::<Vec<_>>(),
        [840, 1_320, 1_800]
    );
    assert_eq!(
        move_selection_to(&mut notes, &all, 0, 60, 5_040, pattern).outcome,
        Outcome::Moved
    );
}

#[test]
fn marked_notes_stay_selected_while_the_cursor_walks_past_others() {
    let mut notes = scale();
    let mut press =
        |selection: &Selection, command| super::apply(&mut notes, selection, command, GRID);
    let marked = press(&Selection::one(0), RollCommand::Mark);
    assert_eq!(marked.outcome, Outcome::Marked { count: 1 });
    let passing = press(&marked.selection, RollCommand::Next);
    assert_eq!(passing.selection.notes(), [0, 1]);
    assert!(!passing.selection.marks_the_cursor());
    let past = press(&passing.selection, RollCommand::Next);
    assert_eq!(past.selection.notes(), [0, 2], "the note between is let go");

    // A run joins the marked note, and marking it all lets another place join both.
    let run = press(&past.selection, RollCommand::ExtendNext);
    assert_eq!(run.selection.notes(), [0, 2, 3]);
    let run = press(&run.selection, RollCommand::Mark);
    assert_eq!(run.outcome, Outcome::Marked { count: 3 });
    let away = press(&run.selection, RollCommand::Next);
    assert_eq!(away.selection.notes(), [0, 2, 3, 4]);

    // The mark comes off the cursor's note alone, which goes when the cursor does.
    let back = press(&away.selection, RollCommand::Previous);
    assert_eq!(back.selection.notes(), [0, 2, 3]);
    assert!(back.selection.marks_the_cursor());
    let unmarked = press(&back.selection, RollCommand::Mark);
    assert_eq!(unmarked.outcome, Outcome::Unmarked);
    assert_eq!(unmarked.selection.notes(), [0, 2, 3]);
    let left = press(&unmarked.selection, RollCommand::Next);
    assert_eq!(left.selection.notes(), [0, 2, 4]);

    let cleared = press(&left.selection, RollCommand::ClearSelection);
    assert!(cleared.selection.is_empty());
    assert_eq!(
        press(&cleared.selection, RollCommand::Mark).outcome,
        Outcome::NoSelection
    );
}

#[test]
fn an_edit_keeps_the_marks_and_changes_every_selected_note_the_cursors_among_them() {
    let mut notes = scale();
    let before = notes.clone();
    let selection = Selection::one(2).marking([0]);
    let edited = super::apply(&mut notes, &selection, RollCommand::PitchUp, GRID);
    assert_eq!(edited.selection, selection);
    for index in 0..notes.len() {
        let raised = u8::from(index == 0 || index == 2);
        assert_eq!(notes[index].pitch, before[index].pitch + raised);
    }
    let deleted = super::apply(&mut notes, &selection, RollCommand::Delete, GRID);
    assert_eq!(deleted.outcome, Outcome::Deleted { count: 2 });
    assert!(deleted.selection.marked().is_empty());
}

#[test]
fn the_pointer_keeps_the_marks_of_a_selection_it_drags_or_adds_to() {
    let mut notes = scale();
    let marked = Selection::one(2).marking([0, 2]);
    let marks = |edited: Edited| edited.selection.marked().to_vec();
    assert_eq!(marks(grab(&notes, &marked, 0, false)), [0, 2]);
    assert_eq!(
        marks(move_selection_to(&mut notes, &marked, 2, 70, 1_200, GRID)),
        [0, 2]
    );
    let resized = resize_selection_to(&mut notes, &marked, 2, 9_600, GRID);
    assert_eq!(resized.outcome, Outcome::Edited);
    let walked = super::apply(&mut notes, &resized.selection, RollCommand::Next, GRID);
    assert_eq!(walked.selection.marked(), [0, 2]);
    assert_eq!(walked.selection.len(), 3);

    assert_eq!(marks(toggle(&notes, &marked, 4)), [0, 2]);
    assert_eq!(marks(toggle(&notes, &marked, 0)), [2]);
    assert_eq!(marks(select_touched(&notes, &marked, &[3], true)), [0, 2]);
    assert!(marks(select_touched(&notes, &marked, &[3], false)).is_empty());
    assert!(marks(grab(&notes, &marked, 1, false)).is_empty());
}
