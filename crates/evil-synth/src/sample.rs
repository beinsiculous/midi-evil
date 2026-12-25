use std::{
    cell::RefCell,
    collections::HashMap,
    fmt::{self, Formatter},
    ops::{Deref, Range},
    path::Path,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{SeqAccess, Visitor},
    ser::Error as _,
};

use crate::{DecodedAudio, Error, StereoSound, decode_audio, exact_audio};
#[cfg(not(target_arch = "wasm32"))]
use crate::{read_aiff, read_audio, read_wav};

pub const MAX_SAMPLE_SECONDS: u32 = 30;

fn is_zero(value: &usize) -> bool {
    *value == 0
}

/// Which oscillator or key zone this is, whatever its settings, its place among the others and its
/// audio become: what it is known by when something begun for it ends later. A copy of one is the
/// same one. It is no part of the sound, so it is written in no file and any two compare as equal.
#[derive(Debug, Clone, Copy)]
pub struct PartIdentity(u64);

impl PartIdentity {
    pub fn is(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Default for PartIdentity {
    /// One like no other.
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl PartialEq for PartIdentity {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// One embedded sample assigned to an inclusive MIDI keyboard range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SampleZone {
    pub low_key: u8,
    pub high_key: u8,
    pub sample: SampleOscillator,
    #[serde(skip)]
    pub identity: PartIdentity,
}

impl SampleZone {
    pub fn new(low_key: u8, high_key: u8, sample: SampleOscillator) -> Self {
        Self {
            low_key,
            high_key,
            sample,
            identity: PartIdentity::default(),
        }
    }

    pub fn contains(&self, key: u8) -> bool {
        (self.low_key..=self.high_key).contains(&key)
    }
}

pub(crate) fn validate_sample_zones(zones: &[SampleZone]) -> Result<(), Error> {
    for zone in zones {
        if zone.low_key > zone.high_key || zone.high_key > 127 {
            return Err(Error::InvalidPatch(
                "sample zones need inclusive MIDI ranges with 0 <= low_key <= high_key <= 127"
                    .to_owned(),
            ));
        }
        zone.sample.validate()?;
    }
    let mut ordered = zones.iter().collect::<Vec<_>>();
    ordered.sort_unstable_by_key(|zone| (zone.low_key, zone.high_key));
    if ordered
        .windows(2)
        .any(|pair| pair[0].high_key >= pair[1].low_key)
    {
        return Err(Error::InvalidPatch(
            "sample zones must not overlap".to_owned(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleDirection {
    #[default]
    Forward,
    ForwardReverse,
    ReverseForward,
}

impl SampleDirection {
    pub fn is_bidirectional(self) -> bool {
        self != Self::Forward
    }
}

/// One channel of a sample's audio, shared by every copy of the patch that holds it: a voice
/// copies its patch as a note is struck, and thirty seconds copied there would be heard as a gap.
/// By itself it is written and read as the plain list of numbers it holds; a patch's file writes
/// each distinct one once, as `exact_audio` does, and where it is played only its place there.
#[derive(Debug, Clone, Default)]
pub struct SampleData(Arc<Audio>);

#[derive(Debug, Default)]
struct Audio {
    samples: Vec<f32>,
    read_through: OnceLock<ReadThrough>,
}

/// What reading all of a sample's audio finds, kept beside it since the audio never changes: a
/// patch is checked, and its audio told apart, again at every step of a control that is dragged.
#[derive(Debug)]
struct ReadThrough {
    hash: u64,
    is_finite: bool,
}

impl SampleData {
    fn read_through(&self) -> &ReadThrough {
        self.0.read_through.get_or_init(|| ReadThrough {
            hash: hash_of(self),
            is_finite: self.iter().all(|sample| sample.is_finite()),
        })
    }

    /// Whether both are one copy in memory, which asks nothing of the samples themselves.
    pub fn is_shared_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The same for all that share one copy, for as long as one of them is held.
    fn address(&self) -> usize {
        Arc::as_ptr(&self.0).addr()
    }

    fn is_the_same_to_the_bit(&self, other: &Self) -> bool {
        self.is_shared_with(other)
            || (self.len() == other.len()
                && self
                    .iter()
                    .zip(other.iter())
                    .all(|(sample, other)| sample.to_bits() == other.to_bits()))
    }
}

impl From<Vec<f32>> for SampleData {
    fn from(samples: Vec<f32>) -> Self {
        Self(Arc::new(Audio {
            samples,
            read_through: OnceLock::new(),
        }))
    }
}

impl FromIterator<f32> for SampleData {
    fn from_iter<Samples: IntoIterator<Item = f32>>(samples: Samples) -> Self {
        Self::from(Vec::from_iter(samples))
    }
}

impl Deref for SampleData {
    type Target = [f32];

    fn deref(&self) -> &[f32] {
        &self.0.samples
    }
}

impl PartialEq for SampleData {
    fn eq(&self, other: &Self) -> bool {
        self.is_shared_with(other) || **self == **other
    }
}

impl Serialize for SampleData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let place = PLACES_WRITTEN.with(|places| {
            places
                .borrow()
                .as_ref()
                .map(|places| places.get(&self.address()).copied())
        });
        match place {
            None => self.0.samples.serialize(serializer),
            Some(Some(place)) => serializer.serialize_u64(place as u64),
            Some(None) => Err(S::Error::custom("the audio has no place in the file")),
        }
    }
}

thread_local! {
    /// Set while a patch's fields are written: where each audio's own text is in the file.
    static PLACES_WRITTEN: RefCell<Option<HashMap<usize, usize>>> = const { RefCell::new(None) };
}

/// The distinct audio of these channels in the order it is first met, told apart by its bits: a
/// file gives back exactly the values it was written from, a zero's sign with them.
#[derive(Debug, Default)]
pub(crate) struct AudioToWrite {
    places: HashMap<usize, usize>,
    pub audio: Vec<SampleData>,
}

impl AudioToWrite {
    pub fn of<'data>(channels: impl Iterator<Item = &'data SampleData>) -> Self {
        let mut to_write = Self::default();
        let mut places_by_hash: HashMap<u64, Vec<usize>> = HashMap::new();
        for channel in channels {
            if to_write.places.contains_key(&channel.address()) {
                continue;
            }
            let alike = places_by_hash
                .entry(channel.read_through().hash)
                .or_default();
            let place = alike
                .iter()
                .copied()
                .find(|place| to_write.audio[*place].is_the_same_to_the_bit(channel))
                .unwrap_or_else(|| {
                    to_write.audio.push(channel.clone());
                    alike.push(to_write.audio.len() - 1);
                    to_write.audio.len() - 1
                });
            to_write.places.insert(channel.address(), place);
        }
        to_write
    }

    /// Runs `write` with every channel written as its place among the audio.
    pub fn writing_places<Written>(&self, write: impl FnOnce() -> Written) -> Written {
        /// Cleared however `write` ends, or a later list of samples would be refused.
        struct Cleared;
        impl Drop for Cleared {
            fn drop(&mut self) {
                PLACES_WRITTEN.set(None);
            }
        }
        PLACES_WRITTEN.set(Some(self.places.clone()));
        let _cleared = Cleared;
        write()
    }
}

impl<'de> Deserialize<'de> for SampleData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if READING_WITHIN.with(|reading| reading.borrow().is_some()) {
            return deserializer.deserialize_any(WithinTheLimit);
        }
        Vec::deserialize(deserializer).map(Self::from)
    }
}

/// Samples, each distinct one held once. One is compared only with those of its own hash: a
/// patch may hold hundreds that differ in their last value alone, and comparing each with every
/// other would hold a page while it is read.
#[derive(Debug, Default)]
pub struct DistinctSamples {
    held: Vec<SampleData>,
    places_by_hash: HashMap<u64, Vec<usize>>,
    /// By where a held one is in memory: a hundred slices of one long sample are found without
    /// reading it a hundred times.
    places_by_address: HashMap<usize, usize>,
    bytes: usize,
}

impl DistinctSamples {
    /// Where these samples are held, now or already; `None` where they are new and would take
    /// what is held over `limit_bytes`.
    pub fn place_within(&mut self, samples: SampleData, limit_bytes: usize) -> Option<usize> {
        if let Some(place) = self.places_by_address.get(&samples.address()) {
            return Some(*place);
        }
        let hash = samples.read_through().hash;
        let places = self.places_by_hash.entry(hash).or_default();
        if let Some(place) = places
            .iter()
            .find(|place| self.held[**place].is_the_same_to_the_bit(&samples))
        {
            return Some(*place);
        }
        let bytes = self.bytes + size_of_val(&*samples);
        if bytes > limit_bytes {
            return None;
        }
        self.bytes = bytes;
        self.places_by_address
            .insert(samples.address(), self.held.len());
        self.held.push(samples);
        places.push(self.held.len() - 1);
        places.last().copied()
    }

    pub fn into_held(self) -> Vec<SampleData> {
        self.held
    }
}

/// The same for samples that are the same to the bit.
fn hash_of(samples: &[f32]) -> u64 {
    const SPREAD: u64 = 0x517c_c1b7_2722_0a95;
    samples.iter().fold(samples.len() as u64, |hash, sample| {
        let bits = u64::from(sample.to_bits());
        (hash.rotate_left(5) ^ bits).wrapping_mul(SPREAD)
    })
}

/// How the samples read under a limit are counted.
enum Counting {
    /// Each distinct sample once, one that repeats an earlier shared with it.
    Distinct {
        limit_bytes: usize,
        read: DistinctSamples,
    },
    /// Every one, repeats too, down from what the reader's caller allows.
    Every { samples_left: usize },
}

/// What is read under a limit, and whether it has passed it.
struct ReadingWithin {
    counting: Counting,
    passed: bool,
    /// The audio the file holds apart from what plays it, which names an entry by its place.
    audio: Vec<SampleData>,
}

thread_local! {
    /// Set while samples are read under a limit: serde hands a field's reader nothing of its
    /// caller's.
    static READING_WITHIN: RefCell<Option<ReadingWithin>> = const { RefCell::new(None) };
}

/// Reads with every sample counted as it is read, one that repeats an earlier sample shared with
/// it and counted once. `None` when they came to more than `limit_bytes`, of which no more than
/// that again was ever held.
pub(crate) fn reading_within<Read>(
    limit_bytes: usize,
    read: impl FnOnce() -> Read,
) -> Option<Read> {
    counted_by(
        Counting::Distinct {
            limit_bytes,
            read: DistinctSamples::default(),
        },
        read,
    )
}

/// Reads with every sample counted as it is read, each repeat of an earlier one too, as a file
/// written back holds them. `None` when they came to more than `limit`, which are all that was
/// ever held.
pub fn reading_every_sample_within<Read>(
    limit: usize,
    read: impl FnOnce() -> Read,
) -> Option<Read> {
    counted_by(
        Counting::Every {
            samples_left: limit,
        },
        read,
    )
}

fn counted_by<Read>(counting: Counting, read: impl FnOnce() -> Read) -> Option<Read> {
    READING_WITHIN.set(Some(ReadingWithin {
        counting,
        passed: false,
        audio: Vec::new(),
    }));
    let read = read();
    let passed = READING_WITHIN.take().is_some_and(|reading| reading.passed);
    (!passed).then_some(read)
}

struct WithinTheLimit;

impl<'de> Visitor<'de> for WithinTheLimit {
    type Value = SampleData;

    fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("a list of samples or the place of an audio the file holds")
    }

    fn visit_u64<E: serde::de::Error>(self, place: u64) -> Result<SampleData, E> {
        READING_WITHIN
            .with(|reading| {
                let reading = reading.borrow();
                let audio = &reading.as_ref()?.audio;
                audio.get(usize::try_from(place).ok()?).cloned()
            })
            .ok_or_else(|| E::custom(format!("the file holds no audio {place}")))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<SampleData, A::Error> {
        let at_most = samples_at_most();
        let mut samples: Vec<f32> = Vec::new();
        while let Some(sample) = list.next_element()? {
            if samples.len() == at_most {
                return Err(too_many());
            }
            if samples.len() == samples.capacity() {
                // Doubled, as a list grows, and never past what may still be read.
                samples.reserve_exact(samples.len().max(1_024).min(at_most - samples.len()));
            }
            samples.push(sample);
        }
        samples.shrink_to_fit();
        counted(samples.into()).ok_or_else(too_many)
    }
}

fn too_many<E: serde::de::Error>() -> E {
    READING_WITHIN.with(|reading| {
        if let Some(reading) = reading.borrow_mut().as_mut() {
            reading.passed = true;
        }
    });
    E::custom("the samples are over the limit")
}

/// The most one audio may hold where it is being read.
fn samples_at_most() -> usize {
    READING_WITHIN.with(|reading| match reading.borrow().as_ref() {
        None => usize::MAX,
        Some(reading) => match reading.counting {
            Counting::Distinct { limit_bytes, .. } => limit_bytes / size_of::<f32>(),
            Counting::Every { samples_left } => samples_left,
        },
    })
}

/// The samples just read, or those read before that they repeat; `None` over the limit.
fn counted(samples: SampleData) -> Option<SampleData> {
    READING_WITHIN.with(|reading| {
        let mut reading = reading.borrow_mut();
        let Some(reading) = reading.as_mut() else {
            return Some(samples);
        };
        match &mut reading.counting {
            Counting::Distinct { limit_bytes, read } => {
                let place = read.place_within(samples, *limit_bytes)?;
                Some(read.held[place].clone())
            }
            Counting::Every { samples_left } => {
                *samples_left -= samples.len();
                Some(samples)
            }
        }
    })
}

/// The audio a file holds apart from what plays it, which is all this reads of the file: it may
/// come after the fields that name it. It is given to them by `name_the_audio`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct AudioApart {
    audio: Vec<ReadExactly>,
}

impl AudioApart {
    /// Lets the samples read next, for as long as this reading goes on, name this audio.
    pub fn name_the_audio(self) {
        READING_WITHIN.with(|reading| {
            if let Some(reading) = reading.borrow_mut().as_mut() {
                reading.audio = self.audio.into_iter().map(|audio| audio.0).collect();
            }
        });
    }
}

#[derive(Debug)]
struct ReadExactly(SampleData);

impl<'de> Deserialize<'de> for ReadExactly {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Text;
        impl Visitor<'_> for Text {
            type Value = SampleData;

            fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
                formatter.write_str("samples as 32-bit values in base64")
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<SampleData, E> {
                if exact_audio::samples_in(text) > samples_at_most() {
                    return Err(too_many());
                }
                let samples = exact_audio::read(text)
                    .ok_or_else(|| E::invalid_value(serde::de::Unexpected::Other("text"), &self))?;
                counted(samples.into()).ok_or_else(too_many)
            }
        }
        deserializer.deserialize_str(Text).map(Self)
    }
}

/// Embedded mono or stereo audio for one sample oscillator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SampleOscillator {
    pub name: String,
    pub samples: SampleData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_samples: Option<SampleData>,
    pub sample_rate: u32,
    /// Source fundamental corresponding to the oscillator's base frequency.
    pub root_frequency_hz: f32,
    /// First source frame played by this sample or keyboard slice.
    #[serde(skip_serializing_if = "is_zero")]
    pub playback_start_frame: usize,
    /// Exclusive playback end; `None` preserves the default full-source range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playback_end_frame: Option<usize>,
    pub loop_enabled: bool,
    pub direction: SampleDirection,
    /// First frame in the loop region, within the playback range.
    pub loop_start_frame: usize,
    /// Exclusive loop end; `None` preserves the default playback-range loop.
    pub loop_end_frame: Option<usize>,
}

impl Default for SampleOscillator {
    fn default() -> Self {
        Self {
            name: "Sample".to_owned(),
            samples: SampleData::default(),
            right_samples: None,
            sample_rate: 48_000,
            root_frequency_hz: 440.0,
            playback_start_frame: 0,
            playback_end_frame: None,
            loop_enabled: false,
            direction: SampleDirection::Forward,
            loop_start_frame: 0,
            loop_end_frame: None,
        }
    }
}

impl SampleOscillator {
    pub fn new(samples: Vec<f32>, sample_rate: u32) -> Self {
        Self {
            samples: samples.into(),
            sample_rate,
            ..Self::default()
        }
    }

    pub fn new_stereo(left: Vec<f32>, right: Vec<f32>, sample_rate: u32) -> Self {
        Self {
            samples: left.into(),
            right_samples: Some(right.into()),
            sample_rate,
            ..Self::default()
        }
    }

    pub fn is_stereo(&self) -> bool {
        self.right_samples.is_some()
    }

    /// Peak amplitude across mono or stereo channels in `start..end` for mono waveform views.
    pub fn mono_display_peak(&self, start: usize, end: usize) -> f32 {
        let end = end.min(self.samples.len());
        let start = start.min(end);
        let left_peak = self.samples[start..end]
            .iter()
            .fold(0.0_f32, |peak, value| peak.max(value.abs()));
        let Some(right) = &self.right_samples else {
            return left_peak;
        };
        let right_end = end.min(right.len());
        let right_start = start.min(right_end);
        right[right_start..right_end]
            .iter()
            .fold(left_peak, |peak, value| peak.max(value.abs()))
    }

    /// Preserve stereo channels when embedding a rendered stereo section.
    pub fn from_stereo(name: impl Into<String>, sound: StereoSound) -> Result<Self, Error> {
        if sound.left.len() != sound.right.len() {
            return Err(Error::InvalidMix(
                "resampled audio channels must have the same frame count".to_owned(),
            ));
        }
        let mut sample = Self::new_stereo(sound.left, sound.right, sound.sample_rate);
        sample.name = name.into();
        sample.validate()?;
        Ok(sample)
    }

    /// Import a WAV or AIFF/AIFC source already in memory, choosing the decoder by the file name's
    /// extension and naming the sample by its stem, preserving stereo.
    pub fn from_audio_bytes(file_name: &str, bytes: &[u8]) -> Result<Self, Error> {
        Self::from_decoded(
            Self::stem_name(Path::new(file_name)),
            decode_audio(file_name, bytes)?,
        )
    }

    /// Import a WAV or AIFF/AIFC source based on its file extension, preserving stereo. A WAV
    /// longer than a sample may be is refused from its header, without its audio being read.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        Self::from_decoded(Self::stem_name(path), read_audio(path)?)
    }

    /// Import mono/stereo PCM or float WAV, preserving stereo channels.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_wav(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        Self::from_decoded(Self::stem_name(path), read_wav(path)?)
    }

    /// Import mono/stereo uncompressed AIFF/AIFC, preserving stereo channels.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_aiff(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        Self::from_decoded(Self::stem_name(path), read_aiff(path)?)
    }

    pub fn from_decoded(name: impl Into<String>, audio: DecodedAudio) -> Result<Self, Error> {
        let sample = Self {
            name: name.into(),
            samples: audio.samples.into(),
            right_samples: audio.right_samples.map(SampleData::from),
            sample_rate: audio.sample_rate,
            ..Self::default()
        };
        sample.validate()?;
        Ok(sample)
    }

    fn stem_name(path: &Path) -> String {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    /// Every channel of audio this holds.
    pub fn channels(&self) -> impl Iterator<Item = &SampleData> {
        std::iter::once(&self.samples).chain(&self.right_samples)
    }

    pub fn validate(&self) -> Result<(), Error> {
        if !(8_000..=192_000).contains(&self.sample_rate)
            || self.samples.is_empty()
            || self.samples.len() > self.sample_rate as usize * MAX_SAMPLE_SECONDS as usize
            || self
                .right_samples
                .as_ref()
                .is_some_and(|right| right.len() != self.samples.len())
            || !self
                .channels()
                .all(|channel| channel.read_through().is_finite)
            || !self.root_frequency_hz.is_finite()
            || self.root_frequency_hz <= 0.0
            || self.root_frequency_hz > self.sample_rate as f32 / 2.0
        {
            return Err(Error::InvalidPatch(
                "sample audio must be finite, nonempty, at most 30 seconds, and have a valid root frequency"
                    .to_owned(),
            ));
        }
        let playback_range = self.playback_range();
        if playback_range.start >= playback_range.end || playback_range.end > self.samples.len() {
            return Err(Error::InvalidPatch(
                "sample playback points must satisfy 0 <= start < end <= source frame count"
                    .to_owned(),
            ));
        }
        let loop_range = self.loop_range();
        if loop_range.start >= loop_range.end
            || loop_range.start < playback_range.start
            || loop_range.end > playback_range.end
        {
            return Err(Error::InvalidPatch(
                "sample loop points must be nonempty and lie within the playback range".to_owned(),
            ));
        }
        if self.direction.is_bidirectional() && !self.loop_enabled {
            return Err(Error::InvalidPatch(
                "bidirectional sample directions require loop playback".to_owned(),
            ));
        }
        Ok(())
    }

    /// The validated playback region, with an exclusive end frame.
    pub fn playback_range(&self) -> Range<usize> {
        self.playback_start_frame..self.playback_end_frame.unwrap_or(self.samples.len())
    }

    /// The validated loop region, with an exclusive end frame.
    pub fn loop_range(&self) -> Range<usize> {
        self.loop_start_frame..self.loop_end_frame.unwrap_or(self.playback_range().end)
    }

    /// Divide the current playback range into contiguous, non-destructive keyboard slices.
    ///
    /// Keys and frames are distributed evenly; earlier slices receive one extra item when
    /// either total has a remainder. Loop-enabled slices loop their own complete range.
    /// Every zone retains the original source frames, root frequency, and playback settings.
    pub fn keyboard_slices(
        &self,
        low_key: u8,
        high_key: u8,
        slice_count: usize,
    ) -> Result<Vec<SampleZone>, Error> {
        self.validate()?;
        if low_key > high_key || high_key > 127 {
            return Err(Error::InvalidPatch(
                "keyboard slicing needs an inclusive MIDI range with 0 <= low <= high <= 127"
                    .to_owned(),
            ));
        }
        let key_count = usize::from(high_key - low_key) + 1;
        if slice_count == 0 || slice_count > key_count {
            return Err(Error::InvalidPatch(
                "slice count must be between 1 and the number of selected keys".to_owned(),
            ));
        }
        if slice_count == 1 {
            return Ok(vec![SampleZone::new(low_key, high_key, self.clone())]);
        }
        let playback = self.playback_range();
        let frame_count = playback.end - playback.start;
        if slice_count > frame_count {
            return Err(Error::InvalidPatch(
                "slice count cannot exceed the playback frame count".to_owned(),
            ));
        }

        Ok((0..slice_count)
            .map(|index| {
                let first_key = usize::from(low_key) + split_offset(index, key_count, slice_count);
                let next_key =
                    usize::from(low_key) + split_offset(index + 1, key_count, slice_count);
                let start = playback.start + split_offset(index, frame_count, slice_count);
                let end = playback.start + split_offset(index + 1, frame_count, slice_count);
                let mut sample = self.clone();
                sample.playback_start_frame = start;
                sample.playback_end_frame = Some(end);
                sample.loop_start_frame = start;
                sample.loop_end_frame = Some(end);
                SampleZone::new(first_key as u8, (next_key - 1) as u8, sample)
            })
            .collect())
    }

    pub(crate) fn advance(&self, position: f64, frames: f64) -> f64 {
        let position = position + frames;
        if self.loop_enabled {
            if self.direction.is_bidirectional() {
                position
            } else {
                self.loop_position(position)
            }
        } else {
            position.min(self.playback_range().end as f64)
        }
    }

    pub(crate) fn at(&self, position: f64) -> f32 {
        let [left, right] = self.at_stereo(position);
        if self.right_samples.is_some() {
            (left + right) * 0.5
        } else {
            left
        }
    }

    pub(crate) fn at_stereo(&self, position: f64) -> [f32; 2] {
        let Some((index, next, fraction)) = self.interpolation_points(position) else {
            return [0.0, 0.0];
        };
        let left = self.samples[index] + (self.samples[next] - self.samples[index]) * fraction;
        let right = match &self.right_samples {
            Some(right) => right[index] + (right[next] - right[index]) * fraction,
            None => left,
        };
        [left, right]
    }

    fn interpolation_points(&self, position: f64) -> Option<(usize, usize, f32)> {
        let len = self.samples.len();
        if len == 0 || position < 0.0 {
            return None;
        }
        let playback_range = self.playback_range();
        if self.loop_enabled && self.direction.is_bidirectional() {
            let (position, reverse) = self.bidirectional_position(position);
            if position < playback_range.start as f64 || position >= playback_range.end as f64 {
                return None;
            }
            let reverse_fractional = reverse && position.fract() > 0.0;
            let index = if reverse_fractional {
                position.ceil() as usize
            } else {
                position.floor() as usize
            };
            let next = if reverse {
                index.saturating_sub(1)
            } else {
                index + 1
            };
            let next = if playback_range.contains(&next) {
                next
            } else {
                index
            };
            let fraction = if reverse_fractional {
                index as f64 - position
            } else {
                position.fract()
            } as f32;
            return Some((index, next, fraction));
        }
        let position = if self.loop_enabled {
            self.loop_position(position)
        } else {
            position
        };
        if position < playback_range.start as f64 || position >= playback_range.end as f64 {
            return None;
        }
        let index = position.floor() as usize;
        let loop_range = self.loop_range();
        let next = if self.loop_enabled && index + 1 == loop_range.end {
            loop_range.start
        } else if index + 1 < playback_range.end {
            index + 1
        } else if self.loop_enabled && loop_range.end == playback_range.end {
            loop_range.start
        } else {
            index
        };
        Some((index, next, position.fract() as f32))
    }

    fn bidirectional_position(&self, position: f64) -> (f64, bool) {
        let loop_range = self.loop_range();
        let frame_count = loop_range.end - loop_range.start;
        if frame_count <= 1 {
            return (loop_range.start as f64, false);
        }
        let endpoint = (frame_count - 1) as f64;
        let period = endpoint * 2.0;
        let phase = match self.direction {
            SampleDirection::ForwardReverse if position < loop_range.end as f64 => {
                return (position, false);
            }
            SampleDirection::ForwardReverse => endpoint + position - (loop_range.end - 1) as f64,
            SampleDirection::ReverseForward => endpoint + position - loop_range.start as f64,
            SampleDirection::Forward => return (position, false),
        }
        .rem_euclid(period);
        if phase < endpoint {
            (loop_range.start as f64 + phase, false)
        } else {
            (loop_range.start as f64 + period - phase, true)
        }
    }

    fn loop_position(&self, position: f64) -> f64 {
        let loop_range = self.loop_range();
        if position >= loop_range.end as f64 && loop_range.start < loop_range.end {
            loop_range.start as f64
                + (position - loop_range.end as f64)
                    .rem_euclid((loop_range.end - loop_range.start) as f64)
        } else {
            position
        }
    }
}

fn split_offset(index: usize, total: usize, parts: usize) -> usize {
    index * (total / parts) + index.min(total % parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_samples_are_held_once_and_told_apart_by_hash() {
        let ending_in = |last: f32| SampleData::from_iter([0.25; 40].into_iter().chain([last]));
        let hashes: std::collections::HashSet<_> = (0..1024_u16)
            .map(|last| hash_of(&ending_in(f32::from(last))))
            .collect();
        assert_eq!(hashes.len(), 1024, "each is compared with no other");

        let bytes = 41 * size_of::<f32>();
        let mut held = DistinctSamples::default();
        assert_eq!(held.place_within(ending_in(1.0), 2 * bytes), Some(0));
        assert_eq!(held.place_within(ending_in(0.0), 2 * bytes), Some(1));
        assert_eq!(held.place_within(ending_in(2.0), 2 * bytes), None);
        assert_eq!(held.place_within(ending_in(-0.0), 2 * bytes), None);
        assert_eq!(held.place_within(ending_in(1.0), 2 * bytes), Some(0));
        assert_eq!(held.into_held(), [ending_in(1.0), ending_in(0.0)]);
    }

    #[test]
    fn a_zone_is_the_same_zone_when_copied_and_no_other_and_compares_by_its_sound_alone() {
        let zone = || SampleZone::new(0, 9, SampleOscillator::new(vec![0.5], 48_000));
        let (one, another) = (zone(), zone());
        let mut moved = one.clone();
        moved.high_key = 5;
        assert!(moved.identity.is(&one.identity));
        assert!(!one.identity.is(&another.identity));
        assert_eq!(one, another);
        let read: SampleZone = serde_json::from_str(&serde_json::to_string(&one).unwrap()).unwrap();
        assert!(!read.identity.is(&one.identity));
        let slices = one.sample.keyboard_slices(0, 9, 1).unwrap();
        assert!(!slices[0].identity.is(&one.identity));
    }

    #[test]
    fn equal_hashes_do_not_make_samples_equal() {
        let samples = SampleData::from(vec![0.5]);
        let mut held = DistinctSamples::default();
        held.held.push(SampleData::from(vec![0.75]));
        held.places_by_hash.insert(hash_of(&samples), vec![0]);
        assert_eq!(held.place_within(samples.clone(), usize::MAX), Some(1));
        assert_eq!(held.place_within(samples, usize::MAX), Some(1));
    }

    #[test]
    fn audio_bytes_import_as_the_file_does_named_by_their_stem() {
        let directory = tempfile::tempdir().unwrap();
        let wav = StereoSound {
            left: vec![0.5, -0.5],
            right: vec![-0.25, 0.25],
            sample_rate: 48_000,
        }
        .to_wav_bytes()
        .unwrap();
        let aiff = crate::aiff::tests::fixture(*b"AIFC", Some(*b"fl32"), 1, 32, 8_000, {
            [0.25_f32, -0.5]
                .into_iter()
                .flat_map(f32::to_be_bytes)
                .collect()
        });
        for (name, bytes) in [("Snare Hit.wav", &wav), ("Bell.aifc", &aiff)] {
            let path = directory.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            let from_bytes = SampleOscillator::from_audio_bytes(name, bytes).unwrap();
            assert_eq!(from_bytes, SampleOscillator::read(&path).unwrap());
            assert_eq!(
                from_bytes.name,
                Path::new(name).file_stem().unwrap().to_str().unwrap()
            );
        }
    }

    #[test]
    fn a_three_hour_wav_is_refused_by_the_file_and_by_its_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("long.wav");
        let header = crate::wav::tests::three_hour_wav_header();
        std::fs::write(&path, &header).unwrap();
        let sentence = "invalid WAV audio: WAV instrument sources can be at most 30 seconds long";
        assert_eq!(
            SampleOscillator::read(&path).unwrap_err().to_string(),
            sentence
        );
        assert_eq!(
            SampleOscillator::from_audio_bytes("long.wav", &header)
                .unwrap_err()
                .to_string(),
            sentence
        );
    }

    #[test]
    fn wav_import_preserves_stereo_and_embeds_mono_without_right_channel() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("source.wav");
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate: 48_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for value in [16_384_i16, -8_192, -16_384, 8_192] {
            writer.write_sample(value).unwrap();
        }
        writer.finalize().unwrap();

        let sample = SampleOscillator::read_wav(&path).unwrap();
        assert_eq!(sample.name, "source");
        assert_eq!(sample.sample_rate, 48_000);
        assert_eq!(sample.samples, vec![0.5, -0.5].into());
        assert_eq!(sample.right_samples, Some(vec![-0.25, 0.25].into()));
        assert!(sample.is_stereo());
        assert!(!sample.loop_enabled);
        assert_eq!(sample.loop_range(), 0..2);

        let right_only = SampleOscillator::new_stereo(vec![0.0, 0.1], vec![0.0, -0.75], 48_000);
        assert_eq!(right_only.mono_display_peak(0, 2), 0.75);

        let mono = SampleOscillator::new(vec![0.25, -0.5], 48_000);
        assert!(!mono.is_stereo());
        let json = serde_json::to_string(&mono).unwrap();
        assert!(!json.contains("right_samples"));
        assert_eq!(
            serde_json::from_str::<SampleOscillator>(&json).unwrap(),
            mono
        );
    }

    #[test]
    fn stereo_resampling_preserves_channels_and_validates_embedded_audio() {
        let sound = |right| crate::StereoSound {
            left: vec![0.5, -0.25],
            right,
            sample_rate: 48_000,
        };
        let sample = SampleOscillator::from_stereo("Section", sound(vec![0.25, 0.75])).unwrap();
        assert_eq!(sample.name, "Section");
        assert_eq!(sample.samples, vec![0.5, -0.25].into());
        assert_eq!(sample.right_samples, Some(vec![0.25, 0.75].into()));
        assert_eq!(sample.sample_rate, 48_000);
        assert!(sample.is_stereo());
        assert!(SampleOscillator::from_stereo("Invalid", sound(Vec::new())).is_err());

        let stereo_json = serde_json::to_string(&sample).unwrap();
        assert_eq!(
            serde_json::from_str::<SampleOscillator>(&stereo_json).unwrap(),
            sample
        );
    }

    #[test]
    fn stereo_samples_interpolate_loop_bidirectionally_and_slice_across_keys() {
        let mut sample = SampleOscillator {
            loop_enabled: true,
            direction: SampleDirection::ForwardReverse,
            ..SampleOscillator::new_stereo(
                vec![0.0, 0.25, 0.5, 0.75],
                vec![-0.1, -0.2, -0.3, -0.4],
                8_000,
            )
        };
        assert_eq!(sample.at_stereo(0.5), [0.125, -0.15]);
        let next = sample.advance(3.0, 1.0);
        let at_rev = sample.at_stereo(next);
        assert!((at_rev[0] - 0.5).abs() < 1e-6);
        assert!((at_rev[1] + 0.3).abs() < 1e-6);
        assert!((sample.at(0.5) - (0.125 - 0.15) * 0.5).abs() < 1e-6);

        let slices = sample.keyboard_slices(36, 37, 2).unwrap();
        assert_eq!(slices.len(), 2);
        for zone in slices {
            assert!(zone.sample.is_stereo());
            assert_eq!(zone.sample.right_samples, sample.right_samples);
        }
        sample.right_samples = Some(vec![0.0].into());
        assert!(sample.validate().is_err());
    }

    #[test]
    fn a_sample_is_written_and_read_as_the_plain_list_it_was() {
        let sample = SampleOscillator::new_stereo(vec![0.0, 0.5], vec![0.25, -1.0], 48_000);
        let written = serde_json::to_value(&sample).unwrap();
        assert_eq!(written["samples"], serde_json::json!([0.0, 0.5]));
        assert_eq!(written["right_samples"], serde_json::json!([0.25, -1.0]));
        let read: SampleOscillator = serde_json::from_value(written).unwrap();
        assert_eq!(read, sample);
    }

    #[test]
    fn interpolation_supports_loop_boundaries_and_one_shot_ends() {
        let mut sample = SampleOscillator::new(vec![0.0, 1.0, -1.0], 48_000);
        assert_eq!(sample.at(0.5), 0.5);
        assert_eq!(sample.at(1.5), 0.0);
        assert_eq!(sample.at(2.5), -1.0);
        assert_eq!(sample.at(3.0), 0.0);
        sample.loop_enabled = true;
        assert_eq!(sample.at(2.5), -0.5);
        assert_eq!(sample.at(3.5), 0.5);

        let explicit_full_source = SampleOscillator {
            loop_end_frame: Some(3),
            ..sample.clone()
        };
        for position in [0.0, 0.5, 2.5, 3.0, 3.5, 19.25] {
            assert_eq!(sample.at(position), explicit_full_source.at(position));
            assert_eq!(
                sample.advance(position, 0.75),
                explicit_full_source.advance(position, 0.75)
            );
        }
    }

    #[test]
    fn bidirectional_loops_reverse_at_both_endpoints_without_repeating_them() {
        fn render_positions(sample: &SampleOscillator, count: usize) -> Vec<f32> {
            let mut position = if sample.direction == SampleDirection::ReverseForward {
                sample.loop_range().start as f64
            } else {
                sample.playback_range().start as f64
            };
            (0..count)
                .map(|_| {
                    let value = sample.at(position);
                    position = sample.advance(position, 1.0);
                    value
                })
                .collect()
        }

        let mut sample = SampleOscillator {
            loop_enabled: true,
            direction: SampleDirection::ForwardReverse,
            ..SampleOscillator::new(vec![0.0, 1.0, 2.0, 3.0], 8_000)
        };
        assert_eq!(
            render_positions(&sample, 8),
            vec![0.0, 1.0, 2.0, 3.0, 2.0, 1.0, 0.0, 1.0]
        );
        sample.direction = SampleDirection::ReverseForward;
        assert_eq!(
            render_positions(&sample, 8),
            vec![3.0, 2.0, 1.0, 0.0, 1.0, 2.0, 3.0, 2.0]
        );
        assert_eq!(sample.at(0.5), 2.5);
        assert_eq!(sample.at(1.5), 1.5);
        sample.loop_enabled = false;
        assert!(sample.validate().is_err());
    }

    #[test]
    fn custom_loop_points_wrap_and_interpolate_without_replaying_the_intro() {
        let mut sample = SampleOscillator {
            loop_enabled: true,
            loop_start_frame: 1,
            loop_end_frame: Some(3),
            ..SampleOscillator::new(vec![0.25, 1.0, -1.0, 0.75], 48_000)
        };
        assert_eq!(sample.at(0.5), 0.625);
        assert_eq!(sample.at(1.5), 0.0);
        assert_eq!(sample.at(2.5), 0.0);
        assert_eq!(sample.at(3.0), 1.0);
        assert_eq!(sample.at(3.5), 0.0);
        assert_eq!(sample.at(8.5), 0.0);
        assert_eq!(sample.advance(2.5, 0.75), 1.25);
        assert_eq!(sample.advance(2.5, 8.75), 1.25);

        sample.loop_start_frame = 2;
        assert_eq!(sample.at(2.25), -1.0);
        assert_eq!(sample.at(3.25), -1.0);
        assert_eq!(sample.advance(2.5, 0.5), 2.0);
    }

    #[test]
    fn disabled_looping_ignores_retained_custom_points() {
        let one_shot = SampleOscillator::new(vec![0.25, 1.0, -1.0, 0.75], 48_000);
        let retained_points = SampleOscillator {
            loop_start_frame: 1,
            loop_end_frame: Some(3),
            ..one_shot.clone()
        };
        for position in [0.0, 0.5, 1.5, 2.5, 3.5, 8.5] {
            assert_eq!(one_shot.at(position), retained_points.at(position));
            assert_eq!(
                one_shot.advance(position, 0.75),
                retained_points.advance(position, 0.75)
            );
        }
    }

    #[test]
    fn playback_ranges_interpolate_loop_and_end_without_cropping_source_audio() {
        let source = (0..8).map(|value| value as f32 / 10.0).collect::<Vec<_>>();
        let mut sample = SampleOscillator {
            playback_start_frame: 2,
            playback_end_frame: Some(6),
            loop_start_frame: 2,
            ..SampleOscillator::new(source.clone(), 8_000)
        };
        assert_eq!(sample.at(1.75), 0.0);
        assert_eq!(sample.at(2.5), 0.25);
        assert_eq!(sample.at(5.5), 0.5);
        assert_eq!(sample.at(6.0), 0.0);
        assert_eq!(sample.advance(5.5, 0.75), 6.0);

        sample.loop_enabled = true;
        assert!((sample.at(5.5) - 0.35).abs() < 0.000_001);
        assert_eq!(sample.at(6.5), 0.25);
        assert_eq!(sample.advance(5.5, 0.75), 2.25);

        sample.loop_start_frame = 3;
        sample.loop_end_frame = Some(5);
        assert_eq!(sample.at(2.5), 0.25);
        assert!((sample.at(4.5) - 0.35).abs() < 0.000_001);
        assert!((sample.at(5.5) - 0.35).abs() < 0.000_001);
        assert_eq!(sample.advance(4.5, 1.25), 3.75);
        assert_eq!(sample.samples, source.into());
    }

    #[test]
    fn keyboard_slicing_distributes_remainders_and_preserves_the_source() {
        let original = SampleOscillator {
            root_frequency_hz: 220.0,
            loop_enabled: true,
            ..SampleOscillator::new((0..10).map(|value| value as f32 / 20.0).collect(), 8_000)
        };
        let unchanged = original.clone();
        let zones = original.keyboard_slices(20, 24, 3).unwrap();
        assert_eq!(original, unchanged);
        assert_eq!(
            zones
                .iter()
                .map(|zone| (zone.low_key, zone.high_key))
                .collect::<Vec<_>>(),
            vec![(20, 21), (22, 23), (24, 24)]
        );
        assert_eq!(
            zones
                .iter()
                .map(|zone| zone.sample.playback_range())
                .collect::<Vec<_>>(),
            vec![0..4, 4..7, 7..10]
        );
        for zone in &zones {
            assert_eq!(zone.sample.samples, original.samples);
            assert_eq!(zone.sample.root_frequency_hz, 220.0);
            assert!(zone.sample.loop_enabled);
            assert_eq!(zone.sample.loop_range(), zone.sample.playback_range());
            zone.sample.validate().unwrap();
        }
        assert_eq!(
            original.keyboard_slices(20, 24, 1).unwrap(),
            vec![SampleZone::new(20, 24, original.clone())]
        );
    }

    #[test]
    fn keyboard_slicing_rejects_invalid_ranges_counts_and_empty_slices() {
        let sample = SampleOscillator::new(vec![0.0; 10], 8_000);
        for (low_key, high_key, count) in
            [(5, 4, 1), (0, 128, 1), (0, 1, 0), (0, 1, 3), (0, 127, 11)]
        {
            assert!(
                sample.keyboard_slices(low_key, high_key, count).is_err(),
                "accepted invalid slicing request {low_key}..={high_key}, {count} slices"
            );
        }
        assert!(
            SampleOscillator::default()
                .keyboard_slices(0, 127, 1)
                .is_err()
        );
    }
}
