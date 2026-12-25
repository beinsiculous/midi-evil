//! What a page posts to its audio worklet, as bytes both sides read by this one module. Notes,
//! the sustain, the pads' values and the controls each take a fixed room, since they come while
//! the sound plays; a patch is its own fields as text, and its sampled audio crosses beside it as
//! arrays the browser hands over without a copy.

use evil_beats::PadInput;
use evil_synth::{
    Bitcrush, Chorus, Compressor, Delay, DelayMode, Equalizer, Filter, FilterMode, Flanger,
    INSERT_LIMIT, InsertEffect, LiveControls, PERFORMANCE_SOURCE_COUNT, Patch, Reverb, Waveshaper,
};

mod pads;
pub use pads::{Kit, Pad, Repeat, RepeatsOfABlock, read_repeats};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    On { pitch: u8, velocity: u8 },
    Off { pitch: u8 },
    Panic,
    ReleaseSustained { pitch: u8 },
}

/// How a patch is taken up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakenUp {
    /// In place of whatever sounded, as the whole state of the page's keyboard.
    Afresh,
    /// By the notes to come, those that sound going on.
    ByLaterNotes,
}

/// A patch and all that is heard with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub taken_up: TakenUp,
    /// The patch with every sample taken out of it.
    pub patch: Patch,
    /// Which of the distinct samples each of the patch's channels plays, in `samples`' order.
    pub played: Vec<u32>,
    /// The samples cross beside this message; otherwise they are the last that did.
    pub brings_samples: bool,
    pub controls: LiveControls,
    pub sustain: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Note(Note),
    Sustain(bool),
    PerformanceValues([f32; PERFORMANCE_SOURCE_COUNT]),
    Controls(Box<LiveControls>),
    Sound(Box<Sound>),
    Kit(Box<Kit>),
    /// What plays the pads from here on, in the take of the page's numbered so.
    PadInput {
        input: PadInput,
        take: u32,
    },
    /// Ends every pad and lets go of what is held; the keyboard's notes go on.
    SilencePads,
}

/// The bytes are not a message this release writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAMessage;

mod tag {
    pub const NOTE: u8 = 1;
    pub const SUSTAIN: u8 = 2;
    pub const PERFORMANCE_VALUES: u8 = 3;
    pub const CONTROLS: u8 = 4;
    pub const SOUND: u8 = 5;
    pub const KIT: u8 = 6;
    pub const PAD_INPUT: u8 = 7;
    pub const SILENCE_PADS: u8 = 8;
}

/// The room of one insert, whichever it is: the largest's, a delay's.
const INSERT_BYTES: usize = 32;

#[derive(Default)]
struct Form(Vec<u8>);

impl Form {
    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }
    fn flag(&mut self, value: bool) {
        self.u8(u8::from(value));
    }
    fn u32(&mut self, value: u32) {
        self.0.extend(value.to_le_bytes());
    }
    fn f32(&mut self, value: f32) {
        self.0.extend(value.to_le_bytes());
    }
    fn f64(&mut self, value: f64) {
        self.0.extend(value.to_le_bytes());
    }
    fn f32s<const COUNT: usize>(&mut self, values: [f32; COUNT]) {
        for value in values {
            self.f32(value);
        }
    }
    fn optional(&mut self, value: Option<f32>) {
        self.flag(value.is_some());
        self.f32(value.unwrap_or_default());
    }

    /// What `write` writes, filled up to `room` bytes, so that whether a thing is there changes
    /// no message's length.
    fn in_room(&mut self, room: usize, write: impl FnOnce(&mut Self)) {
        let end = self.0.len() + room;
        write(self);
        debug_assert!(self.0.len() <= end);
        self.0.resize(end, 0);
    }
}

struct Reading<'bytes>(&'bytes [u8]);

impl<'bytes> Reading<'bytes> {
    fn take(&mut self, count: usize) -> Result<&'bytes [u8], NotAMessage> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(NotAMessage)?;
        self.0 = rest;
        Ok(taken)
    }
    fn array<const COUNT: usize>(&mut self) -> Result<[u8; COUNT], NotAMessage> {
        self.take(COUNT)?.try_into().map_err(|_| NotAMessage)
    }
    fn u8(&mut self) -> Result<u8, NotAMessage> {
        self.array().map(|[byte]| byte)
    }
    fn flag(&mut self) -> Result<bool, NotAMessage> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(NotAMessage),
        }
    }
    fn u32(&mut self) -> Result<u32, NotAMessage> {
        self.array().map(u32::from_le_bytes)
    }
    fn f32(&mut self) -> Result<f32, NotAMessage> {
        self.array().map(f32::from_le_bytes)
    }
    fn f64(&mut self) -> Result<f64, NotAMessage> {
        self.array().map(f64::from_le_bytes)
    }
    fn f32s<const COUNT: usize>(&mut self) -> Result<[f32; COUNT], NotAMessage> {
        let mut values = [0.0; COUNT];
        for value in &mut values {
            *value = self.f32()?;
        }
        Ok(values)
    }
    fn optional(&mut self) -> Result<Option<f32>, NotAMessage> {
        let there = self.flag()?;
        let value = self.f32()?;
        Ok(there.then_some(value))
    }
    fn in_room(&mut self, room: usize) -> Result<Reading<'bytes>, NotAMessage> {
        self.take(room).map(Reading)
    }
}

pub fn encode(message: &Message) -> Vec<u8> {
    let mut form = Form::default();
    match message {
        Message::Note(note) => {
            form.u8(tag::NOTE);
            let (kind, pitch, velocity) = match *note {
                Note::On { pitch, velocity } => (0, pitch, velocity),
                Note::Off { pitch } => (1, pitch, 0),
                Note::Panic => (2, 0, 0),
                Note::ReleaseSustained { pitch } => (3, pitch, 0),
            };
            form.u8(kind);
            form.u8(pitch);
            form.u8(velocity);
        }
        Message::Sustain(sustain) => {
            form.u8(tag::SUSTAIN);
            form.flag(*sustain);
        }
        Message::PerformanceValues(values) => {
            form.u8(tag::PERFORMANCE_VALUES);
            form.f32s(*values);
        }
        Message::Controls(controls) => {
            form.u8(tag::CONTROLS);
            write_controls(&mut form, controls);
        }
        Message::Sound(sound) => write_sound(&mut form, sound),
        Message::Kit(kit) => {
            form.u8(tag::KIT);
            pads::write_kit(&mut form, kit);
        }
        Message::PadInput { input, take } => {
            form.u8(tag::PAD_INPUT);
            pads::write_input(&mut form, *input, *take);
        }
        Message::SilencePads => form.u8(tag::SILENCE_PADS),
    }
    form.0
}

/// Whether these bytes, not yet read, are a sound's, which takes room of its own to take up.
pub fn is_a_sound(bytes: &[u8]) -> bool {
    bytes.first() == Some(&tag::SOUND)
}

/// The same of a kit's.
pub fn is_a_kit(bytes: &[u8]) -> bool {
    bytes.first() == Some(&tag::KIT)
}

pub fn decode(bytes: &[u8]) -> Result<Message, NotAMessage> {
    let mut reading = Reading(bytes);
    let message = match reading.u8()? {
        tag::NOTE => {
            let [kind, pitch, velocity] = reading.array()?;
            Message::Note(match kind {
                0 => Note::On { pitch, velocity },
                1 => Note::Off { pitch },
                2 => Note::Panic,
                3 => Note::ReleaseSustained { pitch },
                _ => return Err(NotAMessage),
            })
        }
        tag::SUSTAIN => Message::Sustain(reading.flag()?),
        tag::PERFORMANCE_VALUES => Message::PerformanceValues(reading.f32s()?),
        tag::CONTROLS => Message::Controls(Box::new(read_controls(&mut reading)?)),
        tag::SOUND => Message::Sound(Box::new(read_sound(&mut reading)?)),
        tag::KIT => Message::Kit(Box::new(pads::read_kit(&mut reading)?)),
        tag::PAD_INPUT => {
            let (input, take) = pads::read_input(&mut reading)?;
            Message::PadInput { input, take }
        }
        tag::SILENCE_PADS => Message::SilencePads,
        _ => return Err(NotAMessage),
    };
    if reading.0.is_empty() {
        Ok(message)
    } else {
        Err(NotAMessage)
    }
}

fn write_sound(form: &mut Form, sound: &Sound) {
    let Sound {
        taken_up,
        patch,
        played,
        brings_samples,
        controls,
        sustain,
    } = sound;
    form.u8(tag::SOUND);
    form.flag(*taken_up == TakenUp::ByLaterNotes);
    form.flag(*brings_samples);
    form.flag(*sustain);
    write_controls(form, controls);
    form.u32(played.len() as u32);
    for place in played {
        form.u32(*place);
    }
    // A patch is a plain record of numbers, words and lists, which always has a text.
    form.0
        .extend(serde_json::to_vec(patch).expect("a patch is written as text"));
}

fn read_sound(reading: &mut Reading<'_>) -> Result<Sound, NotAMessage> {
    let taken_up = if reading.flag()? {
        TakenUp::ByLaterNotes
    } else {
        TakenUp::Afresh
    };
    let brings_samples = reading.flag()?;
    let sustain = reading.flag()?;
    let controls = read_controls(reading)?;
    let count = usize::try_from(reading.u32()?).map_err(|_| NotAMessage)?;
    let places = reading.take(count.checked_mul(4).ok_or(NotAMessage)?)?;
    let mut places = Reading(places);
    let played = (0..count).map(|_| places.u32()).collect::<Result<_, _>>()?;
    let text = std::mem::take(&mut reading.0);
    Ok(Sound {
        taken_up,
        patch: serde_json::from_slice(text).map_err(|_| NotAMessage)?,
        played,
        brings_samples,
        controls,
        sustain,
    })
}

/// Every field by name, here and below: one added to what is written must be added to the wire.
fn write_controls(form: &mut Form, controls: &LiveControls) {
    let LiveControls {
        bend,
        bend_range_semitones,
        gain,
        pan,
        tempo_bpm,
        song_beat,
        filter,
        waveshaper,
        delay,
        inserts,
        performance_values,
    } = controls;
    form.f32s([*bend, *bend_range_semitones, *gain, *pan, *tempo_bpm]);
    form.f64(*song_beat);
    form.flag(performance_values.is_some());
    form.f32s(performance_values.unwrap_or_default());
    form.flag(filter.is_some());
    form.in_room(FILTER_BYTES, |form| {
        if let Some(filter) = filter {
            write_filter(form, filter);
        }
    });
    form.flag(waveshaper.is_some());
    form.in_room(INSERT_BYTES, |form| {
        if let Some(waveshaper) = waveshaper {
            write_waveshaper(form, waveshaper);
        }
    });
    form.flag(delay.is_some());
    form.in_room(INSERT_BYTES, |form| {
        if let Some(delay) = delay {
            write_delay(form, delay);
        }
    });
    form.u8(inserts.len() as u8);
    form.in_room(INSERT_LIMIT * (1 + INSERT_BYTES), |form| {
        // The page sends no controls of more inserts than a channel may have.
        for insert in inserts.iter().take(INSERT_LIMIT) {
            write_insert(form, insert);
        }
    });
}

fn read_controls(reading: &mut Reading<'_>) -> Result<LiveControls, NotAMessage> {
    let [bend, bend_range_semitones, gain, pan, tempo_bpm] = reading.f32s()?;
    let song_beat = reading.f64()?;
    let has_values = reading.flag()?;
    let values = reading.f32s()?;
    let has_filter = reading.flag()?;
    let mut filter = reading.in_room(FILTER_BYTES)?;
    let has_waveshaper = reading.flag()?;
    let mut waveshaper = reading.in_room(INSERT_BYTES)?;
    let has_delay = reading.flag()?;
    let mut delay = reading.in_room(INSERT_BYTES)?;
    let count = usize::from(reading.u8()?);
    let mut inserts = reading.in_room(INSERT_LIMIT * (1 + INSERT_BYTES))?;
    if count > INSERT_LIMIT {
        return Err(NotAMessage);
    }
    Ok(LiveControls {
        bend,
        bend_range_semitones,
        gain,
        pan,
        tempo_bpm,
        song_beat,
        filter: has_filter.then(|| read_filter(&mut filter)).transpose()?,
        waveshaper: has_waveshaper
            .then(|| read_waveshaper(&mut waveshaper))
            .transpose()?,
        delay: has_delay.then(|| read_delay(&mut delay)).transpose()?,
        inserts: (0..count)
            .map(|_| read_insert(&mut inserts))
            .collect::<Result<_, _>>()?,
        performance_values: has_values.then_some(values),
    })
}

const FILTER_BYTES: usize = 19;

fn write_filter(form: &mut Form, filter: &Filter) {
    let Filter {
        mode,
        cutoff_hz,
        envelope_amount,
        resonance,
        stages,
        key_tracking,
        key_tracking_ratio,
    } = filter;
    write_filter_mode(form, *mode);
    form.f32s([
        *cutoff_hz,
        *envelope_amount,
        *resonance,
        *key_tracking_ratio,
    ]);
    form.u8(*stages);
    form.flag(*key_tracking);
}

fn write_filter_mode(form: &mut Form, mode: FilterMode) {
    form.u8(match mode {
        FilterMode::LowPass => 0,
        FilterMode::HighPass => 1,
        FilterMode::BandPass => 2,
    });
}

fn read_filter_mode(reading: &mut Reading<'_>) -> Result<FilterMode, NotAMessage> {
    match reading.u8()? {
        0 => Ok(FilterMode::LowPass),
        1 => Ok(FilterMode::HighPass),
        2 => Ok(FilterMode::BandPass),
        _ => Err(NotAMessage),
    }
}

fn read_filter(reading: &mut Reading<'_>) -> Result<Filter, NotAMessage> {
    let mode = read_filter_mode(reading)?;
    let [cutoff_hz, envelope_amount, resonance, key_tracking_ratio] = reading.f32s()?;
    Ok(Filter {
        mode,
        cutoff_hz,
        envelope_amount,
        resonance,
        stages: reading.u8()?,
        key_tracking: reading.flag()?,
        key_tracking_ratio,
    })
}

fn write_waveshaper(form: &mut Form, waveshaper: &Waveshaper) {
    let Waveshaper {
        drive,
        contour,
        level,
    } = waveshaper;
    form.f32s([*drive, *contour, *level]);
}

fn read_waveshaper(reading: &mut Reading<'_>) -> Result<Waveshaper, NotAMessage> {
    let [drive, contour, level] = reading.f32s()?;
    Ok(Waveshaper {
        drive,
        contour,
        level,
    })
}

fn write_delay(form: &mut Form, delay: &Delay) {
    let Delay {
        time_seconds,
        feedback,
        mix,
        mode,
        beats_per_cycle,
        maximum_time_seconds,
        right_time_ratio,
        tail_seconds,
    } = delay;
    form.u8(match mode {
        DelayMode::Mono => 0,
        DelayMode::StereoCross => 1,
        DelayMode::PingPong => 2,
    });
    form.f32s([
        *time_seconds,
        *feedback,
        *mix,
        *right_time_ratio,
        *tail_seconds,
    ]);
    form.optional(*beats_per_cycle);
    form.optional(*maximum_time_seconds);
}

fn read_delay(reading: &mut Reading<'_>) -> Result<Delay, NotAMessage> {
    let mode = match reading.u8()? {
        0 => DelayMode::Mono,
        1 => DelayMode::StereoCross,
        2 => DelayMode::PingPong,
        _ => return Err(NotAMessage),
    };
    let [time_seconds, feedback, mix, right_time_ratio, tail_seconds] = reading.f32s()?;
    Ok(Delay {
        time_seconds,
        feedback,
        mix,
        mode,
        beats_per_cycle: reading.optional()?,
        maximum_time_seconds: reading.optional()?,
        right_time_ratio,
        tail_seconds,
    })
}

fn write_insert(form: &mut Form, insert: &InsertEffect) {
    form.u8(match insert {
        InsertEffect::Waveshaper(_) => 0,
        InsertEffect::Delay(_) => 1,
        InsertEffect::Bitcrush(_) => 2,
        InsertEffect::Equalizer(_) => 3,
        InsertEffect::Compressor(_) => 4,
        InsertEffect::Chorus(_) => 5,
        InsertEffect::Flanger(_) => 6,
        InsertEffect::Reverb(_) => 7,
    });
    form.in_room(INSERT_BYTES, |form| match insert {
        InsertEffect::Waveshaper(waveshaper) => write_waveshaper(form, waveshaper),
        InsertEffect::Delay(delay) => write_delay(form, delay),
        InsertEffect::Bitcrush(Bitcrush {
            bits,
            downsample,
            mix,
        }) => {
            form.u8(*bits);
            form.u8(*downsample);
            form.f32(*mix);
        }
        InsertEffect::Equalizer(Equalizer {
            low_gain_db,
            mid_gain_db,
            high_gain_db,
            mix,
        }) => form.f32s([*low_gain_db, *mid_gain_db, *high_gain_db, *mix]),
        InsertEffect::Compressor(Compressor {
            threshold_db,
            ratio,
            attack_seconds,
            release_seconds,
            makeup_gain_db,
            mix,
        }) => form.f32s([
            *threshold_db,
            *ratio,
            *attack_seconds,
            *release_seconds,
            *makeup_gain_db,
            *mix,
        ]),
        InsertEffect::Chorus(Chorus {
            rate_hz,
            depth_seconds,
            delay_seconds,
            feedback,
            mix,
        })
        | InsertEffect::Flanger(Flanger {
            rate_hz,
            depth_seconds,
            delay_seconds,
            feedback,
            mix,
        }) => form.f32s([*rate_hz, *depth_seconds, *delay_seconds, *feedback, *mix]),
        InsertEffect::Reverb(Reverb {
            room_size,
            damping,
            mix,
        }) => form.f32s([*room_size, *damping, *mix]),
    });
}

fn read_insert(reading: &mut Reading<'_>) -> Result<InsertEffect, NotAMessage> {
    let kind = reading.u8()?;
    let mut reading = reading.in_room(INSERT_BYTES)?;
    let reading = &mut reading;
    Ok(match kind {
        0 => InsertEffect::Waveshaper(read_waveshaper(reading)?),
        1 => InsertEffect::Delay(read_delay(reading)?),
        2 => InsertEffect::Bitcrush(Bitcrush {
            bits: reading.u8()?,
            downsample: reading.u8()?,
            mix: reading.f32()?,
        }),
        3 => {
            let [low_gain_db, mid_gain_db, high_gain_db, mix] = reading.f32s()?;
            InsertEffect::Equalizer(Equalizer {
                low_gain_db,
                mid_gain_db,
                high_gain_db,
                mix,
            })
        }
        4 => {
            let [
                threshold_db,
                ratio,
                attack_seconds,
                release_seconds,
                makeup_gain_db,
                mix,
            ] = reading.f32s()?;
            InsertEffect::Compressor(Compressor {
                threshold_db,
                ratio,
                attack_seconds,
                release_seconds,
                makeup_gain_db,
                mix,
            })
        }
        5 | 6 => {
            let [rate_hz, depth_seconds, delay_seconds, feedback, mix] = reading.f32s()?;
            if kind == 5 {
                InsertEffect::Chorus(Chorus {
                    rate_hz,
                    depth_seconds,
                    delay_seconds,
                    feedback,
                    mix,
                })
            } else {
                InsertEffect::Flanger(Flanger {
                    rate_hz,
                    depth_seconds,
                    delay_seconds,
                    feedback,
                    mix,
                })
            }
        }
        7 => {
            let [room_size, damping, mix] = reading.f32s()?;
            InsertEffect::Reverb(Reverb {
                room_size,
                damping,
                mix,
            })
        }
        _ => return Err(NotAMessage),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_insert() -> Vec<InsertEffect> {
        vec![
            InsertEffect::Waveshaper(Waveshaper {
                drive: 3.5,
                contour: -0.25,
                level: 0.75,
            }),
            InsertEffect::Delay(Delay {
                time_seconds: 0.3,
                feedback: 0.4,
                mix: 0.5,
                mode: DelayMode::PingPong,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: None,
                right_time_ratio: 1.5,
                tail_seconds: 2.5,
            }),
            InsertEffect::Bitcrush(Bitcrush {
                bits: 7,
                downsample: 9,
                mix: 0.1,
            }),
            InsertEffect::Equalizer(Equalizer {
                low_gain_db: 1.0,
                mid_gain_db: -2.0,
                high_gain_db: 3.0,
                mix: 0.2,
            }),
            InsertEffect::Compressor(Compressor {
                threshold_db: -20.0,
                ratio: 3.0,
                attack_seconds: 0.01,
                release_seconds: 0.2,
                makeup_gain_db: 4.0,
                mix: 0.3,
            }),
            InsertEffect::Chorus(Chorus {
                rate_hz: 0.5,
                depth_seconds: 0.002,
                delay_seconds: 0.02,
                feedback: 0.1,
                mix: 0.4,
            }),
            InsertEffect::Flanger(Flanger {
                rate_hz: 0.6,
                depth_seconds: 0.003,
                delay_seconds: 0.004,
                feedback: 0.2,
                mix: 0.5,
            }),
            InsertEffect::Reverb(Reverb {
                room_size: 0.7,
                damping: 0.8,
                mix: 0.6,
            }),
        ]
    }

    fn controls(inserts: Vec<InsertEffect>) -> LiveControls {
        LiveControls {
            bend: -0.5,
            bend_range_semitones: 12.0,
            gain: 0.625,
            pan: 0.25,
            tempo_bpm: 131.5,
            song_beat: 1_234.567_890_123,
            filter: Some(Filter {
                mode: FilterMode::BandPass,
                cutoff_hz: 1_234.5,
                envelope_amount: 2.0,
                resonance: 0.3,
                stages: 3,
                key_tracking: true,
                key_tracking_ratio: 0.5,
            }),
            waveshaper: Some(Waveshaper::default()),
            delay: Some(Delay {
                mode: DelayMode::StereoCross,
                maximum_time_seconds: Some(1.5),
                ..Delay::default()
            }),
            inserts,
            performance_values: Some([0.1, 0.2, 0.3, 0.4, 0.5]),
        }
    }

    #[track_caller]
    fn round_trip(message: &Message) -> usize {
        let bytes = encode(message);
        assert_eq!(decode(&bytes).as_ref(), Ok(message));
        for cut in 0..bytes.len().min(400) {
            assert_eq!(decode(&bytes[..cut]), Err(NotAMessage), "cut at {cut}");
        }
        bytes.len()
    }

    #[test]
    fn every_message_is_read_as_it_was_written() {
        for note in [
            Note::On {
                pitch: 61,
                velocity: 99,
            },
            Note::Off { pitch: 127 },
            Note::Panic,
            Note::ReleaseSustained { pitch: 3 },
        ] {
            assert_eq!(round_trip(&Message::Note(note)), 4);
        }
        for sustain in [true, false] {
            round_trip(&Message::Sustain(sustain));
        }
        round_trip(&Message::PerformanceValues([0.0, 0.25, 0.5, 0.75, 1.0]));
        for name in evil_synth::PRESET_NAMES {
            let patch = evil_synth::preset(name).unwrap();
            let message = Message::Sound(Box::new(Sound {
                taken_up: TakenUp::Afresh,
                controls: LiveControls::for_patch(&patch),
                patch,
                played: vec![0, 1, 0],
                brings_samples: true,
                sustain: true,
            }));
            let bytes = encode(&message);
            assert_eq!(decode(&bytes), Ok(message), "{name}");
        }
    }

    #[test]
    fn the_controls_cross_whole_in_one_room_whatever_they_hold() {
        let bare = LiveControls {
            filter: None,
            waveshaper: None,
            delay: None,
            performance_values: None,
            ..controls(Vec::new())
        };
        let room = round_trip(&Message::Controls(Box::new(bare)));
        for inserts in every_insert().chunks(INSERT_LIMIT) {
            let message = Message::Controls(Box::new(controls(inserts.to_vec())));
            assert_eq!(round_trip(&message), room);
        }
    }

    #[test]
    fn what_is_not_a_message_is_refused() {
        for bytes in [
            &[][..],
            &[0],
            &[99, 1, 2],
            &[tag::NOTE, 9, 0, 0],
            &[tag::SUSTAIN, 2],
            &[tag::SUSTAIN, 1, 0],
        ] {
            assert_eq!(decode(bytes), Err(NotAMessage), "{bytes:?}");
        }
    }
}
