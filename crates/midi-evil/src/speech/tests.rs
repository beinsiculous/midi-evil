use super::*;
use crate::piano_roll::edits::ChordModifier;

const COMMON_TIME: Meter = Meter {
    ticks_per_quarter: 480,
    beats_per_bar: 4,
    beat_unit: 4,
};

const SIX_EIGHT: Meter = Meter {
    ticks_per_quarter: 480,
    beats_per_bar: 6,
    beat_unit: 8,
};

fn note_at(pitch: u8, start_tick: u64, duration_ticks: u64) -> Note {
    Note {
        pitch,
        velocity: 100,
        start_tick,
        duration_ticks,
    }
}

#[test]
fn pitch_names_cover_the_midi_range_with_middle_c_as_c_4() {
    assert_eq!(pitch_name(60), "C 4");
    assert_eq!(pitch_name(61), "C sharp 4");
    assert_eq!(pitch_name(0), "C minus 1");
    assert_eq!(pitch_name(127), "G 9");
}

#[test]
fn a_note_in_the_song_is_described_by_bar_beat_length_and_velocity() {
    let described = describe_note(&note_at(64, 1_920 + 720, 240), COMMON_TIME, Origin::Song);
    assert_eq!(described, "E 4, bar 2 beat 2.5, 0.5 beats, velocity 100");
}

#[test]
fn six_eight_counts_eighth_note_beats_in_six_beat_bars() {
    assert_eq!(SIX_EIGHT.bar_ticks(), 1_440);
    assert_eq!(
        position(1_440 + 240, SIX_EIGHT, Origin::Song),
        "bar 2 beat 2"
    );
    assert_eq!(position(1_200, SIX_EIGHT, Origin::Song), "bar 1 beat 6");
    assert_eq!(length(240, SIX_EIGHT), "1 beat");
    assert_eq!(length(480, SIX_EIGHT), "2 beats");
}

#[test]
fn a_shared_pattern_counts_from_the_pattern_and_an_edit_says_how_far_it_reaches() {
    let origin = Origin::Pattern { sharing_parts: 3 };
    let note = note_at(62, 960, 480);
    assert_eq!(
        roll_name(Some(&note), false, 1, 1, COMMON_TIME, origin),
        "Piano roll, D 4, pattern bar 1 beat 3, 1 beat, velocity 100"
    );
    assert_eq!(
        describe_outcome(Outcome::Deleted { count: 1 }, origin).as_deref(),
        Some("Removed from 3 parts.")
    );
    assert_eq!(
        describe_outcome(Outcome::Edited, origin).as_deref(),
        Some("Changed in 3 parts.")
    );
    assert_eq!(
        describe_outcome(Outcome::Added, Origin::Pattern { sharing_parts: 1 }).as_deref(),
        Some("Added.")
    );
    assert_eq!(describe_outcome(Outcome::Edited, Origin::Song), None);
}

#[test]
fn several_selected_notes_are_counted_in_the_name_and_in_what_was_removed() {
    let note = note_at(60, 0, 480);
    assert_eq!(
        roll_name(Some(&note), false, 5, 12, COMMON_TIME, Origin::Song),
        "Piano roll, C 4, bar 1 beat 1, 1 beat, velocity 100, 5 notes selected"
    );
    assert_eq!(
        describe_outcome(Outcome::Deleted { count: 5 }, Origin::Song).as_deref(),
        Some("Removed 5 notes.")
    );
    assert_eq!(
        describe_outcome(
            Outcome::Deleted { count: 5 },
            Origin::Pattern { sharing_parts: 3 }
        )
        .as_deref(),
        Some("Removed 5 notes from 3 parts.")
    );
    assert_eq!(
        describe_outcome(Outcome::Deleted { count: 1 }, Origin::Song).as_deref(),
        Some("Removed.")
    );
}

#[test]
fn the_name_carries_state_only_and_never_an_outcome() {
    let note = note_at(60, 0, 480);
    assert_eq!(
        roll_name(None, false, 0, 0, COMMON_TIME, Origin::Song),
        "Piano roll, empty"
    );
    assert_eq!(
        roll_name(None, false, 0, 4, COMMON_TIME, Origin::Song),
        "Piano roll, no note selected"
    );
    let name = roll_name(Some(&note), false, 1, 1, COMMON_TIME, Origin::Song).to_lowercase();
    for word in [
        "deleted", "removed", "already", "added", "cannot", "nothing",
    ] {
        assert!(!name.contains(word), "{word:?} in {name:?}");
    }
}

#[test]
fn every_outcome_that_changes_no_note_has_words_of_its_own() {
    for outcome in [
        Outcome::AlreadyFirst,
        Outcome::AlreadyLast,
        Outcome::AlreadyHighest,
        Outcome::AlreadyLowest,
        Outcome::AlreadyAtStart,
        Outcome::AlreadyAtEnd,
        Outcome::AlreadyShortest,
        Outcome::AlreadyLongest,
        Outcome::AlreadyAllSelected,
        Outcome::Marked { count: 1 },
        Outcome::Unmarked,
        Outcome::NoRoom,
        Outcome::NoNoteDrawn,
        Outcome::NoSelection,
        Outcome::Empty,
        Outcome::Cleared,
        Outcome::SelectionReset,
        Outcome::SelectionNarrowed,
    ] {
        assert!(
            describe_outcome(outcome, Origin::Song).is_some(),
            "{outcome:?} would be silent"
        );
    }
    assert_eq!(
        describe_outcome(Outcome::Cleared, Origin::Song).as_deref(),
        Some("No note selected; Quantize, transpose and Copy apply to all notes.")
    );
}

#[test]
fn a_lane_says_what_it_automates_and_how_many_points_it_holds() {
    assert_eq!(
        describe_lane("Automation lane", "Pitch bend", 1),
        "Automation lane, Pitch bend, 1 point"
    );
    assert_eq!(
        describe_lane("Mixer automation lane", "Channel gain", 0),
        "Mixer automation lane, Channel gain, 0 points"
    );
}

#[test]
fn the_transport_says_its_state_tempo_meter_and_position_in_bars_and_in_time() {
    let mut transport = TransportState {
        playing: PlayingState::Stopped,
        rendering: None,
        tempo_beats_per_minute: 64.0,
        meter: COMMON_TIME,
        position_tick: 0,
        position_milliseconds: 0,
    };
    assert_eq!(
        describe_transport(&transport),
        "Transport, stopped, tempo 64 beats per minute, 4 4 time, bar 1 beat 1, \
         position 0 minutes, 0 seconds"
    );
    transport.playing = PlayingState::Playing;
    transport.tempo_beats_per_minute = 120.5;
    transport.position_tick = 1_920 + 480 + 300;
    transport.position_milliseconds = 61_900;
    assert_eq!(
        describe_transport(&transport),
        "Transport, playing, tempo 120.5 beats per minute, 4 4 time, bar 2 beat 2, \
         position 1 minute, 1 second"
    );
    transport.meter = SIX_EIGHT;
    transport.position_tick = 1_440 + 5 * 240;
    assert!(describe_transport(&transport).contains("6 8 time, bar 2 beat 6,"));
}

#[test]
fn a_render_says_its_tracks_done_then_that_they_are_mixed() {
    let progress = |rendered_tracks, tracks| {
        Some(RenderProgress {
            rendered_tracks,
            tracks,
        })
    };
    for (progress, sentence) in [
        (None, "Still rendering."),
        (progress(0, 1), "Still rendering."),
        (progress(1, 1), "Still rendering, mixing 1 track."),
        (progress(0, 2), "Still rendering, 0 of 2 tracks done."),
        (progress(45, 92), "Still rendering, 45 of 92 tracks done."),
        (progress(92, 92), "Still rendering, mixing 92 tracks."),
    ] {
        assert_eq!(still_rendering(progress), sentence);
    }
    let shown =
        |rendered_tracks, tracks| rendering_shown(progress(rendered_tracks, tracks).unwrap());
    assert_eq!(shown(45, 92).as_deref(), Some("45 OF 92 TRACKS"));
    assert_eq!(shown(92, 92).as_deref(), Some("MIXING 92 TRACKS"));
    assert_eq!(shown(0, 1), None, "the bar and beat stay");
}

#[test]
fn every_unavailable_control_has_a_reason() {
    for reason in [
        Unavailable::NoNoteSelected,
        Unavailable::NothingToUndo,
        Unavailable::NothingToRedo,
        Unavailable::WhileRecording,
        Unavailable::NoTrack,
        Unavailable::NoOtherSound,
        Unavailable::NoPointSelected,
        Unavailable::NothingToRampTo,
    ] {
        assert!(!unavailable_reason(reason).is_empty(), "{reason:?}");
    }
    assert_eq!(
        Some(unavailable_reason(Unavailable::NoNoteSelected)),
        describe_outcome(Outcome::NoSelection, Origin::Song).as_deref(),
        "a disabled one-note button and its chord give the same reason"
    );
    assert_eq!(
        Some(unavailable_reason(Unavailable::NoPointSelected)),
        describe_lane_outcome(Outcome::NoSelection, Origin::Song).as_deref(),
        "a disabled one-point button and its chord give the same reason"
    );
}

#[test]
fn a_lanes_name_says_its_cursors_point_or_how_many_it_holds_and_its_values_read_truly() {
    let point = describe_lane_point(1, 3, 480, &bend_words(1024.0), COMMON_TIME, Origin::Song);
    assert_eq!(point, "point 2 of 3, bar 1 beat 2, bend 1024");
    assert_eq!(
        lane_name(AUTOMATION_LANE, "Pitch bend", Some(&point), 3),
        "Automation lane, Pitch bend, point 2 of 3, bar 1 beat 2, bend 1024"
    );
    assert_eq!(
        lane_name(AUTOMATION_LANE, "Pitch bend", None, 1),
        "Automation lane, Pitch bend, 1 point"
    );
    assert_eq!(
        lane_state(Some(&point), 3),
        "Point 2 of 3, bar 1 beat 2, bend 1024"
    );
    assert_eq!(lane_state(None, 0), "No points yet.");
    assert_eq!(lane_state(None, 2), "No point selected.");
    assert_eq!(lane_value_words(0.25, 2), "value 0.25");
    assert_eq!(lane_value_words(0.5, 3), "value 0.5");
    assert_eq!(lane_value_words(-0.001, 2), "value 0");
    assert_eq!(lane_value_words(64.0, 0), "value 64");
    assert_eq!(ramped(1, Origin::Song), "Ramped with 1 point.");
    assert_eq!(
        ramped(3, Origin::Pattern { sharing_parts: 2 }),
        "Ramped with 3 points in 2 parts."
    );
    assert_eq!(
        ramped(3, Origin::Pattern { sharing_parts: 1 }),
        "Ramped with 3 points."
    );
    let hint = lane_hint("Control", "Shares piano-roll zoom");
    assert!(hint.starts_with("Click or Enter to add"), "{hint}");
    assert!(hint.contains("Delete to remove"), "{hint}");
    assert!(hint.ends_with("Shares piano-roll zoom"), "{hint}");
}

#[test]
fn a_sound_says_where_it_is_in_the_list_and_an_arranger_lane_and_part_say_what_they_hold() {
    assert_eq!(
        describe_sound("Bass", Some(3), 12, "Synth"),
        "Bass, 4 of 12 synth sounds"
    );
    assert_eq!(
        describe_sound("Mine", None, 1, "Drum kit"),
        "Mine, not one of the 1 drum kit sound listed"
    );
    assert_eq!(
        describe_track(1, 3, "Bass", true, "Sub"),
        "track 2 of 3, Bass, muted, sound Sub"
    );
    let part = PartPlace {
        place: 1,
        part_count: 3,
        pattern: "Pattern 1",
        start_tick: 1_920 * 2,
        length_ticks: 1_920,
        sharing: 2,
    };
    assert_eq!(
        describe_part(part, COMMON_TIME),
        "part 2 of 3, Pattern 1, bar 3 beat 1, 1 bar, shared by 2 parts"
    );
    assert_eq!(
        describe_part(
            PartPlace {
                length_ticks: 960,
                sharing: 1,
                ..part
            },
            COMMON_TIME
        ),
        "part 2 of 3, Pattern 1, bar 3 beat 1, 2 beats, the only part playing it"
    );
}

#[test]
fn the_song_name_says_the_track_its_sound_and_the_part_or_the_timeline_under_the_cursor() {
    use evil_project::{Part, Pattern, Track};
    let mut project = Project::new("Song");
    for name in ["Lead", "Bass"] {
        project
            .add_track(Track {
                name: name.into(),
                ..Track::default()
            })
            .unwrap();
    }
    project.tracks[0].notes.push(Note::default());
    let pattern = project
        .add_pattern(Pattern {
            name: "Riff".into(),
            length_ticks: 1_920,
            ..Pattern::default()
        })
        .unwrap();
    for start_tick in [1_920, 0] {
        project
            .add_part(
                0,
                Part {
                    pattern,
                    start_tick,
                    length_ticks: 1_920,
                },
            )
            .unwrap();
    }
    let at = |track, part| Some(SongCursor { track, part });
    assert_eq!(
        song_name(&project, at(0, Some(0)), "Lead"),
        "Song, track 1 of 2, Lead, sound Lead, part 2 of 2, Riff, bar 2 beat 1, 1 bar, \
         shared by 2 parts; the unique timeline has 1 note"
    );
    assert_eq!(
        song_name(&project, at(0, None), "Lead"),
        "Song, track 1 of 2, Lead, sound Lead, unique timeline, 1 note, 2 parts"
    );
    project.tracks[1].muted = true;
    assert_eq!(
        song_name(&project, at(1, None), "Kit"),
        "Song, track 2 of 2, Bass, muted, sound Kit, unique timeline, empty, no parts"
    );
    let name = song_name(&project, at(0, Some(1)), "Lead").to_lowercase();
    for word in ["removed", "added", "cannot", "nothing", "already"] {
        assert!(!name.contains(word), "{word:?} in {name:?}");
    }
}

#[test]
fn every_song_outcome_that_leaves_the_name_unchanged_has_words_of_its_own() {
    for outcome in [
        SongOutcome::AlreadyFirst,
        SongOutcome::AlreadyLast,
        SongOutcome::NoTrackAbove,
        SongOutcome::NoTrackBelow,
        SongOutcome::AlreadyAtStart,
        SongOutcome::NoPart,
        SongOutcome::Removed,
        SongOutcome::SectionDuplicated { copied: 0 },
        SongOutcome::PlaybackStartsAt { bar: 3 },
        SongOutcome::Merged,
    ] {
        assert!(
            describe_song_outcome(&outcome, COMMON_TIME).is_some(),
            "{outcome:?} would be silent"
        );
    }
    assert_eq!(
        describe_song_outcome(&SongOutcome::Moved, COMMON_TIME),
        None
    );
    assert_eq!(
        describe_song_outcome(&SongOutcome::NoPart, COMMON_TIME).as_deref(),
        Some("Select a part first.")
    );
}

#[test]
fn the_key_help_names_every_chord_of_the_model_with_the_platform_command_key() {
    for command_key in ["Control", "Command"] {
        let help = roll_key_help(command_key);
        for command in RollCommand::ALL {
            let (modifier, key) = command.chord();
            let chord = match modifier {
                ChordModifier::None => key.name().to_owned(),
                ChordModifier::Shift => format!("Shift+{}", key.name()),
                ChordModifier::Command => format!("{command_key}+{}", key.name()),
                ChordModifier::CommandShift => format!("{command_key}+Shift+{}", key.name()),
                ChordModifier::Alt => unreachable!("the roll binds no Alt chord"),
            };
            assert!(help.contains(&chord), "{chord:?} missing from {help:?}");
        }
        for chord in ["Home", "End", "Shift+Up", "Shift+Down", "Escape", "F6"] {
            assert!(help.contains(chord), "{chord:?} missing from {help:?}");
        }
    }
    assert!(!roll_key_help("Command").contains("Control"));
}

/// egui gives the header of a part that opens and closes a role of its own; said as nothing, it
/// would be a stop that names no control.
#[test]
fn a_header_that_opens_a_part_is_a_button_that_says_which_way_it_stands() {
    use eframe::egui::accesskit::{Node, Role};
    for (expanded, state) in [(false, "collapsed"), (true, "expanded")] {
        let mut header = Node::new(Role::DisclosureTriangle);
        header.set_expanded(expanded);
        assert_eq!(role_word(&header), "button");
        assert_eq!(state_words(&header, false), [state]);
    }
}
