use evil_synth::{ChannelMeter, StereoSound};

use super::*;
use crate::preview::levels_as_the_desktop_takes_it;

/// A sound and its channels' measures in memory, as a front end holds them elsewhere.
struct InMemory {
    sound: StereoSound,
    channels: Vec<(usize, ChannelMeter)>,
}

impl MeasuredSound for InMemory {
    fn channel_blocks(&self, place: usize, first: usize, blocks: &mut [[f32; 2]]) {
        let measured = self.channels[place].1.meter_blocks.iter().skip(first);
        for (block, measured) in blocks.iter_mut().zip(measured) {
            *block = *measured;
        }
    }

    fn samples(&self, first: usize, left: &mut [f32], right: &mut [f32]) {
        left.copy_from_slice(&self.sound.left[first..first + left.len()]);
        right.copy_from_slice(&self.sound.right[first..first + right.len()]);
    }
}

const SAMPLE_RATE: u32 = 48_000;

/// A sound of `frames` that is never the same from one block to the next, loudest in its last
/// frame, with three channels: one as long as the sound, one half as long and one that is silent.
/// They are the tracks 4, 0 and 2.
fn uneven_sound(frames: usize) -> InMemory {
    let level = |frame: usize| ((frame * 7_919) % 1_000) as f32 / 2_000.0;
    let mut left: Vec<f32> = (0..frames).map(level).collect();
    let right: Vec<f32> = (0..frames).map(|frame| -level(frame + 313)).collect();
    left[frames - 1] = 0.95;
    let blocks = frames.div_ceil(METER_BLOCK_FRAMES);
    let channel = |blocks: usize, loud: f32| ChannelMeter {
        pre_sum_peak: [loud; 2],
        clipped_frames: 0,
        meter_blocks: (0..blocks)
            .map(|block| [loud * level(block * 31), loud * level(block * 17 + 5)])
            .collect(),
    };
    InMemory {
        sound: StereoSound {
            left,
            right,
            sample_rate: SAMPLE_RATE,
        },
        channels: vec![
            (4, channel(blocks, 1.0)),
            (0, channel(blocks / 2, 0.8)),
            (2, channel(blocks, 0.0)),
        ],
    }
}

fn position_meter(sound: &InMemory, repeats: bool) -> PositionMeter {
    PositionMeter::new(
        sound.channels.iter().map(|(track, _)| *track),
        sound.sound.left.len() as u64,
        SAMPLE_RATE,
        repeats,
    )
}

/// The levels after each of `readings`, as a front end that knows only its position tells them.
fn levels_by_position(sound: &InMemory, repeats: bool, readings: &[u64]) -> Vec<PreviewLevels> {
    let mut meter = position_meter(sound, repeats);
    readings
        .iter()
        .map(|&played| {
            meter.read_to(played, sound);
            meter.levels().clone()
        })
        .collect()
}

fn levels_on_the_desktop(sound: &InMemory, repeats: bool, readings: &[u64]) -> Vec<PreviewLevels> {
    let copy = StereoSound {
        left: sound.sound.left.clone(),
        right: sound.sound.right.clone(),
        sample_rate: SAMPLE_RATE,
    };
    levels_as_the_desktop_takes_it(copy, sound.channels.clone(), repeats, readings)
}

/// Readings `step` frames apart to `end`, and one at it.
fn every(step: u64, end: u64) -> Vec<u64> {
    (1..)
        .map(|reading| reading * step)
        .take_while(|&frame| frame < end)
        .chain([end])
        .collect()
}

/// The two compared reading by reading, so a difference names its reading and not every one.
fn assert_as_the_desktop_measures(sound: &InMemory, repeats: bool, readings: &[u64], label: &str) {
    let by_position = levels_by_position(sound, repeats, readings);
    let on_the_desktop = levels_on_the_desktop(sound, repeats, readings);
    for ((played, by_position), on_the_desktop) in
        readings.iter().zip(by_position).zip(on_the_desktop)
    {
        assert_eq!(by_position, on_the_desktop, "{label}, at frame {played}");
    }
}

#[test]
fn a_position_tells_the_levels_the_desktop_measures_however_often_it_is_read() {
    // Whole blocks, a last block that is not whole, and a sound of less than one.
    for frames in [6_400, 6_437, 41] {
        let sound = uneven_sound(frames);
        let end = frames as u64;
        for step in [1, 63, 64, 65, 800, 6_400] {
            // The desktop finds the end by asking for a frame past it, so the last reading is there.
            let readings = every(step, end + 1);
            let label = format!("{frames} frames read every {step}");
            let readings: Vec<u64> = readings.into_iter().filter(|&read| read != end).collect();
            assert_as_the_desktop_measures(&sound, false, &readings, &label);
        }
    }
}

#[test]
fn a_repeats_turn_is_measured_through_as_the_desktop_measures_it() {
    // The desktop completes a turn's short last block as it takes the next turn's first frame, so
    // the two are compared one frame into a turn and later, never at the turn itself.
    for frames in [6_437, 700, 41] {
        let sound = uneven_sound(frames);
        let end = 3 * frames as u64 + 1;
        for step in [frames as u64 + 1, frames as u64 - 1, 800] {
            let readings: Vec<u64> = every(step, end)
                .into_iter()
                .filter(|reading| reading % frames as u64 != 0)
                .collect();
            let label = format!("{frames} frames repeated, read every {step}");
            assert_as_the_desktop_measures(&sound, true, &readings, &label);
        }
    }
}

#[test]
fn a_turn_that_ends_further_on_than_it_began_is_still_a_whole_turn() {
    let mut sound = uneven_sound(6_400);
    sound.sound.left.fill(0.0);
    sound.sound.right.fill(0.0);
    // Loud only behind the first reading's place, which a position folded into the turn never
    // passes again.
    sound.sound.left[100] = 0.5;
    let mut meter = position_meter(&sound, true);
    meter.read_to(1_000, &sound);
    let once = meter.levels().master.level[0];
    meter.read_to(6_400 + 1_064, &sound);
    let twice = meter.levels().master.level[0];
    assert!(once > 0.0);
    // One block further from the loud one than before, so one fall lower and not a turn's.
    assert!((twice - once * 0.65).abs() < 1e-6, "{once} then {twice}");
}

#[test]
fn the_end_of_the_sound_completes_its_last_block_and_no_reading_past_it_changes_anything() {
    let sound = uneven_sound(6_437);
    let mut meter = position_meter(&sound, false);
    meter.read_to(6_436, &sound);
    assert!(meter.levels().master.peak[0] < 0.95);
    meter.read_to(6_437, &sound);
    assert_eq!(meter.levels().master.peak[0], 0.95);
    let at_the_end = meter.levels().clone();
    meter.read_to(1_000_000, &sound);
    assert_eq!(*meter.levels(), at_the_end);
}

#[test]
fn a_channel_reads_silence_past_its_own_end_and_keeps_its_peak() {
    let sound = uneven_sound(6_400);
    let mut meter = position_meter(&sound, false);
    meter.read_to(3_200, &sound);
    let (track, halfway) = meter.levels().channels[1];
    assert_eq!(track, 0);
    assert!(halfway.level[0] > 0.01);
    meter.read_to(6_400, &sound);
    let (_, at_the_end) = meter.levels().channels[1];
    assert!(at_the_end.level[0] < 1e-6, "{at_the_end:?}");
    assert_eq!(at_the_end.peak, halfway.peak);
    // A channel of silence stays silent throughout.
    assert_eq!(meter.levels().channels[2], (2, MeterSnapshot::default()));
}

#[test]
fn a_jump_tells_the_level_by_the_last_quarter_second_and_still_holds_every_peak() {
    /// Counts what it is asked for.
    struct Counted<'a>(&'a InMemory, std::cell::Cell<usize>);
    impl MeasuredSound for Counted<'_> {
        fn channel_blocks(&self, place: usize, first: usize, blocks: &mut [[f32; 2]]) {
            self.0.channel_blocks(place, first, blocks);
        }
        fn samples(&self, first: usize, left: &mut [f32], right: &mut [f32]) {
            self.1.set(self.1.get() + left.len());
            self.0.samples(first, left, right);
        }
    }

    let quarter_second = SAMPLE_RATE as usize / 4;
    let mut sound = uneven_sound(4 * SAMPLE_RATE as usize);
    sound.sound.left.fill(0.1);
    sound.sound.left[SAMPLE_RATE as usize] = 0.9;
    for repeats in [false, true] {
        let counted = Counted(&sound, std::cell::Cell::new(0));
        let mut meter = position_meter(&sound, repeats);
        meter.read_to(800, &counted);
        let held = meter.levels().master.peak[1];
        counted.1.set(0);
        // Across a turn where it repeats.
        let turn = if repeats { sound.sound.left.len() } else { 0 };
        meter.read_to((turn + 3 * SAMPLE_RATE as usize) as u64, &counted);
        // Each frame is looked at once, and no more than one turn of them.
        assert!(counted.1.get() <= sound.sound.left.len() + quarter_second);
        assert_eq!(meter.levels().master.level[0], 0.1);
        assert_eq!(
            meter.levels().master.peak[0],
            0.9,
            "the loud frame was passed over"
        );
        assert!(
            meter.levels().master.peak[1] >= held,
            "the peak held so far stays"
        );
    }
    // A turn within the quarter second itself: the end of one and the start of the next.
    let mut meter = position_meter(&sound, true);
    let frames = sound.sound.left.len() as u64;
    sound.sound.left[SAMPLE_RATE as usize] = 0.1;
    sound.sound.left[frames as usize - 1_000] = 0.7;
    meter.read_to(frames + 1_000, &sound);
    assert_eq!(meter.levels().master.peak[0], 0.7);
}

#[test]
fn a_position_that_stands_still_or_a_sound_of_no_frames_changes_nothing() {
    let sound = uneven_sound(6_400);
    let mut meter = position_meter(&sound, true);
    meter.read_to(3_000, &sound);
    let before = meter.levels().clone();
    meter.read_to(3_000, &sound);
    assert_eq!(*meter.levels(), before);
    let mut nothing = PositionMeter::new([0], 0, SAMPLE_RATE, true);
    nothing.read_to(5_000, &sound);
    assert_eq!(*nothing.levels(), PreviewLevels::of_tracks([0]));
}

#[test]
fn a_level_falls_by_a_fixed_share_a_block_and_the_peak_is_held() {
    let mut levels = PreviewLevels::of_tracks([3]);
    levels.take_in([0.8, 0.1], |_| [0.4, 0.0]);
    levels.take_in([0.0, 0.3], |_| [0.0, 0.2]);
    assert_eq!(levels.master.level, [0.8 * 0.65, 0.3]);
    assert_eq!(levels.master.peak, [0.8, 0.3]);
    assert_eq!(levels.channels[0].0, 3);
    assert_eq!(levels.channels[0].1.level, [0.4 * 0.65, 0.2]);
    assert_eq!(levels.channels[0].1.peak, [0.4, 0.2]);
}

#[test]
fn a_long_songs_missed_peaks_are_held_within_a_few_readings_none_of_them_long() {
    struct Counted<'a>(&'a InMemory, std::cell::Cell<usize>);
    impl MeasuredSound for Counted<'_> {
        fn channel_blocks(&self, place: usize, first: usize, blocks: &mut [[f32; 2]]) {
            self.0.channel_blocks(place, first, blocks);
        }
        fn samples(&self, first: usize, left: &mut [f32], right: &mut [f32]) {
            self.1.set(self.1.get() + left.len());
            self.0.samples(first, left, right);
        }
    }

    // A minute and a half, its one loud frame and its first channel's one loud block at the start.
    let frames = 90 * SAMPLE_RATE as usize;
    let mut sound = uneven_sound(frames);
    sound.sound.left.fill(0.1);
    sound.sound.left[500] = 0.9;
    sound.channels[0].1.meter_blocks.fill([0.1; 2]);
    sound.channels[0].1.meter_blocks[7] = [0.8, 0.3];
    let most = (MOST_BLOCKS_CAUGHT_UP as usize) * METER_BLOCK_FRAMES + SAMPLE_RATE as usize / 4;
    for repeats in [false, true] {
        let counted = Counted(&sound, std::cell::Cell::new(0));
        let mut meter = position_meter(&sound, repeats);
        for reading in 0..5 {
            counted.1.set(0);
            // Opened past the third turn where it repeats.
            let turns = if repeats { 3 * frames } else { 0 };
            meter.read_to((turns + frames - 5_000 + reading * 800) as u64, &counted);
            assert!(
                counted.1.get() <= most,
                "{} frames at once",
                counted.1.get()
            );
        }
        assert_eq!(meter.levels().master.peak[0], 0.9);
        assert_eq!(meter.levels().master.level[0], 0.1);
        assert_eq!(meter.levels().channels[0].1.peak, [0.8, 0.3]);
        // All of it was looked through, and nothing is looked at again.
        counted.1.set(0);
        meter.read_to(
            if repeats {
                4 * frames - 1_000
            } else {
                frames - 1_000
            } as u64,
            &counted,
        );
        assert!(counted.1.get() <= 2 * 800, "{} frames", counted.1.get());
    }
}
