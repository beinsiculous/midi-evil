use std::ops::RangeInclusive;

use super::*;
use crate::lane::{Join, fit};
use crate::speech::{self, Origin};

/// A lane of 0–127 values held in tick order, ties after the points already at a tick.
struct ListLane {
    points: Vec<LanePoint>,
    resting: f64,
}

impl ListLane {
    fn of(points: &[(u64, f64)]) -> Self {
        Self {
            points: points
                .iter()
                .map(|&(tick, value)| LanePoint { tick, value })
                .collect(),
            resting: 0.0,
        }
    }

    fn ticks(&self) -> Vec<u64> {
        self.points.iter().map(|point| point.tick).collect()
    }

    fn values(&self) -> Vec<f64> {
        self.points.iter().map(|point| point.value).collect()
    }
}

impl LanePoints for ListLane {
    fn points(&self) -> Vec<LanePoint> {
        self.points.clone()
    }
    fn insert(&mut self, tick: u64, value: f64) -> usize {
        let position = self.points.partition_point(|point| point.tick <= tick);
        let value = fit(value, self.range(), true);
        self.points.insert(position, LanePoint { tick, value });
        position
    }
    fn replace(&mut self, position: usize, tick: u64, value: f64) -> usize {
        let value = fit(value, self.range(), true);
        if self.points[position].tick == tick {
            self.points[position].value = value;
            return position;
        }
        self.points.remove(position);
        self.insert(tick, value)
    }
    fn remove(&mut self, position: usize) {
        self.points.remove(position);
    }
    fn range(&self) -> RangeInclusive<f64> {
        0.0..=127.0
    }
    fn step(&self) -> f64 {
        1.0
    }
    fn large_step(&self) -> f64 {
        16.0
    }
    fn is_whole(&self) -> bool {
        true
    }
    fn resting_value(&self) -> f64 {
        self.resting
    }
    fn joined_by(&self) -> Join {
        Join::Stepped
    }
    fn value_words(&self, value: f64) -> String {
        speech::lane_value_words(value, 0)
    }
}

const GRID: EditGrid = EditGrid {
    snap: 120,
    beat: 480,
    pattern_length: None,
};

fn run(lane: &mut ListLane, cursor: Option<usize>, command: LaneCommand) -> Edited {
    let points = lane.points();
    apply(lane, &points, cursor, command, GRID)
}

fn run_in(
    lane: &mut ListLane,
    cursor: Option<usize>,
    command: LaneCommand,
    grid: EditGrid,
) -> Edited {
    let points = lane.points();
    apply(lane, &points, cursor, command, grid)
}

fn three() -> ListLane {
    ListLane::of(&[(0, 10.0), (480, 64.0), (960, 127.0)])
}

#[test]
fn the_moves_walk_the_points_in_tick_order_and_say_where_they_stop() {
    let mut lane = three();
    assert_eq!(
        run(&mut lane, None, LaneCommand::Next),
        Edited {
            cursor: Some(0),
            outcome: Outcome::Moved
        }
    );
    assert_eq!(run(&mut lane, None, LaneCommand::Previous).cursor, Some(2));
    assert_eq!(run(&mut lane, Some(0), LaneCommand::Next).cursor, Some(1));
    assert_eq!(
        run(&mut lane, Some(1), LaneCommand::Previous).cursor,
        Some(0)
    );
    assert_eq!(run(&mut lane, Some(0), LaneCommand::Last).cursor, Some(2));
    assert_eq!(run(&mut lane, Some(2), LaneCommand::First).cursor, Some(0));
    assert_eq!(
        run(&mut lane, Some(2), LaneCommand::Next).outcome,
        Outcome::AlreadyLast
    );
    assert_eq!(
        run(&mut lane, Some(2), LaneCommand::Last).outcome,
        Outcome::AlreadyLast
    );
    assert_eq!(
        run(&mut lane, Some(0), LaneCommand::Previous).outcome,
        Outcome::AlreadyFirst
    );
    assert_eq!(
        run(&mut lane, Some(0), LaneCommand::First).outcome,
        Outcome::AlreadyFirst
    );
    assert_eq!(lane.values(), [10.0, 64.0, 127.0], "a move edits nothing");
}

#[test]
fn a_nudge_steps_the_value_clamps_it_and_refuses_at_either_end() {
    let mut lane = three();
    assert_eq!(
        run(&mut lane, Some(1), LaneCommand::ValueUp),
        Edited {
            cursor: Some(1),
            outcome: Outcome::Edited
        }
    );
    assert_eq!(lane.values()[1], 65.0);
    run(&mut lane, Some(1), LaneCommand::ValueDownFar);
    assert_eq!(lane.values()[1], 49.0);
    run(&mut lane, Some(1), LaneCommand::ValueDown);
    assert_eq!(lane.values()[1], 48.0);
    run(&mut lane, Some(0), LaneCommand::ValueDownFar);
    assert_eq!(lane.values()[0], 0.0, "clamped to the lowest value");
    assert_eq!(
        run(&mut lane, Some(0), LaneCommand::ValueDown).outcome,
        Outcome::AlreadyLowest
    );
    assert_eq!(
        run(&mut lane, Some(2), LaneCommand::ValueUpFar).outcome,
        Outcome::AlreadyHighest
    );
    run(&mut lane, Some(1), LaneCommand::ValueUpFar);
    assert_eq!(lane.values()[1], 64.0);
    assert_eq!(lane.ticks(), [0, 480, 960], "a nudge moves nothing in time");
}

#[test]
fn earlier_and_later_go_to_the_next_free_sixteenth_passing_neighbours_without_stacking() {
    let mut lane = ListLane::of(&[(0, 1.0), (130, 2.0), (240, 3.0), (360, 4.0)]);
    assert_eq!(
        run(&mut lane, Some(1), LaneCommand::Later),
        Edited {
            cursor: Some(3),
            outcome: Outcome::Edited
        },
        "past 240 and 360, which are taken, to 480"
    );
    assert_eq!(lane.ticks(), [0, 240, 360, 480]);
    assert_eq!(lane.values()[3], 2.0, "the value went with it");
    assert_eq!(
        run(&mut lane, Some(3), LaneCommand::Earlier).cursor,
        Some(1)
    );
    assert_eq!(
        lane.ticks(),
        [0, 120, 240, 360],
        "past 360, 240 and 0's neighbours to the free 120"
    );
    assert_eq!(
        run(&mut lane, Some(0), LaneCommand::Earlier).outcome,
        Outcome::AlreadyAtStart
    );
    assert_eq!(
        run(&mut lane, Some(1), LaneCommand::Earlier).outcome,
        Outcome::AlreadyAtStart,
        "the only earlier step, tick 0, is taken"
    );
    assert_eq!(lane.ticks(), [0, 120, 240, 360]);
}

#[test]
fn later_and_add_stay_inside_a_pattern_and_never_wrap_past_the_end_of_a_tick() {
    let pattern = EditGrid {
        pattern_length: Some(480),
        ..GRID
    };
    let mut lane = ListLane::of(&[(240, 1.0), (360, 2.0)]);
    assert_eq!(
        run_in(&mut lane, Some(0), LaneCommand::Later, pattern).outcome,
        Outcome::AlreadyAtEnd,
        "the only later step inside the pattern, 360, is taken"
    );
    assert_eq!(
        run_in(&mut lane, Some(1), LaneCommand::Add, pattern),
        Edited {
            cursor: Some(1),
            outcome: Outcome::NoRoom
        }
    );
    assert_eq!(
        lane.ticks(),
        [240, 360],
        "nothing at or past the pattern's end"
    );

    let last_step = u64::MAX / 120 * 120;
    let mut lane = ListLane::of(&[(last_step, 1.0)]);
    assert_eq!(
        run(&mut lane, Some(0), LaneCommand::Later).outcome,
        Outcome::AlreadyAtEnd
    );
    assert_eq!(
        run(&mut lane, Some(0), LaneCommand::Add).outcome,
        Outcome::NoRoom
    );
    assert_eq!(lane.ticks(), [last_step], "never wrapped to the start");
}

#[test]
fn add_takes_the_first_free_step_after_the_cursor_with_its_value_or_from_zero_at_rest() {
    let mut lane = ListLane::of(&[(0, 90.0), (120, 5.0)]);
    assert_eq!(
        run(&mut lane, Some(0), LaneCommand::Add),
        Edited {
            cursor: Some(2),
            outcome: Outcome::Added
        }
    );
    assert_eq!(lane.ticks(), [0, 120, 240], "120 is taken");
    assert_eq!(lane.values()[2], 90.0, "the cursor's value");
    let mut lane = ListLane::of(&[(0, 90.0)]);
    lane.resting = 42.0;
    assert_eq!(run(&mut lane, None, LaneCommand::Add).cursor, Some(1));
    assert_eq!(lane.ticks(), [0, 120], "tick 0 is taken");
    assert_eq!(lane.values()[1], 42.0, "the resting value");
    let mut empty = ListLane::of(&[]);
    assert_eq!(run(&mut empty, None, LaneCommand::Add).cursor, Some(0));
    assert_eq!(empty.ticks(), [0]);
}

#[test]
fn delete_moves_the_cursor_to_the_point_that_followed_else_the_one_before() {
    for (cursor, wanted, left) in [
        (0, Some(0), [480, 960]),
        (1, Some(1), [0, 960]),
        (2, Some(1), [0, 480]),
    ] {
        let mut lane = three();
        assert_eq!(
            run(&mut lane, Some(cursor), LaneCommand::Delete),
            Edited {
                cursor: wanted,
                outcome: Outcome::Deleted
            },
            "deleting the point at {cursor}"
        );
        assert_eq!(lane.ticks(), left);
    }
    let mut lane = ListLane::of(&[(0, 1.0)]);
    assert_eq!(
        run(&mut lane, Some(0), LaneCommand::Delete),
        Edited {
            cursor: None,
            outcome: Outcome::Deleted
        }
    );
}

#[test]
fn every_command_without_a_cursor_or_in_an_empty_lane_says_so_in_a_lanes_words() {
    let mut said = Vec::new();
    for points in [&[(0, 1.0), (480, 2.0)][..], &[][..]] {
        for command in LaneCommand::ALL {
            let mut lane = ListLane::of(points);
            let result = run(&mut lane, None, command);
            if command.edits_one_point() || matches!(command, LaneCommand::ValueUp) {
                assert!(
                    matches!(result.outcome, Outcome::NoSelection | Outcome::Empty),
                    "{command:?}: {result:?}"
                );
            }
            said.extend(speech::describe_lane_outcome(result.outcome, Origin::Song));
        }
    }
    let mut lane = three();
    let cleared = run(&mut lane, Some(1), LaneCommand::ClearSelection);
    assert_eq!(
        cleared,
        Edited {
            cursor: None,
            outcome: Outcome::Cleared
        }
    );
    said.extend(speech::describe_lane_outcome(cleared.outcome, Origin::Song));
    for wanted in [
        "Select a point first.",
        "No points yet.",
        "No point selected.",
    ] {
        assert!(said.iter().any(|text| text == wanted), "{wanted}: {said:?}");
    }
    for text in &said {
        assert!(
            !text.contains("note") && !text.contains("Quantize"),
            "{text}"
        );
    }
}

#[test]
fn a_ramp_fills_the_segment_on_its_grid_rounding_as_a_rising_one_does() {
    let mut lane = ListLane::of(&[(0, 127.0), (480, 0.0), (960, 64.0)]);
    let points = lane.points();
    assert_eq!(ramp_to_next(&mut lane, &points, 0, 120), Some(3));
    assert_eq!(
        lane.points()
            .iter()
            .map(|point| (point.tick, point.value))
            .collect::<Vec<_>>(),
        [
            (0, 127.0),
            (120, 95.0),
            (240, 63.0),
            (360, 32.0),
            (480, 0.0),
            (960, 64.0)
        ]
    );
    let points = lane.points();
    assert!(
        !can_ramp(&points, Some(0), 120),
        "the next point is a step away"
    );
    assert!(can_ramp(&points, Some(4), 120));
    assert!(
        !can_ramp(&points, Some(5), 120),
        "the last point has no next"
    );
    assert!(!can_ramp(&points, None, 120));
}

#[test]
fn every_chord_is_the_one_its_command_is_read_from_and_only_moves_and_nudges_repeat() {
    for command in LaneCommand::ALL {
        let (modifier, key) = command.chord();
        let modifiers = match modifier {
            ChordModifier::None => egui::Modifiers::NONE,
            ChordModifier::Shift => egui::Modifiers::SHIFT,
            _ => egui::Modifiers::COMMAND,
        };
        assert_eq!(LaneCommand::from_key(key, modifiers), Some(command));
    }
    for command in [
        LaneCommand::Add,
        LaneCommand::Delete,
        LaneCommand::ClearSelection,
    ] {
        assert!(!command.repeats_when_held(), "{command:?}");
    }
    assert!(LaneCommand::Later.repeats_when_held());
    assert!(LaneCommand::ValueUpFar.repeats_when_held());
}
