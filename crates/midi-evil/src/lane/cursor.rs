//! The lane's cursor: a position among the lane's points, kept by the generic keeper as the
//! roll's note cursor is. A change of lane — another kind, controller, poly note or mixer
//! parameter — is the person's own choice and clears it silently; another pattern under the same
//! part is not, as in the roll.

use evil_project::MixerParameter;

use super::LanePoint;
use crate::cursor_keeper::{CursorKeeper, CursorRules};
use crate::piano_roll::cursor::SequenceContext;

/// Which events a lane edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneKind {
    PitchBend,
    ChannelAftertouch,
    PolyAftertouch { note: u8 },
    Controller { number: u8 },
    Mixer(MixerParameter),
}

/// The sequence a lane is in and which lane it is. A cursor is never compared across another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneContext {
    pub sequence: SequenceContext,
    pub lane: LaneKind,
}

impl CursorRules<LanePoint> for LaneContext {
    fn change_is_a_reset(from: Self, to: Self) -> bool {
        from.lane == to.lane && from.sequence.is_the_same_part(to.sequence)
    }

    fn follow(before: &[LanePoint], index: usize, after: &[LanePoint]) -> Option<usize> {
        follow(before, index, after)
    }
}

/// The lane's keeper.
pub type LaneCursor = CursorKeeper<LanePoint, LaneContext>;

/// Where a point is after a change nobody accounted for: only a point unique by tick and value
/// before, found once after. Anything else is `None`, and the cursor is cleared rather than land
/// on a twin.
pub fn follow(before: &[LanePoint], index: usize, after: &[LanePoint]) -> Option<usize> {
    let point = *before.get(index)?;
    let equal_before = before.iter().filter(|other| **other == point).count();
    let mut equal_after = after
        .iter()
        .enumerate()
        .filter(|(_, other)| **other == point)
        .map(|(position, _)| position);
    match (equal_before, equal_after.next(), equal_after.next()) {
        (1, Some(position), None) => Some(position),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cursor_keeper::Reconciled;

    const SEQUENCE: SequenceContext = SequenceContext {
        document: 1,
        track: 0,
        part: None,
        pattern: None,
    };
    const BEND: LaneContext = LaneContext {
        sequence: SEQUENCE,
        lane: LaneKind::PitchBend,
    };

    fn point(tick: u64, value: f64) -> LanePoint {
        LanePoint { tick, value }
    }

    #[test]
    fn twin_points_at_one_tick_are_never_followed_and_a_unique_one_is() {
        let twin = point(480, 64.0);
        assert_eq!(follow(&[twin, twin], 1, &[twin, twin]), None);
        assert_eq!(
            follow(&[twin, point(0, 1.0)], 0, &[point(0, 1.0), twin]),
            Some(1)
        );
        assert_eq!(follow(&[twin], 0, &[twin, twin]), None);
    }

    #[test]
    fn a_point_removed_by_a_change_nobody_accounted_for_resets_the_cursor() {
        let mut keeper = LaneCursor::default();
        keeper.set(BEND, Some(1), &[point(0, 0.0), point(480, 64.0)]);
        assert_eq!(keeper.reconcile(BEND, &[point(0, 0.0)]), Reconciled::Reset);
        assert_eq!(keeper.index(BEND), None);
    }

    #[test]
    fn a_point_moved_by_a_change_nobody_accounted_for_is_followed() {
        let mut keeper = LaneCursor::default();
        keeper.set(BEND, Some(0), &[point(480, 64.0), point(960, 0.0)]);
        let grown = [point(0, 10.0), point(480, 64.0), point(960, 0.0)];
        assert_eq!(keeper.reconcile(BEND, &grown), Reconciled::Followed);
        assert_eq!(keeper.index(BEND), Some(1));
    }

    #[test]
    fn a_change_of_kind_or_of_controller_with_a_cursor_clears_it_silently() {
        let points = [point(0, 64.0)];
        let controller = |number| LaneContext {
            lane: LaneKind::Controller { number },
            ..BEND
        };
        let mut keeper = LaneCursor::default();
        keeper.set(BEND, Some(0), &points);
        assert_eq!(
            keeper.reconcile(controller(1), &points),
            Reconciled::Unchanged
        );
        assert_eq!(keeper.index(controller(1)), None);
        keeper.set(controller(1), Some(0), &points);
        assert_eq!(
            keeper.reconcile(controller(11), &points),
            Reconciled::Unchanged
        );
        assert_eq!(keeper.index(controller(11)), None);
        keeper.set(controller(1), Some(0), &points);
        let poly = LaneContext {
            lane: LaneKind::PolyAftertouch { note: 60 },
            ..BEND
        };
        assert_eq!(keeper.reconcile(poly, &points), Reconciled::Unchanged);
    }

    #[test]
    fn another_pattern_under_the_same_part_resets_the_lanes_cursor_as_it_does_the_rolls() {
        let points = [point(0, 64.0)];
        let part = LaneContext {
            sequence: SequenceContext {
                part: Some(0),
                pattern: Some(0),
                ..SEQUENCE
            },
            ..BEND
        };
        let made_unique = LaneContext {
            sequence: SequenceContext {
                pattern: Some(1),
                ..part.sequence
            },
            ..part
        };
        let mut keeper = LaneCursor::default();
        keeper.set(part, Some(0), &points);
        assert_eq!(keeper.reconcile(made_unique, &points), Reconciled::Reset);
    }
}
