use crate::buffer::lengthen;
use crate::delay::{
    allocated_tail_frames, delay_frame_count, maximum_delay_frames, stereo_delay_frame_counts,
    stereo_delay_input, tempo_bpm_at,
};
use crate::{Delay, Error, RenderCancellation, SynthController, SynthTempoChange, Waveshaper};

pub const WAVESHAPER_DRIVE_CC: u8 = 20;
pub const WAVESHAPER_CONTOUR_CC: u8 = 21;
pub const WAVESHAPER_LEVEL_CC: u8 = 22;
pub const DELAY_TIME_CC: u8 = 23;
pub const DELAY_FEEDBACK_CC: u8 = 24;
pub const DELAY_MIX_CC: u8 = 25;

pub fn controller_is_insert_automation(controller: u8) -> bool {
    (WAVESHAPER_DRIVE_CC..=DELAY_MIX_CC).contains(&controller)
}

pub(crate) fn has_waveshaper_automation(controllers: &[SynthController]) -> bool {
    controllers
        .iter()
        .any(|event| (WAVESHAPER_DRIVE_CC..=WAVESHAPER_LEVEL_CC).contains(&event.controller))
}

pub(crate) fn has_delay_automation(controllers: &[SynthController]) -> bool {
    controllers
        .iter()
        .any(|event| (DELAY_TIME_CC..=DELAY_MIX_CC).contains(&event.controller))
}

pub(crate) fn apply_waveshaper_automation_with_cancellation(
    samples: &mut [f32],
    sample_rate: u32,
    base: &Waveshaper,
    controllers: &[SynthController],
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    let mut automation = InsertAutomation::new(controllers);
    for (frame, sample) in samples.iter_mut().enumerate() {
        cancellation.check_frame(frame)?;
        let time = frame as f64 / f64::from(sample_rate);
        automation.advance_to(time, cancellation)?;
        *sample = automated_waveshaper(base, &automation).process(*sample);
    }
    Ok(())
}

pub(crate) fn apply_stereo_waveshaper_automation_with_cancellation(
    left: &mut [f32],
    right: &mut [f32],
    sample_rate: u32,
    base: &Waveshaper,
    controllers: &[SynthController],
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    debug_assert_eq!(left.len(), right.len());
    let mut automation = InsertAutomation::new(controllers);
    for (frame, (left, right)) in left.iter_mut().zip(right).enumerate() {
        cancellation.check_frame(frame)?;
        let time = frame as f64 / f64::from(sample_rate);
        automation.advance_to(time, cancellation)?;
        let waveshaper = automated_waveshaper(base, &automation);
        *left = waveshaper.process(*left);
        *right = waveshaper.process(*right);
    }
    Ok(())
}

pub(crate) fn apply_delay_automation_with_cancellation(
    samples: &mut Vec<f32>,
    sample_rate: u32,
    base: &Delay,
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    let maximum_delay =
        maximum_automated_delay_frames(sample_rate, base, controllers, tempo_changes);
    let original_len = samples.len();
    lengthen(
        samples,
        original_len + allocated_tail_frames(sample_rate, maximum_delay, base),
    );
    let mut delay_line = vec![0.0; maximum_delay + 1];
    let mut position = 0;
    let mut automation = InsertAutomation::new(controllers);
    for (frame, sample) in samples.iter_mut().enumerate() {
        cancellation.check_frame(frame)?;
        let time = frame as f64 / f64::from(sample_rate);
        automation.advance_to(time, cancellation)?;
        let delay = automated_delay(base, &automation);
        let delay_frames =
            delay_frame_count(sample_rate, &delay, tempo_bpm_at(tempo_changes, time));
        let read = (position + delay_line.len() - delay_frames) % delay_line.len();
        let dry = *sample;
        let delayed = delay_line[read];
        delay_line[position] = dry + delayed * delay.feedback;
        *sample = dry + delayed * delay.mix;
        position = (position + 1) % delay_line.len();
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn apply_stereo_delay_automation_with_tempo(
    left: &mut Vec<f32>,
    right: &mut Vec<f32>,
    sample_rate: u32,
    base: &Delay,
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
) {
    let _ = apply_stereo_delay_automation_with_tempo_and_cancellation(
        left,
        right,
        sample_rate,
        base,
        controllers,
        tempo_changes,
        &RenderCancellation::default(),
    );
}

pub(crate) fn apply_stereo_delay_automation_with_tempo_and_cancellation(
    left: &mut Vec<f32>,
    right: &mut Vec<f32>,
    sample_rate: u32,
    base: &Delay,
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    debug_assert_eq!(left.len(), right.len());
    let maximum_delay =
        maximum_automated_delay_frames(sample_rate, base, controllers, tempo_changes);
    let original_len = left.len();
    let tail_frames = allocated_tail_frames(sample_rate, maximum_delay, base);
    lengthen(left, original_len + tail_frames);
    lengthen(right, original_len + tail_frames);
    let mut left_line = vec![0.0; maximum_delay + 1];
    let mut right_line = vec![0.0; maximum_delay + 1];
    let mut position = 0;
    let mut automation = InsertAutomation::new(controllers);
    for frame in 0..left.len() {
        cancellation.check_frame(frame)?;
        let time = frame as f64 / f64::from(sample_rate);
        automation.advance_to(time, cancellation)?;
        let delay = automated_delay(base, &automation);
        let [left_frames, right_frames] =
            stereo_delay_frame_counts(sample_rate, &delay, tempo_bpm_at(tempo_changes, time));
        let read_left = (position + left_line.len() - left_frames) % left_line.len();
        let read_right = (position + right_line.len() - right_frames) % right_line.len();
        let dry_left = left[frame];
        let dry_right = right[frame];
        let delayed_left = left_line[read_left];
        let delayed_right = right_line[read_right];
        let input = stereo_delay_input(
            base.mode,
            [dry_left, dry_right],
            [delayed_left, delayed_right],
            delay.feedback,
        );
        left_line[position] = input[0];
        right_line[position] = input[1];
        left[frame] = dry_left + delayed_left * delay.mix;
        right[frame] = dry_right + delayed_right * delay.mix;
        position = (position + 1) % left_line.len();
    }
    Ok(())
}

fn automated_waveshaper(base: &Waveshaper, automation: &InsertAutomation<'_>) -> Waveshaper {
    let mut waveshaper = base.clone();
    if let Some(value) = automation.value(WAVESHAPER_DRIVE_CC) {
        waveshaper.drive = 1.0 + value * 31.0;
    }
    if let Some(value) = automation.value(WAVESHAPER_CONTOUR_CC) {
        waveshaper.contour = value * 2.0 - 1.0;
    }
    if let Some(value) = automation.value(WAVESHAPER_LEVEL_CC) {
        waveshaper.level = value;
    }
    waveshaper
}

fn automated_delay(base: &Delay, automation: &InsertAutomation<'_>) -> Delay {
    let mut delay = base.clone();
    if let Some(value) = automation.value(DELAY_TIME_CC) {
        delay.time_seconds = 0.001 + value * 1.999;
        delay.beats_per_cycle = None;
    }
    if let Some(value) = automation.value(DELAY_FEEDBACK_CC) {
        delay.feedback = value * 0.95;
    }
    if let Some(value) = automation.value(DELAY_MIX_CC) {
        delay.mix = value;
    }
    delay
}

fn maximum_automated_delay_frames(
    sample_rate: u32,
    base: &Delay,
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
) -> usize {
    let maximum_seconds = controllers
        .iter()
        .filter(|event| event.controller == DELAY_TIME_CC)
        .fold(base.time_seconds, |maximum, event| {
            maximum.max(0.001 + f32::from(event.value) / 127.0 * 1.999)
        });
    let automated_frames = ((maximum_seconds * sample_rate as f32).round() as usize).max(1);
    automated_frames.max(maximum_delay_frames(sample_rate, base, tempo_changes))
}

/// The latest insert values as a render moves forward through time-ordered controller events.
struct InsertAutomation<'a> {
    remaining: &'a [SynthController],
    values: [Option<f32>; (DELAY_MIX_CC - WAVESHAPER_DRIVE_CC + 1) as usize],
}

impl<'a> InsertAutomation<'a> {
    fn new(controllers: &'a [SynthController]) -> Self {
        Self {
            remaining: controllers,
            values: Default::default(),
        }
    }

    fn advance_to(
        &mut self,
        time_seconds: f64,
        cancellation: &RenderCancellation,
    ) -> Result<(), Error> {
        while let Some((event, later)) = self.remaining.split_first()
            && event.time_seconds <= time_seconds
        {
            cancellation.check_frame(self.remaining.len())?;
            if controller_is_insert_automation(event.controller) {
                self.values[usize::from(event.controller - WAVESHAPER_DRIVE_CC)] =
                    Some(f32::from(event.value) / 127.0);
            }
            self.remaining = later;
        }
        Ok(())
    }

    fn value(&self, controller: u8) -> Option<f32> {
        self.values[usize::from(controller - WAVESHAPER_DRIVE_CC)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_insert_events_keep_their_timing_with_dense_unrelated_controllers() {
        let mut controllers: Vec<_> = (0..40_000)
            .map(|event| SynthController {
                time_seconds: f64::from(event) / 40_000_000.0,
                controller: 1,
                value: 64,
            })
            .collect();
        for controller in [WAVESHAPER_DRIVE_CC, DELAY_MIX_CC] {
            controllers.extend([0, 64, 127].map(|value| SynthController {
                time_seconds: 0.002,
                controller,
                value,
            }));
        }

        let cancellation = RenderCancellation::default();
        let input = [0.0625, 0.125, 0.25, 0.5];
        let waveshaper = Waveshaper::default();
        let saturated = Waveshaper {
            drive: 32.0,
            ..waveshaper.clone()
        };
        let expected = [
            waveshaper.process(input[0]),
            waveshaper.process(input[1]),
            saturated.process(input[2]),
            saturated.process(input[3]),
        ];
        let (mut mono, mut left, mut right) = (input, input, input.map(|sample| -sample));
        apply_waveshaper_automation_with_cancellation(
            &mut mono,
            1_000,
            &waveshaper,
            &controllers,
            &cancellation,
        )
        .unwrap();
        apply_stereo_waveshaper_automation_with_cancellation(
            &mut left,
            &mut right,
            1_000,
            &waveshaper,
            &controllers,
            &cancellation,
        )
        .unwrap();
        assert_eq!(mono, expected);
        assert_eq!(left, expected);
        assert_eq!(right, expected.map(|sample| -sample));

        let delay = Delay {
            time_seconds: 0.001,
            feedback: 0.0,
            mix: 0.0,
            ..Delay::default()
        };
        let (mut mono, mut left, mut right) = (
            input.to_vec(),
            input.to_vec(),
            input.map(|sample| -sample).to_vec(),
        );
        apply_delay_automation_with_cancellation(
            &mut mono,
            1_000,
            &delay,
            &controllers,
            &[],
            &cancellation,
        )
        .unwrap();
        apply_stereo_delay_automation_with_tempo(
            &mut left,
            &mut right,
            1_000,
            &delay,
            &controllers,
            &[],
        );
        assert_eq!(
            mono[..4],
            [input[0], input[1], input[2] + input[1], input[3] + input[2]]
        );
        assert_eq!(left, mono);
        assert_eq!(right.len(), mono.len());
        assert!(right.iter().zip(mono).all(|(&right, mono)| right == -mono));
    }

    #[test]
    fn time_automation_overrides_beat_sync() {
        let delay = Delay {
            beats_per_cycle: Some(1.0),
            feedback: 0.0,
            mix: 1.0,
            ..Delay::default()
        };
        let controllers = [SynthController {
            time_seconds: 0.0,
            controller: DELAY_TIME_CC,
            value: 0,
        }];
        let tempo = [SynthTempoChange {
            time_seconds: 0.0,
            bpm: 60.0,
        }];
        let mut left = vec![1.0];
        let mut right = vec![0.0];
        apply_stereo_delay_automation_with_tempo(
            &mut left,
            &mut right,
            1_000,
            &delay,
            &controllers,
            &tempo,
        );
        assert_eq!(left[1], 1.0);
        assert_eq!(left[1_000], 0.0);
    }

    #[test]
    fn stereo_delay_automation_preserves_right_time_ratio() {
        let delay = Delay {
            time_seconds: 0.04,
            feedback: 0.5,
            mix: 0.5,
            mode: crate::DelayMode::StereoCross,
            right_time_ratio: 0.5,
            ..Delay::default()
        };
        let mut static_left = vec![1.0];
        let mut static_right = vec![1.0];
        crate::delay::apply_stereo_delay_with_tempo(
            &mut static_left,
            &mut static_right,
            1_000,
            &delay,
            &[],
        );

        let mut auto_left = vec![1.0];
        let mut auto_right = vec![1.0];
        apply_stereo_delay_automation_with_tempo(
            &mut auto_left,
            &mut auto_right,
            1_000,
            &delay,
            &[],
            &[],
        );
        assert_eq!(auto_left, static_left);
        assert_eq!(auto_right, static_right);
    }
}
