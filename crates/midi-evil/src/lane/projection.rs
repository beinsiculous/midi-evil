//! The one projection from a lane's positions to the events behind them. A lane's events share
//! one list with other lanes' — other controllers, other notes' aftertouch, other mixer
//! parameters — and a stored list need not be in tick order (a loaded file, a copied pattern), so
//! a position is never "the nth matching event": the lane's points are the events that pass its
//! filter, sorted by tick with ties kept in stored order, and every operation goes from a position
//! to its event's place in the list and finds the position again in the projection made after.
//! Only the lane adapters call these.

use super::LanePoint;

/// An event one lane edits: where it is and what it holds.
pub trait LaneEvent: Copy {
    fn tick(&self) -> u64;
    fn value(&self) -> f64;
    /// The event at another tick and value; the value is already inside its lane's range.
    fn placed(self, tick: u64, value: f64) -> Self;
}

/// Each position's place in the stored list.
fn backing<T: LaneEvent>(events: &[T], belongs: impl Fn(&T) -> bool) -> Vec<usize> {
    let mut places: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, event)| belongs(event))
        .map(|(place, _)| place)
        .collect();
    // A stable sort, so events at one tick stay in the order they are stored and sent.
    places.sort_by_key(|&place| events[place].tick());
    places
}

fn position_of<T: LaneEvent>(
    events: &[T],
    belongs: impl Fn(&T) -> bool,
    stored_place: usize,
) -> usize {
    backing(events, belongs)
        .iter()
        .position(|&place| place == stored_place)
        .expect("an event the lane just placed is one of its points")
}

/// The lane's points, in position order.
pub fn points<T: LaneEvent>(events: &[T], belongs: impl Fn(&T) -> bool) -> Vec<LanePoint> {
    backing(events, &belongs)
        .into_iter()
        .map(|place| LanePoint {
            tick: events[place].tick(),
            value: events[place].value(),
        })
        .collect()
}

/// Stores the event after every event already at or before its tick — what a sorted list's
/// ordered insert does, without assuming the list is sorted — and returns its position.
pub fn insert<T: LaneEvent>(events: &mut Vec<T>, belongs: impl Fn(&T) -> bool, event: T) -> usize {
    let place = events
        .iter()
        .rposition(|stored| stored.tick() <= event.tick())
        .map_or(0, |before| before + 1);
    events.insert(place, event);
    position_of(events, belongs, place)
}

/// Moves the point at `position` and sets its value; returns where it now is. A value-only edit
/// writes in place: removing and reinserting would carry a CC 6 past the RPN deselect stored
/// after it at the same tick.
pub fn replace<T: LaneEvent>(
    events: &mut Vec<T>,
    belongs: impl Fn(&T) -> bool,
    position: usize,
    tick: u64,
    value: f64,
) -> usize {
    let place = backing(events, &belongs)[position];
    let event = events[place];
    if event.tick() == tick {
        events[place] = event.placed(tick, value);
        return position;
    }
    events.remove(place);
    insert(events, belongs, event.placed(tick, value))
}

pub fn remove<T: LaneEvent>(events: &mut Vec<T>, belongs: impl Fn(&T) -> bool, position: usize) {
    let place = backing(events, belongs)[position];
    events.remove(place);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Event {
        tick: u64,
        lane: u8,
        value: f64,
    }

    impl LaneEvent for Event {
        fn tick(&self) -> u64 {
            self.tick
        }
        fn value(&self) -> f64 {
            self.value
        }
        fn placed(self, tick: u64, value: f64) -> Self {
            Self {
                tick,
                value,
                ..self
            }
        }
    }

    fn event(tick: u64, lane: u8, value: f64) -> Event {
        Event { tick, lane, value }
    }

    fn of_lane_one(event: &Event) -> bool {
        event.lane == 1
    }

    #[test]
    fn a_list_stored_out_of_tick_order_is_walked_in_tick_order_and_edited_by_position() {
        let mut events = vec![event(960, 1, 9.0), event(0, 1, 1.0)];
        let ticks = |events: &[Event]| -> Vec<u64> {
            points(events, of_lane_one)
                .iter()
                .map(|point| point.tick)
                .collect()
        };
        assert_eq!(ticks(&events), [0, 960]);
        assert_eq!(insert(&mut events, of_lane_one, event(480, 1, 5.0)), 1);
        assert_eq!(ticks(&events), [0, 480, 960]);
        assert_eq!(replace(&mut events, of_lane_one, 0, 0, 2.0), 0);
        assert_eq!(events[1], event(0, 1, 2.0), "the value written where it is");
        assert_eq!(replace(&mut events, of_lane_one, 0, 1_200, 2.0), 2);
        assert_eq!(ticks(&events), [480, 960, 1_200]);
        remove(&mut events, of_lane_one, 1);
        assert_eq!(ticks(&events), [480, 1_200]);
        assert!(events.iter().all(|stored| stored.tick != 960));
    }

    #[test]
    fn another_lanes_events_before_the_target_never_shift_a_position() {
        let mut events = vec![
            event(0, 2, 0.0),
            event(240, 2, 0.0),
            event(480, 1, 4.0),
            event(720, 2, 0.0),
            event(960, 1, 8.0),
        ];
        assert_eq!(replace(&mut events, of_lane_one, 1, 960, 9.0), 1);
        assert_eq!(events[4], event(960, 1, 9.0));
        assert_eq!(replace(&mut events, of_lane_one, 0, 120, 3.0), 0);
        assert_eq!(
            events[1],
            event(120, 1, 3.0),
            "after the other lane's tick 0"
        );
        remove(&mut events, of_lane_one, 1);
        assert_eq!(
            events.iter().filter(|stored| stored.lane == 2).count(),
            3,
            "the other lane is untouched"
        );
        assert_eq!(points(&events, of_lane_one).len(), 1);
        assert_eq!(insert(&mut events, of_lane_one, event(240, 1, 6.0)), 1);
        assert_eq!(
            events[3],
            event(240, 1, 6.0),
            "after the events at its tick"
        );
    }

    #[test]
    fn a_point_moved_to_an_occupied_tick_goes_after_the_events_already_there() {
        let mut events = vec![event(0, 1, 1.0), event(480, 2, 0.0), event(960, 1, 2.0)];
        assert_eq!(replace(&mut events, of_lane_one, 0, 480, 1.0), 0);
        assert_eq!(
            events,
            [event(480, 2, 0.0), event(480, 1, 1.0), event(960, 1, 2.0)]
        );
    }
}
