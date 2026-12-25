//! One strike of a pad made into a WAV a few frames at a time, so that a caller who may not stand
//! still for the whole of it — a pad tuned far down lasts minutes — can go on between the pieces.

use evil_synth::WavInPieces;

use crate::voice::PlaybackVoice;
use crate::{DrumHit, Error, KitPad};

/// A full-velocity strike of a pad as it stands, heard for its gate where it has one: what
/// [`crate::DrumPad::render`] gives of it, or [`crate::DrumPad::render_stereo`] for a stereo pad,
/// sample for sample.
pub struct StrikeWav {
    voice: PlaybackVoice,
    gain: f32,
    is_stereo: bool,
    wav: WavInPieces,
}

impl StrikeWav {
    pub fn new(pad: &KitPad) -> Result<Self, Error> {
        let strike = DrumHit {
            start_seconds: 0.0,
            duration_seconds: pad.gate_seconds,
            velocity: 127,
        };
        let voice = pad.voice.voice_of(&strike)?;
        let is_stereo = pad.voice.is_stereo();
        let sample_rate = pad.voice.sample_rate;
        let seconds = voice.duration_seconds().ok_or(Error::UngatedLoop(0))?;
        let frames = (seconds * f64::from(sample_rate)).ceil() as usize;
        Ok(Self {
            voice,
            gain: pad.voice.gain,
            is_stereo,
            wav: WavInPieces::new(is_stereo, sample_rate, frames)?,
        })
    }

    /// Renders the next `frames`, or as many as are left, and says whether any may be.
    pub fn render(&mut self, frames: usize) -> bool {
        for _ in 0..frames {
            if self.voice.is_finished() {
                return false;
            }
            if self.is_stereo {
                let frame = self.voice.next_frame().unwrap_or_default();
                self.wav.push(&frame.map(|sample| sample * self.gain));
            } else {
                let sample = self.voice.next_sample().unwrap_or_default();
                self.wav.push(&[sample * self.gain]);
            }
        }
        true
    }

    /// The file's bytes, whatever is left rendered first.
    pub fn finish(mut self) -> Vec<u8> {
        while self.render(usize::MAX) {}
        self.wav.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DrumFilter, DrumPad, SampleDirection};

    fn whole(pad: &KitPad) -> Vec<u8> {
        let strike = [DrumHit {
            start_seconds: 0.0,
            duration_seconds: pad.gate_seconds,
            velocity: 127,
        }];
        if pad.voice.is_stereo() {
            pad.voice.render_stereo(&strike).unwrap().to_wav_bytes()
        } else {
            pad.voice.render(&strike).unwrap().to_wav_bytes()
        }
        .unwrap()
    }

    fn wave(length: usize, step: f32) -> Vec<f32> {
        (0..length)
            .map(|frame| (frame as f32 * step).sin() * 0.7)
            .collect()
    }

    #[test]
    fn a_strike_rendered_in_pieces_is_the_whole_render_sample_for_sample() {
        let mut filtered = KitPad::new(DrumPad::new(wave(3_000, 0.07), 44_100));
        filtered.voice.filter = Some(DrumFilter::default());
        filtered.voice.tuning_semitones = -13.5;
        let mut looped = KitPad::new(DrumPad::new_stereo(
            wave(700, 0.05),
            wave(700, 0.09),
            48_000,
        ));
        looped.voice.loop_enabled = true;
        looped.voice.direction = SampleDirection::Reverse;
        looped.gate_seconds = Some(0.11);
        let short = KitPad::new(DrumPad::new(vec![0.5], 8_000));
        for (name, pad) in [("filtered", filtered), ("looped", looped), ("short", short)] {
            let whole = whole(&pad);
            for piece in [1, 7, 512, usize::MAX] {
                let mut strike = StrikeWav::new(&pad).unwrap();
                while strike.render(piece) {}
                assert_eq!(strike.finish(), whole, "{name} by {piece}");
            }
            assert_eq!(StrikeWav::new(&pad).unwrap().finish(), whole, "{name}");
        }
    }

    #[test]
    fn a_looped_pad_with_no_gate_is_refused() {
        let mut pad = KitPad::new(DrumPad::new(vec![0.5; 10], 8_000));
        pad.voice.loop_enabled = true;
        assert!(matches!(StrikeWav::new(&pad), Err(Error::UngatedLoop(0))));
    }
}
