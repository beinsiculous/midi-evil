use super::*;
use crate::lane::LanePoint;
use crate::lane::edits::{LaneCommand, apply, can_ramp, ramp_to_next};
use crate::piano_roll::edits::{EditGrid, Outcome};
use evil_project::{Aftertouch, ControllerEvent, PitchBend, Track};

fn lane_of(track: &mut Track, kind: MidiKind) -> MidiLane<'_> {
    MidiLane::new(track, kind)
}

fn controller(tick: u64, number: u8, value: u8) -> ControllerEvent {
    ControllerEvent {
        tick,
        controller: number,
        value,
    }
}

fn stored(track: &Track) -> Vec<(u64, u8, u8)> {
    track
        .controllers
        .iter()
        .map(|event| (event.tick, event.controller, event.value))
        .collect()
}

fn ticks_and_values(points: &[LanePoint]) -> Vec<(u64, f64)> {
    points
        .iter()
        .map(|point| (point.tick, point.value))
        .collect()
}

const GRID: EditGrid = EditGrid {
    snap: 120,
    beat: 480,
    pattern_length: None,
};

fn run(lane: &mut MidiLane, cursor: Option<usize>, command: LaneCommand) -> Option<usize> {
    let points = lane.points();
    apply(lane, &points, cursor, command, GRID).cursor()
}

#[test]
fn edits_keep_combined_aftertouch_lanes_ordered_and_scoped() {
    let mut track = Track::default();
    lane_of(&mut track, MidiKind::PolyAftertouch(60)).insert(480, 80.0);
    let mut channel = lane_of(&mut track, MidiKind::ChannelAftertouch);
    let added = channel.insert(240, 40.0);
    channel.replace(added, 720, 90.0);
    assert_eq!(
        track
            .aftertouch
            .iter()
            .map(|event| (event.tick, event.note, event.value))
            .collect::<Vec<_>>(),
        vec![(480, Some(60), 80), (720, None, 90)]
    );
    assert_eq!(
        lane_of(&mut track, MidiKind::ChannelAftertouch)
            .points()
            .len(),
        1
    );
    assert_eq!(
        lane_of(&mut track, MidiKind::PolyAftertouch(60))
            .points()
            .len(),
        1
    );
    assert!(
        lane_of(&mut track, MidiKind::PolyAftertouch(61))
            .points()
            .is_empty()
    );
}

#[test]
fn pitch_bend_and_controller_values_stay_in_midi_ranges() {
    let mut track = Track::default();
    let index = lane_of(&mut track, MidiKind::PitchBend).insert(0, 20_000.0);
    assert_eq!(track.pitch_bends[index].value, 8191);
    lane_of(&mut track, MidiKind::PitchBend).replace(index, 0, -20_000.0);
    assert_eq!(track.pitch_bends[0].value, -8192);

    let index = lane_of(&mut track, MidiKind::Controller(2)).insert(0, 200.0);
    assert_eq!(track.controllers[index].value, 127);
    assert_eq!(unsupported_controller_count(&track), 1);
    assert!(render_status("Preview".to_owned(), 1, 1, 0).contains("not rendered"));
    assert!(render_status("Preview".to_owned(), 0, 0, 2).contains("outside the kit"));
}

#[test]
fn deleting_one_cc_lane_preserves_other_controllers() {
    let mut track = Track::default();
    lane_of(&mut track, MidiKind::Controller(1)).insert(0, 20.0);
    let mut second = lane_of(&mut track, MidiKind::Controller(2));
    second.insert(120, 30.0);
    assert_eq!(run(&mut second, Some(0), LaneCommand::Delete), None);
    assert_eq!(stored(&track), [(0, 1, 20)]);
}

#[test]
fn controller_ramp_materializes_midi_points_without_touching_other_lanes() {
    let mut track = Track {
        controllers: vec![
            controller(0, 1, 0),
            controller(120, 11, 90),
            controller(480, 1, 100),
            controller(960, 1, 0),
        ],
        ..Track::default()
    };
    let mut lane = lane_of(&mut track, MidiKind::Controller(1));
    let points = lane.points();
    assert_eq!(ramp_to_next(&mut lane, &points, 0, 120), Some(3));
    assert_eq!(
        ticks_and_values(&lane.points()),
        [
            (0, 0.0),
            (120, 25.0),
            (240, 50.0),
            (360, 75.0),
            (480, 100.0),
            (960, 0.0)
        ]
    );
    assert!(
        track
            .controllers
            .iter()
            .any(|event| { event.controller == 11 && event.tick == 120 && event.value == 90 })
    );
}

#[test]
fn descending_controller_ramp_rounds_values_and_preserves_endpoints() {
    let mut track = Track::default();
    let mut lane = lane_of(&mut track, MidiKind::Controller(1));
    lane.insert(0, 127.0);
    lane.insert(480, 0.0);
    let points = lane.points();
    assert_eq!(ramp_to_next(&mut lane, &points, 0, 120), Some(3));
    assert_eq!(
        stored(&track)
            .into_iter()
            .map(|(tick, _, value)| (tick, value))
            .collect::<Vec<_>>(),
        [(0, 127), (120, 95), (240, 63), (360, 32), (480, 0)]
    );
    assert_eq!(ramp_grid(480, 16), 120);
    assert_eq!(ramp_grid(384, 64), 24);
}

#[test]
fn an_out_of_order_list_is_read_in_tick_order_and_every_edit_lands_on_the_point_it_names() {
    let mut track = Track {
        controllers: vec![controller(960, 1, 90), controller(0, 1, 10)],
        ..Track::default()
    };
    let mut lane = lane_of(&mut track, MidiKind::Controller(1));
    assert_eq!(ticks_and_values(&lane.points()), [(0, 10.0), (960, 90.0)]);
    assert_eq!(run(&mut lane, Some(0), LaneCommand::ValueUp), Some(0));
    assert_eq!(ticks_and_values(&lane.points())[0], (0, 11.0));
    assert_eq!(run(&mut lane, Some(1), LaneCommand::Earlier), Some(1));
    assert_eq!(ticks_and_values(&lane.points()), [(0, 11.0), (840, 90.0)]);
    assert_eq!(run(&mut lane, Some(0), LaneCommand::Delete), Some(0));
    assert_eq!(stored(&track), [(840, 1, 90)]);

    let mut track = Track {
        controllers: vec![controller(960, 1, 90), controller(0, 1, 10)],
        ..Track::default()
    };
    let mut lane = lane_of(&mut track, MidiKind::Controller(1));
    let points = lane.points();
    assert_eq!(ramp_to_next(&mut lane, &points, 0, 480), Some(1));
    assert_eq!(
        ticks_and_values(&lane.points()),
        [(0, 10.0), (480, 50.0), (960, 90.0)]
    );
}

#[test]
fn another_controller_stored_first_is_never_what_an_edit_touches() {
    let other = controller(0, 7, 100);
    let fresh = || Track {
        controllers: vec![other, controller(0, 1, 10), controller(480, 1, 20)],
        ..Track::default()
    };
    for command in LaneCommand::ALL {
        let mut track = fresh();
        run(
            &mut lane_of(&mut track, MidiKind::Controller(1)),
            Some(0),
            command,
        );
        assert_eq!(
            track
                .controllers
                .iter()
                .filter(|event| event.controller == 7)
                .collect::<Vec<_>>(),
            [&other],
            "{command:?}"
        );
    }
    let mut track = fresh();
    let mut lane = lane_of(&mut track, MidiKind::Controller(1));
    let moved = lane.replace(0, 240, 30.0);
    assert_eq!(ticks_and_values(&lane.points())[moved], (240, 30.0));
    let points = lane.points();
    assert_eq!(ramp_to_next(&mut lane, &points, moved, 120), Some(1));
    assert_eq!(track.controllers[0], other);
    let mut track = fresh();
    lane_of(&mut track, MidiKind::Controller(1)).remove(0);
    assert_eq!(stored(&track), [(0, 7, 100), (480, 1, 20)]);

    let poly = Aftertouch {
        tick: 0,
        note: Some(64),
        value: 5,
    };
    let mut track = Track {
        aftertouch: vec![
            poly,
            Aftertouch {
                tick: 0,
                note: None,
                value: 1,
            },
        ],
        ..Track::default()
    };
    let mut channel = lane_of(&mut track, MidiKind::ChannelAftertouch);
    assert_eq!(run(&mut channel, Some(0), LaneCommand::ValueUp), Some(0));
    run(&mut channel, Some(0), LaneCommand::Later);
    run(&mut channel, Some(0), LaneCommand::Delete);
    assert_eq!(track.aftertouch, [poly], "the poly lane's event, untouched");
}

#[test]
fn twins_at_one_tick_ramp_from_the_one_the_cursor_names() {
    let mut track = Track {
        controllers: vec![
            controller(0, 1, 10),
            controller(0, 1, 10),
            controller(480, 1, 50),
        ],
        ..Track::default()
    };
    let mut lane = lane_of(&mut track, MidiKind::Controller(1));
    let points = lane.points();
    assert!(
        !can_ramp(&points, Some(0), 120),
        "its next point is its twin"
    );
    assert!(can_ramp(&points, Some(1), 120));
    assert_eq!(ramp_to_next(&mut lane, &points, 1, 120), Some(3));
    assert_eq!(
        ticks_and_values(&lane.points()),
        [
            (0, 10.0),
            (0, 10.0),
            (120, 20.0),
            (240, 30.0),
            (360, 40.0),
            (480, 50.0)
        ]
    );
}

/// The pitch-bend range a MIDI reader takes from the track's controllers once exported: a data
/// entry is read as the range only while the range's parameter is selected, so the range says
/// whether the entry stayed between the selects and the null parameter after them.
fn bend_range_read_back(controllers: Vec<ControllerEvent>, nudge: bool) -> f32 {
    let mut project = Project::new("RPN");
    project
        .add_track(Track {
            // A track of controllers alone is not read back as a track.
            notes: vec![evil_project::Note::default()],
            controllers,
            ..Track::default()
        })
        .unwrap();
    if nudge {
        let mut data_entry = lane_of(&mut project.tracks[0], MidiKind::Controller(6));
        assert_eq!(run(&mut data_entry, Some(0), LaneCommand::ValueUp), Some(0));
    }
    let report = evil_exports::export_native_project(&project, std::path::Path::new("."))
        .expect("the project exports");
    let imported = evil_imports::import_midi(&report.data).expect("the export reads back");
    imported.tracks[0].pitch_bend_range_semitones
}

#[test]
fn a_nudged_rpn_data_entry_keeps_its_place_among_the_selects_in_the_exported_midi() {
    let selected_then_nulled = |data_entry| {
        vec![
            controller(0, 101, 0),
            controller(0, 100, 0),
            data_entry,
            controller(0, 101, 127),
            controller(0, 100, 127),
        ]
    };
    assert_eq!(
        bend_range_read_back(selected_then_nulled(controller(0, 6, 2)), true),
        3.0
    );
    let mut out_of_place = selected_then_nulled(controller(0, 6, 2));
    out_of_place.swap(2, 4);
    assert_eq!(
        bend_range_read_back(out_of_place, false),
        2.0,
        "an entry after the null parameter is not read as the range"
    );
}

#[test]
fn the_midi_lanes_words_and_steps() {
    let mut track = Track {
        pitch_bends: vec![PitchBend {
            tick: 0,
            value: 1024,
        }],
        ..Track::default()
    };
    let mut bend = lane_of(&mut track, MidiKind::PitchBend);
    assert_eq!(bend.value_words(1024.0), "bend 1024");
    assert_eq!(bend.centre(), Some(0.0));
    run(&mut bend, Some(0), LaneCommand::ValueDownFar);
    run(&mut bend, Some(0), LaneCommand::ValueDown);
    assert_eq!(track.pitch_bends[0].value, -128);
    let mut empty = Track::default();
    let mut lane = lane_of(&mut empty, MidiKind::Controller(1));
    assert_eq!(lane.value_words(64.0), "value 64");
    assert_eq!(lane.centre(), None);
    assert_eq!(
        apply(&mut lane, &[], None, LaneCommand::ValueUp, GRID).outcome,
        Outcome::Empty
    );
}

#[test]
fn another_controllers_edit_in_the_shared_list_leaves_this_lanes_cursor_where_it_was() {
    use crate::cursor_keeper::Reconciled;
    use crate::lane::{LaneContext, LaneCursor};
    use crate::piano_roll::cursor::SequenceContext;

    let mut track = Track {
        controllers: vec![controller(0, 1, 10), controller(480, 1, 20)],
        ..Track::default()
    };
    let context = LaneContext {
        sequence: SequenceContext {
            document: 0,
            track: 0,
            part: None,
            pattern: None,
        },
        lane: MidiKind::Controller(1).lane_kind(),
    };
    let mut cursor = LaneCursor::default();
    cursor.set(
        context,
        Some(1),
        &lane_of(&mut track, MidiKind::Controller(1)).points(),
    );
    // Written by something other than the lane, as an import or a take writes: before and
    // between this lane's events in the list they share.
    track.controllers.insert(0, controller(0, 7, 100));
    track.controllers.insert(2, controller(240, 7, 90));
    lane_of(&mut track, MidiKind::Controller(7)).insert(480, 80.0);
    let points = lane_of(&mut track, MidiKind::Controller(1)).points();
    assert_eq!(cursor.reconcile(context, &points), Reconciled::Unchanged);
    assert_eq!(cursor.index(context), Some(1));
}
