//! What the page posts for the pads, and the repeats the worklet reports back. A kit's settings
//! cross whole in one room, since they are small and the last of them is all that counts; its
//! samples cross beside them, only the ones the worklet does not hold yet.

use evil_beats::{
    BUS_COUNT, DrumBus, DrumFilter, DrumPad, KitPad, PAD_COUNT, PadInput, SampleDirection,
};
use evil_synth::{Envelope, FilterMode, SampleData};

use super::{Form, NotAMessage, Reading, TakenUp};
use crate::BLOCK_FRAMES;

/// One pad, its samples and its name aside.
#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    pub settings: KitPad,
    /// Which of `Kit::plays` each channel is; a pad of one channel has no right.
    pub left: u32,
    pub right: Option<u32>,
}

/// All that the pads sound with.
#[derive(Clone, Debug, PartialEq)]
pub struct Kit {
    pub taken_up: TakenUp,
    /// What the context runs at, which the machine is heard at.
    pub sample_rate: u32,
    pub gain: f32,
    pub buses: [DrumBus; BUS_COUNT],
    pub pads: [Option<Pad>; PAD_COUNT],
    /// The distinct samples the kit plays, each by its place among those the worklet holds and,
    /// after them, those beside this message.
    pub plays: Vec<u32>,
}

/// The most distinct samples a kit plays: two channels of every pad.
const MOST_SAMPLES: usize = 2 * PAD_COUNT;
const FILTER_BYTES: usize = 10;
const PAD_BYTES: usize = 92;
const BUS_BYTES: usize = 2 + FILTER_BYTES + 8;

pub(super) fn write_input(form: &mut Form, input: PadInput, take: u32) {
    let PadInput {
        held,
        velocity,
        repeat,
        tempo,
    } = input;
    form.u32(u32::from(held));
    form.u8(velocity);
    // No rate is no repeats: the machine has none of that number.
    form.u8(repeat.unwrap_or_default());
    form.f32(tempo);
    form.u32(take);
}

pub(super) fn read_input(reading: &mut Reading<'_>) -> Result<(PadInput, u32), NotAMessage> {
    let input = PadInput {
        held: u16::try_from(reading.u32()?).map_err(|_| NotAMessage)?,
        velocity: reading.u8()?,
        repeat: Some(reading.u8()?).filter(|repeat| *repeat != 0),
        tempo: reading.f32()?,
    };
    Ok((input, reading.u32()?))
}

pub(super) fn write_kit(form: &mut Form, kit: &Kit) {
    let Kit {
        taken_up,
        sample_rate,
        gain,
        buses,
        pads,
        plays,
    } = kit;
    form.flag(*taken_up == TakenUp::ByLaterNotes);
    form.u32(*sample_rate);
    form.f32(*gain);
    for bus in buses {
        form.in_room(BUS_BYTES, |form| write_bus(form, bus));
    }
    for pad in pads {
        form.flag(pad.is_some());
        form.in_room(PAD_BYTES, |form| {
            if let Some(pad) = pad {
                write_pad(form, pad);
            }
        });
    }
    form.u8(plays.len() as u8);
    form.in_room(MOST_SAMPLES * 4, |form| {
        for place in plays {
            form.u32(*place);
        }
    });
}

pub(super) fn read_kit(reading: &mut Reading<'_>) -> Result<Kit, NotAMessage> {
    let taken_up = if reading.flag()? {
        TakenUp::ByLaterNotes
    } else {
        TakenUp::Afresh
    };
    let sample_rate = reading.u32()?;
    let gain = reading.f32()?;
    let mut buses = [DrumBus::default(); BUS_COUNT];
    for bus in &mut buses {
        *bus = read_bus(&mut reading.in_room(BUS_BYTES)?)?;
    }
    let mut pads = [const { None }; PAD_COUNT];
    for pad in &mut pads {
        let is_there = reading.flag()?;
        let mut reading = reading.in_room(PAD_BYTES)?;
        *pad = is_there.then(|| read_pad(&mut reading)).transpose()?;
    }
    let count = usize::from(reading.u8()?);
    let mut places = reading.in_room(MOST_SAMPLES * 4)?;
    Ok(Kit {
        taken_up,
        sample_rate,
        gain,
        buses,
        pads,
        plays: (0..count).map(|_| places.u32()).collect::<Result<_, _>>()?,
    })
}

/// Every field by name, here and below: one added to a pad must be added to the wire.
fn write_pad(form: &mut Form, pad: &Pad) {
    let Pad {
        settings,
        left,
        right,
    } = pad;
    let KitPad {
        voice,
        pan,
        muted,
        gate_seconds,
        choke_group,
        bus_sends,
    } = settings;
    let DrumPad {
        name: _,
        samples: _,
        right_samples: _,
        sample_rate,
        gain,
        tuning_semitones,
        envelope:
            Envelope {
                attack_seconds,
                decay_seconds,
                sustain_level,
                release_seconds,
            },
        playback_start_frame,
        playback_end_frame,
        direction,
        loop_enabled,
        filter,
    } = voice;
    form.u32(*left);
    form.flag(right.is_some());
    form.u32(right.unwrap_or_default());
    form.u32(*sample_rate);
    form.f32s([
        *gain,
        *tuning_semitones,
        *attack_seconds,
        *decay_seconds,
        *sustain_level,
        *release_seconds,
    ]);
    // Each is a place in samples the page has counted, far fewer than this holds.
    form.u32(*playback_start_frame as u32);
    form.flag(playback_end_frame.is_some());
    form.u32(playback_end_frame.unwrap_or_default() as u32);
    form.flag(*direction == SampleDirection::Reverse);
    form.flag(*loop_enabled);
    write_filter(form, *filter);
    form.f32(*pan);
    form.flag(*muted);
    form.flag(gate_seconds.is_some());
    form.f64(gate_seconds.unwrap_or_default());
    form.u8(*choke_group);
    form.f32s(*bus_sends);
}

fn read_pad(reading: &mut Reading<'_>) -> Result<Pad, NotAMessage> {
    let left = reading.u32()?;
    let has_right = reading.flag()?;
    let right = reading.u32()?;
    let sample_rate = reading.u32()?;
    let [
        gain,
        tuning_semitones,
        attack_seconds,
        decay_seconds,
        sustain_level,
        release_seconds,
    ] = reading.f32s()?;
    let playback_start_frame = reading.u32()? as usize;
    let has_end = reading.flag()?;
    let end = reading.u32()? as usize;
    let direction = if reading.flag()? {
        SampleDirection::Reverse
    } else {
        SampleDirection::Forward
    };
    let voice = DrumPad {
        name: String::new(),
        samples: SampleData::default(),
        right_samples: None,
        sample_rate,
        gain,
        tuning_semitones,
        envelope: Envelope {
            attack_seconds,
            decay_seconds,
            sustain_level,
            release_seconds,
        },
        playback_start_frame,
        playback_end_frame: has_end.then_some(end),
        direction,
        loop_enabled: reading.flag()?,
        filter: read_filter(reading)?,
    };
    let pan = reading.f32()?;
    let muted = reading.flag()?;
    let has_gate = reading.flag()?;
    let gate_seconds = reading.f64()?;
    Ok(Pad {
        settings: KitPad {
            voice,
            pan,
            muted,
            gate_seconds: has_gate.then_some(gate_seconds),
            choke_group: reading.u8()?,
            bus_sends: reading.f32s()?,
        },
        left,
        right: has_right.then_some(right),
    })
}

fn write_bus(form: &mut Form, bus: &DrumBus) {
    let DrumBus {
        filter,
        gain,
        pan,
        muted,
    } = bus;
    write_filter(form, *filter);
    form.f32s([*gain, *pan]);
    form.flag(*muted);
}

fn read_bus(reading: &mut Reading<'_>) -> Result<DrumBus, NotAMessage> {
    let filter = read_filter(reading)?;
    let [gain, pan] = reading.f32s()?;
    Ok(DrumBus {
        filter,
        gain,
        pan,
        muted: reading.flag()?,
    })
}

fn write_filter(form: &mut Form, filter: Option<DrumFilter>) {
    form.flag(filter.is_some());
    form.in_room(FILTER_BYTES, |form| {
        if let Some(DrumFilter {
            mode,
            cutoff_hz,
            resonance,
            stages,
        }) = filter
        {
            super::write_filter_mode(form, mode);
            form.f32s([cutoff_hz, resonance]);
            form.u8(stages);
        }
    });
}

fn read_filter(reading: &mut Reading<'_>) -> Result<Option<DrumFilter>, NotAMessage> {
    let is_there = reading.flag()?;
    let mut reading = reading.in_room(FILTER_BYTES)?;
    if !is_there {
        return Ok(None);
    }
    let mode: FilterMode = super::read_filter_mode(&mut reading)?;
    let [cutoff_hz, resonance] = reading.f32s()?;
    Ok(Some(DrumFilter {
        mode,
        cutoff_hz,
        resonance,
        stages: reading.u8()?,
    }))
}

/// The pads whose held repeat was struck in one frame of a block, a bit each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repeat {
    pub frame: u8,
    pub velocity: u8,
    pub pads: u16,
}

const REPEAT_BYTES: usize = 4;

/// The repeats of one block as they are posted, in a room made once: the audio thread asks for
/// none as it plays.
pub struct RepeatsOfABlock {
    bytes: [u8; 4 + BLOCK_FRAMES * REPEAT_BYTES],
    count: usize,
}

impl Default for RepeatsOfABlock {
    fn default() -> Self {
        Self {
            bytes: [0; 4 + BLOCK_FRAMES * REPEAT_BYTES],
            count: 0,
        }
    }
}

impl RepeatsOfABlock {
    /// Begins a block whose strikes belong to the take numbered so.
    pub fn begin(&mut self, take: u32) {
        self.count = 0;
        self.bytes[..4].copy_from_slice(&take.to_le_bytes());
    }

    /// One frame of the block's, of which there are no more than its own.
    pub fn push(&mut self, repeat: Repeat) {
        let place = 4 + self.count * REPEAT_BYTES;
        if let Some(room) = self.bytes.get_mut(place..place + REPEAT_BYTES) {
            let [low, high] = repeat.pads.to_le_bytes();
            room.copy_from_slice(&[repeat.frame, repeat.velocity, low, high]);
            self.count += 1;
        }
    }

    /// What is posted: nothing for a block without a repeat.
    pub fn bytes(&self) -> &[u8] {
        match self.count {
            0 => &[],
            count => &self.bytes[..4 + count * REPEAT_BYTES],
        }
    }
}

/// The take the worklet knew of, and the repeats it struck.
pub fn read_repeats(bytes: &[u8]) -> Result<(u32, Vec<Repeat>), NotAMessage> {
    let mut reading = Reading(bytes);
    let take = reading.u32()?;
    let mut repeats = Vec::new();
    while !reading.0.is_empty() {
        let [frame, velocity, low, high] = reading.array()?;
        repeats.push(Repeat {
            frame,
            velocity,
            pads: u16::from_le_bytes([low, high]),
        });
    }
    Ok((take, repeats))
}

#[cfg(test)]
mod tests {
    use super::super::{Message, decode, encode};
    use super::*;

    fn full_pad(place: u32) -> Pad {
        Pad {
            settings: KitPad {
                voice: DrumPad {
                    name: String::new(),
                    samples: SampleData::default(),
                    right_samples: None,
                    sample_rate: 44_100,
                    gain: 0.625,
                    tuning_semitones: -7.5,
                    envelope: Envelope {
                        attack_seconds: 0.125,
                        decay_seconds: 0.25,
                        sustain_level: 0.5,
                        release_seconds: 0.75,
                    },
                    playback_start_frame: 12_345,
                    playback_end_frame: Some(2_880_000),
                    direction: SampleDirection::Reverse,
                    loop_enabled: true,
                    filter: Some(DrumFilter {
                        mode: FilterMode::BandPass,
                        cutoff_hz: 1_234.5,
                        resonance: 0.375,
                        stages: 3,
                    }),
                },
                pan: -0.25,
                muted: true,
                gate_seconds: Some(0.1),
                choke_group: 2,
                bus_sends: [0.1, 0.2, 0.3],
            },
            left: place,
            right: Some(place + 1),
        }
    }

    fn kit(pads: [Option<Pad>; PAD_COUNT], plays: Vec<u32>) -> Kit {
        Kit {
            taken_up: TakenUp::ByLaterNotes,
            sample_rate: 44_100,
            gain: 0.7,
            buses: std::array::from_fn(|index| DrumBus {
                filter: (index == 1).then(DrumFilter::default),
                gain: 0.25,
                pan: 0.5,
                muted: index == 2,
            }),
            pads,
            plays,
        }
    }

    #[test]
    fn a_kit_crosses_whole_in_one_room_whatever_it_holds() {
        let empty = kit([const { None }; PAD_COUNT], Vec::new());
        let full = kit(
            std::array::from_fn(|slot| Some(full_pad(slot as u32 * 2))),
            (0..MOST_SAMPLES as u32).collect(),
        );
        let lengths = [empty, full].map(|kit| {
            let message = Message::Kit(Box::new(kit));
            let bytes = encode(&message);
            assert_eq!(decode(&bytes).as_ref(), Ok(&message));
            for cut in 0..bytes.len() {
                assert_eq!(decode(&bytes[..cut]), Err(NotAMessage), "cut at {cut}");
            }
            bytes.len()
        });
        assert_eq!(lengths[0], lengths[1]);
    }

    #[test]
    fn what_is_played_crosses_whole() {
        for repeat in [None, Some(32)] {
            let input = PadInput {
                held: 0b1000_0000_0000_0101,
                velocity: 127,
                repeat,
                tempo: 133.25,
            };
            let message = Message::PadInput { input, take: 7 };
            assert_eq!(decode(&encode(&message)), Ok(message));
        }
        let message = Message::SilencePads;
        assert_eq!(decode(&encode(&message)), Ok(message));
    }

    #[test]
    fn the_repeats_of_a_block_are_read_as_they_were_struck() {
        let mut block = RepeatsOfABlock::default();
        block.begin(3);
        assert!(block.bytes().is_empty());
        let struck: Vec<_> = (0..BLOCK_FRAMES)
            .map(|frame| Repeat {
                frame: frame as u8,
                velocity: 90,
                pads: 0x8001,
            })
            .collect();
        for repeat in &struck {
            block.push(*repeat);
        }
        assert_eq!(read_repeats(block.bytes()), Ok((3, struck)));
        block.begin(4);
        assert!(block.bytes().is_empty());
        assert_eq!(read_repeats(&[1, 0, 0]), Err(NotAMessage));
        assert_eq!(read_repeats(&[1, 0, 0, 0, 5]), Err(NotAMessage));
    }
}
