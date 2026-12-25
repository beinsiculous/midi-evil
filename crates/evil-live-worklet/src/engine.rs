//! The worklet's work: the one synth and the one drum machine, played by the messages it is
//! given. It runs on the browser's audio thread, so it takes a sound's samples as they lie and
//! copies none of them, and it asks for the room a sound needs before it takes the sound up: one
//! there is no room for leaves what sounds as it was, where running out would end the worklet.

use evil_synth::{LiveSynth, SampleData};

use crate::BLOCK_FRAMES;
use crate::cost::NOTES_WITH_NO_LIMIT;
use crate::pads::{Pads, ROOM_FOR_A_KIT_BYTES};
use crate::rate;
use crate::samples;
use crate::wire::{self, Kit, Message, Note, RepeatsOfABlock, Sound, TakenUp};

/// What taking up a patch needs besides its samples: the synth's delay line and its inserts'
/// lines, at the highest rate a patch has, and the voices.
const ROOM_FOR_A_SYNTH_BYTES: usize = 16 * 1_048_576;
/// A patch read from its text takes more room than the text.
const ROOM_FOR_A_BYTE_OF_TEXT: usize = 8;
/// The synth keeps the patch, and every note that sounds a copy of it without its samples.
const COPIES_OF_A_PATCH: usize = 1 + NOTES_WITH_NO_LIMIT as usize;

const NO_ROOM: &str = "the browser has no more memory for this sound";
const UNREADABLE: &str = "its audio worklet could not read what the page sent";

pub struct Engine {
    synth: Option<LiveSynth>,
    pads: Option<Pads>,
    /// The distinct samples of the last patch that brought any, which a later one may play again.
    samples: Vec<SampleData>,
    /// The message being written in, and the samples beside it.
    message: Vec<u8>,
    beside: Vec<Vec<f32>>,
    left: [f32; BLOCK_FRAMES],
    right: [f32; BLOCK_FRAMES],
    repeats: RepeatsOfABlock,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            synth: None,
            pads: None,
            samples: Vec::new(),
            message: Vec::new(),
            beside: Vec::new(),
            left: [0.0; BLOCK_FRAMES],
            right: [0.0; BLOCK_FRAMES],
            repeats: RepeatsOfABlock::default(),
        }
    }
}

/// Room for `count` values, or none where the browser gives no more memory.
fn room<Value: Clone + Default>(count: usize) -> Option<Vec<Value>> {
    let mut room = Vec::new();
    room.try_reserve_exact(count).ok()?;
    room.resize(count, Value::default());
    Some(room)
}

/// What a sound whose message has this many bytes takes at the most, its samples aside: a note
/// struck later asks for no room, and running out would end the worklet.
fn room_for_a_sound(message_bytes: usize) -> usize {
    message_bytes
        .saturating_mul(ROOM_FOR_A_BYTE_OF_TEXT * COPIES_OF_A_PATCH)
        .saturating_add(ROOM_FOR_A_SYNTH_BYTES)
}

/// Whether the browser gives this much more memory, which is let go again.
fn there_is_room_for(bytes: usize) -> bool {
    let mut room = Vec::<u8>::new();
    // Kept from an optimizer that would leave out an allocation nothing uses.
    std::hint::black_box(&mut room)
        .try_reserve_exact(bytes)
        .is_ok()
}

impl Engine {
    /// Room for the next message's bytes, letting go of whatever was written before and not taken.
    pub fn message_room(&mut self, bytes: usize) -> Option<&mut [u8]> {
        self.beside.clear();
        self.message = Vec::new();
        self.message = room(bytes)?;
        Some(&mut self.message)
    }

    /// Room for the next sample beside the message. One there is no room for takes the others
    /// with it, so the message then brings none and is refused.
    pub fn sample_room(&mut self, samples: usize) -> Option<&mut [f32]> {
        match room(samples) {
            Some(room) => {
                self.beside.push(room);
                self.beside.last_mut().map(Vec::as_mut_slice)
            }
            None => {
                self.beside = Vec::new();
                None
            }
        }
    }

    /// Takes up the message written in, or says why a sound is not taken.
    pub fn take(&mut self) -> Result<(), String> {
        let bytes = std::mem::take(&mut self.message);
        let beside = std::mem::take(&mut self.beside);
        // No message is empty: this one was not given its room.
        if bytes.is_empty() {
            return Err(NO_ROOM.to_owned());
        }
        let needed = if wire::is_a_sound(&bytes) {
            room_for_a_sound(bytes.len())
        } else if wire::is_a_kit(&bytes) {
            ROOM_FOR_A_KIT_BYTES
        } else {
            0
        };
        if needed > 0 && !there_is_room_for(needed) {
            return Err(NO_ROOM.to_owned());
        }
        let message = wire::decode(&bytes).map_err(|_| UNREADABLE)?;
        drop(bytes);
        let message = match message {
            Message::Sound(sound) => return self.take_up(*sound, beside),
            Message::Kit(kit) => return self.take_up_a_kit(*kit, beside),
            Message::PadInput { input, take } => {
                if let Some(pads) = &mut self.pads {
                    pads.play(input, take);
                }
                return Ok(());
            }
            Message::SilencePads => {
                if let Some(pads) = &mut self.pads {
                    pads.silence();
                }
                return Ok(());
            }
            of_the_keyboard => of_the_keyboard,
        };
        let Some(synth) = &mut self.synth else {
            return Ok(());
        };
        match message {
            // The page has asked the same of each of these before it sent it.
            Message::Note(Note::On { pitch, velocity }) => {
                let _ = synth.note_on(pitch, velocity);
            }
            Message::Note(Note::Off { pitch }) => synth.note_off(pitch),
            Message::Note(Note::Panic) => synth.all_notes_off(),
            Message::Note(Note::ReleaseSustained { pitch }) => synth.release_sustained(pitch),
            Message::Sustain(sustain) => synth.set_sustain(sustain),
            Message::PerformanceValues(values) => {
                let _ = synth.set_performance_values(values);
            }
            Message::Controls(controls) => {
                let _ = synth.set_controls(*controls);
            }
            Message::Sound(_)
            | Message::Kit(_)
            | Message::PadInput { .. }
            | Message::SilencePads => {}
        }
        Ok(())
    }

    fn take_up(&mut self, sound: Sound, beside: Vec<Vec<f32>>) -> Result<(), String> {
        let Sound {
            taken_up,
            mut patch,
            played,
            brings_samples,
            controls,
            sustain,
        } = sound;
        let brought: Option<Vec<SampleData>> =
            brings_samples.then(|| beside.into_iter().map(SampleData::from).collect());
        if !samples::put_back(
            &mut patch,
            brought.as_deref().unwrap_or(&self.samples),
            &played,
        ) {
            return Err(NO_ROOM.to_owned());
        }
        match (&mut self.synth, taken_up) {
            (Some(synth), TakenUp::ByLaterNotes) => {
                controls
                    .validate(patch.sample_rate)
                    .and_then(|()| synth.set_patch(patch))
                    .and_then(|()| synth.set_controls(controls))
                    .map_err(|error| error.to_string())?;
                synth.set_sustain(sustain);
            }
            _ => {
                let mut synth = LiveSynth::new(patch).map_err(|error| error.to_string())?;
                synth
                    .set_controls(controls)
                    .map_err(|error| error.to_string())?;
                synth.set_sustain(sustain);
                self.synth = Some(synth);
            }
        }
        if let Some(brought) = brought {
            self.samples = brought;
        }
        Ok(())
    }

    fn take_up_a_kit(&mut self, kit: Kit, beside: Vec<Vec<f32>>) -> Result<(), String> {
        if !rate::is_playable(kit.sample_rate) {
            return Err(UNREADABLE.to_owned());
        }
        if Pads::take_up(&mut self.pads, kit, beside) {
            Ok(())
        } else {
            Err(NO_ROOM.to_owned())
        }
    }

    /// Plays the next block, which `left` and `right` then hold: silence before the first sound.
    pub fn render(&mut self) {
        match &mut self.synth {
            Some(synth) => {
                for (left, right) in self.left.iter_mut().zip(&mut self.right) {
                    [*left, *right] = synth.next_frame();
                }
            }
            None => {
                self.left = [0.0; BLOCK_FRAMES];
                self.right = [0.0; BLOCK_FRAMES];
            }
        }
        if let Some(pads) = &mut self.pads {
            pads.add_a_block(&mut self.left, &mut self.right, &mut self.repeats);
        }
    }

    /// The pads' repeats in that block, as `wire::read_repeats` reads them; empty for none.
    pub fn repeats(&self) -> &[u8] {
        self.repeats.bytes()
    }

    pub fn left(&self) -> &[f32; BLOCK_FRAMES] {
        &self.left
    }

    pub fn right(&self) -> &[f32; BLOCK_FRAMES] {
        &self.right
    }
}

#[cfg(test)]
mod tests {
    use evil_synth::{LiveControls, Oscillator, Patch, SampleOscillator, SampleZone, Waveform};

    use super::*;

    fn message_bytes(patch: Patch) -> usize {
        wire::encode(&Message::Sound(Box::new(Sound {
            taken_up: TakenUp::Afresh,
            controls: LiveControls::for_patch(&patch),
            patch,
            played: Vec::new(),
            brings_samples: true,
            sustain: false,
        })))
        .len()
    }

    fn sampled(sample: SampleOscillator, sample_zones: Vec<SampleZone>) -> Patch {
        Patch {
            oscillators: vec![Oscillator {
                waveform: Waveform::Sample,
                sample: Some(sample),
                sample_zones,
                ..Oscillator::default()
            }],
            ..Patch::default()
        }
    }

    #[test]
    fn a_sound_is_given_room_for_a_copy_of_its_patch_in_every_note_at_once() {
        const NOTES_AND_THE_SYNTH: usize = 33;
        let name = "N".repeat(1_000_000);
        let named = sampled(
            SampleOscillator {
                name: name.clone(),
                ..SampleOscillator::default()
            },
            Vec::new(),
        );
        assert!(room_for_a_sound(message_bytes(named)) >= name.len() * NOTES_AND_THE_SYNTH);
        let zone = SampleZone::new(
            0,
            127,
            SampleOscillator {
                name: String::new(),
                ..SampleOscillator::default()
            },
        );
        let zones = vec![zone; 10_000];
        let zones_take = size_of_val(zones.as_slice());
        let zoned = sampled(SampleOscillator::default(), zones);
        assert!(room_for_a_sound(message_bytes(zoned)) >= zones_take * NOTES_AND_THE_SYNTH);
    }

    #[test]
    fn the_room_for_a_message_of_any_length_is_a_number() {
        assert_eq!(room_for_a_sound(usize::MAX), usize::MAX);
    }
}
