#[cfg(not(target_arch = "wasm32"))]
use std::{io::Read, path::Path};

use serde::{Deserialize, Serialize};

use crate::{BUS_COUNT, DrumBus, DrumPad, Error};

pub const PAD_COUNT: usize = 16;
/// The most a bank may hold. A reader that cuts a bank at this many bytes plus one hands
/// [`DrumKit::from_bytes`] enough to refuse it.
pub const MAX_BANK_BYTES: u64 = 128 * 1024 * 1024;
/// What reading a file that is not text has always said, in the standard library's words. A bank
/// given as bytes is checked where it lies, with no copy, and says the same.
const NOT_TEXT: &str = "stream did not contain valid UTF-8";

/// A portable bank: sample audio is embedded, so moving the file keeps its sounds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumKit {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub gain: f32,
    pub pads: [Option<KitPad>; PAD_COUNT],
    #[serde(default)]
    pub buses: [DrumBus; BUS_COUNT],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KitPad {
    pub voice: DrumPad,
    pub pan: f32,
    pub muted: bool,
    #[serde(default)]
    pub gate_seconds: Option<f64>,
    /// Zero is independent; pads sharing group 1 or 2 silence each other.
    #[serde(default)]
    pub choke_group: u8,
    /// Post-pad-gain, pre-pan sends into the three output buses.
    #[serde(default)]
    pub bus_sends: [f32; BUS_COUNT],
}

impl KitPad {
    pub fn new(voice: DrumPad) -> Self {
        Self {
            voice,
            pan: 0.0,
            muted: false,
            gate_seconds: None,
            choke_group: 0,
            bus_sends: [0.0; BUS_COUNT],
        }
    }

    pub fn validate(&self) -> Result<(), Error> {
        self.voice.validate()?;
        self.validate_routing()
    }

    /// The same without reading the samples, which have been checked and are shared since.
    pub fn validate_settings(&self) -> Result<(), Error> {
        self.voice.validate_settings()?;
        self.validate_routing()
    }

    fn validate_routing(&self) -> Result<(), Error> {
        if self
            .gate_seconds
            .is_some_and(|gate| !gate.is_finite() || gate <= 0.0 || gate > 30.0)
        {
            return Err(Error::InvalidKit(
                "pad gate must be between 0 and 30 seconds".into(),
            ));
        }
        if !self.pan.is_finite() || !(-1.0..=1.0).contains(&self.pan) {
            return Err(Error::InvalidKit("pad pan must be between -1 and 1".into()));
        }
        if self.choke_group > 2 {
            return Err(Error::InvalidKit(
                "pad choke group must be 0 (off), 1, or 2".into(),
            ));
        }
        if self
            .bus_sends
            .iter()
            .any(|send| !send.is_finite() || !(0.0..=1.0).contains(send))
        {
            return Err(Error::InvalidKit("pad bus sends must be 0..=1".into()));
        }
        Ok(())
    }
}

impl KitPad {
    /// The seconds a hit on this pad sounds with no held gate: its gate, or its source at its
    /// tuning, and its release. A looped pad with no gate sounds for no render, which refuses it.
    fn sounding_seconds(&self) -> f64 {
        let gate = self
            .gate_seconds
            .or_else(|| (!self.voice.loop_enabled).then(|| self.voice.tuned_source_seconds()));
        gate.map_or(0.0, |gate| {
            gate + f64::from(self.voice.envelope.release_seconds)
        })
    }
}

/// Two frames at the lowest rate a kit renders at: no less than what rounding a hit's start and
/// its end to frames adds at any rate.
const ROUNDING_SECONDS: f64 = 2.0 / crate::render::LOWEST_SAMPLE_RATE as f64;

impl DrumKit {
    /// The most a render of this kit's hits may allocate past the last hit's start, in seconds,
    /// at any rate: the longest a pad that sounds plays for, and the bus filters' ring when any
    /// bus has a filter.
    pub fn tail_seconds(&self) -> f64 {
        let longest_pad = self
            .pads
            .iter()
            .flatten()
            .filter(|pad| !pad.muted)
            .map(KitPad::sounding_seconds)
            .fold(0.0, f64::max);
        let bus_ring = if self.buses.iter().any(|bus| bus.filter.is_some()) {
            f64::from(crate::render::MAX_BUS_TAIL_SECONDS)
        } else {
            0.0
        };
        longest_pad + bus_ring + ROUNDING_SECONDS
    }

    pub fn empty(name: impl Into<String>) -> Self {
        Self {
            format: "midi-evil-drumkit".into(),
            version: 1,
            name: name.into(),
            gain: 0.8,
            pads: std::array::from_fn(|_| None),
            buses: [DrumBus::default(); BUS_COUNT],
        }
    }

    pub fn validate(&self) -> Result<(), Error> {
        self.validate_with(KitPad::validate)
    }

    /// The same without reading the samples, which have been checked and are shared since.
    pub fn validate_settings(&self) -> Result<(), Error> {
        self.validate_with(KitPad::validate_settings)
    }

    fn validate_with(&self, pad_is_sound: fn(&KitPad) -> Result<(), Error>) -> Result<(), Error> {
        if self.format != "midi-evil-drumkit" || self.version != 1 {
            return Err(Error::InvalidKit("unsupported format or version".into()));
        }
        if !self.gain.is_finite() || !(0.0..=1.0).contains(&self.gain) {
            return Err(Error::InvalidKit(
                "bank gain must be between 0 and 1".into(),
            ));
        }
        for pad in self.pads.iter().flatten() {
            pad_is_sound(pad)?;
        }
        for bus in self.buses {
            bus.validate()?;
        }
        Ok(())
    }

    pub fn from_json(json: &str) -> Result<Self, Error> {
        let kit: Self = serde_json::from_str(json)?;
        kit.validate()?;
        Ok(kit)
    }

    pub fn to_json(&self) -> Result<String, Error> {
        self.validate()?;
        let json = serde_json::to_string(self)?;
        if json.len() as u64 > MAX_BANK_BYTES {
            return Err(Error::InvalidKit(
                "bank exceeds 128 MiB; use shorter pad samples".into(),
            ));
        }
        Ok(json)
    }

    /// A bank from bytes in memory. Its checks run in one order wherever the bytes came from: text
    /// first, then the bank's limit, then the bank itself, so an over-long bank that is not text
    /// says it is not text.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        Self::from_json(bank_text(bytes)?)
    }

    /// The same, refusing a bank whose pads hold more than `sample_limit` samples in all, both
    /// channels counted. They are counted as they are read, so no more than that is ever held.
    pub fn from_bytes_within(bytes: &[u8], sample_limit: usize) -> Result<Self, Error> {
        let text = bank_text(bytes)?;
        evil_synth::reading_every_sample_within(sample_limit, || Self::from_json(text)).unwrap_or(
            Err(Error::TooManySamples {
                limit: sample_limit,
            }),
        )
    }

    /// How many samples the pads hold in all, both channels counted, each as often as the bank's
    /// file writes it.
    pub fn sample_count(&self) -> usize {
        self.pads
            .iter()
            .flatten()
            .map(|pad| pad.voice.sample_count())
            .sum()
    }

    /// A bank file, of which no more than the bank's limit plus one byte is ever read.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(path: impl AsRef<Path>) -> Result<Self, Error> {
        let file = std::fs::File::open(path).map_err(|e| Error::InvalidKit(e.to_string()))?;
        let mut bytes = Vec::new();
        file.take(MAX_BANK_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::InvalidKit(e.to_string()))?;
        Self::from_bytes(&bytes)
    }
}

/// A bank's text, checked to be text and then to be no longer than a bank may be.
fn bank_text(bytes: &[u8]) -> Result<&str, Error> {
    let json = std::str::from_utf8(bytes).map_err(|_| Error::InvalidKit(NOT_TEXT.to_owned()))?;
    if json.len() as u64 > MAX_BANK_BYTES {
        return Err(Error::InvalidKit("bank exceeds 128 MiB".into()));
    }
    Ok(json)
}

impl DrumPad {
    /// How many samples the pad holds, both channels counted.
    pub fn sample_count(&self) -> usize {
        self.samples.len() + self.right_samples.as_ref().map_or(0, |right| right.len())
    }

    /// [`DrumPad::from_audio_bytes`], refusing a sound its header says is of more than
    /// `sample_limit` samples, both channels counted, before any is decoded.
    pub fn from_audio_bytes_within(
        file_name: &str,
        bytes: &[u8],
        sample_limit: usize,
    ) -> Result<Self, Error> {
        let samples = evil_synth::audio_sample_count(file_name, bytes)
            .map_err(|error| Error::InvalidPad(error.to_string()))?;
        if samples > sample_limit {
            return Err(Error::TooManySamples {
                limit: sample_limit,
            });
        }
        Self::from_audio_bytes(file_name, bytes)
    }

    /// Import WAV or uncompressed AIFF/AIFC audio already in memory, choosing the decoder by the
    /// file name's extension and naming the pad by its stem, preserving stereo.
    pub fn from_audio_bytes(file_name: &str, bytes: &[u8]) -> Result<Self, Error> {
        let audio = evil_synth::decode_audio(file_name, bytes)
            .map_err(|error| Error::InvalidPad(error.to_string()))?;
        Self::from_decoded(std::path::Path::new(file_name), audio)
    }

    /// Import WAV or uncompressed AIFF/AIFC audio based on file extension, preserving stereo.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let audio =
            evil_synth::read_audio(path).map_err(|error| Error::InvalidPad(error.to_string()))?;
        Self::from_decoded(path, audio)
    }

    /// Import PCM/float mono or stereo WAV, preserving stereo channels.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_wav(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let audio =
            evil_synth::read_wav(path).map_err(|error| Error::InvalidPad(error.to_string()))?;
        Self::from_decoded(path, audio)
    }

    /// Import mono or stereo uncompressed AIFF/AIFC, preserving stereo channels.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_aiff(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let audio =
            evil_synth::read_aiff(path).map_err(|error| Error::InvalidPad(error.to_string()))?;
        Self::from_decoded(path, audio)
    }

    fn from_decoded(
        path: &std::path::Path,
        audio: evil_synth::DecodedAudio,
    ) -> Result<Self, Error> {
        let mut pad = match audio.right_samples {
            Some(right) => Self::new_stereo(audio.samples, right, audio.sample_rate),
            None => Self::new(audio.samples, audio.sample_rate),
        };
        pad.name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        pad.validate()?;
        Ok(pad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bank_from_bytes_is_the_bank_its_file_holds_and_refused_alike() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("bank.evilkit");
        let mut kit = DrumKit::empty("Bytes");
        kit.pads[3] = Some(KitPad::new(DrumPad::new(vec![0.5, -0.25], 48_000)));
        let json = kit.to_json().unwrap();
        std::fs::write(&path, &json).unwrap();
        assert_eq!(DrumKit::from_bytes(json.as_bytes()).unwrap(), kit);
        assert_eq!(DrumKit::read(&path).unwrap(), kit);
        for bytes in [&b"{}"[..], &[0xff, 0xfe], b"not json"] {
            std::fs::write(&path, bytes).unwrap();
            assert_eq!(
                DrumKit::from_bytes(bytes).unwrap_err().to_string(),
                DrumKit::read(&path).unwrap_err().to_string()
            );
        }
    }

    #[test]
    fn a_bank_read_within_a_limit_counts_every_sample_of_both_channels_and_every_repeat() {
        let mut kit = DrumKit::empty("Counted");
        let stereo = DrumPad::new_stereo(vec![0.25; 100], vec![0.5; 100], 48_000);
        kit.pads[0] = Some(KitPad::new(stereo.clone()));
        kit.pads[1] = Some(KitPad::new(DrumPad::new(vec![0.25; 100], 48_000)));
        kit.pads[9] = Some(KitPad::new(stereo));
        assert_eq!(kit.sample_count(), 500);
        let bytes = kit.to_json().unwrap().into_bytes();
        assert_eq!(DrumKit::from_bytes_within(&bytes, 500).unwrap(), kit);
        for limit in [499, 250, 100, 99, 0] {
            assert!(
                matches!(
                    DrumKit::from_bytes_within(&bytes, limit),
                    Err(Error::TooManySamples { limit: refused }) if refused == limit
                ),
                "{limit}"
            );
        }
        assert_eq!(
            DrumKit::from_bytes(&bytes).unwrap(),
            kit,
            "no limit is left"
        );
        assert!(matches!(
            DrumKit::from_bytes_within(b"{", 500),
            Err(Error::Json(_))
        ));
    }

    #[test]
    fn a_sound_is_counted_from_its_header_before_it_is_decoded() {
        let sound = evil_synth::StereoSound {
            left: vec![0.25; 100],
            right: vec![0.5; 100],
            sample_rate: 48_000,
        };
        let mut bytes = sound.to_wav_bytes().unwrap();
        let pad = DrumPad::from_audio_bytes_within("hat.wav", &bytes, 200).unwrap();
        assert_eq!((pad.name.as_str(), pad.sample_count()), ("hat", 200));
        // Cut short, so that decoding it would fail in other words.
        bytes.truncate(60);
        assert!(matches!(
            DrumPad::from_audio_bytes_within("hat.wav", &bytes, 199),
            Err(Error::TooManySamples { limit: 199 })
        ));
    }

    #[test]
    fn bank_bytes_over_the_limit_are_refused_and_not_text_says_so_first() {
        let mut long = vec![b' '; MAX_BANK_BYTES as usize + 1];
        assert_eq!(
            DrumKit::from_bytes(&long).unwrap_err().to_string(),
            "invalid drum bank: bank exceeds 128 MiB"
        );
        long[0] = 0xff;
        assert_eq!(
            DrumKit::from_bytes(&long).unwrap_err().to_string(),
            "invalid drum bank: stream did not contain valid UTF-8"
        );
    }

    #[test]
    fn a_pad_from_bytes_is_the_pad_its_file_makes_and_a_long_one_is_refused_alike() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("Rim Shot.wav");
        let wav = evil_synth::StereoSound {
            left: vec![0.5, -0.5],
            right: vec![0.0, 0.25],
            sample_rate: 48_000,
        }
        .to_wav_bytes()
        .unwrap();
        std::fs::write(&path, &wav).unwrap();
        let from_bytes = DrumPad::from_audio_bytes("Rim Shot.wav", &wav).unwrap();
        assert_eq!(from_bytes, DrumPad::read(&path).unwrap());
        assert_eq!(from_bytes.name, "Rim Shot");

        // A mono 16-bit 48 kHz header that says it holds three hours, and nothing after it.
        let data_bytes: u32 = 48_000 * 3 * 60 * 60 * 2;
        let mut header = Vec::new();
        header.extend(b"RIFF");
        header.extend((36 + data_bytes).to_le_bytes());
        header.extend(b"WAVEfmt ");
        header.extend(16_u32.to_le_bytes());
        header.extend([1, 0, 1, 0]);
        header.extend(48_000_u32.to_le_bytes());
        header.extend(96_000_u32.to_le_bytes());
        header.extend([2, 0, 16, 0]);
        header.extend(b"data");
        header.extend(data_bytes.to_le_bytes());
        let long = directory.path().join("long.wav");
        std::fs::write(&long, &header).unwrap();
        let sentence = "invalid drum pad: invalid WAV audio: \
                        WAV instrument sources can be at most 30 seconds long";
        assert_eq!(DrumPad::read(&long).unwrap_err().to_string(), sentence);
        assert_eq!(
            DrumPad::from_audio_bytes("long.wav", &header)
                .unwrap_err()
                .to_string(),
            sentence
        );
    }

    #[test]
    fn bank_round_trip_keeps_empty_slots_audio_and_mixer_settings() {
        let mut kit = DrumKit::empty("Test");
        let mut pad = KitPad::new(DrumPad::new(vec![0.0, 0.5, -0.5], 48_000));
        pad.pan = -0.6;
        pad.voice.tuning_semitones = 7.0;
        pad.voice.playback_start_frame = 1;
        pad.voice.playback_end_frame = Some(3);
        pad.voice.direction = crate::SampleDirection::Reverse;
        pad.voice.loop_enabled = true;
        pad.gate_seconds = Some(0.25);
        pad.choke_group = 2;
        pad.bus_sends = [0.25, 0.5, 0.75];
        pad.voice.filter = Some(crate::DrumFilter {
            mode: evil_synth::FilterMode::HighPass,
            cutoff_hz: 2_000.0,
            resonance: 0.3,
            stages: 4,
        });
        kit.buses[0] = DrumBus {
            filter: Some(crate::DrumFilter::default()),
            gain: 0.7,
            pan: 0.4,
            muted: false,
        };
        kit.pads[15] = Some(pad);
        assert_eq!(DrumKit::from_json(&kit.to_json().unwrap()).unwrap(), kit);

        let mut legacy = serde_json::to_value(&kit).unwrap();
        legacy.as_object_mut().unwrap().remove("buses");
        let legacy_pad = legacy["pads"][15].as_object_mut().unwrap();
        legacy_pad.remove("choke_group");
        legacy_pad.remove("gate_seconds");
        legacy_pad.remove("bus_sends");
        let voice = legacy_pad["voice"].as_object_mut().unwrap();
        for field in [
            "playback_start_frame",
            "playback_end_frame",
            "direction",
            "loop_enabled",
            "filter",
        ] {
            voice.remove(field);
        }
        let migrated = DrumKit::from_json(&legacy.to_string()).unwrap();
        let voice = &migrated.pads[15].as_ref().unwrap().voice;
        assert_eq!(voice.playback_range(), 0..3);
        assert_eq!(voice.direction, crate::SampleDirection::Forward);
        assert!(!voice.loop_enabled);
        assert_eq!(voice.filter, None);
        let legacy_pad = migrated.pads[15].as_ref().unwrap();
        assert_eq!(legacy_pad.choke_group, 0);
        assert_eq!(legacy_pad.bus_sends, [0.0; BUS_COUNT]);
        assert_eq!(migrated.buses, [DrumBus::default(); BUS_COUNT]);

        kit.pads[15].as_mut().unwrap().bus_sends[0] = 1.1;
        assert!(kit.validate().is_err());
        kit.pads[15].as_mut().unwrap().bus_sends[0] = 0.25;
        kit.buses[0].gain = -0.1;
        assert!(kit.validate().is_err());
        kit.buses[0].gain = 0.7;
        kit.pads[15]
            .as_mut()
            .unwrap()
            .voice
            .filter
            .as_mut()
            .unwrap()
            .cutoff_hz = 0.0;
        assert!(kit.validate().is_err());
        kit.pads[15]
            .as_mut()
            .unwrap()
            .voice
            .filter
            .as_mut()
            .unwrap()
            .cutoff_hz = 2_000.0;

        kit.pads[15].as_mut().unwrap().choke_group = 3;
        assert!(kit.validate().is_err());
        kit.pads[15].as_mut().unwrap().choke_group = 2;

        kit.version = 99;
        assert!(kit.to_json().is_err());
    }

    #[test]
    fn imports_pcm_stereo_and_aiff_and_rejects_nonfinite_float_audio() {
        let path = std::env::temp_dir().join(format!("evil-beats-wav-{}.wav", std::process::id()));
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for sample in [16384_i16, 0, -16384, 8192] {
            writer.write_sample(sample).unwrap();
        }
        writer.finalize().unwrap();
        let stereo_pad = DrumPad::read_wav(&path).unwrap();
        assert_eq!(*stereo_pad.samples, [0.5, -0.5]);
        assert_eq!(stereo_pad.right_samples, Some(vec![0.0, 0.25].into()));
        assert!(stereo_pad.is_stereo());

        let mut kit = DrumKit::empty("Stereo");
        kit.pads[0] = Some(KitPad::new(stereo_pad.clone()));
        let kit_json = kit.to_json().unwrap();
        assert_eq!(DrumKit::from_json(&kit_json).unwrap(), kit);
        let mono_kit = {
            let mut mono = DrumKit::empty("Mono");
            mono.pads[0] = Some(KitPad::new(DrumPad::new(vec![0.25], 48_000)));
            mono
        };
        assert!(!mono_kit.to_json().unwrap().contains("right_samples"));

        let aiff_path =
            std::env::temp_dir().join(format!("evil-beats-aiff-{}.aiff", std::process::id()));
        let mut pcm = Vec::new();
        for value in [16_384_i16, -8_192, -16_384, 8_192] {
            pcm.extend(value.to_be_bytes());
        }
        let mut comm = Vec::new();
        comm.extend(2_u16.to_be_bytes());
        comm.extend(2_u32.to_be_bytes());
        comm.extend(16_u16.to_be_bytes());
        let mut rate = [0_u8; 10];
        let exp = 31 - 48_000_u32.leading_zeros();
        let sig = u64::from(48_000_u32) << (63 - exp);
        rate[0..2].copy_from_slice(&(16_383 + exp as u16).to_be_bytes());
        rate[2..10].copy_from_slice(&sig.to_be_bytes());
        comm.extend(rate);
        let mut ssnd = vec![0_u8; 8];
        ssnd.extend(pcm);
        let mut chunks = Vec::new();
        for (id, data) in [(b"COMM", &comm), (b"SSND", &ssnd)] {
            chunks.extend(id);
            chunks.extend((data.len() as u32).to_be_bytes());
            chunks.extend(data);
        }
        let mut aiff = Vec::new();
        aiff.extend(b"FORM");
        aiff.extend((chunks.len() as u32 + 4).to_be_bytes());
        aiff.extend(b"AIFF");
        aiff.extend(chunks);
        std::fs::write(&aiff_path, aiff).unwrap();
        let aiff_pad = DrumPad::read(&aiff_path).unwrap();
        assert_eq!(*aiff_pad.samples, [0.5, -0.5]);
        assert_eq!(aiff_pad.right_samples, Some(vec![-0.25, 0.25].into()));
        assert_eq!(DrumPad::read_aiff(&aiff_path).unwrap(), aiff_pad);
        std::fs::remove_file(aiff_path).unwrap();

        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
                ..spec
            },
        )
        .unwrap();
        writer.write_sample(f32::NAN).unwrap();
        writer.finalize().unwrap();
        assert!(DrumPad::read_wav(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
