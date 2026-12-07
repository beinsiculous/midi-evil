use serde::{Deserialize, Serialize};

mod mixer;
pub use mixer::{EffectParameter, MixerAutomationEvent, MixerParameter};

pub const DEFAULT_TICKS_PER_QUARTER: u16 = 480;

/// Continuous controllers currently mapped to synthesis and instrument-insert parameters.
/// Other controllers remain editable and are preserved through MIDI export.
pub fn controller_is_rendered(controller: u8) -> bool {
    matches!(controller, 1 | 11 | 20..=25)
}

#[derive(Debug)]
pub struct Performance {
    pub tempo_bpm: f32,
    pub beats_per_bar: u32,
    pub beat_unit: u32,
    pub ticks_per_quarter: u16,
    pub tempo_changes: Vec<TempoChange>,
    pub tracks: Vec<PerformanceTrack>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoChange {
    pub tick: u64,
    pub microseconds_per_quarter: u32,
}

#[derive(Debug)]
pub struct PerformanceTrack {
    pub track_index: usize,
    pub name: String,
    pub notes: Vec<PerformanceNote>,
    pub pitch_bends: Vec<PitchBend>,
    pub aftertouch: Vec<Aftertouch>,
    pub controllers: Vec<ControllerEvent>,
    pub mixer_automation: Vec<MixerAutomationEvent>,
    pub pitch_bend_range_semitones: f32,
    pub program: Option<u8>,
    pub volume: Option<u8>,
    pub pan: Option<u8>,
    pub skipped_controller_events: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PerformanceNote {
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PitchBend {
    pub tick: u64,
    /// Signed 14-bit MIDI pitch bend, from -8192 through 8191.
    pub value: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aftertouch {
    pub tick: u64,
    /// MIDI pitch for polyphonic pressure, or `None` for channel pressure.
    pub note: Option<u8>,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ControllerEvent {
    pub tick: u64,
    pub controller: u8,
    pub value: u8,
}

impl Performance {
    pub fn note_count(&self) -> usize {
        self.tracks.iter().map(|track| track.notes.len()).sum()
    }

    pub fn pitch_bend_count(&self) -> usize {
        self.tracks
            .iter()
            .map(|track| track.pitch_bends.len())
            .sum()
    }

    pub fn aftertouch_count(&self) -> usize {
        self.tracks.iter().map(|track| track.aftertouch.len()).sum()
    }

    pub fn controller_count(&self) -> usize {
        self.tracks
            .iter()
            .map(|track| track.controllers.len())
            .sum()
    }

    pub fn skipped_controller_events(&self) -> usize {
        self.tracks
            .iter()
            .map(|track| track.skipped_controller_events)
            .sum()
    }

    pub fn note_timing(&self, note: &PerformanceNote) -> (f64, f64) {
        let start = self.seconds_at(note.start_tick);
        let end = self.seconds_at(note.start_tick + note.duration_ticks);
        (start, end - start)
    }

    pub fn duration_seconds(&self) -> f64 {
        self.tracks
            .iter()
            .flat_map(|track| &track.notes)
            .map(|note| note.start_tick + note.duration_ticks)
            .max()
            .map_or(0.0, |tick| self.seconds_at(tick))
    }

    /// Pairs each time-ordered tempo change with the seconds elapsed at its tick in one pass.
    pub fn timed_tempo_changes(&self) -> impl ExactSizeIterator<Item = (&TempoChange, f64)> {
        let mut walk = TempoWalk::new(self);
        self.tempo_changes.iter().map(move |change| {
            walk.advance(change);
            (change, walk.elapsed)
        })
    }

    pub fn seconds_at(&self, tick: u64) -> f64 {
        let mut walk = TempoWalk::new(self);
        for change in &self.tempo_changes {
            if change.tick > tick {
                break;
            }
            walk.advance(change);
        }
        walk.elapsed + self.seconds_between(walk.tick, tick, walk.microseconds)
    }

    pub fn tick_at_seconds(&self, seconds: f64) -> u64 {
        if seconds <= 0.0 {
            return 0;
        }
        let mut elapsed = 0.0;
        let mut previous_tick = 0;
        let mut microseconds = 500_000;
        for change in &self.tempo_changes {
            if change.tick == 0 {
                microseconds = change.microseconds_per_quarter;
                continue;
            }
            let segment = self.seconds_between(previous_tick, change.tick, microseconds);
            if elapsed + segment >= seconds {
                return self.tick_between(previous_tick, seconds - elapsed, microseconds);
            }
            elapsed += segment;
            previous_tick = change.tick;
            microseconds = change.microseconds_per_quarter;
        }
        self.tick_between(previous_tick, seconds - elapsed, microseconds)
    }

    fn tick_between(&self, start: u64, seconds: f64, microseconds_per_quarter: u32) -> u64 {
        start
            + (seconds * f64::from(self.ticks_per_quarter) * 1_000_000.0
                / f64::from(microseconds_per_quarter))
            .round() as u64
    }

    fn seconds_between(&self, start: u64, end: u64, microseconds_per_quarter: u32) -> f64 {
        (end - start) as f64 * f64::from(microseconds_per_quarter)
            / (f64::from(self.ticks_per_quarter) * 1_000_000.0)
    }
}

struct TempoWalk<'a> {
    performance: &'a Performance,
    elapsed: f64,
    tick: u64,
    microseconds: u32,
}

impl<'a> TempoWalk<'a> {
    fn new(performance: &'a Performance) -> Self {
        Self {
            performance,
            elapsed: 0.0,
            tick: 0,
            microseconds: 500_000,
        }
    }

    fn advance(&mut self, change: &TempoChange) {
        if change.tick != 0 {
            self.elapsed +=
                self.performance
                    .seconds_between(self.tick, change.tick, self.microseconds);
            self.tick = change.tick;
        }
        self.microseconds = change.microseconds_per_quarter;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_at_seconds_inverts_tempo_changes() {
        let performance = Performance {
            tempo_bpm: 120.0,
            beats_per_bar: 4,
            beat_unit: 4,
            ticks_per_quarter: 480,
            tempo_changes: vec![
                TempoChange {
                    tick: 0,
                    microseconds_per_quarter: 500_000,
                },
                TempoChange {
                    tick: 480,
                    microseconds_per_quarter: 250_000,
                },
            ],
            tracks: Vec::new(),
        };
        assert_eq!(performance.seconds_at(960), 0.75);
        assert_eq!(
            performance
                .timed_tempo_changes()
                .map(|(change, seconds)| (change.tick, seconds))
                .collect::<Vec<_>>(),
            [(0, 0.0), (480, 0.5)]
        );
        assert_eq!(performance.tick_at_seconds(0.75), 960);
        assert_eq!(performance.tick_at_seconds(0.25), 240);
        assert_eq!(performance.tick_at_seconds(-1.0), 0);
    }
}
