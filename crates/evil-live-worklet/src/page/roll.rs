//! When the pads' held repeats sound, as the page knows it: told by the worklet with the frame
//! each was struck at, and worked out here, as the machine does, for the moment a take ends,
//! when the last of them have sounded and not yet been told of.

use evil_beats::{PAD_COUNT, PadInput};

use super::clock::{Clock, Moment};
use crate::wire::Repeat;

/// One repeat of a held pad, at the page's own time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Repeated {
    pub slot: u8,
    pub velocity: u8,
    pub at_seconds: f64,
}

#[derive(Default)]
pub(super) struct Roll {
    clock: Clock,
    /// What the machine was last told, and nothing once it was silenced.
    input: Option<PadInput>,
    /// When each pad repeats next, if it is held.
    due: [f64; PAD_COUNT],
    /// Up to here a pad's repeats were counted without being told of, and are not counted again.
    counted: [f64; PAD_COUNT],
    /// The number of the take, or of the part of one between two silences. What is told of under
    /// another number has been counted.
    take: u32,
    /// Each placed on the page's clock as it is counted, since the context may stand still before
    /// they are taken.
    repeats: Vec<Repeated>,
}

impl Roll {
    pub fn input(&self) -> Option<PadInput> {
        self.input
    }

    pub fn take(&self) -> u32 {
        self.take
    }

    /// The page's clock and the context's are read, which comes before all else at any moment.
    /// Gives the context's own time, which is every other time here.
    pub fn at(&mut self, now: Moment) -> f64 {
        self.clock.compare(now);
        now.in_the_context
    }

    /// Counts a repeat for the take.
    fn count(&mut self, slot: usize, velocity: u8, at_seconds: f64) {
        self.repeats.push(Repeated {
            slot: slot as u8,
            velocity,
            at_seconds: self.clock.on_the_page(at_seconds),
        });
    }

    /// The machine is told this, and what it was told before is counted until now. A pad pressed is
    /// due a repeat's length from now, as every pad is when that length changes.
    pub fn play(&mut self, input: PadInput, now: f64) {
        self.count_until(now);
        let last = self.input.replace(input);
        let changed =
            last.is_none_or(|last| last.repeat != input.repeat || last.tempo != input.tempo);
        let held_before = last.map_or(0, |last| last.held);
        let period = input.period_seconds().unwrap_or(f64::INFINITY);
        for slot in 0..PAD_COUNT {
            if changed || input.held & !held_before & (1 << slot) != 0 {
                self.due[slot] = now + period;
                // A repeat just counted may be told of after now, and none of the new ones comes
                // before half their length.
                self.counted[slot] = self.counted[slot].min(now + period / 2.0);
            }
        }
    }

    /// The machine was silenced, or ended: nothing is held and nothing is due.
    pub fn end(&mut self) {
        self.input = None;
    }

    /// Counts every repeat due until `now`, and begins another number for those after it.
    pub fn settle(&mut self, now: f64) {
        self.count_until(now);
        self.take = self.take.wrapping_add(1);
    }

    fn count_until(&mut self, now: f64) {
        let Some((input, period)) = self
            .input
            .and_then(|input| Some((input, input.period_seconds()?)))
        else {
            return;
        };
        for slot in 0..PAD_COUNT {
            if input.held & (1 << slot) == 0 {
                continue;
            }
            while self.due[slot] <= now {
                self.count(slot, input.velocity, self.due[slot]);
                // The machine heard of the press later than the page made it, so its own strike
                // comes a little after this one, and well before the next.
                self.counted[slot] = self.due[slot] + period / 2.0;
                self.due[slot] += period;
            }
        }
    }

    /// The machine struck these pads by itself at this time, in the take numbered so; none where
    /// it is no take's.
    pub fn repeated(&mut self, repeat: Repeat, at_seconds: f64, take: Option<u32>) {
        let period = self.input.and_then(PadInput::period_seconds);
        for slot in 0..PAD_COUNT {
            if repeat.pads & (1 << slot) == 0 {
                continue;
            }
            if let Some(period) = period {
                self.due[slot] = self.due[slot].max(at_seconds + period);
            }
            if take == Some(self.take) && at_seconds >= self.counted[slot] {
                self.count(slot, repeat.velocity, at_seconds);
            }
        }
    }

    pub fn take_repeats(&mut self) -> Vec<Repeated> {
        std::mem::take(&mut self.repeats)
    }
}
