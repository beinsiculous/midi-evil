//! The lane's keyboard model and its edits, the roll's twin. Every edit is a function of the
//! lane's points as read, the cursor and the command, writing through the lane's adapter and
//! returning the new cursor and what happened; keys, the inspector's buttons and the pointer all
//! call these, so the cursor is never guessed after an edit the lane made itself.

use eframe::egui;

use super::{LanePoint, LanePoints};
use crate::key_help::ChordModifier;
use crate::piano_roll::edits::{EditGrid, Edited, Outcome};

/// One command of the lane's keyboard model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneCommand {
    Previous,
    Next,
    First,
    Last,
    ValueUp,
    ValueDown,
    ValueUpFar,
    ValueDownFar,
    Earlier,
    Later,
    Add,
    Delete,
    ClearSelection,
    ReadTransport,
}

impl LaneCommand {
    pub const ALL: [Self; 14] = [
        Self::Previous,
        Self::Next,
        Self::First,
        Self::Last,
        Self::ValueUp,
        Self::ValueDown,
        Self::ValueUpFar,
        Self::ValueDownFar,
        Self::Earlier,
        Self::Later,
        Self::Add,
        Self::Delete,
        Self::ClearSelection,
        Self::ReadTransport,
    ];

    /// The one chord bound to this command: the key help, the canvas's description, the hint
    /// line and the key dispatch all read it. Each means in the lane what it means in the roll.
    pub fn chord(self) -> (ChordModifier, egui::Key) {
        use ChordModifier::{Command, None, Shift};
        use egui::Key;
        match self {
            Self::Previous => (None, Key::ArrowLeft),
            Self::Next => (None, Key::ArrowRight),
            Self::First => (None, Key::Home),
            Self::Last => (None, Key::End),
            Self::ValueUp => (None, Key::ArrowUp),
            Self::ValueDown => (None, Key::ArrowDown),
            Self::ValueUpFar => (Shift, Key::ArrowUp),
            Self::ValueDownFar => (Shift, Key::ArrowDown),
            Self::Earlier => (Command, Key::ArrowLeft),
            Self::Later => (Command, Key::ArrowRight),
            Self::Add => (None, Key::Enter),
            Self::Delete => (None, Key::Delete),
            Self::ClearSelection => (None, Key::Escape),
            Self::ReadTransport => (None, Key::I),
        }
    }

    /// The command a key press means, if the lane takes it. Modifiers must match exactly.
    pub fn from_key(key: egui::Key, modifiers: egui::Modifiers) -> Option<Self> {
        let modifier = ChordModifier::of_editor_press(modifiers)?;
        Self::ALL
            .into_iter()
            .find(|command| command.chord() == (modifier, key))
    }

    /// The moves and nudges, which a held key repeats. A held Delete or Enter must not empty the
    /// lane or fill it.
    pub fn repeats_when_held(self) -> bool {
        matches!(
            self,
            Self::Previous
                | Self::Next
                | Self::ValueUp
                | Self::ValueDown
                | Self::ValueUpFar
                | Self::ValueDownFar
                | Self::Earlier
                | Self::Later
        )
    }

    /// The commands that edit the cursor's point: without a cursor their buttons are refused.
    pub fn edits_one_point(self) -> bool {
        matches!(self, Self::Earlier | Self::Later | Self::Delete)
    }
}

fn edited(cursor: Option<usize>, outcome: Outcome) -> Edited {
    Edited::new(cursor, outcome)
}

/// Applies one command to the lane whose points, in position order, are `points`. A cursor out
/// of range is treated as no cursor. Reading the transport changes no point and is the caller's.
pub fn apply(
    lane: &mut dyn LanePoints,
    points: &[LanePoint],
    cursor: Option<usize>,
    command: LaneCommand,
    grid: EditGrid,
) -> Edited {
    let cursor = cursor.filter(|&position| position < points.len());
    match command {
        LaneCommand::ClearSelection => {
            let outcome = if cursor.is_some() {
                Outcome::Cleared
            } else {
                Outcome::NoSelection
            };
            return edited(None, outcome);
        }
        LaneCommand::ReadTransport => return edited(cursor, Outcome::Moved),
        LaneCommand::Add => return add(lane, points, cursor, grid),
        _ => {}
    }
    if points.is_empty() {
        return edited(None, Outcome::Empty);
    }
    let last = points.len() - 1;
    match (command, cursor) {
        (LaneCommand::Next | LaneCommand::First, None) => edited(Some(0), Outcome::Moved),
        (LaneCommand::Previous | LaneCommand::Last, None) => edited(Some(last), Outcome::Moved),
        (LaneCommand::Next | LaneCommand::Last, Some(position)) if position == last => {
            edited(cursor, Outcome::AlreadyLast)
        }
        (LaneCommand::Next, Some(position)) => edited(Some(position + 1), Outcome::Moved),
        (LaneCommand::Last, Some(_)) => edited(Some(last), Outcome::Moved),
        (LaneCommand::Previous | LaneCommand::First, Some(0)) => {
            edited(cursor, Outcome::AlreadyFirst)
        }
        (LaneCommand::Previous, Some(position)) => edited(Some(position - 1), Outcome::Moved),
        (LaneCommand::First, Some(_)) => edited(Some(0), Outcome::Moved),
        (LaneCommand::Delete, Some(position)) => {
            lane.remove(position);
            // The point that followed now sits where the removed one was; at the end, the one
            // before it.
            let neighbour = if position < last {
                Some(position)
            } else {
                position.checked_sub(1)
            };
            edited(neighbour, Outcome::Deleted { count: 1 })
        }
        (LaneCommand::Earlier | LaneCommand::Later, Some(position)) => {
            move_in_time(lane, points, position, command == LaneCommand::Later, grid)
        }
        (_, Some(position)) => nudge(lane, points[position], position, command),
        (_, None) => edited(None, Outcome::NoSelection),
    }
}

/// The point's value by one step or one large step, kept inside the lane's range.
fn nudge(
    lane: &mut dyn LanePoints,
    point: LanePoint,
    position: usize,
    command: LaneCommand,
) -> Edited {
    let range = lane.range();
    let (step, upwards) = match command {
        LaneCommand::ValueUp => (lane.step(), true),
        LaneCommand::ValueDown => (lane.step(), false),
        LaneCommand::ValueUpFar => (lane.large_step(), true),
        _ => (lane.large_step(), false),
    };
    let value = if upwards {
        if point.value >= *range.end() {
            return edited(Some(position), Outcome::AlreadyHighest);
        }
        (point.value + step).min(*range.end())
    } else {
        if point.value <= *range.start() {
            return edited(Some(position), Outcome::AlreadyLowest);
        }
        (point.value - step).max(*range.start())
    };
    let position = lane.replace(position, point.tick, value);
    edited(Some(position), Outcome::Edited)
}

/// Whether the lane holds a point at `tick` other than the one at `except`.
pub(super) fn occupied(points: &[LanePoint], tick: u64, except: Option<usize>) -> bool {
    let first = points.partition_point(|point| point.tick < tick);
    points[first..]
        .iter()
        .enumerate()
        .take_while(|(_, point)| point.tick == tick)
        .any(|(offset, _)| Some(first + offset) != except)
}

/// The first grid step from `start` onwards, stepping `forwards` or back, that is inside the
/// sequence and that the lane holds no point at but `except`. A pattern's events must start
/// inside it, or no later save succeeds; ticks never wrap past either end of a `u64`.
fn free_step(
    points: &[LanePoint],
    start: Option<u64>,
    forwards: bool,
    except: Option<usize>,
    grid: EditGrid,
) -> Option<u64> {
    let snap = grid.snap.max(1);
    let mut candidate = start;
    while let Some(tick) = candidate {
        if grid.pattern_length.is_some_and(|length| tick >= length) {
            return None;
        }
        if !occupied(points, tick, except) {
            return Some(tick);
        }
        candidate = if forwards {
            tick.checked_add(snap)
        } else {
            tick.checked_sub(snap)
        };
    }
    None
}

/// `tick`, or the nearest tick after it — before it, where none is left up to `last_tick` — that
/// the lane holds no point at but the one at `position`.
pub(super) fn nearest_free_tick(
    points: &[LanePoint],
    tick: u64,
    position: usize,
    last_tick: u64,
) -> Option<u64> {
    let every_tick = EditGrid {
        snap: 1,
        beat: 1,
        pattern_length: last_tick.checked_add(1),
    };
    free_step(points, Some(tick), true, Some(position), every_tick)
        .or_else(|| free_step(points, Some(tick), false, Some(position), every_tick))
}

/// The grid step after `tick`, or `None` past the end of a `u64`.
fn step_after(tick: u64, snap: u64) -> Option<u64> {
    (tick / snap).checked_add(1)?.checked_mul(snap)
}

/// The grid step before `tick`, or `None` at tick 0.
fn step_before(tick: u64, snap: u64) -> Option<u64> {
    tick.checked_sub(1).map(|before| before / snap * snap)
}

/// The point to the nearest free grid step in that direction: it passes its neighbours and
/// never stacks on one.
fn move_in_time(
    lane: &mut dyn LanePoints,
    points: &[LanePoint],
    position: usize,
    later: bool,
    grid: EditGrid,
) -> Edited {
    let point = points[position];
    let snap = grid.snap.max(1);
    let start = if later {
        step_after(point.tick, snap)
    } else {
        step_before(point.tick, snap)
    };
    match free_step(points, start, later, Some(position), grid) {
        Some(tick) => edited(
            Some(lane.replace(position, tick, point.value)),
            Outcome::Edited,
        ),
        None if later => edited(Some(position), Outcome::AlreadyAtEnd),
        None => edited(Some(position), Outcome::AlreadyAtStart),
    }
}

/// A point at the first free grid step after the cursor's, with its value; with no cursor, at
/// the first free grid step from tick 0, at the lane's resting value. A key never makes two
/// points of one lane at one tick: the later would silently override the earlier.
fn add(
    lane: &mut dyn LanePoints,
    points: &[LanePoint],
    cursor: Option<usize>,
    grid: EditGrid,
) -> Edited {
    let (start, value) = match cursor {
        Some(position) => (
            step_after(points[position].tick, grid.snap.max(1)),
            points[position].value,
        ),
        None => (Some(0), lane.resting_value()),
    };
    match free_step(points, start, true, None, grid) {
        Some(tick) => edited(Some(lane.insert(tick, value)), Outcome::Added),
        None => edited(cursor, Outcome::NoRoom),
    }
}

/// Whether the cursor's point has a next point far enough after it for a ramp on this grid to
/// put a point between them.
pub fn can_ramp(points: &[LanePoint], cursor: Option<usize>, grid_ticks: u64) -> bool {
    cursor
        .and_then(|position| Some((points.get(position)?, points.get(position + 1)?)))
        .is_some_and(|(from, to)| to.tick > from.tick && grid_ticks < to.tick - from.tick)
}

/// Fills the segment from the cursor's point to the next with points on the ramp grid, their
/// values interpolated, so the same ramp is heard by the native renderer and received by an
/// external MIDI instrument. Returns how many it added. The points it adds all lie after the
/// cursor's, so the cursor's position is still the point it ramped from — that event, not a
/// twin of it at its tick and value.
pub fn ramp_to_next(
    lane: &mut dyn LanePoints,
    points: &[LanePoint],
    cursor: usize,
    grid_ticks: u64,
) -> Option<usize> {
    if grid_ticks == 0 || !can_ramp(points, Some(cursor), grid_ticks) {
        return None;
    }
    let (from, to) = (points[cursor], points[cursor + 1]);
    let duration = (to.tick - from.tick) as f64;
    let rise = to.value - from.value;
    let mut inserted = 0;
    let mut tick = from.tick;
    while let Some(next_tick) = tick.checked_add(grid_ticks) {
        tick = next_tick;
        if tick >= to.tick {
            break;
        }
        // The offset is rounded, not the sum, so a falling ramp rounds as a rising one does.
        let offset = rise * (tick - from.tick) as f64 / duration;
        let offset = if lane.is_whole() {
            offset.round()
        } else {
            offset
        };
        lane.insert(tick, from.value + offset);
        inserted += 1;
    }
    Some(inserted)
}

#[cfg(test)]
mod tests;
