//! Sample-clocked pad playback and held-pad repeat, shared by audio frontends.
use std::sync::Arc;

use crate::{
    BUS_COUNT, DrumBus, DrumPad, Error, KitPad, PAD_COUNT,
    routing::{BusMixer, VoiceMix},
    voice::{PlaybackVoice, VOICE_LIMIT, allocate_voice},
};

#[derive(Clone)]
pub struct PreparedPad {
    pub(crate) voice: Arc<DrumPad>,
    pub(crate) pan: f32,
    pub(crate) muted: bool,
    pub(crate) gate_seconds: Option<f64>,
    pub(crate) choke_group: u8,
    pub(crate) bus_sends: [f32; BUS_COUNT],
}

impl PreparedPad {
    /// Shares the pad's samples, so that a pad dragged through many settings copies none.
    pub fn new(pad: &KitPad) -> Result<Self, Error> {
        pad.validate()?;
        Ok(Self::of_a_checked_pad(pad.clone()))
    }

    /// The same of a pad that has been validated where there was time for it: an audio thread has
    /// none to read every sample again.
    pub fn of_a_checked_pad(pad: KitPad) -> Self {
        Self {
            voice: Arc::new(pad.voice),
            pan: pad.pan,
            muted: pad.muted,
            gate_seconds: pad.gate_seconds,
            choke_group: pad.choke_group,
            bus_sends: pad.bus_sends,
        }
    }

    pub(crate) fn playback(
        &self,
        slot: usize,
        output_sample_rate: u32,
        velocity: u8,
        gate_override: Option<f64>,
    ) -> PlaybackVoice {
        PlaybackVoice::new(
            self.voice.clone(),
            slot,
            self.choke_group,
            output_sample_rate,
            velocity,
            gate_override.or(self.gate_seconds),
        )
    }
}

/// What plays the pads from one moment on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadInput {
    /// The pads held, a bit each: one that was not held before is struck.
    pub held: u16,
    /// Of what is struck, and of every repeat.
    pub velocity: u8,
    /// Held pads repeat this many times a whole note.
    pub repeat: Option<u8>,
    pub tempo: f32,
}

impl PadInput {
    /// The inputs that sound each of `strikes`, a slot and its velocity, in its order, and then
    /// leave `self`, after the input that was `last`. A pad struck while it is held is let go
    /// first, since the machine strikes only a pad it did not hold; an input that changes
    /// nothing is left out.
    pub fn after(
        self,
        mut last: Option<Self>,
        strikes: impl IntoIterator<Item = (usize, u8)>,
    ) -> Vec<Self> {
        let mut held = last.map_or(0, |last| last.held);
        let mut inputs = Vec::new();
        let mut then = |input: Self| {
            if last != Some(input) {
                inputs.push(input);
                last = Some(input);
            }
            input.held
        };
        for (slot, velocity) in strikes {
            let others = held & !(1 << slot);
            for now_held in [others, others | 1 << slot] {
                held = then(Self {
                    held: now_held,
                    velocity,
                    ..self
                });
            }
        }
        then(self);
        inputs
    }

    /// The seconds from one repeat of a held pad to the next: none without repeats.
    pub fn period_seconds(self) -> Option<f64> {
        self.repeat.map(|repeat| {
            (240.0 / f64::from(self.tempo) / f64::from(repeat))
                .max(1.0 / f64::from(DrumMachine::SAMPLE_RATE))
        })
    }
}

pub struct DrumMachine {
    pads: [Option<PreparedPad>; PAD_COUNT],
    voices: Vec<PlaybackVoice>,
    held: u16,
    velocity: u8,
    repeat: Option<u8>,
    tempo: f32,
    frame: u64,
    next_repeat: [f64; PAD_COUNT],
    gain: f32,
    buses: BusMixer,
}

impl Default for DrumMachine {
    fn default() -> Self {
        Self {
            pads: std::array::from_fn(|_| None),
            voices: Vec::with_capacity(VOICE_LIMIT),
            held: 0,
            velocity: 100,
            repeat: None,
            tempo: 120.0,
            frame: 0,
            next_repeat: [0.0; PAD_COUNT],
            gain: 0.8,
            buses: BusMixer::new([DrumBus::default(); BUS_COUNT]),
        }
    }
}

impl DrumMachine {
    pub const SAMPLE_RATE: u32 = 48_000;

    pub fn set_pad(&mut self, index: usize, pad: Option<PreparedPad>) {
        if index >= PAD_COUNT {
            return;
        }
        if pad.as_ref().is_none_or(|pad| pad.muted) {
            self.voices.retain(|voice| voice.slot != index);
        }
        self.pads[index] = pad;
    }

    pub fn set_gain(&mut self, gain: f32) {
        if gain.is_finite() {
            self.gain = gain.clamp(0.0, 1.0);
        }
    }

    pub fn set_buses(&mut self, buses: [DrumBus; BUS_COUNT]) {
        self.buses.set_buses(buses);
    }

    pub fn input_velocity(&self) -> u8 {
        self.velocity
    }

    pub fn stop(&mut self) {
        self.held = 0;
        self.voices.clear();
        self.buses.reset();
    }

    /// A rising held bit fires immediately; held pads repeat on the audio clock.
    pub fn set_input(
        &mut self,
        held: u16,
        velocity: u8,
        repeat: Option<u8>,
        tempo: f32,
    ) -> Result<(), Error> {
        if velocity == 0
            || velocity > 127
            || !tempo.is_finite()
            || tempo <= 0.0
            || repeat.is_some_and(|rate| ![1, 2, 4, 8, 16, 32].contains(&rate))
        {
            return Err(Error::InvalidKit("invalid pad performance controls".into()));
        }
        let changed = repeat != self.repeat || tempo != self.tempo;
        self.velocity = velocity;
        self.repeat = repeat;
        self.tempo = tempo;
        for slot in 0..PAD_COUNT {
            let bit = 1 << slot;
            let rising = held & bit != 0 && self.held & bit == 0;
            if rising {
                self.trigger(slot);
            }
            if rising || changed {
                self.next_repeat[slot] = self.frame as f64 + self.period();
            }
        }
        self.held = held;
        Ok(())
    }

    fn period(&self) -> f64 {
        (f64::from(Self::SAMPLE_RATE) * 240.0
            / f64::from(self.tempo)
            / f64::from(self.repeat.unwrap_or(1)))
        .max(1.0)
    }

    fn trigger(&mut self, slot: usize) {
        let Some(pad) = &self.pads[slot] else {
            return;
        };
        if pad.muted {
            return;
        }
        let voice = pad.playback(slot, Self::SAMPLE_RATE, self.velocity, None);
        allocate_voice(&mut self.voices, voice);
    }

    pub fn next_frame(&mut self) -> [f32; 2] {
        self.next_frame_with_repeats().0
    }

    /// Return the audio frame and a bitmask of hits fired by held-pad repeat.
    /// Direct rising-edge hits are excluded so frontends do not record them twice.
    pub fn next_frame_with_repeats(&mut self) -> ([f32; 2], u16) {
        let mut repeated = 0_u16;
        if self.repeat.is_some() {
            for slot in 0..PAD_COUNT {
                if self.held & (1 << slot) != 0 && self.frame as f64 >= self.next_repeat[slot] {
                    self.trigger(slot);
                    repeated |= 1 << slot;
                    self.next_repeat[slot] += self.period();
                }
            }
        }
        let mut voice_mix = VoiceMix::default();
        self.voices.retain(|voice| !voice.is_finished());
        for voice in &mut self.voices {
            if let Some(frame) = voice.next_frame()
                && let Some(pad) = &self.pads[voice.slot]
            {
                voice_mix.add(pad, frame);
            }
        }
        let output = self
            .buses
            .mix(voice_mix, self.gain, Self::SAMPLE_RATE)
            .map(f32::tanh);
        self.voices.retain(|voice| !voice.is_finished());
        self.frame = self.frame.wrapping_add(1);
        (output, repeated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DrumFilter, DrumPad};

    /// A strike is a rise the machine hears, in the order struck, whatever was held.
    #[test]
    fn each_strike_is_let_go_and_struck_again_and_what_is_held_comes_last() {
        let held = |held, velocity| PadInput {
            held,
            velocity,
            repeat: None,
            tempo: 120.0,
        };
        let inputs = held(0b01, 100).after(Some(held(0b01, 100)), [(0, 90), (1, 80)]);
        let heard: Vec<_> = inputs.iter().map(|now| (now.held, now.velocity)).collect();
        assert_eq!(
            heard,
            [(0, 90), (0b01, 90), (0b01, 80), (0b11, 80), (0b01, 100)]
        );
        assert!(held(1, 100).after(Some(held(1, 100)), []).is_empty());
    }

    #[test]
    fn a_change_of_a_pads_settings_copies_none_of_its_samples() {
        let mut pad = KitPad::new(DrumPad::new_stereo(vec![0.5; 64], vec![0.25; 64], 48_000));
        for step in 0..4 {
            pad.voice.tuning_semitones = step as f32;
            let prepared = PreparedPad::new(&pad).unwrap();
            assert!(prepared.voice.samples.is_shared_with(&pad.voice.samples));
            let [prepared, right] =
                [&prepared.voice, &pad.voice].map(|voice| voice.right_samples.clone().unwrap());
            assert!(prepared.is_shared_with(&right));
        }
    }

    /// What was struck keeps the tuning, the filter, the envelope and the trim it was struck with;
    /// only the gain, the balance and the sends are the pad's as it is now.
    #[test]
    fn a_voice_that_sounds_keeps_the_sound_it_was_struck_with() {
        let ramp: Vec<f32> = (0..400).map(|frame| frame as f32 / 800.0).collect();
        let struck = KitPad::new(DrumPad::new(ramp, 48_000));
        let play = |changed: Option<&KitPad>| {
            let mut machine = DrumMachine::default();
            machine.set_pad(0, Some(PreparedPad::new(&struck).unwrap()));
            machine.set_input(1, 127, None, 120.0).unwrap();
            let mut frames: Vec<_> = (0..100).map(|_| machine.next_frame()).collect();
            if let Some(changed) = changed {
                machine.set_pad(0, Some(PreparedPad::new(changed).unwrap()));
            }
            frames.extend((0..200).map(|_| machine.next_frame()));
            frames
        };
        let as_struck = play(None);
        let mut changed = struck.clone();
        changed.voice.tuning_semitones = 12.0;
        changed.voice.filter = Some(DrumFilter::default());
        changed.voice.envelope.attack_seconds = 1.0;
        changed.voice.playback_start_frame = 200;
        assert_eq!(play(Some(&changed)), as_struck);
        changed.voice.gain = 0.1;
        assert_ne!(play(Some(&changed)), as_struck);
    }

    fn machine() -> DrumMachine {
        let mut machine = DrumMachine::default();
        let mut pad = KitPad::new(DrumPad::new(vec![1.0], 48_000));
        pad.voice.envelope.release_seconds = 0.0;
        pad.pan = -1.0;
        machine.set_pad(0, Some(PreparedPad::new(&pad).unwrap()));
        machine
    }

    #[test]
    fn repeat_uses_sample_clock_and_release_stops_new_hits() {
        let mut machine = machine();
        machine.set_input(1, 127, Some(16), 120.0).unwrap();
        let onsets: Vec<_> = (0..12001)
            .filter(|_| machine.next_frame()[0] > 0.0)
            .collect();
        assert_eq!(onsets, vec![0, 6000, 12000]);
        machine.set_input(0, 127, Some(16), 120.0).unwrap();
        assert!((0..12000).all(|_| machine.next_frame() == [0.0; 2]));
    }

    #[test]
    fn repeat_frames_report_only_automatic_retrigger_bits() {
        let mut machine = machine();
        machine.set_input(1, 127, Some(16), 120.0).unwrap();
        let repeated: Vec<_> = (0..12_001)
            .filter(|_| machine.next_frame_with_repeats().1 == 1)
            .collect();
        assert_eq!(repeated, [6_000, 12_000]);
    }

    #[test]
    fn input_updates_do_not_retrigger_and_panic_clears_every_voice() {
        let mut machine = machine();
        machine.set_input(1, 127, None, 120.0).unwrap();
        let first = machine.next_frame();
        assert!(first[0] > 0.0 && first[1].abs() < 1e-6);
        machine.set_input(1, 100, None, 130.0).unwrap();
        assert_eq!(machine.next_frame(), [0.0; 2]);
        machine.stop();
        assert!((0..100).all(|_| machine.next_frame() == [0.0; 2]));
    }

    #[test]
    fn gated_pad_resampling_pan_and_mute_reach_the_live_output() {
        let mut pad = KitPad::new(DrumPad::new(vec![0.5; 8_000], 8_000));
        pad.gate_seconds = Some(0.01);
        pad.voice.envelope.release_seconds = 0.01;
        pad.pan = 1.0;
        let mut machine = DrumMachine::default();
        machine.set_pad(0, Some(PreparedPad::new(&pad).unwrap()));
        machine.set_input(1, 127, None, 120.0).unwrap();
        for _ in 0..480 {
            let frame = machine.next_frame();
            assert!(frame[0].abs() < 1e-6 && frame[1] > 0.1);
        }
        for _ in 0..500 {
            machine.next_frame();
        }
        assert_eq!(machine.next_frame(), [0.0; 2]);
        machine.set_input(0, 127, None, 120.0).unwrap();
        machine.set_input(1, 127, Some(32), 120.0).unwrap();
        assert!(machine.next_frame()[1] > 0.0);
        pad.muted = true;
        machine.set_pad(0, Some(PreparedPad::new(&pad).unwrap()));
        assert!((0..6_000).all(|_| machine.next_frame() == [0.0; 2]));
    }

    #[test]
    fn bus_gain_updates_preserve_filter_tails_and_stop_resets_them() {
        let mut machine = DrumMachine::default();
        machine.set_gain(1.0);
        let mut pad = KitPad::new(DrumPad::new(vec![1.0], 48_000));
        pad.voice.envelope.release_seconds = 0.0;
        pad.pan = -1.0;
        pad.bus_sends[0] = 1.0;
        machine.set_pad(0, Some(PreparedPad::new(&pad).unwrap()));
        let mut buses = [DrumBus::default(); BUS_COUNT];
        buses[0].filter = Some(crate::DrumFilter {
            cutoff_hz: 1_000.0,
            ..crate::DrumFilter::default()
        });
        buses[0].pan = 1.0;
        machine.set_buses(buses);
        machine.set_input(1, 127, None, 120.0).unwrap();
        assert!(machine.next_frame()[1] > 0.0);

        buses[0].gain = 0.0;
        machine.set_buses(buses);
        assert_eq!(machine.next_frame()[1], 0.0);
        buses[0].gain = 1.0;
        machine.set_buses(buses);
        assert!(machine.next_frame()[1] > 0.0);
        machine.stop();
        assert_eq!(machine.next_frame(), [0.0; 2]);
    }

    #[test]
    fn live_gain_updates_reach_an_active_voice_without_retriggering() {
        let mut machine = DrumMachine::default();
        machine.set_gain(1.0);
        let mut pad = KitPad::new(DrumPad::new(vec![1.0; 16], 48_000));
        pad.voice.gain = 0.5;
        pad.voice.envelope.release_seconds = 0.0;
        pad.pan = -1.0;
        machine.set_pad(0, Some(PreparedPad::new(&pad).unwrap()));
        machine.set_input(1, 127, None, 120.0).unwrap();
        assert!((machine.next_frame()[0] - 0.5_f32.tanh()).abs() < 1e-6);

        pad.voice.gain = 1.0;
        machine.set_pad(0, Some(PreparedPad::new(&pad).unwrap()));
        assert!((machine.next_frame()[0] - 1.0_f32.tanh()).abs() < 1e-6);
    }

    #[test]
    fn live_chokes_and_steals_voices_with_the_shared_limit() {
        let mut machine = machine();
        for _ in 0..VOICE_LIMIT + 1 {
            machine.set_input(1, 127, None, 120.0).unwrap();
            machine.set_input(0, 127, None, 120.0).unwrap();
        }
        machine.set_input(1, 127, None, 120.0).unwrap();
        let expected = (VOICE_LIMIT as f32 * 0.8 * 0.8).tanh();
        assert!((machine.next_frame()[0] - expected).abs() < 1e-6);

        let mut choked = DrumMachine::default();
        choked.set_gain(1.0);
        for slot in 0..2 {
            let mut pad = KitPad::new(DrumPad::new(vec![1.0; 16], 48_000));
            pad.voice.gain = 1.0;
            pad.voice.envelope.release_seconds = 0.0;
            pad.pan = -1.0;
            pad.choke_group = 1;
            choked.set_pad(slot, Some(PreparedPad::new(&pad).unwrap()));
        }
        choked.set_input(1, 127, None, 120.0).unwrap();
        assert!(choked.next_frame()[0] > 0.5);
        choked.set_input(2, 64, None, 120.0).unwrap();
        let expected = (64.0 / 127.0_f32).tanh();
        assert!((choked.next_frame()[0] - expected).abs() < 1e-6);
    }
}
