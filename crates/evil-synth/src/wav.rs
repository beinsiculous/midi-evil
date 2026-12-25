use std::io::{Cursor, Read, Seek, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

use crate::{Error, RenderCancellation, RenderedSound, StereoSound, sample::MAX_SAMPLE_SECONDS};

/// Decoded mono or stereo audio preserving discrete left/right channels when present.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedAudio {
    pub samples: Vec<f32>,
    pub right_samples: Option<Vec<f32>>,
    pub sample_rate: u32,
}

impl DecodedAudio {
    pub fn is_stereo(&self) -> bool {
        self.right_samples.is_some()
    }

    pub fn into_mono(self) -> RenderedSound {
        let samples = match self.right_samples {
            Some(right) => self
                .samples
                .into_iter()
                .zip(right)
                .map(|(left, right)| (left + right) * 0.5)
                .collect(),
            None => self.samples,
        };
        RenderedSound {
            samples,
            sample_rate: self.sample_rate,
        }
    }
}

/// Read finite mono/stereo PCM or float WAV audio, preserving stereo channels.
/// Instrument sources share the 8–192 kHz and 30-second bounds.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_wav(path: impl AsRef<Path>) -> Result<DecodedAudio, Error> {
    decode_wav_from(WavReader::open(path)?)
}

/// Decode finite mono/stereo PCM or float WAV audio held in memory, preserving stereo channels,
/// under the same bounds and with the same messages as [`read_wav`].
pub fn decode_wav(bytes: &[u8]) -> Result<DecodedAudio, Error> {
    let reader = WavReader::new(Cursor::new(bytes))?;
    refuse_from_the_header(&reader)?;
    let (spec, count) = (reader.spec(), reader.len() as usize);
    let start = reader.into_inner().position() as usize;
    match samples_at_once(bytes, start, spec, count) {
        Some(samples) => decoded(samples, spec),
        None => decode_wav_from(WavReader::new(Cursor::new(bytes))?),
    }
}

/// The samples of a whole WAV in memory, whose audio starts at `start`. The reader asks for each
/// sample by itself, and a page would be held for a second by a long one. `None` where the audio is
/// cut short or of a width the reader is to refuse.
fn samples_at_once(bytes: &[u8], start: usize, spec: WavSpec, count: usize) -> Option<Vec<f32>> {
    // The length of the audio stands before it, and the reader does not say how wide a sample is.
    let length = u32::from_le_bytes(*bytes.get(..start)?.last_chunk::<4>()?) as usize;
    let audio = bytes.get(start..start.checked_add(length)?)?;
    let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
    Some(
        match (
            spec.sample_format,
            length.checked_div(count)?,
            spec.bits_per_sample,
        ) {
            (SampleFormat::Float, 4, 32) => {
                let samples = audio.as_chunks::<4>().0.iter();
                samples.map(|sample| f32::from_le_bytes(*sample)).collect()
            }
            (SampleFormat::Int, 1, 8) => {
                let samples = audio.iter();
                samples
                    .map(|sample| (f32::from(*sample) - 128.0) / scale)
                    .collect()
            }
            (SampleFormat::Int, 2, 16) => {
                let samples = audio.as_chunks::<2>().0.iter();
                samples
                    .map(|sample| f32::from(i16::from_le_bytes(*sample)) / scale)
                    .collect()
            }
            (SampleFormat::Int, 3, 24) => {
                let samples = audio.as_chunks::<3>().0.iter();
                samples
                    .map(|&[low, middle, high]| {
                        // Shifted down again with its sign.
                        (i32::from_le_bytes([0, low, middle, high]) >> 8) as f32 / scale
                    })
                    .collect()
            }
            (SampleFormat::Int, 4, 32) => {
                let samples = audio.as_chunks::<4>().0.iter();
                samples
                    .map(|sample| i32::from_le_bytes(*sample) as f32 / scale)
                    .collect()
            }
            _ => return None,
        },
    )
}

/// How many samples, every channel's counted, a WAV's header says it holds.
pub(crate) fn sample_count(bytes: &[u8]) -> Result<usize, Error> {
    Ok(WavReader::new(Cursor::new(bytes))?.len() as usize)
}

/// The WAV rules a header answers for, asked before a sample is read.
fn refuse_from_the_header(reader: &WavReader<impl Read>) -> Result<(), Error> {
    let spec = reader.spec();
    if !(1..=2).contains(&spec.channels) || !(8_000..=192_000).contains(&spec.sample_rate) {
        return Err(Error::InvalidWav(
            "use a mono/stereo WAV at 8–192 kHz".to_owned(),
        ));
    }
    if reader.duration() > spec.sample_rate * MAX_SAMPLE_SECONDS {
        return Err(Error::InvalidWav(
            "WAV instrument sources can be at most 30 seconds long".to_owned(),
        ));
    }
    Ok(())
}

/// The WAV rules, once for a file and for bytes.
pub(crate) fn decode_wav_from(mut reader: WavReader<impl Read>) -> Result<DecodedAudio, Error> {
    refuse_from_the_header(&reader)?;
    let spec = reader.spec();
    let samples: Vec<f32> = match spec.sample_format {
        SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        SampleFormat::Int => {
            let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
            reader
                .samples::<i32>()
                .map(|sample| sample.map(|sample| sample as f32 / scale))
                .collect::<Result<_, _>>()?
        }
    };
    decoded(samples, spec)
}

fn decoded(samples: Vec<f32>, spec: WavSpec) -> Result<DecodedAudio, Error> {
    deinterleave_audio(samples, spec.channels, spec.sample_rate)
        .map_err(|message| Error::InvalidWav(format!("WAV {message}")))
}

/// Read finite mono/stereo PCM or float WAV audio and downmix it to mono.
/// Instrument sources share the 8–192 kHz and 30-second bounds.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_mono_wav(path: impl AsRef<Path>) -> Result<RenderedSound, Error> {
    read_wav(path).map(DecodedAudio::into_mono)
}

pub(crate) fn deinterleave_audio(
    samples: Vec<f32>,
    channels: u16,
    sample_rate: u32,
) -> Result<DecodedAudio, &'static str> {
    if samples.is_empty() {
        return Err("samples must be nonempty and finite");
    }
    match channels {
        1 => {
            if samples.iter().any(|sample| !sample.is_finite()) {
                return Err("samples must be nonempty and finite");
            }
            Ok(DecodedAudio {
                samples,
                right_samples: None,
                sample_rate,
            })
        }
        2 => {
            if !samples.len().is_multiple_of(2) {
                return Err("stereo audio must contain complete left/right frames");
            }
            let frame_count = samples.len() / 2;
            let mut left = Vec::with_capacity(frame_count);
            let mut right = Vec::with_capacity(frame_count);
            for &[left_sample, right_sample] in samples.as_chunks::<2>().0 {
                if !left_sample.is_finite() || !right_sample.is_finite() {
                    return Err("samples must be nonempty and finite");
                }
                left.push(left_sample);
                right.push(right_sample);
            }
            Ok(DecodedAudio {
                samples: left,
                right_samples: Some(right),
                sample_rate,
            })
        }
        _ => Err("audio must be mono or stereo"),
    }
}

impl RenderedSound {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_wav(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        self.write_wav_with_cancellation(path, &RenderCancellation::default())
    }

    /// Writes a frame at a time; a cancelled write leaves the part already written in the file.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_wav_with_cancellation(
        &self,
        path: impl AsRef<Path>,
        cancellation: &RenderCancellation,
    ) -> Result<(), Error> {
        write_planar_wav(
            |spec| WavWriter::create(path, spec),
            self.sample_rate,
            &[&self.samples],
            cancellation,
        )
    }

    /// The bytes [`RenderedSound::write_wav`] puts in a file.
    pub fn to_wav_bytes(&self) -> Result<Vec<u8>, Error> {
        self.to_wav_bytes_with_cancellation(&RenderCancellation::default())
    }

    /// A cancelled encoding gives the cancellation error and no bytes.
    pub fn to_wav_bytes_with_cancellation(
        &self,
        cancellation: &RenderCancellation,
    ) -> Result<Vec<u8>, Error> {
        planar_wav_bytes(self.sample_rate, &[&self.samples], cancellation)
    }
}

impl StereoSound {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_wav(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        self.write_wav_with_cancellation(path, &RenderCancellation::default())
    }

    /// Writes a frame at a time; a cancelled write leaves the part already written in the file.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_wav_with_cancellation(
        &self,
        path: impl AsRef<Path>,
        cancellation: &RenderCancellation,
    ) -> Result<(), Error> {
        write_planar_wav(
            |spec| WavWriter::create(path, spec),
            self.sample_rate,
            &[&self.left, &self.right],
            cancellation,
        )
    }

    /// The bytes [`StereoSound::write_wav`] puts in a file.
    pub fn to_wav_bytes(&self) -> Result<Vec<u8>, Error> {
        self.to_wav_bytes_with_cancellation(&RenderCancellation::default())
    }

    /// A cancelled encoding gives the cancellation error and no bytes.
    pub fn to_wav_bytes_with_cancellation(
        &self,
        cancellation: &RenderCancellation,
    ) -> Result<Vec<u8>, Error> {
        planar_wav_bytes(self.sample_rate, &[&self.left, &self.right], cancellation)
    }
}

/// The bytes before the samples of a WAV this module writes.
const WAV_HEADER_BYTES: usize = 44;

fn planar_wav_bytes(
    sample_rate: u32,
    channels: &[&[f32]],
    cancellation: &RenderCancellation,
) -> Result<Vec<u8>, Error> {
    let samples = channels.iter().map(|channel| channel.len()).sum::<usize>();
    let encoded_bytes = WAV_HEADER_BYTES + samples * std::mem::size_of::<i16>();
    let mut bytes = Cursor::new(Vec::new());
    // Handed by reference: hound's finalize consumes the writer, and the bytes must outlive it.
    write_planar_wav(
        |spec| {
            bytes.get_mut().reserve_exact(encoded_bytes);
            WavWriter::new(&mut bytes, spec)
        },
        sample_rate,
        channels,
        cancellation,
    )?;
    Ok(bytes.into_inner())
}

/// The WAV encoding, once for a file and for bytes: 16-bit PCM, one or two channels, a frame at a
/// time. Nothing is created until the channels are known to be writable and the render is not
/// cancelled.
fn write_planar_wav<W: Write + Seek>(
    create: impl FnOnce(WavSpec) -> hound::Result<WavWriter<W>>,
    sample_rate: u32,
    channels: &[&[f32]],
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    if channels.is_empty() || channels.len() > 2 {
        return Err(Error::InvalidMix(
            "WAV output supports one or two channels".to_owned(),
        ));
    }
    let frame_count = channels[0].len();
    if channels.iter().any(|channel| channel.len() != frame_count) {
        return Err(Error::InvalidMix(
            "audio channels must have the same frame count".to_owned(),
        ));
    }
    let spec = spec_of(channels.len() as u16, sample_rate);
    cancellation.check()?;
    let mut writer = create(spec)?;
    for frame in 0..frame_count {
        cancellation.check_frame(frame)?;
        for channel in channels {
            writer.write_sample(sixteen_bit(channel[frame]))?;
        }
    }
    cancellation.check()?;
    writer.finalize()?;
    Ok(())
}

fn spec_of(channels: u16, sample_rate: u32) -> WavSpec {
    WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    }
}

fn sixteen_bit(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16
}

/// Where the header gives the length of all that follows it, and of the samples.
const RIFF_LENGTH_AT: usize = 4;
const DATA_LENGTH_AT: usize = WAV_HEADER_BYTES - 4;

/// A WAV made a frame at a time, for a sound rendered in pieces: its bytes are those
/// [`StereoSound::to_wav_bytes`], or [`RenderedSound::to_wav_bytes`], makes of the whole.
pub struct WavInPieces {
    bytes: Vec<u8>,
}

impl WavInPieces {
    /// A WAV of one channel, or of two, with room for `frames` of them.
    pub fn new(is_stereo: bool, sample_rate: u32, frames: usize) -> Result<Self, Error> {
        let channels = if is_stereo { 2 } else { 1 };
        let mut header = Cursor::new(Vec::new());
        WavWriter::new(&mut header, spec_of(channels, sample_rate))?.finalize()?;
        let mut bytes = header.into_inner();
        debug_assert_eq!(bytes.len(), WAV_HEADER_BYTES);
        bytes.reserve_exact(frames * usize::from(channels) * size_of::<i16>());
        Ok(Self { bytes })
    }

    /// The next frame, one sample for each channel.
    pub fn push(&mut self, frame: &[f32]) {
        for sample in frame {
            self.bytes
                .extend_from_slice(&sixteen_bit(*sample).to_le_bytes());
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        for (at, before) in [(RIFF_LENGTH_AT, 8), (DATA_LENGTH_AT, WAV_HEADER_BYTES)] {
            let length = u32::try_from(self.bytes.len() - before).unwrap_or(u32::MAX);
            self.bytes[at..at + 4].copy_from_slice(&length.to_le_bytes());
        }
        self.bytes
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Read;

    use crate::{Patch, RenderCancellation, RenderedSound, StereoSound, render};

    #[test]
    fn wav_output_is_readable_16_bit_mono_audio() {
        let sound = render(&Patch::default()).unwrap();
        let path = tempfile::tempdir().unwrap().keep().join("tone.wav");
        sound.write_wav(&path).unwrap();
        let mut reader = hound::WavReader::open(&path).unwrap();
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, 48_000);
        assert_eq!(reader.spec().bits_per_sample, 16);
        assert_eq!(reader.samples::<i16>().count(), sound.samples.len());
    }

    #[test]
    fn a_wav_made_in_pieces_is_the_one_made_of_the_whole() {
        let left = vec![0.5, -0.5, 1.5, -1.5, 0.0];
        let right = vec![-0.25, 0.25, 0.1, -0.1, 1.0];
        let stereo = StereoSound {
            left: left.clone(),
            right: right.clone(),
            sample_rate: 44_100,
        };
        let mono = RenderedSound {
            samples: left.clone(),
            sample_rate: 8_000,
        };
        let mut pieces = super::WavInPieces::new(true, 44_100, 5).unwrap();
        for (left, right) in left.iter().zip(&right) {
            pieces.push(&[*left, *right]);
        }
        assert_eq!(pieces.finish(), stereo.to_wav_bytes().unwrap());
        let mut pieces = super::WavInPieces::new(false, 8_000, 0).unwrap();
        for sample in &left {
            pieces.push(&[*sample]);
        }
        assert_eq!(pieces.finish(), mono.to_wav_bytes().unwrap());
    }

    #[test]
    fn a_header_says_how_many_samples_every_channel_together_holds() {
        let stereo = StereoSound {
            left: vec![0.0; 300],
            right: vec![0.0; 300],
            sample_rate: 48_000,
        };
        assert_eq!(
            crate::audio_sample_count("a.wav", &stereo.to_wav_bytes().unwrap()).unwrap(),
            600
        );
        assert_eq!(
            crate::audio_sample_count("long.WAV", &three_hour_wav_header()).unwrap(),
            48_000 * 3 * 60 * 60,
            "read from the header, though no sample follows it"
        );
    }

    #[test]
    fn stereo_wav_interleaves_left_and_right_samples() {
        let sound = StereoSound {
            left: vec![0.5, -0.5],
            right: vec![-0.25, 0.25],
            sample_rate: 48_000,
        };
        let path = tempfile::tempdir().unwrap().keep().join("stereo.wav");
        sound.write_wav(&path).unwrap();
        let mut reader = hound::WavReader::open(&path).unwrap();
        assert_eq!(reader.spec().channels, 2);
        let samples: Vec<i16> = reader.samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(samples.len(), 4);
        assert!(samples[0] > 0 && samples[1] < 0);
        assert!(samples[2] < 0 && samples[3] > 0);
    }

    #[test]
    fn read_wav_preserves_stereo_and_keeps_mono_single_channel() {
        let directory = tempfile::tempdir().unwrap();
        let stereo_path = directory.path().join("stereo.wav");
        let mut writer = hound::WavWriter::create(
            &stereo_path,
            hound::WavSpec {
                channels: 2,
                sample_rate: 48_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for sample in [16_384_i16, -8_192, -16_384, 8_192] {
            writer.write_sample(sample).unwrap();
        }
        writer.finalize().unwrap();
        let decoded = super::read_wav(&stereo_path).unwrap();
        assert_eq!(decoded.samples, vec![0.5, -0.5]);
        assert_eq!(decoded.right_samples, Some(vec![-0.25, 0.25]));
        assert!(decoded.is_stereo());
        assert_eq!(
            super::read_mono_wav(&stereo_path).unwrap().samples,
            vec![0.125, -0.125]
        );

        let mono_path = directory.path().join("mono.wav");
        let mut writer = hound::WavWriter::create(
            &mono_path,
            hound::WavSpec {
                channels: 1,
                sample_rate: 48_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        writer.write_sample(16_384_i16).unwrap();
        writer.finalize().unwrap();
        let mono = super::read_wav(&mono_path).unwrap();
        assert_eq!(mono.samples, vec![0.5]);
        assert_eq!(mono.right_samples, None);
        assert!(!mono.is_stereo());
    }

    /// A reader that records how far into its source it has been asked to read, so a test can
    /// show a decoder stopped at a header or a bounded read stopped at its limit.
    pub(crate) struct CountingReader<R> {
        inner: R,
        handed: usize,
        pub(crate) furthest_asked: usize,
    }

    impl<R> CountingReader<R> {
        pub(crate) fn new(inner: R) -> Self {
            Self {
                inner,
                handed: 0,
                furthest_asked: 0,
            }
        }
    }

    impl<R: Read> Read for CountingReader<R> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            self.furthest_asked = self.furthest_asked.max(self.handed + buffer.len());
            let count = self.inner.read(buffer)?;
            self.handed += count;
            Ok(count)
        }
    }

    /// The 44-byte header of a mono 16-bit 48 kHz WAV that says it holds three hours.
    pub(crate) fn three_hour_wav_header() -> Vec<u8> {
        let data_bytes: u32 = 48_000 * 3 * 60 * 60 * 2;
        let mut header = Vec::new();
        header.extend(b"RIFF");
        header.extend((36 + data_bytes).to_le_bytes());
        header.extend(b"WAVEfmt ");
        header.extend(16_u32.to_le_bytes());
        header.extend(1_u16.to_le_bytes());
        header.extend(1_u16.to_le_bytes());
        header.extend(48_000_u32.to_le_bytes());
        header.extend((48_000_u32 * 2).to_le_bytes());
        header.extend(2_u16.to_le_bytes());
        header.extend(16_u16.to_le_bytes());
        header.extend(b"data");
        header.extend(data_bytes.to_le_bytes());
        header
    }

    #[test]
    fn bytes_decode_as_the_file_reads_for_every_wav_format() {
        let directory = tempfile::tempdir().unwrap();
        let formats = [
            ("mono-16", 1, 16, hound::SampleFormat::Int),
            ("stereo-16", 2, 16, hound::SampleFormat::Int),
            ("mono-8", 1, 8, hound::SampleFormat::Int),
            ("stereo-24", 2, 24, hound::SampleFormat::Int),
            ("mono-32", 1, 32, hound::SampleFormat::Int),
            ("stereo-float", 2, 32, hound::SampleFormat::Float),
        ];
        for (name, channels, bits_per_sample, sample_format) in formats {
            let path = directory.path().join(format!("{name}.wav"));
            let spec = hound::WavSpec {
                channels,
                sample_rate: 44_100,
                bits_per_sample,
                sample_format,
            };
            let mut writer = hound::WavWriter::create(&path, spec).unwrap();
            for index in 0..64_i32 {
                let fraction = (index - 32) as f32 / 32.0;
                match sample_format {
                    hound::SampleFormat::Float => writer.write_sample(fraction).unwrap(),
                    hound::SampleFormat::Int => {
                        let scale = (1_i64 << (bits_per_sample - 1)) - 1;
                        writer
                            .write_sample((f64::from(fraction) * scale as f64) as i32)
                            .unwrap()
                    }
                }
            }
            writer.finalize().unwrap();
            let from_path = super::read_wav(&path).unwrap();
            let from_bytes = super::decode_wav(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(from_bytes, from_path, "{name}");
            assert_eq!(from_bytes.is_stereo(), channels == 2, "{name}");
            let bytes = std::fs::read(&path).unwrap();
            let reader = hound::WavReader::new(std::io::Cursor::new(&bytes)).unwrap();
            let (spec, count) = (reader.spec(), reader.len() as usize);
            let start = reader.into_inner().position() as usize;
            let at_once = super::samples_at_once(&bytes, start, spec, count);
            assert!(at_once.is_some(), "{name} is read a sample at a time");
            let cut_short = &bytes[..bytes.len() - 1];
            std::fs::write(&path, cut_short).unwrap();
            assert_eq!(
                super::decode_wav(cut_short).unwrap_err().to_string(),
                super::read_wav(&path).unwrap_err().to_string(),
                "{name}, cut short"
            );
        }
    }

    #[test]
    fn bytes_are_refused_with_the_files_sentences() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("long.wav");
        std::fs::write(&path, three_hour_wav_header()).unwrap();
        for bytes in [three_hour_wav_header(), b"not a wav".to_vec(), Vec::new()] {
            std::fs::write(&path, &bytes).unwrap();
            assert_eq!(
                super::decode_wav(&bytes).unwrap_err().to_string(),
                super::read_wav(&path).unwrap_err().to_string()
            );
        }
    }

    #[test]
    fn a_three_hour_wav_is_refused_from_its_header_alone() {
        let mut source = three_hour_wav_header();
        let header_length = source.len();
        source.extend(vec![0; 1 << 20]);
        let mut reader = CountingReader::new(source.as_slice());
        let error =
            super::decode_wav_from(hound::WavReader::new(&mut reader).unwrap()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid WAV audio: WAV instrument sources can be at most 30 seconds long"
        );
        assert!(
            reader.furthest_asked <= header_length,
            "read {} bytes of a {header_length}-byte header",
            reader.furthest_asked
        );
    }

    #[test]
    fn wav_bytes_are_the_bytes_the_file_holds() {
        let directory = tempfile::tempdir().unwrap();
        let mono = render(&Patch::default()).unwrap();
        let mono_path = directory.path().join("mono.wav");
        mono.write_wav(&mono_path).unwrap();
        assert_eq!(
            mono.to_wav_bytes().unwrap(),
            std::fs::read(&mono_path).unwrap()
        );

        let stereo = StereoSound {
            left: mono.samples.clone(),
            right: mono.samples.iter().map(|sample| -sample * 0.5).collect(),
            sample_rate: mono.sample_rate,
        };
        let stereo_path = directory.path().join("stereo.wav");
        stereo.write_wav(&stereo_path).unwrap();
        assert_eq!(
            stereo.to_wav_bytes().unwrap(),
            std::fs::read(&stereo_path).unwrap()
        );
        assert_eq!(
            stereo
                .to_wav_bytes_with_cancellation(&RenderCancellation::default())
                .unwrap(),
            std::fs::read(&stereo_path).unwrap()
        );
    }

    #[test]
    fn a_cancelled_encoding_gives_the_cancellation_and_no_bytes() {
        let cancellation = RenderCancellation::default();
        cancellation.cancel();
        let mono = RenderedSound {
            samples: vec![0.25; 1_024],
            sample_rate: 48_000,
        };
        assert!(matches!(
            mono.to_wav_bytes_with_cancellation(&cancellation),
            Err(crate::Error::RenderCancelled)
        ));
        let stereo = StereoSound {
            left: vec![0.25; 1_024],
            right: vec![-0.25; 1_024],
            sample_rate: 48_000,
        };
        assert!(matches!(
            stereo.to_wav_bytes_with_cancellation(&cancellation),
            Err(crate::Error::RenderCancelled)
        ));
    }
}
