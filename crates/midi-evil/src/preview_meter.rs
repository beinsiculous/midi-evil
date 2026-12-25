//! How a playing preview's levels are told from what it has played: one rule for the desktop,
//! which measures the sound as the device takes it, and for a front end that knows only how far
//! into the sound it is.

use std::ops::Range;

use evil_synth::METER_BLOCK_FRAMES;

use crate::preview_output::MeterSnapshot;

/// The most a reading takes in at once, in seconds. A page that slept, or a view shown again after
/// a while, tells the level by the last of what was played and not by every block since. By the end
/// of it the level of whatever came before has long fallen away; its peak is held a little later.
const LONGEST_READING_SECONDS: f64 = 0.25;

/// The most blocks a reading looks through for the peaks of what earlier readings passed over:
/// about twenty seconds of sound, a few milliseconds' work, so a song's worth is caught up on in
/// a few frames and none of them is long.
const MOST_BLOCKS_CAUGHT_UP: u64 = 16_384;

/// The blocks fetched at once.
const MOST_BLOCKS_FETCHED: u64 = 1_024;

/// The levels of the whole mix and of each channel, by track, as they stand after the blocks
/// taken in so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreviewLevels {
    pub master: MeterSnapshot,
    pub channels: Vec<(usize, MeterSnapshot)>,
}

impl PreviewLevels {
    /// Silence, for these tracks' channels in the order the render measured them.
    pub fn of_tracks(tracks: impl IntoIterator<Item = usize>) -> Self {
        Self {
            master: MeterSnapshot::default(),
            channels: tracks
                .into_iter()
                .map(|track| (track, MeterSnapshot::default()))
                .collect(),
        }
    }

    /// Takes in one block: the mix's peak in it, and each channel's by its place.
    pub fn take_in(&mut self, master: [f32; 2], channel_peak: impl Fn(usize) -> [f32; 2]) {
        update(&mut self.master, master);
        for (place, (_, snapshot)) in self.channels.iter_mut().enumerate() {
            update(snapshot, channel_peak(place));
        }
    }
}

/// Holds a peak that was passed over, whatever the level is now.
fn hold_peak(snapshot: &mut MeterSnapshot, peak: [f32; 2]) {
    for (held, peak) in snapshot.peak.iter_mut().zip(peak) {
        *held = held.max(peak);
    }
}

/// The level falls by a fixed share a block unless the block is louder; the peak is held.
fn update(snapshot: &mut MeterSnapshot, block_peak: [f32; 2]) {
    for (side, block_peak) in block_peak.into_iter().enumerate() {
        snapshot.level[side] = block_peak.max(snapshot.level[side] * 0.65);
        snapshot.peak[side] = snapshot.peak[side].max(block_peak);
    }
}

/// A rendered sound and its channels' measures, wherever a front end keeps them.
pub trait MeasuredSound {
    /// Writes a channel's blocks from block `first` on into `blocks`, which arrive silent; those
    /// past the channel's own end are left so.
    fn channel_blocks(&self, place: usize, first: usize, blocks: &mut [[f32; 2]]);

    /// Writes the sound's frames from `first` on into `left` and `right`.
    fn samples(&self, first: usize, left: &mut [f32], right: &mut [f32]);
}

/// Reads a sound's levels by how far it has played. Only blocks wholly played are taken in and
/// the rest waits, so the levels do not depend on how often they are read. The sound's end
/// completes its last block, however short.
pub struct PositionMeter {
    levels: PreviewLevels,
    frames: u64,
    repeats: bool,
    longest_reading_frames: u64,
    /// The blocks taken in or passed over since the start, every turn of a repeat counted, so a
    /// short loop's whole turn is never taken for no step at all.
    blocks_read: u64,
    /// The stretches passed over whose peaks are still to be held, in the same count.
    passed_over: Vec<Range<u64>>,
    /// Kept between readings only to be filled again.
    blocks: Vec<Vec<[f32; 2]>>,
    left: Vec<f32>,
    right: Vec<f32>,
}

impl PositionMeter {
    /// For a sound of `frames` whose channels are these tracks', in the order it measures them.
    pub fn new(
        tracks: impl IntoIterator<Item = usize>,
        frames: u64,
        sample_rate: u32,
        repeats: bool,
    ) -> Self {
        let levels = PreviewLevels::of_tracks(tracks);
        let blocks = vec![Vec::new(); levels.channels.len()];
        Self {
            levels,
            frames,
            repeats,
            longest_reading_frames: (f64::from(sample_rate) * LONGEST_READING_SECONDS) as u64,
            blocks_read: 0,
            passed_over: Vec::new(),
            blocks,
            left: Vec::new(),
            right: Vec::new(),
        }
    }

    pub fn levels(&self) -> &PreviewLevels {
        &self.levels
    }

    /// Takes in what has been played since the last reading, `frames_played` being every frame
    /// played since the start, each turn of a repeat counted.
    pub fn read_to(&mut self, frames_played: u64, sound: &impl MeasuredSound) {
        if self.frames == 0 {
            return;
        }
        let played = if self.repeats {
            frames_played
        } else {
            frames_played.min(self.frames)
        };
        let block_frames = METER_BLOCK_FRAMES as u64;
        let blocks_a_turn = self.frames.div_ceil(block_frames);
        let turns = |frames: u64| (frames / self.frames * blocks_a_turn, frames % self.frames);
        let (whole_turns, into_turn) = turns(played);
        let passed = whole_turns + into_turn / block_frames;
        let (whole_turns, into_turn) = turns(played.saturating_sub(self.longest_reading_frames));
        let earliest = whole_turns + into_turn.div_ceil(block_frames);
        let earliest = earliest.min(passed);
        if self.blocks_read < earliest {
            // One turn's length of a repeat holds every block there is.
            let from = self.blocks_read.max(earliest.saturating_sub(blocks_a_turn));
            self.passed_over.push(from..earliest);
            self.blocks_read = earliest;
        }
        while self.blocks_read < passed {
            let count = self.fetch(self.blocks_read..passed, blocks_a_turn, sound);
            self.take_in();
            self.blocks_read += count;
        }
        self.catch_up(blocks_a_turn, sound);
    }

    /// Holds the peaks of what was passed over, as much of it as one reading looks through.
    fn catch_up(&mut self, blocks_a_turn: u64, sound: &impl MeasuredSound) {
        let mut left = MOST_BLOCKS_CAUGHT_UP;
        while left > 0
            && let Some(mut stretch) = self.passed_over.pop()
        {
            let until = stretch.end.min(stretch.start + left);
            let count = self.fetch(stretch.start..until, blocks_a_turn, sound);
            hold_peak(
                &mut self.levels.master,
                [loudest(&self.left), loudest(&self.right)],
            );
            for ((_, snapshot), blocks) in self.levels.channels.iter_mut().zip(&self.blocks) {
                for block in blocks {
                    hold_peak(snapshot, *block);
                }
            }
            left -= count;
            stretch.start += count;
            if !stretch.is_empty() {
                self.passed_over.push(stretch);
            }
        }
    }

    /// Fetches the first of these blocks, no further than one turn's end; how many they are.
    fn fetch(&mut self, wanted: Range<u64>, blocks_a_turn: u64, sound: &impl MeasuredSound) -> u64 {
        let first = wanted.start % blocks_a_turn;
        let fetched = (wanted.end - wanted.start)
            .min(blocks_a_turn - first)
            .min(MOST_BLOCKS_FETCHED);
        let (first, count) = (first as usize, fetched as usize);
        for (place, blocks) in self.blocks.iter_mut().enumerate() {
            blocks.clear();
            blocks.resize(count, [0.0; 2]);
            sound.channel_blocks(place, first, blocks);
        }
        let first_frame = first * METER_BLOCK_FRAMES;
        let frames = (count * METER_BLOCK_FRAMES).min(self.frames as usize - first_frame);
        for side in [&mut self.left, &mut self.right] {
            side.clear();
            side.resize(frames, 0.0);
        }
        sound.samples(first_frame, &mut self.left, &mut self.right);
        fetched
    }

    /// Takes in the blocks last fetched, one after another.
    fn take_in(&mut self) {
        let sides = self
            .left
            .chunks(METER_BLOCK_FRAMES)
            .zip(self.right.chunks(METER_BLOCK_FRAMES));
        for (block, (left, right)) in sides.enumerate() {
            self.levels
                .take_in([loudest(left), loudest(right)], |place| {
                    self.blocks[place][block]
                });
        }
    }
}

fn loudest(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |loudest: f32, sample| loudest.max(sample.abs()))
}

#[cfg(test)]
#[path = "preview_meter_tests.rs"]
mod tests;
