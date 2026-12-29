//! Bounded, sample-by-sample synthesis for the performance keyboard.
use crate::delay::{stereo_delay_frame_counts, stereo_delay_input};
use crate::effects::InsertProcessor;
use crate::performance::{
    PERFORMANCE_SOURCE_COUNT, PerformanceRoute, VoicePerformanceBase, apply_to_insert_effects,
    validate_values,
};
use crate::polyphony::{oldest_voice_to_steal, release_frame_count};
use crate::render::{DcBlocker, ModulationState};
use crate::voice::{VoiceControls, VoiceState, glide_offset_semitones};
use crate::{
    Delay, Error, Filter, INSERT_LIMIT, InsertEffect, Patch, VoiceMode, Waveform, Waveshaper,
};

#[derive(Clone, Debug, PartialEq)]
pub struct LiveControls {
    pub bend: f32,
    pub bend_range_semitones: f32,
    pub gain: f32,
    pub pan: f32,
    pub tempo_bpm: f32,
    /// Sequencer position in quarter-note beats at the most recent controls update.
    pub song_beat: f64,
    pub filter: Option<Filter>,
    pub waveshaper: Option<Waveshaper>,
    pub delay: Option<Delay>,
    pub inserts: Vec<InsertEffect>,
    pub performance_values: Option<[f32; PERFORMANCE_SOURCE_COUNT]>,
}

impl LiveControls {
    pub fn for_patch(patch: &Patch) -> Self {
        Self {
            bend: 0.0,
            bend_range_semitones: patch.pitch_bend_range_semitones,
            gain: 0.8,
            pan: 0.0,
            tempo_bpm: 120.0,
            song_beat: 0.0,
            filter: patch.filter.clone(),
            waveshaper: patch.waveshaper.clone(),
            delay: patch.delay.clone(),
            inserts: Vec::new(),
            performance_values: patch.performance.as_ref().map(|patchbay| patchbay.values),
        }
    }

    /// Whether [`LiveSynth::set_controls`] takes these for a patch at `sample_rate`, asked where
    /// no synth is at hand: a page asks before it sends them to one on another thread.
    pub fn validate(&self, sample_rate: u32) -> Result<(), Error> {
        self.validate_controls()?;
        self.validate_inserts_of_the_patch(sample_rate)
    }

    fn validate_controls(&self) -> Result<(), Error> {
        if !self.bend.is_finite()
            || !(-1.0..=1.0).contains(&self.bend)
            || !self.bend_range_semitones.is_finite()
            || self.bend_range_semitones <= 0.0
            || self.bend_range_semitones > 24.0
            || !self.gain.is_finite()
            || !(0.0..=1.0).contains(&self.gain)
            || !self.pan.is_finite()
            || !(-1.0..=1.0).contains(&self.pan)
            || !self.tempo_bpm.is_finite()
            || self.tempo_bpm <= 0.0
            || !self.song_beat.is_finite()
            || self.song_beat < 0.0
        {
            return Err(Error::InvalidPatch(
                "invalid live performance controls".to_owned(),
            ));
        }
        if self.inserts.len() > INSERT_LIMIT {
            return Err(Error::InvalidPatch(
                "a live channel supports at most four inserts".to_owned(),
            ));
        }
        for effect in &self.inserts {
            effect.validate()?;
        }
        if let Some(values) = &self.performance_values {
            validate_values(values)?;
        }
        Ok(())
    }

    /// The filter, waveshaper and delay, as the patch that carries them is validated, without
    /// that patch and its samples being copied.
    fn validate_inserts_of_the_patch(&self, sample_rate: u32) -> Result<(), Error> {
        Patch {
            sample_rate,
            filter: self.filter.clone(),
            waveshaper: self.waveshaper.clone(),
            delay: self.delay.clone(),
            ..Patch::default()
        }
        .validate()
    }
}

struct Voice {
    pitch: u8,
    glide_from_semitones: f32,
    /// The voice's frame at which its latest note began.
    glide_start_frame: u64,
    held: bool,
    base_scalars: VoicePerformanceBase,
    routes: Vec<PerformanceRoute>,
    patch: Patch,
    state: VoiceState,
    modulation: ModulationState,
    frame: u64,
    gate: Option<f32>,
    gate_frame: Option<u64>,
    release_end_frame: Option<u64>,
}

impl Voice {
    fn time(&self) -> f32 {
        self.frame as f32 / self.patch.sample_rate as f32
    }

    fn glide_elapsed_seconds(&self) -> f32 {
        (self.frame - self.glide_start_frame) as f32 / self.patch.sample_rate as f32
    }

    /// The pitch being heard, which a glide not yet over has still to bring to `pitch`.
    fn sounding_pitch(&self) -> f32 {
        f32::from(self.pitch)
            + glide_offset_semitones(
                &self.patch,
                self.glide_from_semitones,
                self.glide_elapsed_seconds(),
            )
    }

    /// Whether a note starting on this frame still follows on from this voice. A voice with no
    /// release is finished the moment its key lifts, yet it was heard up to that very frame.
    fn sounded_until_now(&self) -> bool {
        !self.finished() || self.gate_frame == Some(self.frame)
    }

    fn release(&mut self) {
        if self.gate.is_none() {
            self.gate = Some(self.time());
            self.gate_frame = Some(self.frame);
            self.release_end_frame = Some(
                self.frame
                    + release_frame_count(
                        self.patch.envelope.release_seconds,
                        self.patch.sample_rate,
                    ) as u64,
            );
        }
    }
    fn finished(&self) -> bool {
        if self.patch.polyphony.is_some() && self.patch.voice_mode == VoiceMode::Poly {
            return self
                .release_end_frame
                .is_some_and(|release_end| self.frame >= release_end);
        }
        self.gate
            .is_some_and(|gate| self.time() >= gate + self.patch.envelope.release_seconds)
    }
}

pub struct LiveSynth {
    patch: Patch,
    controls: LiveControls,
    performance_values: [f32; PERFORMANCE_SOURCE_COUNT],
    effective_waveshaper: Option<Waveshaper>,
    effective_delay: Option<Delay>,
    voices: Vec<Voice>,
    sustain: bool,
    delay_line: Vec<[f32; 2]>,
    delay_position: usize,
    insert_processors: Vec<InsertProcessor>,
    dc: [DcBlocker; 2],
    frame: u64,
    beat_anchor: f64,
    beat_anchor_frame: u64,
}

impl LiveSynth {
    pub fn new(patch: Patch) -> Result<Self, Error> {
        patch.validate_for_live()?;
        let polyphony = usize::from(patch.polyphony.unwrap_or(32));
        let controls = LiveControls::for_patch(&patch);
        let performance_values = patch.effective_performance_values();
        let routes = patch.effective_performance_routes();
        let (effective_waveshaper, effective_delay) = apply_to_insert_effects(
            controls.waveshaper.as_ref(),
            controls.delay.as_ref(),
            &routes,
            performance_values,
        );
        Ok(Self {
            controls,
            performance_values,
            effective_waveshaper,
            effective_delay,
            delay_line: vec![[0.0; 2]; patch.sample_rate as usize * 2 + 1],
            patch,
            voices: Vec::with_capacity(polyphony),
            sustain: false,
            delay_position: 0,
            insert_processors: Vec::new(),
            dc: [DcBlocker::default(), DcBlocker::default()],
            frame: 0,
            beat_anchor: 0.0,
            beat_anchor_frame: 0,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.patch.sample_rate
    }
    pub fn voice_count(&self) -> usize {
        self.voices.len()
    }

    fn current_beat(&self) -> f64 {
        let elapsed_frames = self.frame.wrapping_sub(self.beat_anchor_frame);
        self.beat_anchor
            + elapsed_frames as f64 * f64::from(self.controls.tempo_bpm)
                / (60.0 * f64::from(self.patch.sample_rate))
    }

    fn refresh_effective_inserts(&mut self) {
        let routes = self.patch.effective_performance_routes();
        let (waveshaper, delay) = apply_to_insert_effects(
            self.controls.waveshaper.as_ref(),
            self.controls.delay.as_ref(),
            &routes,
            self.performance_values,
        );
        self.effective_waveshaper = waveshaper;
        self.effective_delay = delay;
    }

    pub fn set_performance_values(
        &mut self,
        values: [f32; PERFORMANCE_SOURCE_COUNT],
    ) -> Result<(), Error> {
        validate_values(&values)?;
        self.performance_values = values;
        self.controls.performance_values = Some(values);
        self.refresh_effective_inserts();
        let sample_rate = self.patch.sample_rate;
        for voice in &mut self.voices {
            voice
                .base_scalars
                .apply(&voice.routes, values, &mut voice.patch);
            if let Some(gate_frame) = voice.gate_frame {
                voice.release_end_frame = Some(
                    gate_frame
                        + release_frame_count(voice.patch.envelope.release_seconds, sample_rate)
                            as u64,
                );
            }
        }
        Ok(())
    }

    /// Use an edited patch for subsequent notes, preserving held voices and tails.
    /// A sample-rate change requires a new audio source.
    pub fn set_patch(&mut self, patch: Patch) -> Result<(), Error> {
        patch.validate_for_live()?;
        if patch.sample_rate != self.sample_rate() {
            return Err(Error::InvalidPatch(
                "live sample rate cannot change".to_owned(),
            ));
        }
        let next_values = patch
            .performance
            .as_ref()
            .map(|patchbay| patchbay.values)
            .or(self.controls.performance_values)
            .unwrap_or(crate::performance::CENTERED_PERFORMANCE_VALUES);
        self.patch = patch;
        self.performance_values = next_values;
        self.refresh_effective_inserts();
        Ok(())
    }

    pub fn set_controls(&mut self, controls: LiveControls) -> Result<(), Error> {
        controls.validate_controls()?;
        let next_beat = if controls.song_beat != self.controls.song_beat {
            controls.song_beat
        } else {
            self.current_beat()
        };
        let next_performance_values = controls
            .performance_values
            .unwrap_or(self.performance_values);
        let filter_changed = controls.filter != self.controls.filter;
        let waveshaper_changed = controls.waveshaper != self.controls.waveshaper;
        let delay_changed = controls.delay != self.controls.delay;
        let performance_changed = next_performance_values != self.performance_values;
        if filter_changed || waveshaper_changed || delay_changed {
            controls.validate_inserts_of_the_patch(self.patch.sample_rate)?;
            self.patch.filter.clone_from(&controls.filter);
            self.patch.waveshaper.clone_from(&controls.waveshaper);
            self.patch.delay.clone_from(&controls.delay);
        }
        if filter_changed || performance_changed {
            self.performance_values = next_performance_values;
            for voice in &mut self.voices {
                if filter_changed {
                    voice.base_scalars.update_filter(pitched_filter(
                        controls.filter.clone(),
                        voice.pitch,
                        self.patch.sample_rate,
                    ));
                }
                voice
                    .base_scalars
                    .apply(&voice.routes, next_performance_values, &mut voice.patch);
                if let Some(gate_frame) = voice.gate_frame {
                    voice.release_end_frame = Some(
                        gate_frame
                            + release_frame_count(
                                voice.patch.envelope.release_seconds,
                                self.patch.sample_rate,
                            ) as u64,
                    );
                }
            }
        }
        if controls.delay.is_none() && self.controls.delay.is_some() {
            self.delay_line.fill([0.0; 2]);
        }
        for (index, effect) in controls.inserts.iter().enumerate() {
            if self.controls.inserts.get(index) != Some(effect) {
                let processor = InsertProcessor::new(effect, self.patch.sample_rate);
                if index < self.insert_processors.len() {
                    self.insert_processors[index] = processor;
                } else {
                    self.insert_processors.push(processor);
                }
            }
        }
        self.insert_processors.truncate(controls.inserts.len());
        self.beat_anchor = next_beat;
        self.beat_anchor_frame = self.frame;
        self.controls = controls;
        if waveshaper_changed || delay_changed || performance_changed {
            self.refresh_effective_inserts();
        }
        Ok(())
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8) -> Result<(), Error> {
        if pitch > 127 || velocity == 0 || velocity > 127 {
            return Err(Error::InvalidNote {
                index: 0,
                message: "pitch must be 0..127 and velocity 1..127".to_owned(),
            });
        }
        // A lone voice slides on from the pitch it had reached. A chord's notes each slide from the
        // note before.
        let glide_from_semitones = match self.patch.voice_mode {
            VoiceMode::Poly => self
                .voices
                .last()
                .filter(|voice| voice.sounded_until_now())
                .map_or(0.0, |voice| f32::from(voice.pitch) - f32::from(pitch)),
            VoiceMode::Mono | VoiceMode::Legato => self
                .voices
                .last()
                .filter(|voice| voice.sounded_until_now())
                .map_or(0.0, |voice| voice.sounding_pitch() - f32::from(pitch)),
        };
        if self.patch.polyphony.is_some() {
            self.voices.retain(Voice::sounded_until_now);
        }
        let mut patch = self.patch.clone();
        let velocity_gain = f32::from(velocity) / 127.0;
        patch.gain *= if patch.velocity_exponent == 1.0 {
            velocity_gain
        } else {
            velocity_gain.powf(patch.velocity_exponent)
        };
        patch.gain = (patch.gain
            * 2.0_f32.powf((60.0 - f32::from(pitch)) / 12.0 * patch.pitch_gain_per_octave))
        .min(1.0);
        if patch.accent_velocity_threshold > 0 && velocity >= patch.accent_velocity_threshold {
            patch.gain = (patch.gain * (1.0 + patch.accent_gain)).min(1.0);
        }
        if patch.pitch_tracking {
            let ratio = 2.0_f32.powf((f32::from(pitch) - 69.0) / 12.0);
            for oscillator in &mut patch.oscillators {
                if oscillator.waveform != Waveform::Noise {
                    // Live playing supports the entire MIDI keyboard, even for bright patches.
                    let limit = patch.sample_rate as f32 * 0.49;
                    oscillator.start_frequency_hz =
                        (oscillator.start_frequency_hz * ratio).min(limit);
                    oscillator.end_frequency_hz = (oscillator.end_frequency_hz * ratio).min(limit);
                }
            }
        }
        patch.filter = pitched_filter(patch.filter, pitch, patch.sample_rate);
        if patch.velocity_filter_octaves != 0.0
            && let Some(filter) = &mut patch.filter
        {
            filter.cutoff_hz = (filter.cutoff_hz
                * velocity_gain.powf(patch.velocity_filter_octaves))
            .min(patch.sample_rate as f32 * 0.49);
        }
        if patch.accent_velocity_threshold > 0
            && velocity >= patch.accent_velocity_threshold
            && let Some(filter) = &mut patch.filter
        {
            filter.cutoff_hz = (filter.cutoff_hz * 2.0_f32.powf(patch.accent_filter_octaves))
                .min(patch.sample_rate as f32 * 0.49);
        }
        let base_scalars = VoicePerformanceBase::from_patch(&patch);
        let routes = self.patch.effective_performance_routes().into_owned();
        base_scalars.apply(&routes, self.performance_values, &mut patch);
        match self.patch.voice_mode {
            VoiceMode::Poly => {
                self.voices.retain(|voice| voice.pitch != pitch);
                let limit = usize::from(self.patch.polyphony.unwrap_or(32));
                while self.voices.len() >= limit {
                    let oldest_release =
                        oldest_voice_to_steal(self.voices.iter().map(|voice| !voice.held));
                    self.voices.remove(oldest_release);
                }
            }
            VoiceMode::Mono => self.voices.clear(),
            VoiceMode::Legato => {
                if let Some(voice) = self
                    .voices
                    .last_mut()
                    .filter(|voice| voice.sounded_until_now())
                {
                    voice.pitch = pitch;
                    voice.glide_from_semitones = glide_from_semitones;
                    voice.glide_start_frame = voice.frame;
                    voice.held = true;
                    voice.base_scalars = base_scalars;
                    voice.routes = routes;
                    voice.patch = patch;
                    voice.state.select_note(&voice.patch, pitch);
                    voice.gate = None;
                    voice.gate_frame = None;
                    voice.release_end_frame = None;
                    return Ok(());
                }
                self.voices.clear();
            }
        }
        let modulation = ModulationState::at(
            &patch,
            self.frame as f64 / f64::from(patch.sample_rate),
            self.current_beat(),
        );
        self.voices.push(Voice {
            pitch,
            glide_from_semitones,
            glide_start_frame: 0,
            held: true,
            base_scalars,
            routes,
            state: VoiceState::new(&patch, pitch),
            modulation,
            patch,
            frame: 0,
            gate: None,
            gate_frame: None,
            release_end_frame: None,
        });
        Ok(())
    }

    pub fn note_off(&mut self, pitch: u8) {
        for voice in &mut self.voices {
            if voice.pitch == pitch {
                voice.held = false;
                if !self.sustain {
                    voice.release();
                }
            }
        }
    }

    pub fn set_sustain(&mut self, sustain: bool) {
        self.sustain = sustain;
        if !sustain {
            for voice in &mut self.voices {
                if !voice.held {
                    voice.release();
                }
            }
        }
    }

    /// Lets this pitch go if only the sustain still holds it. The sustain stays as it is, and so
    /// does every other pitch, and this one while its key is down.
    pub fn release_sustained(&mut self, pitch: u8) {
        for voice in &mut self.voices {
            if voice.pitch == pitch && !voice.held {
                voice.release();
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        self.voices.clear();
        self.sustain = false;
        self.delay_line.fill([0.0; 2]);
        self.insert_processors = self
            .controls
            .inserts
            .iter()
            .map(|effect| InsertProcessor::new(effect, self.patch.sample_rate))
            .collect();
        self.dc = [DcBlocker::default(), DcBlocker::default()];
    }

    pub fn next_frame(&mut self) -> [f32; 2] {
        self.voices.retain(|voice| !voice.finished());
        let stereo_voices = self.patch.has_stereo_sample()
            || self
                .voices
                .iter()
                .any(|voice| voice.patch.has_stereo_sample());
        let mut stereo = if stereo_voices {
            let mut sum = [0.0_f32; 2];
            for voice in &mut self.voices {
                let time = voice.time();
                let modulation = voice.modulation.next(
                    &voice.patch,
                    self.patch.sample_rate,
                    time,
                    voice.gate.unwrap_or(f32::INFINITY),
                    1.0,
                    self.controls.tempo_bpm / 60.0,
                );
                let frame = voice.state.sample_stereo(
                    &voice.patch,
                    time,
                    voice.gate.unwrap_or(f32::INFINITY),
                    VoiceControls {
                        modulation,
                        bend_semitones: self.controls.bend * self.controls.bend_range_semitones,
                        glide_from_semitones: voice.glide_from_semitones,
                        glide_elapsed_seconds: voice.glide_elapsed_seconds(),
                        pressure: 1.0,
                        expression: 1.0,
                    },
                );
                sum[0] += frame[0];
                sum[1] += frame[1];
                voice.frame += 1;
            }
            let pan = self.controls.pan;
            let left_balance = if pan < 0.0 { 1.0 } else { 1.0 - pan };
            let right_balance = if pan > 0.0 { 1.0 } else { 1.0 + pan };
            [
                sum[0].tanh() * self.controls.gain * left_balance,
                sum[1].tanh() * self.controls.gain * right_balance,
            ]
        } else {
            let mut mono = 0.0;
            for voice in &mut self.voices {
                let time = voice.time();
                let modulation = voice.modulation.next(
                    &voice.patch,
                    self.patch.sample_rate,
                    time,
                    voice.gate.unwrap_or(f32::INFINITY),
                    1.0,
                    self.controls.tempo_bpm / 60.0,
                );
                mono += voice.state.sample(
                    &voice.patch,
                    time,
                    voice.gate.unwrap_or(f32::INFINITY),
                    VoiceControls {
                        modulation,
                        bend_semitones: self.controls.bend * self.controls.bend_range_semitones,
                        glide_from_semitones: voice.glide_from_semitones,
                        glide_elapsed_seconds: voice.glide_elapsed_seconds(),
                        pressure: 1.0,
                        expression: 1.0,
                    },
                );
                voice.frame += 1;
            }
            let mono = mono.tanh() * self.controls.gain;
            let angle = (self.controls.pan + 1.0) * std::f32::consts::FRAC_PI_4;
            [mono * angle.cos(), mono * angle.sin()]
        };
        if let Some(waveshaper) = &self.effective_waveshaper {
            for sample in &mut stereo {
                *sample = waveshaper.process(*sample);
            }
        }
        if let Some(delay) = &self.effective_delay {
            let [left_frames, right_frames] =
                stereo_delay_frame_counts(self.patch.sample_rate, delay, self.controls.tempo_bpm);
            let read_left =
                (self.delay_position + self.delay_line.len() - left_frames) % self.delay_line.len();
            let read_right = (self.delay_position + self.delay_line.len() - right_frames)
                % self.delay_line.len();
            let delayed = [
                self.delay_line[read_left][0],
                self.delay_line[read_right][1],
            ];
            self.delay_line[self.delay_position] =
                stereo_delay_input(delay.mode, stereo, delayed, delay.feedback);
            stereo[0] += delayed[0] * delay.mix;
            stereo[1] += delayed[1] * delay.mix;
            self.delay_position = (self.delay_position + 1) % self.delay_line.len();
        }
        for processor in &mut self.insert_processors {
            processor.process_with_tempo(
                &mut stereo,
                self.patch.sample_rate,
                self.controls.tempo_bpm,
            );
        }
        for (sample, dc) in stereo.iter_mut().zip(&mut self.dc) {
            *sample = sample.tanh();
            if self.patch.uses_output_dc_block() {
                *sample = dc.process(*sample, self.patch.sample_rate);
            }
        }
        self.frame = self.frame.wrapping_add(1);
        stereo
    }
}

fn pitched_filter(filter: Option<Filter>, pitch: u8, sample_rate: u32) -> Option<Filter> {
    filter.map(|mut filter| {
        if filter.key_tracking {
            filter.cutoff_hz = (filter.cutoff_hz
                * 2.0_f32.powf((f32::from(pitch) - 60.0) / 12.0 * filter.key_tracking_ratio))
            .min(sample_rate as f32 * 0.49);
        }
        filter
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_shares_its_samples_audio_and_copies_none_of_it() {
        let mut patch = Patch::default();
        patch.oscillators[0].waveform = Waveform::Sample;
        patch.oscillators[0].sample = Some(crate::SampleOscillator::new_stereo(
            vec![0.25; 64],
            vec![0.5; 64],
            patch.sample_rate,
        ));
        let mut synth = LiveSynth::new(patch).unwrap();
        for pitch in [60, 64, 67] {
            synth.note_on(pitch, 100).unwrap();
        }
        let channels = |patch: &Patch| {
            let sample = patch.oscillators[0].sample.as_ref().unwrap();
            (
                sample.samples.as_ptr(),
                sample.right_samples.as_ref().unwrap().as_ptr(),
            )
        };
        assert_eq!(synth.voices.len(), 3);
        for voice in &synth.voices {
            assert_eq!(channels(&voice.patch), channels(&synth.patch));
        }
    }

    #[test]
    fn pitched_filter_applies_the_key_tracking_ratio() {
        let filter = Filter {
            cutoff_hz: 1_000.0,
            key_tracking: true,
            key_tracking_ratio: 0.5,
            ..Filter::default()
        };
        let pitched = pitched_filter(Some(filter), 72, 48_000).unwrap();
        assert!((pitched.cutoff_hz - 2.0_f32.sqrt() * 1_000.0).abs() < 0.001);
    }

    #[test]
    fn edited_patch_changes_new_notes_and_preserves_held_voices() {
        let patch = Patch::default();
        let mut live = LiveSynth::new(patch.clone()).unwrap();
        let mut reference = LiveSynth::new(patch.clone()).unwrap();
        live.note_on(60, 100).unwrap();
        reference.note_on(60, 100).unwrap();
        let mut edited = patch.clone();
        edited.oscillators[0].waveform = Waveform::Saw;
        edited.envelope.attack_seconds = 0.03;
        live.set_patch(edited.clone()).unwrap();
        for _ in 0..1000 {
            assert_eq!(live.next_frame(), reference.next_frame());
        }
        live.all_notes_off();
        let mut edited_reference = LiveSynth::new(edited).unwrap();
        live.note_on(64, 110).unwrap();
        edited_reference.note_on(64, 110).unwrap();
        let frames: Vec<_> = (0..4000).map(|_| live.next_frame()).collect();
        assert!(frames.iter().any(|frame| frame[0].abs() > 0.01));
        assert_eq!(
            frames,
            (0..4000)
                .map(|_| edited_reference.next_frame())
                .collect::<Vec<_>>()
        );
        let mut invalid = patch.clone();
        invalid.oscillators.clear();
        assert!(live.set_patch(invalid).is_err());
        let mut wrong_rate = patch;
        wrong_rate.sample_rate = 44_100;
        assert!(live.set_patch(wrong_rate).is_err());
        assert_eq!(live.sample_rate(), 48_000);
        live.note_off(64);
        for _ in 0..48_000 {
            live.next_frame();
        }
        assert_eq!(live.voice_count(), 0);
    }

    #[test]
    fn held_notes_sustain_release_and_panic_clears_delay() {
        let mut synth = LiveSynth::new(crate::preset("lead").unwrap()).unwrap();
        synth.note_on(60, 100).unwrap();
        for _ in 0..48_000 {
            synth.next_frame();
        }
        assert_eq!(synth.voice_count(), 1);
        synth.set_sustain(true);
        synth.note_off(60);
        for _ in 0..48_000 {
            synth.next_frame();
        }
        assert_eq!(synth.voice_count(), 1);
        synth.set_sustain(false);
        for _ in 0..48_000 {
            synth.next_frame();
        }
        assert_eq!(synth.voice_count(), 0);
        synth.note_on(64, 100).unwrap();
        for _ in 0..10_000 {
            synth.next_frame();
        }
        synth.all_notes_off();
        assert!((0..1000).all(|_| synth.next_frame() == [0.0; 2]));
    }

    #[test]
    fn one_sustained_pitch_is_let_go_and_the_sustain_holds_the_rest() {
        let mut synth = LiveSynth::new(crate::preset("lead").unwrap()).unwrap();
        let mut sounding_after_a_second = |change: &dyn Fn(&mut LiveSynth)| {
            change(&mut synth);
            for _ in 0..48_000 {
                synth.next_frame();
            }
            let mut pitches: Vec<_> = synth.voices.iter().map(|voice| voice.pitch).collect();
            pitches.sort_unstable();
            pitches
        };
        let sustained = sounding_after_a_second(&|synth| {
            synth.set_sustain(true);
            for pitch in [60, 64, 67] {
                synth.note_on(pitch, 100).unwrap();
            }
            synth.note_off(60);
            synth.note_off(64);
        });
        assert_eq!(sustained, [60, 64, 67]);
        assert_eq!(
            sounding_after_a_second(&|synth| synth.release_sustained(60)),
            [64, 67]
        );
        assert_eq!(
            sounding_after_a_second(&|synth| synth.release_sustained(67)),
            [64, 67],
            "its key is still down"
        );
        assert_eq!(
            sounding_after_a_second(&|synth| synth.note_off(67)),
            [64, 67],
            "the sustain is still on"
        );
    }

    #[test]
    fn live_voice_matches_the_shared_offline_synth_while_held() {
        let patch = crate::preset("lead").unwrap();
        let dry = crate::render_notes_dry(
            &patch,
            &[crate::SynthNote {
                pitch: 60,
                velocity: 100,
                start_seconds: 0.0,
                duration_seconds: f64::from(patch.duration_seconds),
            }],
        )
        .unwrap();
        let mut live = LiveSynth::new(patch).unwrap();
        live.note_on(60, 100).unwrap();
        for expected in dry.samples.iter().take(8_000) {
            let expected = (expected * 0.8 * std::f32::consts::FRAC_1_SQRT_2).tanh();
            assert!((live.next_frame()[0] - expected).abs() < 0.00001);
        }
    }

    #[test]
    fn inverted_amplitude_envelope_matches_offline_and_live() {
        let patch = Patch {
            sample_rate: 8_000,
            duration_seconds: 0.2,
            invert_amp_envelope: true,
            envelope: crate::Envelope {
                attack_seconds: 0.04,
                decay_seconds: 0.04,
                sustain_level: 0.4,
                release_seconds: 0.05,
            },
            ..Patch::default()
        };
        let notes = [test_note(60, 0.0, 0.2)];
        assert_offline_matches_live(patch.clone(), &notes);
        let inverted = crate::render_notes_dry(&patch, &notes).unwrap();
        let normal = crate::render_notes_dry(
            &Patch {
                invert_amp_envelope: false,
                ..patch
            },
            &notes,
        )
        .unwrap();
        assert_ne!(inverted.samples, normal.samples);
        assert!(inverted.samples.iter().any(|sample| sample.abs() > 0.01));
    }

    #[test]
    fn oscillator_modes_match_offline_at_multiple_pitches() {
        for mode in [
            crate::OscillatorMode::Mix,
            crate::OscillatorMode::Sync,
            crate::OscillatorMode::Ring,
            crate::OscillatorMode::Ring2,
        ] {
            for pitch in [48, 60, 72] {
                let patch = Patch {
                    duration_seconds: 0.08,
                    oscillator_mode: mode,
                    sync: (mode == crate::OscillatorMode::Sync).then(Default::default),
                    oscillators: vec![
                        crate::Oscillator {
                            waveform: Waveform::Saw,
                            amplitude: 0.4,
                            ..crate::Oscillator::default()
                        },
                        crate::Oscillator {
                            waveform: Waveform::Square,
                            amplitude: 0.2,
                            detune_cents: 100.0,
                            ..crate::Oscillator::default()
                        },
                    ],
                    envelope: crate::Envelope {
                        attack_seconds: 0.0,
                        decay_seconds: 0.0,
                        sustain_level: 1.0,
                        release_seconds: 0.0,
                    },
                    ..Patch::default()
                };
                assert_offline_matches_live(patch, &[test_note(pitch, 0.0, 0.08)]);
            }
        }
    }

    #[test]
    fn random_and_fading_lfos_match_offline_at_multiple_pitches() {
        for waveform in [
            crate::LfoWaveform::RandomStep,
            crate::LfoWaveform::RandomRamp,
        ] {
            for pitch in [48, 60, 72] {
                let patch = Patch {
                    duration_seconds: 0.2,
                    lfo: Some(crate::Lfo {
                        rate_hz: 11.0,
                        waveform,
                        destination: crate::LfoDestination::Amplitude,
                        amplitude_depth: 0.75,
                        fade_in_seconds: 0.1,
                        ..crate::Lfo::default()
                    }),
                    envelope: crate::Envelope {
                        attack_seconds: 0.0,
                        decay_seconds: 0.0,
                        sustain_level: 1.0,
                        release_seconds: 0.005,
                    },
                    ..Patch::default()
                };
                assert_offline_matches_live(patch, &[test_note(pitch, 0.0, 0.2)]);
            }
        }
    }

    #[test]
    fn phase_synced_lfos_match_offline_for_delayed_notes() {
        for phase_sync in [
            crate::LfoPhaseSync::Off,
            crate::LfoPhaseSync::Key,
            crate::LfoPhaseSync::Beat,
        ] {
            let patch = Patch {
                duration_seconds: 0.2,
                lfo: Some(crate::Lfo {
                    rate_hz: 3.0,
                    beats_per_cycle: (phase_sync == crate::LfoPhaseSync::Beat).then_some(1.0),
                    phase_sync,
                    waveform: crate::LfoWaveform::SawUp,
                    destination: crate::LfoDestination::Amplitude,
                    amplitude_depth: 0.75,
                    ..crate::Lfo::default()
                }),
                envelope: crate::Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.0,
                    sustain_level: 1.0,
                    release_seconds: 0.005,
                },
                ..Patch::default()
            };
            assert_offline_matches_live(patch, &[test_note(60, 0.25, 0.2)]);
        }
    }

    #[test]
    fn octave_sync_rate_modulated_patch_and_asymmetric_delay_match_offline() {
        let mut nasty = crate::preset("nasty").unwrap();
        nasty.duration_seconds = 0.25;
        nasty.delay = None;
        assert_offline_matches_live(nasty, &[test_note(60, 0.25, 0.2)]);

        let delay = Delay {
            time_seconds: 0.04,
            feedback: 0.5,
            mix: 0.5,
            mode: crate::DelayMode::StereoCross,
            right_time_ratio: 0.5,
            ..Delay::default()
        };

        let patch = Patch {
            sample_rate: 8_000,
            duration_seconds: 0.001,
            gain: 1.0,
            oscillators: vec![crate::Oscillator {
                waveform: Waveform::Square,
                ..crate::Oscillator::default()
            }],
            envelope: crate::Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.0,
            },
            delay: Some(delay.clone()),
            ..Patch::default()
        };
        let dry_only = Patch {
            delay: None,
            ..patch.clone()
        };
        let dry_impulse = crate::render_notes_dry(
            &dry_only,
            &[crate::SynthNote {
                pitch: 69,
                start_seconds: 0.0,
                duration_seconds: 0.001,
                velocity: 127,
            }],
        )
        .unwrap()
        .samples;
        let mut expected_left: Vec<f32> = dry_impulse
            .iter()
            .map(|sample| sample * std::f32::consts::FRAC_1_SQRT_2)
            .collect();
        let mut expected_right = expected_left.clone();
        crate::delay::apply_stereo_delay_with_tempo(
            &mut expected_left,
            &mut expected_right,
            8_000,
            &delay,
            &[],
        );

        let mut live = LiveSynth::new(patch).unwrap();
        let mut controls = LiveControls::for_patch(&live.patch);
        controls.gain = 1.0;
        live.set_controls(controls).unwrap();
        live.note_on(69, 127).unwrap();
        for frame in 0..960 {
            if frame == 8 {
                live.note_off(69);
            }
            let actual = live.next_frame();
            assert!(
                (actual[0] - expected_left[frame].tanh()).abs() < 1e-5,
                "live delay left mismatch at frame {frame}: {} != {}",
                actual[0],
                expected_left[frame].tanh()
            );
            assert!(
                (actual[1] - expected_right[frame].tanh()).abs() < 1e-5,
                "live delay right mismatch at frame {frame}: {} != {}",
                actual[1],
                expected_right[frame].tanh()
            );
        }

        let sound_patch = crate::preset("nasty").unwrap();
        let mut live_nasty = LiveSynth::new(sound_patch).unwrap();
        live_nasty.note_on(60, 110).unwrap();
        let frames: Vec<[f32; 2]> = (0..36_000).map(|_| live_nasty.next_frame()).collect();
        assert!(
            frames
                .iter()
                .flatten()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        );
        for stereo in &frames[..17_900] {
            assert!((stereo[0] - stereo[1]).abs() < 1e-6);
        }
        assert!(
            frames[18_000..35_900]
                .iter()
                .any(|stereo| (stereo[0] - stereo[1]).abs() > 0.01)
        );
    }

    #[test]
    fn live_beat_phase_accepts_the_sequencer_position() {
        let patch = Patch {
            lfo: Some(crate::Lfo {
                beats_per_cycle: Some(2.0),
                phase_sync: crate::LfoPhaseSync::Beat,
                destination: crate::LfoDestination::Amplitude,
                amplitude_depth: 1.0,
                ..crate::Lfo::default()
            }),
            ..Patch::default()
        };
        let mut live = LiveSynth::new(patch).unwrap();
        let mut controls = LiveControls::for_patch(&live.patch);
        controls.song_beat = 4.5;
        live.set_controls(controls).unwrap();
        live.note_on(60, 100).unwrap();
        let voice = &mut live.voices[0];
        let modulation = voice.modulation.next(
            &voice.patch,
            voice.patch.sample_rate,
            0.0,
            f32::INFINITY,
            1.0,
            2.0,
        );
        assert!((modulation.amplitude - 1.0).abs() < 0.0001);
        controls = live.controls.clone();
        controls.song_beat = -1.0;
        assert!(live.set_controls(controls).is_err());
    }

    #[test]
    fn all_basic_waveforms_match_offline_at_multiple_pitches_and_sync_modes() {
        for waveform in Waveform::BASIC {
            for synced in [false, true] {
                for pitch in [48, 72, 96] {
                    let patch = Patch {
                        duration_seconds: 0.03,
                        sync: synced.then_some(crate::OscillatorSync {
                            ratio: 1.75,
                            ..crate::OscillatorSync::default()
                        }),
                        oscillators: vec![crate::Oscillator {
                            waveform,
                            ..crate::Oscillator::default()
                        }],
                        envelope: crate::Envelope {
                            attack_seconds: 0.0,
                            decay_seconds: 0.0,
                            sustain_level: 1.0,
                            release_seconds: 0.005,
                        },
                        ..Patch::default()
                    };
                    assert_offline_matches_live(patch, &[test_note(pitch, 0.0, 0.03)]);
                }
            }
        }
    }

    #[test]
    fn live_channel_inserts_are_applied_and_bounded() {
        let mut dry = LiveSynth::new(Patch::default()).unwrap();
        dry.note_on(60, 100).unwrap();
        let dry_frames: Vec<_> = (0..64).map(|_| dry.next_frame()).collect();
        let mut wet = LiveSynth::new(Patch::default()).unwrap();
        let mut controls = LiveControls::for_patch(&Patch::default());
        controls.inserts = vec![crate::InsertEffect::Bitcrush(crate::Bitcrush {
            bits: 2,
            downsample: 4,
            mix: 0.8,
        })];
        wet.set_controls(controls.clone()).unwrap();
        wet.note_on(60, 100).unwrap();
        let wet_frames: Vec<_> = (0..64).map(|_| wet.next_frame()).collect();
        assert_ne!(dry_frames, wet_frames);

        controls.inserts = (0..5)
            .map(|_| crate::InsertEffect::Bitcrush(crate::Bitcrush::default()))
            .collect();
        assert!(wet.set_controls(controls).is_err());
    }

    #[test]
    fn waveshaper_matches_offline_at_multiple_pitches_and_contours() {
        for contour in [-1.0, 0.0, 1.0] {
            for pitch in [48, 60, 72] {
                let patch = Patch {
                    duration_seconds: 0.04,
                    waveshaper: Some(crate::Waveshaper {
                        drive: 8.0,
                        contour,
                        level: 0.9,
                    }),
                    envelope: crate::Envelope {
                        attack_seconds: 0.0,
                        decay_seconds: 0.0,
                        sustain_level: 1.0,
                        release_seconds: 0.01,
                    },
                    ..Patch::default()
                };
                let notes = [test_note(pitch, 0.0, 0.04)];
                let expected = crate::render_notes(&patch, &notes).unwrap().samples;
                let mut live = LiveSynth::new(patch.clone()).unwrap();
                let mut controls = LiveControls::for_patch(&patch);
                controls.gain = 1.0;
                controls.pan = -1.0;
                live.set_controls(controls).unwrap();
                live.note_on(pitch, 100).unwrap();
                for (frame, expected) in expected.into_iter().enumerate() {
                    if frame == 1_920 {
                        live.note_off(pitch);
                    }
                    let actual = live.next_frame()[0];
                    assert!(
                        (actual - expected).abs() < 0.0001,
                        "offline/live mismatch at frame {frame}: {actual} != {expected}"
                    );
                }
            }
        }
    }

    #[test]
    fn independent_filter_envelope_and_slopes_match_offline_at_multiple_pitches() {
        for mode in [
            crate::FilterMode::LowPass,
            crate::FilterMode::BandPass,
            crate::FilterMode::HighPass,
        ] {
            for stages in [2, 4] {
                for resonance in [0.0, 0.4] {
                    for pitch in [48, 60, 72] {
                        let patch = Patch {
                            duration_seconds: 0.1,
                            envelope: crate::Envelope {
                                attack_seconds: 0.002,
                                decay_seconds: 0.04,
                                sustain_level: 0.6,
                                release_seconds: 0.03,
                            },
                            filter: Some(Filter {
                                mode,
                                cutoff_hz: 500.0,
                                envelope_amount: 3.0,
                                resonance,
                                stages,
                                key_tracking: true,
                                key_tracking_ratio: 1.0,
                            }),
                            filter_envelope: Some(crate::Envelope {
                                attack_seconds: 0.01,
                                decay_seconds: 0.02,
                                sustain_level: 0.2,
                                release_seconds: 0.03,
                            }),
                            ..Patch::default()
                        };
                        assert_offline_matches_live(patch, &[test_note(pitch, 0.0, 0.1)]);
                    }
                }
            }
        }
    }

    #[test]
    fn both_auxiliary_matrix_slots_match_offline_at_multiple_pitches() {
        for second in [false, true] {
            for route in 0..8 {
                for sign in [-1.0, 1.0] {
                    for pitch in [48, 60, 72] {
                        let mut aux = crate::AuxEnvelope {
                            envelope: crate::Envelope {
                                attack_seconds: 0.015,
                                decay_seconds: 0.035,
                                sustain_level: 0.3,
                                release_seconds: 0.03,
                            },
                            ..crate::AuxEnvelope::default()
                        };
                        match route {
                            0 => aux.amplitude_depth = sign * 0.6,
                            1 => aux.pitch_depth_cents = sign * 600.0,
                            2 => aux.filter_cutoff_depth_octaves = sign * 3.0,
                            3 => aux.pulse_width_depth = sign * 0.4,
                            4 => aux.sync_ratio_depth = sign * 0.8,
                            5 => {
                                aux.target_lfo = Some(0);
                                aux.lfo_rate_depth = sign;
                            }
                            6 => aux.filter_resonance_depth = sign * 0.6,
                            7 => aux.oscillator_mix_depth = sign * 0.6,
                            _ => unreachable!(),
                        }
                        let mut patch = auxiliary_test_patch();
                        if matches!(route, 3 | 4) {
                            patch.oscillators[0].waveform = Waveform::Square;
                        }
                        if route == 4 {
                            patch.sync = Some(crate::OscillatorSync {
                                ratio: 2.0,
                                ..crate::OscillatorSync::default()
                            });
                        }
                        if route == 7 {
                            patch.oscillators.push(crate::Oscillator {
                                start_frequency_hz: 660.0,
                                end_frequency_hz: 660.0,
                                amplitude: 0.5,
                                ..crate::Oscillator::default()
                            });
                        }
                        if second {
                            patch.aux_envelope_2 = Some(aux);
                        } else {
                            patch.aux_envelope = Some(aux);
                        }
                        assert_offline_matches_live(patch, &[test_note(pitch, 0.0, 0.12)]);
                    }
                }
            }
        }
    }

    #[test]
    fn combined_auxiliary_envelopes_match_offline_for_voice_modes_and_pitches() {
        let first = crate::AuxEnvelope {
            envelope: crate::Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.04,
                sustain_level: 0.2,
                release_seconds: 0.03,
            },
            amplitude_depth: -0.25,
            pitch_depth_cents: -350.0,
            pulse_width_depth: -0.2,
            sync_ratio_depth: -0.5,
            filter_cutoff_depth_octaves: -1.5,
            filter_resonance_depth: -0.4,
            oscillator_mix_depth: -0.3,
            target_lfo: Some(0),
            lfo_rate_depth: -0.75,
        };
        let second = crate::AuxEnvelope {
            envelope: crate::Envelope {
                attack_seconds: 0.03,
                decay_seconds: 0.02,
                sustain_level: 0.7,
                release_seconds: 0.02,
            },
            amplitude_depth: 0.2,
            pitch_depth_cents: 500.0,
            pulse_width_depth: 0.35,
            sync_ratio_depth: 0.8,
            filter_cutoff_depth_octaves: 2.0,
            filter_resonance_depth: 0.6,
            oscillator_mix_depth: 0.5,
            target_lfo: Some(1),
            lfo_rate_depth: 1.25,
        };
        for mode in [VoiceMode::Poly, VoiceMode::Mono, VoiceMode::Legato] {
            for pitch in [48, 60, 72] {
                let mut patch = Patch {
                    voice_mode: mode,
                    glide_seconds: 0.025,
                    sync: Some(crate::OscillatorSync {
                        ratio: 2.0,
                        ..crate::OscillatorSync::default()
                    }),
                    aux_envelope: Some(first.clone()),
                    aux_envelope_2: Some(second.clone()),
                    ..auxiliary_test_patch()
                };
                patch.oscillators[0].waveform = Waveform::Square;
                patch.modulation.push(crate::Lfo {
                    rate_hz: 9.0,
                    destination: crate::LfoDestination::FilterResonance,
                    waveform: crate::LfoWaveform::SawUp,
                    filter_resonance_depth: 0.35,
                    ..crate::Lfo::default()
                });
                patch.modulation.push(crate::Lfo {
                    rate_hz: 11.0,
                    destination: crate::LfoDestination::OscillatorMix,
                    waveform: crate::LfoWaveform::Triangle,
                    oscillator_mix_depth: 0.4,
                    ..crate::Lfo::default()
                });
                let notes = [
                    test_note(pitch, 0.0, 0.1),
                    test_note(pitch + 4, 0.05, 0.1),
                    test_note(pitch + 12, 0.1, 0.08),
                ];
                assert_offline_matches_live(patch, &notes);
            }
        }
    }

    #[test]
    fn custom_sample_loop_points_match_offline_at_multiple_pitches() {
        for loop_enabled in [false, true] {
            for pitch in [48, 60, 72] {
                let patch = Patch {
                    sample_rate: 8_000,
                    duration_seconds: 0.01,
                    oscillators: vec![crate::Oscillator {
                        waveform: Waveform::Sample,
                        sample: Some(crate::SampleOscillator {
                            samples: (0..32)
                                .map(|index| (index % 9) as f32 / 8.0 - 0.5)
                                .collect(),
                            sample_rate: 8_000,
                            loop_enabled,
                            loop_start_frame: 5,
                            loop_end_frame: Some(7),
                            ..crate::SampleOscillator::default()
                        }),
                        ..crate::Oscillator::default()
                    }],
                    envelope: crate::Envelope {
                        attack_seconds: 0.0,
                        decay_seconds: 0.0,
                        sustain_level: 1.0,
                        release_seconds: 0.002,
                    },
                    ..Patch::default()
                };
                assert_offline_matches_live(patch, &[test_note(pitch, 0.0, 0.01)]);
            }
        }
    }

    #[test]
    fn bidirectional_sample_loops_match_offline_at_multiple_pitches() {
        for direction in [
            crate::SampleDirection::ForwardReverse,
            crate::SampleDirection::ReverseForward,
        ] {
            for pitch in [48, 60, 72] {
                let patch = Patch {
                    sample_rate: 8_000,
                    duration_seconds: 0.02,
                    oscillators: vec![crate::Oscillator {
                        waveform: Waveform::Sample,
                        sample: Some(crate::SampleOscillator {
                            samples: (0..32)
                                .map(|index| (index % 9) as f32 / 8.0 - 0.5)
                                .collect(),
                            sample_rate: 8_000,
                            loop_enabled: true,
                            direction,
                            loop_start_frame: 5,
                            loop_end_frame: Some(13),
                            ..crate::SampleOscillator::default()
                        }),
                        ..crate::Oscillator::default()
                    }],
                    envelope: crate::Envelope {
                        attack_seconds: 0.0,
                        decay_seconds: 0.0,
                        sustain_level: 1.0,
                        release_seconds: 0.002,
                    },
                    ..Patch::default()
                };
                assert_offline_matches_live(patch, &[test_note(pitch, 0.0, 0.02)]);
            }
        }
    }

    #[test]
    fn sample_key_zones_match_offline_for_fixed_and_tracked_pitch() {
        for loop_enabled in [false, true] {
            for pitch_tracking in [false, true] {
                for pitch in [48, 59, 60, 72] {
                    let patch = zoned_sample_test_patch(loop_enabled, pitch_tracking);
                    assert_offline_matches_live(patch, &[test_note(pitch, 0.0, 0.01)]);
                }
            }
        }
    }

    #[test]
    fn keyboard_sliced_samples_match_offline_at_multiple_pitches() {
        for loop_enabled in [false, true] {
            for pitch_tracking in [false, true] {
                let source = crate::SampleOscillator {
                    samples: (0..35)
                        .map(|index| (index % 11) as f32 / 10.0 - 0.5)
                        .collect(),
                    sample_rate: 8_000,
                    root_frequency_hz: 220.0,
                    loop_enabled,
                    ..crate::SampleOscillator::default()
                };
                let mut zones = source.keyboard_slices(48, 52, 3).unwrap();
                let middle = &mut zones[1].sample;
                middle.loop_start_frame += 2;
                middle.loop_end_frame = Some(middle.playback_range().end - 1);
                let patch = Patch {
                    sample_rate: 8_000,
                    duration_seconds: 0.02,
                    pitch_tracking,
                    oscillators: vec![crate::Oscillator {
                        waveform: Waveform::Sample,
                        sample_zones: zones,
                        ..crate::Oscillator::default()
                    }],
                    envelope: crate::Envelope {
                        attack_seconds: 0.0,
                        decay_seconds: 0.0,
                        sustain_level: 1.0,
                        release_seconds: 0.002,
                    },
                    ..Patch::default()
                };
                for pitch in [47, 48, 49, 50, 51, 52, 53] {
                    assert_offline_matches_live(patch.clone(), &[test_note(pitch, 0.0, 0.02)]);
                }

                let legato = Patch {
                    voice_mode: VoiceMode::Legato,
                    ..patch
                };
                assert_offline_matches_live(
                    legato,
                    &[
                        test_note(48, 0.0, 0.01),
                        test_note(52, 0.01, 0.01),
                        test_note(50, 0.02, 0.01),
                    ],
                );
            }
        }
    }

    #[test]
    fn legato_sample_zones_reselect_only_at_note_on() {
        let notes = [
            test_note(48, 0.0, 0.01),
            test_note(72, 0.01, 0.01),
            test_note(59, 0.02, 0.01),
        ];
        for pitch_tracking in [false, true] {
            let patch = Patch {
                voice_mode: VoiceMode::Legato,
                ..zoned_sample_test_patch(true, pitch_tracking)
            };
            assert_offline_matches_live(patch, &notes);
        }
    }

    #[test]
    fn live_pitch_modulation_does_not_change_the_selected_sample_zone() {
        let zoned = Patch {
            pitch_bend_range_semitones: 24.0,
            lfo: Some(crate::Lfo {
                rate_hz: 31.0,
                depth_cents: -2_400.0,
                waveform: crate::LfoWaveform::SawDown,
                ..crate::Lfo::default()
            }),
            ..zoned_sample_test_patch(true, true)
        };
        let high = zoned.oscillators[0].sample_for_key(72).unwrap().clone();
        let single = Patch {
            oscillators: vec![crate::Oscillator {
                sample: Some(high),
                sample_zones: Vec::new(),
                ..zoned.oscillators[0].clone()
            }],
            ..zoned.clone()
        };
        let mut zoned_live = LiveSynth::new(zoned).unwrap();
        let mut single_live = LiveSynth::new(single).unwrap();
        for synth in [&mut zoned_live, &mut single_live] {
            let mut controls = LiveControls::for_patch(&synth.patch);
            controls.bend = -1.0;
            controls.bend_range_semitones = 24.0;
            synth.set_controls(controls).unwrap();
            synth.note_on(72, 100).unwrap();
        }
        for _ in 0..160 {
            assert_eq!(zoned_live.next_frame(), single_live.next_frame());
        }
    }

    #[test]
    fn voice_modes_match_offline_across_overlapping_pitches() {
        let notes = [
            test_note(48, 0.0, 0.12),
            test_note(60, 0.06, 0.12),
            test_note(72, 0.12, 0.08),
        ];
        let mut outputs = Vec::new();
        for mode in [VoiceMode::Poly, VoiceMode::Mono, VoiceMode::Legato] {
            let patch = Patch {
                voice_mode: mode,
                envelope: crate::Envelope {
                    attack_seconds: 0.01,
                    decay_seconds: 0.03,
                    sustain_level: 0.7,
                    release_seconds: 0.04,
                },
                ..Patch::default()
            };
            assert_offline_matches_live(patch, &notes);
            outputs.push(
                crate::render_notes_dry(
                    &Patch {
                        voice_mode: mode,
                        envelope: crate::Envelope {
                            attack_seconds: 0.01,
                            decay_seconds: 0.03,
                            sustain_level: 0.7,
                            release_seconds: 0.04,
                        },
                        ..Patch::default()
                    },
                    &notes,
                )
                .unwrap()
                .samples,
            );
        }
        assert_ne!(outputs[0], outputs[1]);
        assert_ne!(outputs[0], outputs[2]);
        assert_ne!(outputs[1], outputs[2]);
    }

    #[test]
    fn phase6_velocity_routes_apply_to_live_notes_and_keep_legacy_defaults() {
        let calibrated = Patch {
            gain: 0.5,
            velocity_exponent: 0.0,
            velocity_filter_octaves: 0.5,
            filter: Some(Filter::default()),
            ..Patch::default()
        };
        let mut live = LiveSynth::new(calibrated).unwrap();
        live.note_on(60, 64).unwrap();
        let voice = &live.voices[0];
        assert_eq!(voice.patch.gain, 0.5);
        let expected_cutoff = 4_000.0 * (64.0_f32 / 127.0).powf(0.5);
        assert!((voice.patch.filter.as_ref().unwrap().cutoff_hz - expected_cutoff).abs() < 0.001);

        let legacy = Patch {
            gain: 0.5,
            filter: Some(Filter::default()),
            ..Patch::default()
        };
        let mut legacy_live = LiveSynth::new(legacy).unwrap();
        legacy_live.note_on(60, 64).unwrap();
        let legacy_voice = &legacy_live.voices[0];
        assert_eq!(legacy_voice.patch.gain, 0.5 * 64.0 / 127.0);
        assert_eq!(
            legacy_voice.patch.filter.as_ref().unwrap().cutoff_hz,
            4_000.0
        );
    }

    #[test]
    fn mono_retriggers_and_legato_preserves_voice_time() {
        for mode in [VoiceMode::Mono, VoiceMode::Legato] {
            let mut synth = LiveSynth::new(Patch {
                voice_mode: mode,
                ..Patch::default()
            })
            .unwrap();
            synth.note_on(48, 100).unwrap();
            for _ in 0..100 {
                synth.next_frame();
            }
            synth.note_on(60, 100).unwrap();
            assert_eq!(synth.voice_count(), 1);
            let expected_frame = if mode == VoiceMode::Legato { 100 } else { 0 };
            assert_eq!(synth.voices[0].frame, expected_frame);
            synth.note_on(72, 100).unwrap();
            assert_eq!(synth.voices[0].frame, expected_frame);
        }
    }

    #[test]
    fn notes_that_interrupt_a_glide_match_offline_in_every_voice_mode() {
        for mode in [VoiceMode::Poly, VoiceMode::Mono, VoiceMode::Legato] {
            let patch = Patch {
                voice_mode: mode,
                glide_seconds: 0.1,
                filter: Some(Filter {
                    cutoff_hz: 900.0,
                    key_tracking: true,
                    ..Filter::default()
                }),
                ..auxiliary_test_patch()
            };
            let notes = [
                test_note(48, 0.0, 0.1),
                test_note(60, 0.02, 0.1),
                test_note(72, 0.04, 0.1),
            ];
            assert_offline_matches_live(patch, &notes);
        }
    }

    #[test]
    fn back_to_back_notes_with_no_release_glide_live_as_they_do_offline() {
        for mode in [VoiceMode::Mono, VoiceMode::Legato] {
            for polyphony in [None, Some(1)] {
                let mut patch = Patch {
                    voice_mode: mode,
                    polyphony,
                    glide_seconds: 0.1,
                    ..auxiliary_test_patch()
                };
                patch.envelope.release_seconds = 0.0;
                let notes = [test_note(48, 0.0, 0.05), test_note(60, 0.05, 0.05)];
                assert_offline_matches_live(patch, &notes);
            }
        }
    }

    #[test]
    fn a_legato_note_starts_its_own_glide_from_the_pitch_being_heard() {
        let mut synth = LiveSynth::new(Patch {
            voice_mode: VoiceMode::Legato,
            glide_seconds: 0.1,
            ..Patch::default()
        })
        .unwrap();
        synth.note_on(48, 100).unwrap();
        for _ in 0..48_000 {
            synth.next_frame();
        }
        synth.note_on(60, 100).unwrap();
        assert_eq!(synth.voices[0].sounding_pitch(), 48.0);
        for _ in 0..2_400 {
            synth.next_frame();
        }
        assert!((synth.voices[0].sounding_pitch() - 54.0).abs() < 0.01);
        synth.note_on(48, 100).unwrap();
        assert!((synth.voices[0].sounding_pitch() - 54.0).abs() < 0.01);
        for _ in 0..4_800 {
            synth.next_frame();
        }
        assert_eq!(synth.voices[0].sounding_pitch(), 48.0);
    }

    fn auxiliary_test_patch() -> Patch {
        Patch {
            duration_seconds: 0.12,
            envelope: crate::Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 0.9,
                release_seconds: 0.03,
            },
            filter: Some(Filter {
                cutoff_hz: 600.0,
                envelope_amount: 1.5,
                resonance: 0.25,
                stages: 2,
                key_tracking: true,
                ..Filter::default()
            }),
            filter_envelope: Some(crate::Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.03,
                sustain_level: 0.4,
                release_seconds: 0.03,
            }),
            lfo: Some(crate::Lfo {
                rate_hz: 7.0,
                destination: crate::LfoDestination::Pitch,
                waveform: crate::LfoWaveform::SawDown,
                depth_cents: 20.0,
                ..crate::Lfo::default()
            }),
            modulation: vec![
                crate::Lfo {
                    rate_hz: 5.0,
                    destination: crate::LfoDestination::FilterCutoff,
                    waveform: crate::LfoWaveform::Triangle,
                    filter_cutoff_depth: 0.7,
                    ..crate::Lfo::default()
                },
                crate::Lfo {
                    rate_hz: 3.0,
                    destination: crate::LfoDestination::Amplitude,
                    waveform: crate::LfoWaveform::SawUp,
                    amplitude_depth: 0.15,
                    ..crate::Lfo::default()
                },
            ],
            ..Patch::default()
        }
    }

    fn zoned_sample_test_patch(loop_enabled: bool, pitch_tracking: bool) -> Patch {
        let low = crate::SampleOscillator {
            name: "low".to_owned(),
            samples: (0..32).map(|index| index as f32 / 64.0 - 0.25).collect(),
            right_samples: None,
            sample_rate: 8_000,
            root_frequency_hz: 220.0,
            playback_start_frame: 0,
            playback_end_frame: None,
            loop_enabled,
            direction: crate::SampleDirection::Forward,
            loop_start_frame: 3,
            loop_end_frame: Some(13),
        };
        let high = crate::SampleOscillator {
            name: "high".to_owned(),
            samples: (0..32).map(|index| 0.5 - index as f32 / 64.0).collect(),
            right_samples: None,
            sample_rate: 8_000,
            root_frequency_hz: 440.0,
            playback_start_frame: 0,
            playback_end_frame: None,
            loop_enabled,
            direction: crate::SampleDirection::Forward,
            loop_start_frame: 5,
            loop_end_frame: Some(17),
        };
        Patch {
            sample_rate: 8_000,
            duration_seconds: 0.01,
            pitch_tracking,
            oscillators: vec![crate::Oscillator {
                waveform: Waveform::Sample,
                sample_zones: vec![
                    crate::SampleZone::new(60, 127, high),
                    crate::SampleZone::new(0, 59, low),
                ],
                ..crate::Oscillator::default()
            }],
            envelope: crate::Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.002,
            },
            ..Patch::default()
        }
    }

    #[test]
    fn configured_polyphony_matches_offline_for_retrigger_release_and_capacity() {
        for limit in [1, 2, 3] {
            let patch = Patch {
                sample_rate: 8_000,
                duration_seconds: 0.1,
                polyphony: Some(limit),
                envelope: crate::Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.0,
                    sustain_level: 1.0,
                    release_seconds: 0.03,
                },
                ..Patch::default()
            };
            let notes = [
                test_note(60, 0.0, 0.1),
                test_note(60, 0.05, 0.15),
                test_note(62, 0.02, 0.04),
                test_note(64, 0.06, 0.1),
                test_note(65, 0.09, 0.02),
                test_note(67, 0.2, 0.05),
                test_note(69, 0.2, 0.05),
                test_note(71, 0.2, 0.05),
            ];
            assert_offline_matches_live(patch, &notes);
        }
    }

    #[test]
    fn configured_polyphony_expires_release_tails_at_note_on_boundaries() {
        let patch = Patch {
            sample_rate: 8_000,
            duration_seconds: 0.1,
            polyphony: Some(2),
            envelope: crate::Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.25,
            },
            ..Patch::default()
        };
        assert_offline_matches_live(
            patch,
            &[
                test_note(60, 0.0, 0.6),
                test_note(62, 0.1, 0.4),
                test_note(64, 0.75, 0.25),
            ],
        );
    }

    #[test]
    fn configured_polyphony_without_retrigger_or_stealing_matches_legacy_offline() {
        let legacy = Patch {
            sample_rate: 8_000,
            duration_seconds: 0.01,
            envelope: crate::Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.002,
            },
            ..Patch::default()
        };
        let configured = Patch {
            polyphony: Some(32),
            ..legacy.clone()
        };
        let notes = [
            test_note(60, 0.0, 0.01),
            test_note(62, 0.0, 0.01),
            test_note(64, 0.0, 0.01),
        ];
        assert_eq!(
            crate::render_notes_dry(&legacy, &notes).unwrap().samples,
            crate::render_notes_dry(&configured, &notes)
                .unwrap()
                .samples
        );
    }

    #[test]
    fn live_limit_reduction_preserves_current_voices_until_the_next_note_on() {
        let patch = Patch {
            sample_rate: 8_000,
            polyphony: Some(4),
            ..Patch::default()
        };
        let mut live = LiveSynth::new(patch.clone()).unwrap();
        for pitch in [60, 62, 64, 67] {
            live.note_on(pitch, 100).unwrap();
        }
        assert_eq!(live.voice_count(), 4);
        live.set_patch(Patch {
            polyphony: Some(2),
            ..patch
        })
        .unwrap();
        assert_eq!(live.voice_count(), 4);
        live.note_on(69, 100).unwrap();
        assert_eq!(live.voice_count(), 2);
        let pitches: Vec<_> = live.voices.iter().map(|voice| voice.pitch).collect();
        assert_eq!(pitches, [67, 69]);
    }

    #[test]
    fn configured_polyphony_does_not_expire_a_retriggered_legato_voice() {
        let patch = Patch {
            sample_rate: 8_000,
            voice_mode: VoiceMode::Legato,
            polyphony: Some(2),
            envelope: crate::Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.1,
            },
            ..Patch::default()
        };
        let mut live = LiveSynth::new(patch).unwrap();
        live.note_on(60, 100).unwrap();
        for _ in 0..800 {
            live.next_frame();
        }
        live.note_off(60);
        for _ in 0..400 {
            live.next_frame();
        }
        live.note_on(62, 100).unwrap();
        for _ in 0..800 {
            live.next_frame();
        }
        assert_eq!(live.voice_count(), 1);
        assert!(live.voices[0].gate.is_none());
        assert_eq!(live.voices[0].release_end_frame, None);
    }

    fn test_note(pitch: u8, start_seconds: f64, duration_seconds: f64) -> crate::SynthNote {
        crate::SynthNote {
            pitch,
            start_seconds,
            duration_seconds,
            velocity: 100,
        }
    }

    fn assert_offline_matches_live(patch: Patch, notes: &[crate::SynthNote]) {
        let dry = crate::render_notes_dry(&patch, notes).unwrap();
        assert_eq!(
            dry.samples,
            crate::render_notes_dry(&patch, notes).unwrap().samples,
            "offline rendering was not deterministic"
        );
        let uses_output_dc_block = patch.uses_output_dc_block();
        let sample_rate = patch.sample_rate;
        let mut dc = DcBlocker::default();
        let mut live = LiveSynth::new(patch).unwrap();
        for (frame, dry_sample) in dry.samples.iter().enumerate() {
            for note in notes {
                let end = ((note.start_seconds + note.duration_seconds)
                    * f64::from(live.sample_rate()))
                .round() as usize;
                if end == frame {
                    live.note_off(note.pitch);
                }
            }
            for note in notes {
                let start = (note.start_seconds * f64::from(live.sample_rate())).round() as usize;
                if start == frame {
                    live.note_on(note.pitch, note.velocity).unwrap();
                }
            }
            let expected = (dry_sample * 0.8 * std::f32::consts::FRAC_1_SQRT_2).tanh();
            let expected = if uses_output_dc_block {
                dc.process(expected, sample_rate)
            } else {
                expected
            };
            let actual = live.next_frame()[0];
            assert!(
                (actual - expected).abs() < 0.00001,
                "offline/live mismatch at frame {frame}: {actual} != {expected}"
            );
        }
    }

    #[test]
    fn stereo_sample_patch_matches_offline_rendering_across_modes() {
        use crate::{Delay, Envelope, Filter, Oscillator, SampleOscillator, SampleZone, Waveform};

        let low = SampleOscillator {
            root_frequency_hz: 440.0,
            loop_enabled: true,
            ..SampleOscillator::new_stereo(
                (0..16).map(|index| (index as f32 / 15.0) - 0.5).collect(),
                (0..16).map(|index| 0.5 - (index as f32 / 15.0)).collect(),
                8_000,
            )
        };
        let high = SampleOscillator {
            root_frequency_hz: 440.0,
            loop_enabled: true,
            ..SampleOscillator::new_stereo(vec![0.4; 16], [-0.25, 0.25].repeat(8), 8_000)
        };
        for voice_mode in [VoiceMode::Poly, VoiceMode::Mono, VoiceMode::Legato] {
            let patch = Patch {
                sample_rate: 8_000,
                duration_seconds: 0.01,
                voice_mode,
                oscillators: vec![Oscillator {
                    waveform: Waveform::Sample,
                    sample_zones: vec![
                        SampleZone::new(0, 64, low.clone()),
                        SampleZone::new(65, 127, high.clone()),
                    ],
                    ..Oscillator::default()
                }],
                filter: Some(Filter {
                    cutoff_hz: 1_800.0,
                    resonance: 0.2,
                    stages: 2,
                    ..Filter::default()
                }),
                delay: Some(Delay {
                    time_seconds: 0.002,
                    feedback: 0.3,
                    mix: 0.4,
                    ..Delay::default()
                }),
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.0,
                    sustain_level: 1.0,
                    release_seconds: 0.004,
                },
                ..Patch::default()
            };
            let notes = [test_note(60, 0.0, 0.006), test_note(67, 0.003, 0.006)];
            let dry = crate::render_notes_stereo_dry(&patch, &notes).unwrap();
            assert_ne!(dry.left, dry.right);
            let offline = crate::mix_stereo_with_sends(
                &[],
                &[crate::StereoTrack {
                    sound: &dry,
                    gain: 0.8,
                    pan: -0.25,
                    waveshaper: None,
                    delay: patch.delay.as_ref(),
                    controllers: &[],
                    automation: &[],
                    inserts: &[],
                    send_gains: [0.0; crate::SEND_COUNT],
                    dc_block: false,
                }],
                &[crate::SendBus::default(), crate::SendBus::default()],
                1.0,
            )
            .unwrap();
            let mut live = LiveSynth::new(patch).unwrap();
            let mut controls = LiveControls::for_patch(&live.patch);
            controls.pan = -0.25;
            live.set_controls(controls).unwrap();
            for frame in 0..dry.left.len() {
                for note in notes {
                    let end = ((note.start_seconds + note.duration_seconds)
                        * f64::from(live.sample_rate()))
                    .round() as usize;
                    if end == frame {
                        live.note_off(note.pitch);
                    }
                }
                for note in notes {
                    let start =
                        (note.start_seconds * f64::from(live.sample_rate())).round() as usize;
                    if start == frame {
                        live.note_on(note.pitch, note.velocity).unwrap();
                    }
                }
                let actual = live.next_frame();
                assert!(
                    (actual[0] - offline.left[frame]).abs() < 1e-5,
                    "left mismatch in {voice_mode:?} at {frame}: {} != {}",
                    actual[0],
                    offline.left[frame]
                );
                assert!(
                    (actual[1] - offline.right[frame]).abs() < 1e-5,
                    "right mismatch in {voice_mode:?} at {frame}: {} != {}",
                    actual[1],
                    offline.right[frame]
                );
            }
        }
    }

    #[test]
    fn persisted_performance_values_match_offline_and_update_held_and_releasing_voices() {
        let patch = crate::preset("brass-mono").unwrap();
        let mut dry_routed = Patch {
            sample_rate: 8_000,
            voice_mode: VoiceMode::Poly,
            delay: None,
            performance: Some(crate::PerformancePatchbay {
                values: [0.9, 0.8, 0.5, 0.5, 0.5],
                routes: patch.effective_performance_routes().into_owned(),
            }),
            ..patch.clone()
        };
        assert_offline_matches_live(dry_routed.clone(), &[test_note(60, 0.0, 0.2)]);

        // Re-center and verify updating performance values on a held + releasing voice changes output
        // immediately while keeping oscillator/delay continuity and extended release tails.
        let mut routed = Patch {
            delay: patch.delay.clone(),
            ..dry_routed.clone()
        };
        dry_routed.polyphony = Some(4);
        routed.polyphony = dry_routed.polyphony;
        routed.envelope.release_seconds = 0.2;
        routed.performance = Some(crate::PerformancePatchbay {
            values: [0.2, 0.5, 0.5, 0.5, 0.5],
            routes: vec![
                crate::PerformanceRoute {
                    source: crate::PerformanceSource::Xy1X,
                    destination: crate::PerformanceDestination::FilterCutoff,
                    depth: 3.0,
                },
                crate::PerformanceRoute {
                    source: crate::PerformanceSource::Xy2X,
                    destination: crate::PerformanceDestination::AmpRelease,
                    depth: 0.4,
                },
                crate::PerformanceRoute {
                    source: crate::PerformanceSource::Knob,
                    destination: crate::PerformanceDestination::DelayMix,
                    depth: 0.4,
                },
            ],
        });
        let mut live = LiveSynth::new(routed.clone()).unwrap();
        let mut reference = LiveSynth::new(routed).unwrap();
        live.note_on(60, 100).unwrap();
        live.note_on(64, 100).unwrap();
        reference.note_on(60, 100).unwrap();
        reference.note_on(64, 100).unwrap();
        for _ in 0..800 {
            live.next_frame();
            reference.next_frame();
        }
        live.note_off(64);
        reference.note_off(64);
        for _ in 0..400 {
            live.next_frame();
            reference.next_frame();
        }
        live.set_performance_values([1.0, 0.5, 1.0, 0.5, 1.0])
            .unwrap();
        let changed: Vec<[f32; 2]> = (0..800).map(|_| live.next_frame()).collect();
        let baseline: Vec<[f32; 2]> = (0..800).map(|_| reference.next_frame()).collect();
        assert_ne!(changed, baseline);
        assert!(
            changed
                .iter()
                .flatten()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        );
        // Extended release keeps the releasing note alive longer than baseline.
        for _ in 0..1_200 {
            live.next_frame();
            reference.next_frame();
        }
        assert!(live.voice_count() > reference.voice_count());
    }
}
