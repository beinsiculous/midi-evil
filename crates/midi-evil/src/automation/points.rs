//! The MIDI lanes' adapter: pitch bend, channel and poly aftertouch and one controller's events,
//! read and written through the lane projection, so a position is never an index into the
//! sequence's shared lists.

use std::ops::RangeInclusive;

use evil_project::{Aftertouch, ControllerEvent, EventSequence, PitchBend};

use crate::lane::projection::{self, LaneEvent};
use crate::lane::{Join, LaneKind, LanePoint, LanePoints, fit};
use crate::speech;

/// The grid "Ramp to next" puts its points on: a note value of the ramp's division.
pub(super) fn ramp_grid(ticks_per_quarter: u16, division: u8) -> u64 {
    (u64::from(ticks_per_quarter) * 4 / u64::from(division)).max(1)
}

/// Which MIDI events a lane edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MidiKind {
    PitchBend,
    ChannelAftertouch,
    PolyAftertouch(u8),
    Controller(u8),
}

impl MidiKind {
    pub(super) fn lane_kind(self) -> LaneKind {
        match self {
            Self::PitchBend => LaneKind::PitchBend,
            Self::ChannelAftertouch => LaneKind::ChannelAftertouch,
            Self::PolyAftertouch(note) => LaneKind::PolyAftertouch { note },
            Self::Controller(number) => LaneKind::Controller { number },
        }
    }
}

impl LaneEvent for PitchBend {
    fn tick(&self) -> u64 {
        self.tick
    }
    fn value(&self) -> f64 {
        f64::from(self.value)
    }
    fn placed(self, tick: u64, value: f64) -> Self {
        Self {
            tick,
            value: value as i16,
        }
    }
}

impl LaneEvent for Aftertouch {
    fn tick(&self) -> u64 {
        self.tick
    }
    fn value(&self) -> f64 {
        f64::from(self.value)
    }
    fn placed(self, tick: u64, value: f64) -> Self {
        Self {
            tick,
            value: value as u8,
            ..self
        }
    }
}

impl LaneEvent for ControllerEvent {
    fn tick(&self) -> u64 {
        self.tick
    }
    fn value(&self) -> f64 {
        f64::from(self.value)
    }
    fn placed(self, tick: u64, value: f64) -> Self {
        Self {
            tick,
            value: value as u8,
            ..self
        }
    }
}

/// One MIDI lane over the sequence it is in.
pub(super) struct MidiLane<'a> {
    sequence: &'a mut dyn EventSequence,
    kind: MidiKind,
}

impl<'a> MidiLane<'a> {
    pub(super) fn new(sequence: &'a mut dyn EventSequence, kind: MidiKind) -> Self {
        Self { sequence, kind }
    }
}

fn channel_pressure(event: &Aftertouch) -> bool {
    event.note.is_none()
}

impl LanePoints for MidiLane<'_> {
    fn points(&self) -> Vec<LanePoint> {
        match self.kind {
            MidiKind::PitchBend => projection::points(self.sequence.pitch_bends(), |_| true),
            MidiKind::ChannelAftertouch => {
                projection::points(self.sequence.aftertouch(), channel_pressure)
            }
            MidiKind::PolyAftertouch(note) => {
                projection::points(self.sequence.aftertouch(), |event| event.note == Some(note))
            }
            MidiKind::Controller(number) => {
                projection::points(self.sequence.controllers(), |event| {
                    event.controller == number
                })
            }
        }
    }

    fn insert(&mut self, tick: u64, value: f64) -> usize {
        let value = fit(value, self.range(), true);
        match self.kind {
            MidiKind::PitchBend => projection::insert(
                self.sequence.pitch_bends_mut(),
                |_| true,
                PitchBend {
                    tick,
                    value: value as i16,
                },
            ),
            MidiKind::ChannelAftertouch => projection::insert(
                self.sequence.aftertouch_mut(),
                channel_pressure,
                Aftertouch {
                    tick,
                    note: None,
                    value: value as u8,
                },
            ),
            MidiKind::PolyAftertouch(note) => projection::insert(
                self.sequence.aftertouch_mut(),
                |event| event.note == Some(note),
                Aftertouch {
                    tick,
                    note: Some(note),
                    value: value as u8,
                },
            ),
            MidiKind::Controller(number) => projection::insert(
                self.sequence.controllers_mut(),
                |event| event.controller == number,
                ControllerEvent {
                    tick,
                    controller: number,
                    value: value as u8,
                },
            ),
        }
    }

    fn replace(&mut self, position: usize, tick: u64, value: f64) -> usize {
        let value = fit(value, self.range(), true);
        match self.kind {
            MidiKind::PitchBend => projection::replace(
                self.sequence.pitch_bends_mut(),
                |_| true,
                position,
                tick,
                value,
            ),
            MidiKind::ChannelAftertouch => projection::replace(
                self.sequence.aftertouch_mut(),
                channel_pressure,
                position,
                tick,
                value,
            ),
            MidiKind::PolyAftertouch(note) => projection::replace(
                self.sequence.aftertouch_mut(),
                |event| event.note == Some(note),
                position,
                tick,
                value,
            ),
            MidiKind::Controller(number) => projection::replace(
                self.sequence.controllers_mut(),
                |event| event.controller == number,
                position,
                tick,
                value,
            ),
        }
    }

    fn remove(&mut self, position: usize) {
        match self.kind {
            MidiKind::PitchBend => {
                projection::remove(self.sequence.pitch_bends_mut(), |_| true, position)
            }
            MidiKind::ChannelAftertouch => {
                projection::remove(self.sequence.aftertouch_mut(), channel_pressure, position)
            }
            MidiKind::PolyAftertouch(note) => projection::remove(
                self.sequence.aftertouch_mut(),
                |event| event.note == Some(note),
                position,
            ),
            MidiKind::Controller(number) => projection::remove(
                self.sequence.controllers_mut(),
                |event| event.controller == number,
                position,
            ),
        }
    }

    fn range(&self) -> RangeInclusive<f64> {
        match self.kind {
            MidiKind::PitchBend => -8192.0..=8191.0,
            _ => 0.0..=127.0,
        }
    }

    fn step(&self) -> f64 {
        match self.kind {
            MidiKind::PitchBend => 128.0,
            _ => 1.0,
        }
    }

    fn large_step(&self) -> f64 {
        match self.kind {
            MidiKind::PitchBend => 1_024.0,
            _ => 16.0,
        }
    }

    fn is_whole(&self) -> bool {
        true
    }

    fn resting_value(&self) -> f64 {
        0.0
    }

    fn joined_by(&self) -> Join {
        Join::Stepped
    }

    fn value_words(&self, value: f64) -> String {
        match self.kind {
            MidiKind::PitchBend => speech::bend_words(value),
            _ => speech::lane_value_words(value, 0),
        }
    }

    fn centre(&self) -> Option<f64> {
        (self.kind == MidiKind::PitchBend).then_some(0.0)
    }
}
