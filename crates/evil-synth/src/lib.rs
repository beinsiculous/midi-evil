use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

mod aiff;
mod aux_envelope;
mod buffer;
mod delay;
mod dynamics;
mod effects;
mod envelope;
mod equalizer;
mod exact_audio;
mod filter;
mod insert_automation;
mod lfo;
mod live;
mod mix;
mod modal;
mod modulation;
mod oscillator;
mod patch;
pub mod performance;
mod polyphony;
mod presets;
mod quiet;
mod render;
mod reverb;
mod sample;
mod sync;
mod unison;
mod voice;
mod wav;
mod waveshaper;
mod wavetable;

pub use buffer::{crop, lengthen};
pub use live::{LiveControls, LiveSynth};

pub use aiff::decode_aiff;
#[cfg(not(target_arch = "wasm32"))]
pub use aiff::{read_aiff, read_mono_aiff};
pub use aux_envelope::AuxEnvelope;
pub use delay::{Delay, DelayMode};
pub use dynamics::Compressor;
pub use effects::{
    Bitcrush, INSERT_LIMIT, InsertEffect, SEND_COUNT, SendBus, apply_mono_insert,
    apply_stereo_insert, effect_parameter, set_effect_parameter,
};
pub use envelope::Envelope;
pub use equalizer::Equalizer;
pub use filter::{Filter, FilterMode, FilterProcessor};
pub use insert_automation::{
    DELAY_FEEDBACK_CC, DELAY_MIX_CC, DELAY_TIME_CC, WAVESHAPER_CONTOUR_CC, WAVESHAPER_DRIVE_CC,
    WAVESHAPER_LEVEL_CC, controller_is_insert_automation,
};
pub use lfo::{Lfo, LfoDestination, LfoPhaseSync, LfoWaveform};
pub use mix::{
    AnalyzedMix, ChannelMeter, METER_BLOCK_FRAMES, MixAnalysis, MonoTrack, StereoSound,
    StereoTrack, SynthMixerAutomation, mix_stereo, mix_stereo_analyzed, mix_stereo_with_sends,
    mix_stereo_with_sends_and_tempo, mix_stereo_with_sends_and_tempo_analyzed,
    mix_stereo_with_sends_and_tempo_analyzed_range,
    mix_stereo_with_sends_and_tempo_analyzed_range_and_cancellation, mix_stereo_with_tracks,
};
pub use modal::ModalPartial;
pub use modulation::{Chorus, Flanger};
pub use oscillator::{Oscillator, OscillatorMode, Waveform};
pub use patch::Patch;
pub use performance::{
    CENTERED_PERFORMANCE_VALUES, PERFORMANCE_ROUTE_LIMIT, PERFORMANCE_SOURCE_COUNT,
    PerformanceDestination, PerformancePatchbay, PerformanceRoute, PerformanceSource,
};
pub use presets::{PRESET_NAMES, preset};
#[cfg(feature = "gate")]
pub use render::keep_voices_unbounded_for_the_gate;
pub use render::{
    KEPT_VOICES_LIMIT, KEPT_VOICES_LIMIT_BYTES, RenderedSound, SynthAftertouch, SynthController,
    SynthNote, SynthPitchBend, SynthTempoChange, controller_is_voice_automation, render,
    render_notes, render_notes_dry, render_notes_dry_with_automation,
    render_notes_dry_with_full_automation, render_notes_dry_with_pitch_bend,
    render_notes_dry_with_tempo_and_full_automation,
    render_notes_dry_with_tempo_and_full_automation_and_cancellation, render_notes_stereo_dry,
    render_notes_stereo_dry_with_tempo_and_full_automation,
    render_notes_stereo_dry_with_tempo_and_full_automation_and_cancellation,
    render_notes_with_automation, render_notes_with_full_automation, render_notes_with_pitch_bend,
    render_notes_with_tempo,
};
pub use reverb::Reverb;
pub use sample::{
    DistinctSamples, MAX_SAMPLE_SECONDS, PartIdentity, SampleData, SampleDirection,
    SampleOscillator, SampleZone, reading_every_sample_within,
};
pub use sync::OscillatorSync;
use thiserror::Error;
pub use unison::Unison;
pub use voice::VoiceMode;
pub use wav::{DecodedAudio, WavInPieces, decode_wav};
#[cfg(not(target_arch = "wasm32"))]
pub use wav::{read_mono_wav, read_wav};

/// Import WAV or uncompressed AIFF/AIFC audio based on file extension, preserving stereo.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_audio(path: impl AsRef<std::path::Path>) -> Result<DecodedAudio, Error> {
    let path = path.as_ref();
    if names_aiff(path) {
        read_aiff(path)
    } else {
        read_wav(path)
    }
}

/// Decode WAV or uncompressed AIFF/AIFC audio held in memory, choosing by the file name's
/// extension exactly as [`read_audio`] chooses by a path's, preserving stereo.
pub fn decode_audio(file_name: &str, bytes: &[u8]) -> Result<DecodedAudio, Error> {
    if names_aiff(std::path::Path::new(file_name)) {
        decode_aiff(bytes)
    } else {
        decode_wav(bytes)
    }
}

/// How many samples, every channel's counted, the header of WAV or AIFF/AIFC audio held in memory
/// says it holds: what [`decode_audio`] would make, known before a sample is decoded.
pub fn audio_sample_count(file_name: &str, bytes: &[u8]) -> Result<usize, Error> {
    if names_aiff(std::path::Path::new(file_name)) {
        aiff::sample_count(bytes)
    } else {
        wav::sample_count(bytes)
    }
}

/// An `.aif`, `.aiff` or `.aifc` extension in any case; anything else, or none, is a WAV.
fn names_aiff(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("aif")
                || extension.eq_ignore_ascii_case("aiff")
                || extension.eq_ignore_ascii_case("aifc")
        })
}
pub use waveshaper::Waveshaper;

#[derive(Clone, Debug, Default)]
pub struct RenderCancellation {
    cancelled: Arc<AtomicBool>,
    checkpoints: Arc<AtomicUsize>,
}

impl RenderCancellation {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn check(&self) -> Result<(), Error> {
        if self.is_cancelled() {
            Err(Error::RenderCancelled)
        } else {
            Ok(())
        }
    }

    pub(crate) fn check_frame(&self, frame: usize) -> Result<(), Error> {
        if frame.is_multiple_of(256) {
            self.checkpoints.fetch_add(1, Ordering::Relaxed);
            self.check()
        } else {
            Ok(())
        }
    }

    pub fn checkpoint_count(&self) -> usize {
        self.checkpoints.load(Ordering::Relaxed)
    }

    pub(crate) fn check_range_frame(&self, frame: usize, range_start: usize) -> Result<(), Error> {
        if frame == range_start {
            self.check()
        } else {
            self.check_frame(frame - range_start)
        }
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid synth patch: {0}")]
    InvalidPatch(String),
    #[error("invalid note at index {index}: {message}")]
    InvalidNote { index: usize, message: String },
    #[error("invalid pitch-bend automation: {0}")]
    InvalidAutomation(String),
    #[error("performance exceeds the maximum render length of one hour")]
    PerformanceTooLong,
    #[error("could not allocate the synth controller index: {0}")]
    ControllerIndexAllocation(#[source] std::collections::TryReserveError),
    #[error("invalid stereo mix: {0}")]
    InvalidMix(String),
    #[error("the patch's samples are too large")]
    SamplesTooLarge,
    #[error("unknown synth preset: {0}")]
    UnknownPreset(String),
    #[error("could not read synth patch JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid WAV audio: {0}")]
    InvalidWav(String),
    #[error("invalid AIFF audio: {0}")]
    InvalidAiff(String),
    #[error("WAV I/O error: {0}")]
    Wav(#[from] hound::Error),
    #[error("render cancelled")]
    RenderCancelled,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_choose_their_decoder_by_name_as_a_path_chooses_by_extension() {
        let directory = tempfile::tempdir().unwrap();
        let wav = RenderedSound {
            samples: vec![0.5, -0.5],
            sample_rate: 48_000,
        }
        .to_wav_bytes()
        .unwrap();
        let aiff = aiff::tests::fixture(*b"AIFF", None, 1, 8, 8_000, vec![0x40, 0]);
        for name in [
            "sound.wav",
            "sound.WAV",
            "sound.aif",
            "sound.AIFF",
            "sound.aifc",
            "sound.AiFc",
            "sound.mp3",
            "sound",
        ] {
            let path = directory.path().join(name);
            for bytes in [&wav, &aiff] {
                std::fs::write(&path, bytes).unwrap();
                let from_path = read_audio(&path).map_err(|error| error.to_string());
                let from_bytes = decode_audio(name, bytes).map_err(|error| error.to_string());
                assert_eq!(from_bytes, from_path, "{name}");
            }
        }
        assert!(decode_audio("sound.aiff", &aiff).is_ok());
        assert!(decode_audio("sound", &wav).is_ok());
    }
}
