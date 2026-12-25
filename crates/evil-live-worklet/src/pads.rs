//! The worklet's second instrument: the drum machine the desktop's pads play, heard at the rate
//! the browser's audio runs at.

use evil_beats::{DrumPad, KitPad, PadInput, PreparedPad, ResampledMachine};
use evil_synth::SampleData;

use crate::wire::{self, Kit, Repeat, RepeatsOfABlock, TakenUp};

/// What taking up a kit needs besides its samples, many times over: the machine with room for
/// every voice it may sound, and the settings of sixteen pads. A strike takes no room of its own,
/// since a voice lies in the machine's and shares its pad.
pub const ROOM_FOR_A_KIT_BYTES: usize = 256 * 1024;

pub struct Pads {
    machine: ResampledMachine,
    /// The distinct samples of the kit that plays, which the next may play again.
    samples: Vec<SampleData>,
    /// The page's take, as it last said.
    take: u32,
}

/// The kit's pads with their samples back, and the distinct ones they play; none where a sample
/// is missing.
fn whole(
    kit: &mut Kit,
    held: &[SampleData],
    beside: Vec<Vec<f32>>,
) -> Option<(
    [Option<PreparedPad>; evil_beats::PAD_COUNT],
    Vec<SampleData>,
)> {
    let brought: Vec<SampleData> = beside.into_iter().map(SampleData::from).collect();
    let plays: Vec<SampleData> = kit
        .plays
        .iter()
        .map(|place| {
            let place = usize::try_from(*place).ok()?;
            held.iter().chain(&brought).nth(place).cloned()
        })
        .collect::<Option<_>>()?;
    let played = |place: u32| plays.get(usize::try_from(place).ok()?).cloned();
    let mut pads = [const { None }; evil_beats::PAD_COUNT];
    for (pad, sent) in pads.iter_mut().zip(&mut kit.pads) {
        let Some(wire::Pad {
            settings,
            left,
            right,
        }) = sent.take()
        else {
            continue;
        };
        let right_samples = match right {
            Some(right) => Some(played(right)?),
            None => None,
        };
        *pad = Some(PreparedPad::of_a_checked_pad(KitPad {
            voice: DrumPad {
                samples: played(left)?,
                right_samples,
                ..settings.voice
            },
            ..settings
        }));
    }
    Some((pads, plays))
}

impl Pads {
    /// Takes up a kit the page has checked; false, with everything as it was, where its samples
    /// are not all here.
    pub fn take_up(pads: &mut Option<Self>, mut kit: Kit, beside: Vec<Vec<f32>>) -> bool {
        let held = pads.as_ref().map_or(&[][..], |pads| &pads.samples);
        let Some((prepared, samples)) = whole(&mut kit, held, beside) else {
            return false;
        };
        let known = pads
            .take()
            .filter(|pads| pads.machine.sample_rate() == kit.sample_rate);
        let mut taken = known.unwrap_or_else(|| Self {
            machine: ResampledMachine::new(kit.sample_rate),
            samples: Vec::new(),
            take: 0,
        });
        taken.samples = samples;
        let machine = taken.machine.machine();
        if kit.taken_up == TakenUp::Afresh {
            machine.stop();
        }
        for (slot, pad) in prepared.into_iter().enumerate() {
            machine.set_pad(slot, pad);
        }
        machine.set_buses(kit.buses);
        machine.set_gain(kit.gain);
        *pads = Some(taken);
        true
    }

    pub fn play(&mut self, input: PadInput, take: u32) {
        self.take = take;
        let PadInput {
            held,
            velocity,
            repeat,
            tempo,
        } = input;
        // The page's own controls give nothing the machine refuses.
        let _ = self
            .machine
            .machine()
            .set_input(held, velocity, repeat, tempo);
    }

    pub fn silence(&mut self) {
        self.machine.machine().stop();
    }

    /// Adds the next block to what the keyboard plays, and tells of its repeats.
    pub fn add_a_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        repeats: &mut RepeatsOfABlock,
    ) {
        repeats.begin(self.take);
        for (frame, (left, right)) in left.iter_mut().zip(right).enumerate() {
            let (heard, struck) = self.machine.next_frame_with_repeats();
            *left += heard[0];
            *right += heard[1];
            if struck != 0 {
                repeats.push(Repeat {
                    frame: frame as u8,
                    velocity: self.machine.machine().input_velocity(),
                    pads: struck,
                });
            }
        }
    }
}
