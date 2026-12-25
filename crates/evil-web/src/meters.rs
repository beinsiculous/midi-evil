//! The levels of what the page is playing. A render measures each channel as it mixes it and the
//! worker sends those measures in one array, which stays the browser's, as the sound does; the
//! mix is measured from the audio's own buffer. Both are read only while the Mixer asks, a frame's
//! worth at a time, by the position the transport shows.

use midi_evil::{ChannelMeter, MeasuredSound, MeterSnapshot, PositionMeter};
use web_sys::AudioBuffer;
use web_sys::js_sys::Float32Array;

/// One channel's measures in the array they all came in.
#[derive(Clone, Copy)]
struct Measures {
    track: usize,
    /// Its first block's place in the array, counted in blocks.
    first: usize,
    count: usize,
}

/// Every channel's blocks one after another, each block its left and right peak, as a render sent
/// them.
#[derive(Clone)]
pub struct ChannelMeasures {
    blocks: Float32Array,
    channels: Vec<Measures>,
}

impl ChannelMeasures {
    /// The measures in `blocks`: for each channel in order, its track and how many are its.
    pub fn new(blocks: Float32Array, counts: impl IntoIterator<Item = (usize, usize)>) -> Self {
        let mut first = 0;
        let channels = counts
            .into_iter()
            .map(|(track, count)| {
                let measures = Measures {
                    track,
                    first,
                    count,
                };
                first += count;
                measures
            })
            .collect();
        Self { blocks, channels }
    }

    /// The measures of a render whose samples are in the application's memory.
    pub fn of_samples(channel_meters: &[(usize, ChannelMeter)]) -> Self {
        let blocks: Vec<f32> = channel_meters
            .iter()
            .flat_map(|(_, meter)| meter.meter_blocks.iter().flatten().copied())
            .collect();
        Self::new(
            Float32Array::from(blocks.as_slice()),
            channel_meters
                .iter()
                .map(|(track, meter)| (*track, meter.meter_blocks.len())),
        )
    }

    fn tracks(&self) -> impl Iterator<Item = usize> + '_ {
        self.channels.iter().map(|channel| channel.track)
    }
}

/// What is being played, where the browser keeps it.
struct Played {
    measures: ChannelMeasures,
    buffer: AudioBuffer,
}

impl MeasuredSound for Played {
    fn channel_blocks(&self, place: usize, first: usize, blocks: &mut [[f32; 2]]) {
        let Some(channel) = self.measures.channels.get(place) else {
            return;
        };
        let held = channel.count.saturating_sub(first).min(blocks.len());
        if held == 0 {
            return;
        }
        let start = 2 * (channel.first + first);
        self.measures
            .blocks
            .subarray(start as u32, (start + 2 * held) as u32)
            .copy_to(blocks[..held].as_flattened_mut());
    }

    /// A buffer the browser will not read leaves the frames silent.
    fn samples(&self, first: usize, left: &mut [f32], right: &mut [f32]) {
        for (channel, side) in [(0, left), (1, right)] {
            let _ =
                self.buffer
                    .copy_from_channel_with_start_in_channel(side, channel, first as u32);
        }
    }
}

/// The levels of one preview, from the moment it is heard until it is stopped.
pub struct PlayingMeter {
    played: Played,
    meter: PositionMeter,
    sample_rate: f64,
}

impl PlayingMeter {
    pub fn new(
        measures: ChannelMeasures,
        buffer: AudioBuffer,
        frames: usize,
        sample_rate: u32,
        repeats: bool,
    ) -> Self {
        let meter = PositionMeter::new(measures.tracks(), frames as u64, sample_rate, repeats);
        Self {
            played: Played { measures, buffer },
            meter,
            sample_rate: f64::from(sample_rate),
        }
    }

    /// The whole mix's levels once the sound has played for `elapsed_seconds`, turns of a repeat
    /// counted.
    pub fn master_at(&mut self, elapsed_seconds: f64) -> MeterSnapshot {
        self.read_to(elapsed_seconds);
        self.meter.levels().master
    }

    /// Each channel's levels then, by track.
    pub fn channels_at(&mut self, elapsed_seconds: f64) -> Vec<(usize, MeterSnapshot)> {
        self.read_to(elapsed_seconds);
        self.meter.levels().channels.clone()
    }

    fn read_to(&mut self, elapsed_seconds: f64) {
        #[cfg(feature = "gate")]
        crate::gate::before_a_meter_is_read();
        self.meter
            .read_to((elapsed_seconds * self.sample_rate) as u64, &self.played);
    }
}
