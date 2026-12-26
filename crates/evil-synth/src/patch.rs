use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::{
    AuxEnvelope, Delay, Envelope, Error, Filter, Lfo, LfoDestination, LfoPhaseSync, ModalPartial,
    Oscillator, OscillatorMode, OscillatorSync, SEND_COUNT, Unison, VoiceMode, Waveshaper,
    exact_audio,
    performance::{
        CENTERED_PERFORMANCE_VALUES, PERFORMANCE_SOURCE_COUNT, PerformancePatchbay,
        PerformanceRoute, apply_to_patch, effective_routes_for, send_gain_deltas,
    },
    sample::{AudioApart, AudioToWrite, SampleData, validate_sample_zones},
};

const MAX_DURATION_SECONDS: f32 = 60.0;

/// The lowest sample rate a patch renders at.
pub(crate) const LOWEST_SAMPLE_RATE: u32 = 8_000;
const HIGHEST_SAMPLE_RATE: u32 = 192_000;

/// A frame at the lowest rate: no less than what rounding a length to frames adds at any rate.
pub(crate) const LOWEST_RATE_FRAME_SECONDS: f64 = 1.0 / LOWEST_SAMPLE_RATE as f64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Patch {
    pub name: String,
    pub sample_rate: u32,
    pub duration_seconds: f32,
    pub gain: f32,
    /// Mixer send defaults applied when the preset is assigned to an instrument.
    pub send_gains: [f32; SEND_COUNT],
    /// General MIDI program number (0-based), if the patch has a suitable mapping.
    pub midi_program: Option<u8>,
    /// Scale oscillator frequencies from MIDI notes when rendering a performance.
    pub pitch_tracking: bool,
    /// Additional gain change per octave away from middle C; positive favors low notes.
    pub pitch_gain_per_octave: f32,
    pub pitch_bend_range_semitones: f32,
    /// Velocity response exponent; one preserves the legacy linear mapping.
    pub velocity_exponent: f32,
    /// Seconds to slide from the previous note's pitch; zero disables glide.
    pub glide_seconds: f32,
    /// Velocity-to-filter cutoff exponent in octaves; zero disables the route.
    pub velocity_filter_octaves: f32,
    /// Velocity at which accent is enabled; zero disables accent.
    pub accent_velocity_threshold: u8,
    pub accent_filter_octaves: f32,
    /// Additional gain multiplier applied to accented notes.
    pub accent_gain: f32,
    pub seed: u32,
    pub oscillators: Vec<Oscillator>,
    pub oscillator_mode: OscillatorMode,
    /// Independently decaying inharmonic partials for modal instruments.
    pub modal_partials: Vec<ModalPartial>,
    /// Let modal voices decay after note-off instead of applying the amplitude ADSR.
    pub modal_one_shot: bool,
    /// Sync ratio and compatibility with patches that enabled sync with this field alone.
    pub sync: Option<OscillatorSync>,
    pub voice_mode: VoiceMode,
    /// Configured Poly voice limit; `None` preserves legacy uncapped offline and 32-voice live rendering.
    /// Older builds ignore this field and drop it when saving.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polyphony: Option<u8>,
    pub unison: Option<Unison>,
    pub envelope: Envelope,
    /// Reverse the active amplitude-envelope shape while retaining silence after its release tail.
    pub invert_amp_envelope: bool,
    pub filter: Option<Filter>,
    /// Independent filter ADSR; `None` routes the amplitude envelope to the filter.
    pub filter_envelope: Option<Envelope>,
    /// Optional auxiliary ADSR and its oscillator/filter/LFO-rate matrix depths.
    pub aux_envelope: Option<AuxEnvelope>,
    /// Second independently optional auxiliary ADSR with the same signed routes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aux_envelope_2: Option<AuxEnvelope>,
    /// Primary LFO, retained for compatibility with the original patch format.
    pub lfo: Option<Lfo>,
    pub modulation: Vec<Lfo>,
    /// First instrument insert; applied before the optional delay.
    pub waveshaper: Option<Waveshaper>,
    /// Second instrument insert.
    pub delay: Option<Delay>,
    /// Assignable XY-pad and performance-knob routing; `None` keeps legacy routing omitted from JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub performance: Option<PerformancePatchbay>,
}

impl Default for Patch {
    fn default() -> Self {
        Self {
            name: "Untitled".to_owned(),
            sample_rate: 48_000,
            duration_seconds: 0.25,
            gain: 0.8,
            send_gains: [0.0; SEND_COUNT],
            midi_program: None,
            pitch_tracking: true,
            pitch_gain_per_octave: 0.0,
            pitch_bend_range_semitones: 2.0,
            velocity_exponent: 1.0,
            velocity_filter_octaves: 0.0,
            glide_seconds: 0.0,
            accent_velocity_threshold: 0,
            accent_filter_octaves: 0.0,
            accent_gain: 0.0,
            seed: 0x5255_5354,
            oscillators: vec![Oscillator::default()],
            oscillator_mode: OscillatorMode::Mix,
            modal_partials: Vec::new(),
            modal_one_shot: false,
            sync: None,
            voice_mode: VoiceMode::Poly,
            polyphony: None,
            unison: None,
            envelope: Envelope::default(),
            invert_amp_envelope: false,
            filter: None,
            filter_envelope: None,
            aux_envelope: None,
            aux_envelope_2: None,
            lfo: None,
            modulation: Vec::new(),
            waveshaper: None,
            delay: None,
            performance: None,
        }
    }
}

// The list of audio is put into the fields' text by hand: given to the JSON writer, each of its
// millions of letters would be looked at for one that needs a backslash.
const LIST_OPENS: &str = ",\n  \"audio\": [\n    \"";
const BETWEEN: &str = "\",\n    \"";
const LIST_CLOSES: &str = "\"\n  ]";
/// What a file ends in.
const CLOSES: &str = "\n}";

/// What the list adds to a file.
fn bytes_of_the_list(audio: &[SampleData]) -> usize {
    let Some(between) = audio.len().checked_sub(1) else {
        return 0;
    };
    let letters: usize = audio
        .iter()
        .map(|samples| exact_audio::text_bytes(samples.len()))
        .sum();
    LIST_OPENS.len() + between * BETWEEN.len() + LIST_CLOSES.len() + letters
}

impl Patch {
    /// Reads a patch as `to_json_pretty` writes it, or as it was written before audio was held
    /// apart: each sample's numbers listed wherever they are played. Audio that repeats is held
    /// once either way.
    pub fn from_json(json: &str) -> Result<Self, Error> {
        Self::from_json_within(json, usize::MAX)
    }

    /// The same, refusing a patch whose samples come to more than `sample_limit_bytes`, each
    /// distinct sample counted once and shared by all that repeat it. They are counted as they
    /// are read, so no more than twice that is ever held.
    pub fn from_json_within(json: &str, sample_limit_bytes: usize) -> Result<Self, Error> {
        crate::sample::reading_within(sample_limit_bytes, || {
            // Most patches hold none, and a file of numbers is slow to read twice. The name can only
            // be written otherwise with letters escaped by their numbers.
            if json.contains("\"audio\"") || json.contains("\\u") {
                serde_json::from_str::<AudioApart>(json)?.name_the_audio();
            }
            let patch: Self = serde_json::from_str(json)?;
            patch.validate()?;
            Ok(patch)
        })
        .unwrap_or(Err(Error::SamplesTooLarge))
    }

    /// The patch's file. Sampled audio is held apart from the fields, each distinct one once and
    /// exactly, and a channel names the one it plays by its place: slices of a long sample cost a
    /// few numbers each. A patch without samples has no such list.
    pub fn to_json_pretty(&self) -> Result<String, Error> {
        self.validate()?;
        let audio = AudioToWrite::of(self.sampled_audio());
        let mut json = self.fields(&audio)?;
        if !audio.audio.is_empty() {
            json.reserve_exact(bytes_of_the_list(&audio.audio));
            json.truncate(json.len() - CLOSES.len());
            for (place, samples) in audio.audio.iter().enumerate() {
                let before = if place == 0 { LIST_OPENS } else { BETWEEN };
                json.extend_from_slice(before.as_bytes());
                exact_audio::write(samples, &mut json);
            }
            json.extend_from_slice(LIST_CLOSES.as_bytes());
            json.extend_from_slice(CLOSES.as_bytes());
        }
        String::from_utf8(json).map_err(|error| Error::InvalidPatch(error.to_string()))
    }

    /// How many bytes `to_json_pretty` writes, worked out without writing the audio.
    pub fn written_bytes(&self) -> Result<usize, Error> {
        let audio = AudioToWrite::of(self.sampled_audio());
        Ok(self.fields(&audio)?.len() + bytes_of_the_list(&audio.audio))
    }

    /// The file but for its list of audio.
    fn fields(&self, audio: &AudioToWrite) -> Result<Vec<u8>, Error> {
        Ok(audio.writing_places(|| serde_json::to_vec_pretty(self))?)
    }

    /// Every channel of sampled audio, repeats too: those that share one copy in memory are at one
    /// address.
    pub fn sampled_audio(&self) -> impl Iterator<Item = &SampleData> {
        self.oscillators
            .iter()
            .flat_map(|oscillator| {
                oscillator
                    .sample
                    .iter()
                    .chain(oscillator.sample_zones.iter().map(|zone| &zone.sample))
            })
            .flat_map(crate::SampleOscillator::channels)
    }

    /// Resolve the original `sync: {...}` JSON representation as sync mode.
    pub fn effective_oscillator_mode(&self) -> OscillatorMode {
        if self.oscillator_mode == OscillatorMode::Mix && self.sync.is_some() {
            OscillatorMode::Sync
        } else {
            self.oscillator_mode
        }
    }

    pub fn uses_sync(&self) -> bool {
        self.effective_oscillator_mode() == OscillatorMode::Sync
    }

    /// Whether oscillator `index` tracks the played MIDI key (and is therefore transposed before
    /// live playback clamps frequencies under Nyquist).
    pub fn oscillator_tracks_key(&self, index: usize) -> bool {
        self.pitch_tracking
            && self
                .oscillators
                .get(index)
                .is_some_and(|oscillator| oscillator.waveform != crate::Waveform::Noise)
            && !(index == 1 && self.effective_oscillator_mode() == OscillatorMode::Ring2)
    }

    /// Whether any sample oscillator or key zone carries discrete stereo audio.
    pub fn has_stereo_sample(&self) -> bool {
        self.oscillators
            .iter()
            .filter(|oscillator| oscillator.waveform == crate::Waveform::Sample)
            .any(|oscillator| {
                oscillator
                    .sample
                    .as_ref()
                    .is_some_and(crate::SampleOscillator::is_stereo)
                    || oscillator
                        .sample_zones
                        .iter()
                        .any(|zone| zone.sample.is_stereo())
            })
    }

    /// Whether the output stage should apply the legacy post-limiter DC blocker
    /// for synced oscillators that do not block DC per voice.
    pub fn uses_output_dc_block(&self) -> bool {
        self.uses_sync()
            && self
                .sync
                .as_ref()
                .is_none_or(|sync| sync.dc_block_hz == 0.0)
    }

    pub fn effective_performance_values(&self) -> [f32; PERFORMANCE_SOURCE_COUNT] {
        self.performance
            .as_ref()
            .map_or(CENTERED_PERFORMANCE_VALUES, |patchbay| patchbay.values)
    }

    pub fn effective_performance_routes(&self) -> Cow<'_, [PerformanceRoute]> {
        effective_routes_for(self)
    }

    pub fn performance_mut_or_insert_legacy(&mut self) -> &mut PerformancePatchbay {
        self.performance
            .get_or_insert_with(PerformancePatchbay::default)
    }

    pub fn with_applied_performance(&self) -> Cow<'_, Patch> {
        let Some(patchbay) = &self.performance else {
            return Cow::Borrowed(self);
        };
        if patchbay.is_centered() {
            return Cow::Borrowed(self);
        }
        Cow::Owned(apply_to_patch(self, patchbay.values))
    }

    pub fn performance_send_deltas(&self) -> [f32; SEND_COUNT] {
        let Some(patchbay) = &self.performance else {
            return [0.0; SEND_COUNT];
        };
        if patchbay.is_centered() {
            return [0.0; SEND_COUNT];
        }
        send_gain_deltas(self, patchbay.values)
    }

    /// The most a render of this patch's notes may allocate past the last note's end, in
    /// seconds, whatever the project, the tempo and the automation: the amplitude release once
    /// the performance routes are applied — a voice ends there, whatever its other envelopes
    /// still hold — and the delay insert's longest tail, the waveshaper adding none; and a frame
    /// at the lowest rate for the release's rounding to frames.
    pub fn tail_seconds(&self) -> f64 {
        self.held_tail_seconds()
            + self
                .with_applied_performance()
                .delay
                .as_ref()
                .map_or(0.0, crate::delay::longest_tail_seconds)
    }

    /// The part of `tail_seconds` a track's own sound is rendered through, before it is mixed: the
    /// release alone. The delay rings only while the track is mixed, one track at a time.
    pub fn held_tail_seconds(&self) -> f64 {
        f64::from(self.with_applied_performance().envelope.release_seconds)
            + LOWEST_RATE_FRAME_SECONDS
    }

    pub(crate) fn sync_ratio(&self) -> f32 {
        self.sync.as_ref().map_or(1.5, |sync| sync.ratio)
    }

    pub fn lfos(&self) -> impl Iterator<Item = &Lfo> {
        self.lfo.iter().chain(self.modulation.iter())
    }

    pub fn lfo_count(&self) -> usize {
        self.lfos().count()
    }

    pub fn lfo_mut(&mut self, index: usize) -> Option<&mut Lfo> {
        match (self.lfo.is_some(), index) {
            (true, 0) => self.lfo.as_mut(),
            (true, _) => self.modulation.get_mut(index - 1),
            (false, _) => self.modulation.get_mut(index),
        }
    }

    pub fn add_lfo(&mut self) {
        if self.lfo_count() >= 8 {
            return;
        }
        if self.lfo.is_none() && self.modulation.is_empty() {
            self.lfo = Some(Lfo::default());
        } else {
            self.modulation.push(Lfo::default());
        }
    }

    pub fn remove_lfo(&mut self, index: usize) {
        if index >= self.lfo_count() {
            return;
        }
        if self.lfo.is_none() {
            if index < self.modulation.len() {
                self.modulation.remove(index);
            }
        } else if index == 0 {
            self.lfo = if self.modulation.is_empty() {
                None
            } else {
                Some(self.modulation.remove(0))
            };
        } else if index <= self.modulation.len() {
            self.modulation.remove(index - 1);
        }
        // Routes follow their target lane when its index shifts. Removing the
        // target disconnects that route rather than silently redirecting it.
        for lfo in self.lfo.iter_mut().chain(self.modulation.iter_mut()) {
            if lfo.target_lfo == Some(index) {
                lfo.target_lfo = None;
                lfo.lfo_rate_depth = 0.0;
                if lfo.destination == LfoDestination::LfoRate {
                    lfo.destination = LfoDestination::Pitch;
                    lfo.depth_cents = 0.0;
                }
            } else if let Some(target) = &mut lfo.target_lfo
                && *target > index
            {
                *target -= 1;
            }
        }
        for aux in [&mut self.aux_envelope, &mut self.aux_envelope_2]
            .into_iter()
            .flatten()
        {
            if aux.target_lfo == Some(index) {
                aux.target_lfo = None;
                aux.lfo_rate_depth = 0.0;
            } else if let Some(target) = &mut aux.target_lfo
                && *target > index
            {
                *target -= 1;
            }
        }
        if let Some(performance) = &mut self.performance {
            performance.remove_lfo(index);
        }
    }

    pub fn validate(&self) -> Result<(), Error> {
        self.validate_with_live_headroom(false)
    }

    /// Validates a patch for [`crate::LiveSynth`], allowing key-tracking oscillators to keep base
    /// frequencies up to the highest supported patch rate's Nyquist so live note-on transposes
    /// before clamping to the output context's rate.
    pub fn validate_for_live(&self) -> Result<(), Error> {
        self.validate_with_live_headroom(true)
    }

    fn validate_with_live_headroom(&self, live_pitch_headroom: bool) -> Result<(), Error> {
        if !(LOWEST_SAMPLE_RATE..=HIGHEST_SAMPLE_RATE).contains(&self.sample_rate) {
            return Err(invalid("sample_rate must be between 8000 and 192000"));
        }
        if !self.duration_seconds.is_finite()
            || self.duration_seconds <= 0.0
            || self.duration_seconds > MAX_DURATION_SECONDS
        {
            return Err(invalid("duration_seconds must be between 0 and 60"));
        }
        if !self.gain.is_finite() || !(0.0..=1.0).contains(&self.gain) {
            return Err(invalid("gain must be between 0 and 1"));
        }
        if self
            .send_gains
            .iter()
            .any(|gain| !gain.is_finite() || !(0.0..=1.0).contains(gain))
        {
            return Err(invalid("send gains must be between 0 and 1"));
        }
        if !self.pitch_gain_per_octave.is_finite()
            || !(-2.0..=2.0).contains(&self.pitch_gain_per_octave)
        {
            return Err(invalid("pitch_gain_per_octave must be between -2 and 2"));
        }
        if !self.pitch_bend_range_semitones.is_finite()
            || self.pitch_bend_range_semitones <= 0.0
            || self.pitch_bend_range_semitones > 24.0
        {
            return Err(invalid(
                "pitch bend range must be between 0 and 24 semitones",
            ));
        }
        if !self.velocity_exponent.is_finite() || !(0.0..=4.0).contains(&self.velocity_exponent) {
            return Err(invalid("velocity_exponent must be between 0 and 4"));
        }
        if !self.glide_seconds.is_finite()
            || !(0.0..=MAX_DURATION_SECONDS).contains(&self.glide_seconds)
        {
            return Err(invalid("glide_seconds must be between 0 and 60"));
        }
        if !self.velocity_filter_octaves.is_finite()
            || !(-4.0..=4.0).contains(&self.velocity_filter_octaves)
        {
            return Err(invalid("velocity_filter_octaves must be between -4 and 4"));
        }
        if self.accent_velocity_threshold > 127
            || !self.accent_filter_octaves.is_finite()
            || !self.accent_gain.is_finite()
            || !(0.0..=1.0).contains(&self.accent_gain)
        {
            return Err(invalid("accent settings must be valid"));
        }
        if self.midi_program.is_some_and(|program| program > 127) {
            return Err(invalid("midi_program must be between 0 and 127"));
        }
        if self.oscillators.is_empty() || self.oscillators.len() > 8 {
            return Err(invalid("a patch needs between 1 and 8 oscillators"));
        }
        if matches!(
            self.oscillator_mode,
            OscillatorMode::Ring | OscillatorMode::Ring2
        ) && self.oscillators.len() < 2
        {
            return Err(invalid("ring mode needs Osc A and Osc B"));
        }
        if self
            .polyphony
            .is_some_and(|voices| !(1..=32).contains(&voices))
        {
            return Err(invalid("polyphony must be between 1 and 32 voices"));
        }
        if self
            .oscillators
            .iter()
            .filter(|oscillator| oscillator.waveform == crate::Waveform::Sample)
            .count()
            > 1
        {
            return Err(invalid("a patch supports one sample oscillator"));
        }

        let nyquist = self.sample_rate as f32 / 2.0;
        for (index, oscillator) in self.oscillators.iter().enumerate() {
            let max_frequency = if live_pitch_headroom && self.oscillator_tracks_key(index) {
                HIGHEST_SAMPLE_RATE as f32 / 2.0
            } else {
                nyquist
            };
            if !oscillator.amplitude.is_finite() || !(0.0..=1.0).contains(&oscillator.amplitude) {
                return Err(invalid("oscillator amplitude must be between 0 and 1"));
            }
            if !oscillator.detune_cents.is_finite() {
                return Err(invalid("oscillator detune_cents must be finite"));
            }
            if !oscillator.pulse_width.is_finite()
                || !(0.01..=0.99).contains(&oscillator.pulse_width)
            {
                return Err(invalid(
                    "oscillator pulse_width must be between 0.01 and 0.99",
                ));
            }
            for frequency in [oscillator.start_frequency_hz, oscillator.end_frequency_hz] {
                if !frequency.is_finite() || frequency <= 0.0 || frequency > max_frequency {
                    return Err(invalid(
                        "oscillator frequencies must be positive and no higher than Nyquist",
                    ));
                }
            }
            if oscillator.waveform == crate::Waveform::Sample
                && oscillator.sample.is_none()
                && oscillator.sample_zones.is_empty()
            {
                return Err(invalid("a sample oscillator needs embedded sample audio"));
            }
            if oscillator.sample.is_some() && !oscillator.sample_zones.is_empty() {
                return Err(invalid(
                    "use either a legacy sample or explicit sample_zones, not both",
                ));
            }
            if let Some(sample) = &oscillator.sample {
                sample.validate()?;
            }
            validate_sample_zones(&oscillator.sample_zones)?;
        }

        if self.modal_partials.len() > 16 {
            return Err(invalid("a patch supports at most 16 modal partials"));
        }
        for partial in &self.modal_partials {
            partial.validate()?;
        }
        if let Some(sync) = &self.sync {
            sync.validate()?;
        }
        if let Some(unison) = &self.unison {
            unison.validate()?;
        }

        validate_envelope(&self.envelope)?;
        if self.duration_seconds + self.envelope.release_seconds > MAX_DURATION_SECONDS {
            return Err(invalid("duration plus release cannot exceed 60 seconds"));
        }
        if let Some(envelope) = &self.filter_envelope {
            validate_envelope(envelope)?;
            if self.duration_seconds + envelope.release_seconds > MAX_DURATION_SECONDS {
                return Err(invalid(
                    "duration plus filter-envelope release cannot exceed 60 seconds",
                ));
            }
        }
        for aux in [self.aux_envelope.as_ref(), self.aux_envelope_2.as_ref()]
            .into_iter()
            .flatten()
        {
            validate_envelope(&aux.envelope)?;
            if self.duration_seconds + aux.envelope.release_seconds > MAX_DURATION_SECONDS {
                return Err(invalid(
                    "duration plus auxiliary-envelope release cannot exceed 60 seconds",
                ));
            }
            if !aux.amplitude_depth.is_finite()
                || !(-1.0..=1.0).contains(&aux.amplitude_depth)
                || !aux.pitch_depth_cents.is_finite()
                || !(-2_400.0..=2_400.0).contains(&aux.pitch_depth_cents)
                || !aux.pulse_width_depth.is_finite()
                || !(-0.99..=0.99).contains(&aux.pulse_width_depth)
                || !aux.sync_ratio_depth.is_finite()
                || !(-16.0..=16.0).contains(&aux.sync_ratio_depth)
                || !aux.filter_cutoff_depth_octaves.is_finite()
                || !(-12.0..=12.0).contains(&aux.filter_cutoff_depth_octaves)
                || !aux.filter_resonance_depth.is_finite()
                || !(-1.0..=1.0).contains(&aux.filter_resonance_depth)
                || !aux.oscillator_mix_depth.is_finite()
                || !(-1.0..=1.0).contains(&aux.oscillator_mix_depth)
                || !aux.lfo_rate_depth.is_finite()
                || !(-4.0..=4.0).contains(&aux.lfo_rate_depth)
                || (aux.lfo_rate_depth != 0.0 && aux.target_lfo.is_none())
                || aux
                    .target_lfo
                    .is_some_and(|target| target >= self.lfo_count())
            {
                return Err(invalid(
                    "auxiliary-envelope oscillator, filter, and LFO-rate routes must be valid",
                ));
            }
        }
        if let Some(filter) = &self.filter
            && (!filter.cutoff_hz.is_finite()
                || filter.cutoff_hz <= 0.0
                || filter.cutoff_hz >= nyquist
                || !filter.envelope_amount.is_finite()
                || !filter.resonance.is_finite()
                || !(0.0..=1.0).contains(&filter.resonance)
                || !(1..=4).contains(&filter.stages)
                || !filter.key_tracking_ratio.is_finite()
                || !(0.0..=2.0).contains(&filter.key_tracking_ratio))
        {
            return Err(invalid(
                "filter cutoff, modulation, stages, and key tracking must be valid",
            ));
        }
        if self.lfo_count() > 8 {
            return Err(invalid("a patch supports at most 8 LFO lanes"));
        }
        for (index, lfo) in self.lfos().enumerate() {
            if !lfo.rate_hz.is_finite()
                || lfo.rate_hz < 0.0
                || lfo
                    .beats_per_cycle
                    .is_some_and(|beats| !beats.is_finite() || !(0.001..=64.0).contains(&beats))
                || (lfo.phase_sync == LfoPhaseSync::Beat && lfo.beats_per_cycle.is_none())
                || !lfo.depth_cents.is_finite()
                || !lfo.fade_in_seconds.is_finite()
                || !(0.0..=MAX_DURATION_SECONDS).contains(&lfo.fade_in_seconds)
                || !lfo.pulse_width_depth.is_finite()
                || !(-0.99..=0.99).contains(&lfo.pulse_width_depth)
                || !lfo.sync_ratio_depth.is_finite()
                || !(-16.0..=16.0).contains(&lfo.sync_ratio_depth)
                || !lfo.filter_cutoff_depth.is_finite()
                || !(-12.0..=12.0).contains(&lfo.filter_cutoff_depth)
                || !lfo.filter_resonance_depth.is_finite()
                || !(-1.0..=1.0).contains(&lfo.filter_resonance_depth)
                || !lfo.oscillator_mix_depth.is_finite()
                || !(-1.0..=1.0).contains(&lfo.oscillator_mix_depth)
                || !lfo.amplitude_depth.is_finite()
                || !(-1.0..=1.0).contains(&lfo.amplitude_depth)
                || !lfo.amplitude_transition_seconds.is_finite()
                || !(0.0..=0.1).contains(&lfo.amplitude_transition_seconds)
                || !lfo.lfo_rate_depth.is_finite()
                || !(-4.0..=4.0).contains(&lfo.lfo_rate_depth)
                || (lfo.destination == LfoDestination::LfoRate
                    && lfo
                        .target_lfo
                        .is_none_or(|target| target >= self.lfo_count() || target == index))
            {
                return Err(invalid("lfo rate and destination depths must be valid"));
            }
        }
        if let Some(waveshaper) = &self.waveshaper {
            waveshaper.validate()?;
        }
        if let Some(delay) = &self.delay {
            delay.validate()?;
        }
        if let Some(performance) = &self.performance {
            performance.validate(self.lfo_count())?;
        }
        Ok(())
    }
}

fn validate_envelope(envelope: &Envelope) -> Result<(), Error> {
    for duration in [
        envelope.attack_seconds,
        envelope.decay_seconds,
        envelope.release_seconds,
    ] {
        if !duration.is_finite() || !(0.0..=MAX_DURATION_SECONDS).contains(&duration) {
            return Err(invalid("envelope durations must be between 0 and 60"));
        }
    }
    if !envelope.sustain_level.is_finite() || !(0.0..=1.0).contains(&envelope.sustain_level) {
        return Err(invalid("envelope sustain_level must be between 0 and 1"));
    }
    Ok(())
}

fn invalid(message: &str) -> Error {
    Error::InvalidPatch(message.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Waveform;

    /// Slices of one stereo sound and a zone of another, among them values no decimal of a few
    /// digits holds.
    fn sliced(slices: usize) -> Patch {
        let wave = |step: f32| {
            (0..4_800)
                .map(|frame| (frame as f32 * step).sin() / 3.0)
                .collect()
        };
        let sound = crate::SampleOscillator::new_stereo(wave(0.01), wave(0.013), 48_000);
        let mut patch = Patch::default();
        patch.oscillators[0].waveform = Waveform::Sample;
        patch.oscillators[0].sample_zones = sound.keyboard_slices(0, 126, slices).unwrap();
        let mut odd = wave(0.02);
        odd[..2].copy_from_slice(&[-0.0, f32::MIN_POSITIVE / 7.0]);
        patch.oscillators[0]
            .sample_zones
            .push(crate::SampleZone::new(
                127,
                127,
                crate::SampleOscillator::new(odd, 48_000),
            ));
        patch
    }

    /// As every patch was written before its audio was held apart.
    fn in_the_old_form(patch: &Patch) -> String {
        serde_json::to_string_pretty(patch).unwrap()
    }

    #[test]
    fn a_patch_with_samples_is_written_with_each_audio_once_and_exactly() {
        let patch = sliced(127);
        let json = patch.to_json_pretty().unwrap();
        assert_eq!(patch.written_bytes().unwrap(), json.len());
        let file: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(file["audio"].as_array().unwrap().len(), 3);
        let zones = file["oscillators"][0]["sample_zones"].as_array().unwrap();
        assert_eq!(zones.len(), 128);
        assert_eq!(zones[126]["sample"]["samples"], 0);
        assert_eq!(zones[126]["sample"]["right_samples"], 1);
        assert_eq!(zones[127]["sample"]["samples"], 2);
        assert!(zones[0].get("identity").is_none());

        let read = Patch::from_json(&json).unwrap();
        assert_eq!(read, patch);
        for (read, written) in read.sampled_audio().zip(patch.sampled_audio()) {
            let bits = |samples: &SampleData| -> Vec<u32> {
                samples.iter().map(|sample| sample.to_bits()).collect()
            };
            assert_eq!(bits(read), bits(written));
        }
    }

    #[test]
    fn the_old_and_the_new_form_read_to_the_same_values_and_render_the_same() {
        let patch = sliced(5);
        let old = in_the_old_form(&patch);
        let new = patch.to_json_pretty().unwrap();
        assert!(!old.contains("\"audio\"") && new.contains("\"audio\""));
        let [old, new] = [old, new].map(|json| Patch::from_json(&json).unwrap());
        assert_eq!(old, new);
        assert_eq!(old, patch);
        let rendered = [&old, &new].map(|patch| crate::render(patch).unwrap());
        assert!(rendered[0].samples.iter().any(|sample| *sample != 0.0));
        assert!(rendered[0].samples == rendered[1].samples, "to the bit");
        let held = |patch: &Patch| {
            let audio = patch.sampled_audio().map(|samples| samples.as_ptr());
            audio.collect::<std::collections::HashSet<_>>().len()
        };
        assert_eq!([held(&old), held(&new)], [3, 3], "each audio once");
    }

    #[test]
    fn a_patch_without_samples_is_written_as_it_always_was() {
        for name in crate::PRESET_NAMES {
            let patch = crate::preset(name).unwrap();
            let json = patch.to_json_pretty().unwrap();
            assert_eq!(json, in_the_old_form(&patch), "{name}");
            assert_eq!(patch.written_bytes().unwrap(), json.len(), "{name}");
        }
    }

    #[test]
    fn channels_alike_to_the_bit_are_written_once_and_others_each_for_themselves() {
        for (right, written) in [([0.0, 0.5], 1), ([-0.0, 0.5], 2)] {
            let mut sample = crate::SampleOscillator::new(vec![0.0, 0.5], 48_000);
            sample.right_samples = Some(right.to_vec().into());
            let mut patch = Patch::default();
            patch.oscillators[0].sample = Some(sample);
            let json = patch.to_json_pretty().unwrap();
            assert_eq!(patch.written_bytes().unwrap(), json.len());
            let file: serde_json::Value = serde_json::from_str(&json).unwrap();
            assert_eq!(file["audio"].as_array().unwrap().len(), written);
            let read = Patch::from_json(&json).unwrap();
            let sample = read.oscillators[0].sample.as_ref().unwrap();
            let bits = |samples: &[f32]| [samples[0].to_bits(), samples[1].to_bits()];
            assert_eq!(bits(&sample.samples), bits(&[0.0, 0.5]));
            assert_eq!(bits(sample.right_samples.as_ref().unwrap()), bits(&right));
        }
    }

    #[test]
    fn audio_is_named_wherever_it_stands_in_the_file_and_only_where_it_is_there() {
        let mut letters = Vec::new();
        exact_audio::write(&[0.5, -0.5], &mut letters);
        let entry = String::from_utf8(letters).unwrap();
        let oscillators = |place: &str| {
            format!(
                r#""oscillators": [{{"waveform": "sample", "sample": {{"samples": {place}}}}}]"#
            )
        };
        let after = format!(r#"{{{}, "audio": ["{entry}"]}}"#, oscillators("0"));
        let before = format!(r#"{{"audio": ["{entry}"], {}}}"#, oscillators("0"));
        let escaped = after.replace("\"audio\"", r#""aud\u0069o""#);
        assert_ne!(escaped, after);
        for json in [after, before, escaped] {
            let read = Patch::from_json(&json).unwrap();
            let sample = read.oscillators[0].sample.as_ref().unwrap();
            assert_eq!(*sample.samples, [0.5, -0.5]);
        }
        for (place, audio, reason) in [
            ("1", entry.to_string(), "the file holds no audio 1"),
            ("-1", entry.to_string(), "invalid type: integer `-1`"),
            (
                "0",
                "AAAA".to_owned(),
                "expected samples as 32-bit values in base64",
            ),
        ] {
            let json = format!(r#"{{{}, "audio": ["{audio}"]}}"#, oscillators(place));
            let refused = Patch::from_json(&json).unwrap_err().to_string();
            assert!(refused.contains(reason), "{refused}");
        }
        let left = Patch::from_json(&format!("{{{}}}", oscillators("0")));
        assert!(left.is_err(), "no audio is left from the patch before");
    }

    #[test]
    fn a_patch_read_within_a_limit_counts_each_distinct_sample_once_and_shares_it() {
        let zone = |low_key, first: f32| {
            let audio = (0..100).map(|frame| first + frame as f32 / 1000.0);
            crate::SampleZone::new(
                low_key,
                low_key,
                crate::SampleOscillator::new(audio.collect(), 48_000),
            )
        };
        let mut patch = Patch::default();
        patch.oscillators[0].waveform = Waveform::Sample;
        patch.oscillators[0].sample_zones = vec![zone(60, 0.0), zone(61, 0.0), zone(62, 0.5)];
        for json in [in_the_old_form(&patch), patch.to_json_pretty().unwrap()] {
            let read = Patch::from_json_within(&json, 800).unwrap();
            assert_eq!(read, patch);
            let audio = |index: usize| {
                read.oscillators[0].sample_zones[index]
                    .sample
                    .samples
                    .as_ptr()
            };
            assert_eq!(audio(0), audio(1));
            assert_ne!(audio(0), audio(2));
            for limit in [799, 400, 396, 0] {
                assert!(
                    matches!(
                        Patch::from_json_within(&json, limit),
                        Err(Error::SamplesTooLarge)
                    ),
                    "{limit}"
                );
            }
            assert_eq!(Patch::from_json(&json).unwrap(), patch, "no limit is left");
        }
        assert!(matches!(
            Patch::from_json_within("{", 800),
            Err(Error::Json(_))
        ));
    }

    #[test]
    fn removing_lfo_keeps_routes_on_their_original_lane_or_disconnects_them() {
        let mut patch = Patch::default();
        for _ in 0..3 {
            patch.add_lfo();
        }
        let source = patch.lfo_mut(0).unwrap();
        source.destination = LfoDestination::LfoRate;
        source.target_lfo = Some(2);
        source.lfo_rate_depth = 0.5;
        patch.aux_envelope = Some(AuxEnvelope {
            target_lfo: Some(1),
            lfo_rate_depth: 1.0,
            ..Default::default()
        });
        patch.aux_envelope_2 = Some(AuxEnvelope {
            target_lfo: Some(2),
            lfo_rate_depth: -0.5,
            ..Default::default()
        });
        patch.validate().unwrap();
        patch.remove_lfo(1);
        patch.validate().unwrap();
        assert_eq!(patch.lfo.as_ref().unwrap().target_lfo, Some(1));
        assert_eq!(patch.aux_envelope.as_ref().unwrap().target_lfo, None);
        assert_eq!(patch.aux_envelope.as_ref().unwrap().lfo_rate_depth, 0.0);
        assert_eq!(patch.aux_envelope_2.as_ref().unwrap().target_lfo, Some(1));
        patch.remove_lfo(1);
        patch.validate().unwrap();
        assert_eq!(
            patch.lfo.as_ref().unwrap().destination,
            LfoDestination::Pitch
        );
        assert_eq!(patch.lfo.as_ref().unwrap().depth_cents, 0.0);
        assert_eq!(patch.aux_envelope_2.as_ref().unwrap().target_lfo, None);
        patch.remove_lfo(0);
        patch.validate().unwrap();
        assert_eq!(patch.lfo_count(), 0);
    }

    #[test]
    fn adding_an_lfo_to_modulation_only_patch_preserves_route_indices() {
        let mut patch = Patch {
            modulation: vec![Lfo::default()],
            aux_envelope: Some(AuxEnvelope {
                target_lfo: Some(0),
                lfo_rate_depth: 0.5,
                ..Default::default()
            }),
            ..Default::default()
        };
        patch.modulation[0].rate_hz = 3.0;
        patch.add_lfo();
        patch.validate().unwrap();
        assert_eq!(patch.lfos().next().unwrap().rate_hz, 3.0);
        assert_eq!(patch.aux_envelope.unwrap().target_lfo, Some(0));
    }

    #[test]
    fn json_round_trip_preserves_the_patch() {
        let mut patch = Patch {
            name: "Test tone".to_owned(),
            send_gains: [0.25, 0.75],
            invert_amp_envelope: true,
            midi_program: Some(80),
            oscillator_mode: OscillatorMode::Sync,
            sync: Some(OscillatorSync::default()),
            voice_mode: VoiceMode::Mono,
            unison: Some(Unison::default()),
            filter: Some(Filter {
                mode: crate::FilterMode::BandPass,
                stages: 4,
                ..Filter::default()
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.02,
                decay_seconds: 0.04,
                sustain_level: 0.3,
                release_seconds: 0.08,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.01,
                    decay_seconds: 0.03,
                    sustain_level: 0.4,
                    release_seconds: 0.06,
                },
                amplitude_depth: -0.5,
                pitch_depth_cents: 700.0,
                pulse_width_depth: -0.35,
                sync_ratio_depth: 1.25,
                filter_cutoff_depth_octaves: -3.0,
                filter_resonance_depth: -0.6,
                oscillator_mix_depth: -0.45,
                target_lfo: Some(0),
                lfo_rate_depth: 1.5,
            }),
            aux_envelope_2: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.04,
                    decay_seconds: 0.02,
                    sustain_level: 0.7,
                    release_seconds: 0.01,
                },
                amplitude_depth: 0.25,
                pitch_depth_cents: -450.0,
                pulse_width_depth: 0.2,
                sync_ratio_depth: -0.75,
                filter_cutoff_depth_octaves: 2.0,
                filter_resonance_depth: 0.35,
                oscillator_mix_depth: 0.55,
                target_lfo: Some(1),
                lfo_rate_depth: -2.0,
            }),
            waveshaper: Some(Waveshaper {
                drive: 9.0,
                contour: -0.4,
                level: 0.65,
            }),
            delay: Some(Delay::default()),
            lfo: Some(Lfo {
                rate_hz: 6.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                depth_cents: 25.0,
                waveform: crate::LfoWaveform::RandomRamp,
                fade_in_seconds: 1.25,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                destination: crate::LfoDestination::FilterResonance,
                filter_resonance_depth: -0.65,
                oscillator_mix_depth: 0.75,
                ..Lfo::default()
            }],
            ..Patch::default()
        };
        patch.oscillators[0].waveform = Waveform::Sample;
        patch.oscillators[0].sample = Some(crate::SampleOscillator {
            name: "Embedded source".to_owned(),
            samples: vec![0.0, 0.5, -0.5, 0.0].into(),
            right_samples: None,
            sample_rate: 48_000,
            root_frequency_hz: 220.0,
            direction: crate::SampleDirection::ForwardReverse,
            playback_start_frame: 0,
            playback_end_frame: None,
            loop_enabled: true,
            loop_start_frame: 1,
            loop_end_frame: Some(3),
        });
        let json = patch.to_json_pretty().unwrap();
        let decoded = Patch::from_json(&json).unwrap();
        assert_eq!(decoded, patch);
    }

    #[test]
    fn missing_json_fields_use_useful_defaults() {
        let patch = Patch::from_json("{}").unwrap();
        assert_eq!(patch.sample_rate, 48_000);
        assert_eq!(patch.oscillators.len(), 1);
        assert_eq!(patch.filter_envelope, None);
        assert_eq!(patch.send_gains, [0.0; SEND_COUNT]);
        assert!(!patch.invert_amp_envelope);
        assert_eq!(patch.aux_envelope, None);
        assert_eq!(patch.aux_envelope_2, None);
        assert_eq!(patch.waveshaper, None);
        assert!(!patch.to_json_pretty().unwrap().contains("aux_envelope_2"));
        assert_eq!(patch.oscillators[0].sample, None);
    }

    #[test]
    fn patch_send_gains_are_validated() {
        for value in [-0.1, 1.1, f32::NAN] {
            let patch = Patch {
                send_gains: [0.0, value],
                ..Patch::default()
            };
            assert!(patch.validate().is_err());
        }
    }

    #[test]
    fn legacy_lfo_json_defaults_to_key_sync_and_immediate_fade_in() {
        let patch = Patch::from_json(r#"{"lfo": {"depth_cents": 20.0}}"#).unwrap();
        let lfo = patch.lfo.unwrap();
        assert_eq!(lfo.fade_in_seconds, 0.0);
        assert_eq!(lfo.phase_sync, LfoPhaseSync::Key);
        let invalid_beat = Patch {
            lfo: Some(Lfo {
                phase_sync: LfoPhaseSync::Beat,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        assert!(invalid_beat.validate().is_err());
        for fade_in_seconds in [-0.1, 60.1, f32::NAN] {
            let patch = Patch {
                lfo: Some(Lfo {
                    fade_in_seconds,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            assert!(patch.validate().is_err());
        }
    }

    #[test]
    fn legacy_auxiliary_json_keeps_its_slot_and_omits_the_disabled_second() {
        let patch = Patch::from_json(
            r#"{
                "aux_envelope": {
                    "envelope": {
                        "attack_seconds": 0.01,
                        "decay_seconds": 0.02,
                        "sustain_level": 0.5,
                        "release_seconds": 0.03
                    },
                    "amplitude_depth": -0.4,
                    "pitch_depth_cents": 300.0,
                    "filter_cutoff_depth_octaves": 2.0
                }
            }"#,
        )
        .unwrap();
        assert!(patch.aux_envelope.is_some());
        assert_eq!(patch.aux_envelope.as_ref().unwrap().pulse_width_depth, 0.0);
        assert_eq!(patch.aux_envelope.as_ref().unwrap().sync_ratio_depth, 0.0);
        assert_eq!(
            patch.aux_envelope.as_ref().unwrap().filter_resonance_depth,
            0.0
        );
        assert_eq!(
            patch.aux_envelope.as_ref().unwrap().oscillator_mix_depth,
            0.0
        );
        assert_eq!(patch.aux_envelope.as_ref().unwrap().target_lfo, None);
        assert_eq!(patch.aux_envelope.as_ref().unwrap().lfo_rate_depth, 0.0);
        assert_eq!(patch.aux_envelope_2, None);
        let json = patch.to_json_pretty().unwrap();
        assert!(json.contains("\"aux_envelope\""));
        assert!(!json.contains("aux_envelope_2"));
        assert_eq!(Patch::from_json(&json).unwrap(), patch);
    }

    #[test]
    fn legacy_sample_json_defaults_to_the_full_source_loop() {
        let patch = Patch::from_json(
            r#"{
                "oscillators": [{
                    "waveform": "sample",
                    "sample": {
                        "samples": [0.0, 0.5, -0.5, 0.0],
                        "sample_rate": 8000,
                        "root_frequency_hz": 220.0,
                        "loop_enabled": true
                    }
                }]
            }"#,
        )
        .unwrap();
        let sample = patch.oscillators[0].sample.as_ref().unwrap();
        assert_eq!(sample.loop_start_frame, 0);
        assert_eq!(sample.loop_end_frame, None);
        assert_eq!(sample.playback_range(), 0..4);
        assert_eq!(sample.direction, crate::SampleDirection::Forward);
        assert_eq!(sample.loop_range(), 0..4);
    }

    #[test]
    fn multi_sample_zone_json_round_trips_and_legacy_json_stays_unchanged() {
        let low = crate::SampleOscillator {
            name: "Low".to_owned(),
            loop_enabled: true,
            loop_start_frame: 1,
            loop_end_frame: Some(3),
            ..crate::SampleOscillator::new(vec![0.0, 0.25, -0.25, 0.0], 8_000)
        };
        let high = crate::SampleOscillator {
            name: "High".to_owned(),
            root_frequency_hz: 220.0,
            playback_start_frame: 1,
            playback_end_frame: Some(2),
            loop_start_frame: 1,
            ..crate::SampleOscillator::new(vec![0.5, -0.5], 8_000)
        };
        let patch = Patch {
            oscillators: vec![Oscillator {
                waveform: Waveform::Sample,
                sample_zones: vec![
                    crate::SampleZone::new(60, 127, high),
                    crate::SampleZone::new(0, 59, low),
                ],
                ..Oscillator::default()
            }],
            ..Patch::default()
        };
        let json = patch.to_json_pretty().unwrap();
        assert_eq!(Patch::from_json(&json).unwrap(), patch);

        let legacy = Patch::from_json(
            r#"{
                "oscillators": [{
                    "waveform": "sample",
                    "sample": {
                        "samples": [0.0, 0.5, -0.5],
                        "sample_rate": 8000,
                        "root_frequency_hz": 220.0
                    }
                }]
            }"#,
        )
        .unwrap();
        assert!(legacy.oscillators[0].sample_zones.is_empty());
        let legacy_json = legacy.to_json_pretty().unwrap();
        assert!(!legacy_json.contains("sample_zones"));
        assert!(!legacy_json.contains("playback_start_frame"));
        assert!(!legacy_json.contains("playback_end_frame"));
        for key in [0, 60, 127] {
            assert_eq!(
                legacy.oscillators[0].sample_for_key(key),
                legacy.oscillators[0].sample.as_ref()
            );
        }
    }

    #[test]
    fn sample_zone_validation_rejects_invalid_ranges_overlap_and_ambiguous_sources() {
        let sample = || crate::SampleOscillator::new(vec![0.0, 0.5, -0.5], 8_000);
        let valid = Patch {
            oscillators: vec![Oscillator {
                waveform: Waveform::Sample,
                sample_zones: vec![
                    crate::SampleZone::new(61, 127, sample()),
                    crate::SampleZone::new(0, 60, sample()),
                ],
                ..Oscillator::default()
            }],
            ..Patch::default()
        };
        assert!(valid.validate().is_ok());

        let mut invalid = Vec::new();
        for zone in [
            crate::SampleZone::new(61, 60, sample()),
            crate::SampleZone::new(0, 128, sample()),
        ] {
            let mut patch = valid.clone();
            patch.oscillators[0].sample_zones = vec![zone];
            invalid.push(patch);
        }
        for zones in [
            vec![
                crate::SampleZone::new(60, 127, sample()),
                crate::SampleZone::new(0, 60, sample()),
            ],
            vec![
                crate::SampleZone::new(0, 127, sample()),
                crate::SampleZone::new(60, 60, sample()),
            ],
        ] {
            let mut patch = valid.clone();
            patch.oscillators[0].sample_zones = zones;
            invalid.push(patch);
        }
        let mut ambiguous = valid.clone();
        ambiguous.oscillators[0].sample = Some(sample());
        invalid.push(ambiguous);
        let mut empty = valid;
        empty.oscillators[0].sample_zones[0].sample.samples = Vec::new().into();
        invalid.push(empty);

        for patch in invalid {
            assert!(patch.validate().is_err());
        }
    }

    #[test]
    fn legacy_sync_json_and_explicit_modes_remain_compatible() {
        let legacy = Patch::from_json(r#"{"sync":{"ratio":2.0}}"#).unwrap();
        assert_eq!(legacy.effective_oscillator_mode(), OscillatorMode::Sync);
        assert_eq!(legacy.voice_mode, VoiceMode::Poly);
        assert_eq!(Patch::from_json("{}").unwrap().voice_mode, VoiceMode::Poly);

        let mut ring = Patch {
            oscillator_mode: OscillatorMode::Ring,
            ..Patch::default()
        };
        assert!(ring.validate().is_err());
        ring.oscillators.push(Oscillator::default());
        ring.voice_mode = VoiceMode::Legato;
        let decoded = Patch::from_json(&ring.to_json_pretty().unwrap()).unwrap();
        assert_eq!(decoded, ring);
    }

    #[test]
    fn polyphony_is_opt_in_and_validated() {
        let legacy = Patch::from_json("{}").unwrap();
        assert_eq!(legacy.polyphony, None);
        assert!(!legacy.to_json_pretty().unwrap().contains("polyphony"));
        assert_eq!(Patch::default().polyphony, None);
        for name in crate::PRESET_NAMES {
            assert_eq!(crate::preset(name).unwrap().polyphony, None);
        }

        let configured = Patch {
            polyphony: Some(2),
            ..Patch::default()
        };
        let json = configured.to_json_pretty().unwrap();
        assert!(json.contains("\"polyphony\": 2"));
        assert_eq!(Patch::from_json(&json).unwrap(), configured);
        for polyphony in [0, 33, u8::MAX] {
            assert!(
                Patch {
                    polyphony: Some(polyphony),
                    ..Patch::default()
                }
                .validate()
                .is_err()
            );
        }
    }

    #[test]
    fn modulation_lanes_add_remove_and_preserve_order() {
        let mut patch = Patch::default();
        patch.add_lfo();
        patch.add_lfo();
        patch.add_lfo();
        for index in 0..3 {
            patch.lfo_mut(index).unwrap().rate_hz = (index + 1) as f32;
        }
        patch.remove_lfo(0);
        assert_eq!(patch.lfo_count(), 2);
        assert_eq!(patch.lfo_mut(0).unwrap().rate_hz, 2.0);
        assert_eq!(patch.lfo_mut(1).unwrap().rate_hz, 3.0);
        patch.remove_lfo(1);
        patch.remove_lfo(0);
        assert_eq!(patch.lfo_count(), 0);
        patch.add_lfo();
        assert_eq!(patch.lfo_count(), 1);
    }

    #[test]
    fn validation_rejects_invalid_audio_parameters() {
        let mut patch = Patch::default();
        patch.oscillators.clear();
        assert!(patch.validate().is_err());
        let patch = Patch {
            sample_rate: 0,
            ..Patch::default()
        };
        assert!(patch.validate().is_err());
        let mut patch = Patch::default();
        patch.oscillators[0].start_frequency_hz = f32::NAN;
        assert!(patch.validate().is_err());
        patch.oscillators[0].start_frequency_hz = 440.0;
        patch.filter_envelope = Some(Envelope {
            attack_seconds: f32::NAN,
            ..Envelope::default()
        });
        assert!(patch.validate().is_err());
    }

    #[test]
    fn validation_requires_one_valid_embedded_sample_oscillator() {
        let mut missing = Patch::default();
        missing.oscillators[0].waveform = Waveform::Sample;
        assert!(missing.validate().is_err());

        let valid = crate::SampleOscillator::new(vec![0.0, 0.5, -0.5], 8_000);
        let invalid = [
            crate::SampleOscillator::new(Vec::new(), 8_000),
            crate::SampleOscillator::new(vec![f32::NAN], 8_000),
            crate::SampleOscillator::new(vec![0.0], 4_000),
            crate::SampleOscillator::new(vec![0.0; 240_001], 8_000),
            crate::SampleOscillator {
                root_frequency_hz: 0.0,
                ..valid.clone()
            },
            crate::SampleOscillator {
                loop_start_frame: 1,
                loop_end_frame: Some(1),
                ..valid.clone()
            },
            crate::SampleOscillator {
                loop_start_frame: 2,
                loop_end_frame: Some(1),
                ..valid.clone()
            },
            crate::SampleOscillator {
                loop_end_frame: Some(4),
                ..valid.clone()
            },
            crate::SampleOscillator {
                playback_start_frame: 1,
                playback_end_frame: Some(1),
                loop_start_frame: 1,
                ..valid.clone()
            },
            crate::SampleOscillator {
                playback_end_frame: Some(4),
                ..valid.clone()
            },
            crate::SampleOscillator {
                playback_start_frame: 1,
                playback_end_frame: Some(3),
                loop_start_frame: 0,
                loop_end_frame: Some(3),
                ..valid.clone()
            },
            crate::SampleOscillator {
                loop_start_frame: 3,
                ..valid.clone()
            },
            crate::SampleOscillator {
                right_samples: Some(vec![0.0, 0.5].into()),
                ..valid.clone()
            },
            crate::SampleOscillator {
                right_samples: Some(vec![0.0, f32::NAN, 0.0].into()),
                ..valid.clone()
            },
        ];
        for sample in invalid {
            let mut patch = Patch::default();
            patch.oscillators[0].waveform = Waveform::Sample;
            patch.oscillators[0].sample = Some(sample);
            assert!(patch.validate().is_err());
        }

        let mut patch = Patch::default();
        patch.oscillators[0].waveform = Waveform::Sample;
        patch.oscillators[0].sample = Some(valid.clone());
        assert!(!patch.has_stereo_sample());
        assert!(patch.validate().is_ok());
        patch.oscillators[0].sample = Some(crate::SampleOscillator::new_stereo(
            vec![0.0, 0.5, -0.5],
            vec![0.5, 0.0, 0.25],
            8_000,
        ));
        assert!(patch.has_stereo_sample());
        patch.oscillators.push(patch.oscillators[0].clone());
        assert!(patch.validate().is_err());
    }

    #[test]
    fn validation_bounds_both_auxiliary_envelopes_and_signed_matrix_depths() {
        let valid = AuxEnvelope {
            amplitude_depth: -1.0,
            pitch_depth_cents: 2_400.0,
            pulse_width_depth: 0.99,
            sync_ratio_depth: 16.0,
            filter_cutoff_depth_octaves: -12.0,
            filter_resonance_depth: 1.0,
            oscillator_mix_depth: 1.0,
            target_lfo: Some(0),
            lfo_rate_depth: 4.0,
            ..AuxEnvelope::default()
        };
        let second_valid = AuxEnvelope {
            amplitude_depth: 0.5,
            pitch_depth_cents: -600.0,
            pulse_width_depth: -0.5,
            sync_ratio_depth: -16.0,
            filter_cutoff_depth_octaves: 4.0,
            filter_resonance_depth: -1.0,
            oscillator_mix_depth: -1.0,
            target_lfo: Some(0),
            lfo_rate_depth: -4.0,
            ..AuxEnvelope::default()
        };
        let invalid = [
            AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: f32::NAN,
                    ..Envelope::default()
                },
                ..valid.clone()
            },
            AuxEnvelope {
                envelope: Envelope {
                    release_seconds: 60.0,
                    ..Envelope::default()
                },
                ..valid.clone()
            },
            AuxEnvelope {
                amplitude_depth: -1.01,
                ..valid.clone()
            },
            AuxEnvelope {
                amplitude_depth: f32::NAN,
                ..valid.clone()
            },
            AuxEnvelope {
                pitch_depth_cents: 2_400.01,
                ..valid.clone()
            },
            AuxEnvelope {
                pulse_width_depth: -0.991,
                ..valid.clone()
            },
            AuxEnvelope {
                pulse_width_depth: f32::NAN,
                ..valid.clone()
            },
            AuxEnvelope {
                sync_ratio_depth: 16.01,
                ..valid.clone()
            },
            AuxEnvelope {
                sync_ratio_depth: -16.01,
                ..valid.clone()
            },
            AuxEnvelope {
                sync_ratio_depth: f32::NAN,
                ..valid.clone()
            },
            AuxEnvelope {
                filter_cutoff_depth_octaves: -12.01,
                ..valid.clone()
            },
            AuxEnvelope {
                filter_resonance_depth: 1.01,
                ..valid.clone()
            },
            AuxEnvelope {
                filter_resonance_depth: -1.01,
                ..valid.clone()
            },
            AuxEnvelope {
                filter_resonance_depth: f32::NAN,
                ..valid.clone()
            },
            AuxEnvelope {
                oscillator_mix_depth: 1.01,
                ..valid.clone()
            },
            AuxEnvelope {
                oscillator_mix_depth: -1.01,
                ..valid.clone()
            },
            AuxEnvelope {
                oscillator_mix_depth: f32::NAN,
                ..valid.clone()
            },
            AuxEnvelope {
                lfo_rate_depth: 4.01,
                ..valid.clone()
            },
            AuxEnvelope {
                lfo_rate_depth: -4.01,
                ..valid.clone()
            },
            AuxEnvelope {
                lfo_rate_depth: f32::NAN,
                ..valid.clone()
            },
            AuxEnvelope {
                target_lfo: None,
                lfo_rate_depth: 1.0,
                ..valid.clone()
            },
            AuxEnvelope {
                target_lfo: Some(1),
                ..valid.clone()
            },
        ];
        for invalid_aux in invalid {
            for second in [false, true] {
                let mut patch = Patch {
                    aux_envelope: Some(valid.clone()),
                    aux_envelope_2: Some(second_valid.clone()),
                    lfo: Some(Lfo::default()),
                    ..Patch::default()
                };
                if second {
                    patch.aux_envelope_2 = Some(invalid_aux.clone());
                } else {
                    patch.aux_envelope = Some(invalid_aux.clone());
                }
                assert!(patch.validate().is_err());
            }
        }
        let patch = Patch {
            aux_envelope: Some(valid),
            aux_envelope_2: Some(second_valid),
            lfo: Some(Lfo::default()),
            ..Patch::default()
        };
        assert!(patch.validate().is_ok());
    }

    #[test]
    fn validation_bounds_lfo_filter_resonance_depth() {
        for depth in [-1.0, 1.0] {
            let patch = Patch {
                lfo: Some(Lfo {
                    filter_resonance_depth: depth,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            assert!(patch.validate().is_ok());
        }
        for depth in [-1.01, 1.01, f32::NAN] {
            let patch = Patch {
                lfo: Some(Lfo {
                    filter_resonance_depth: depth,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            assert!(patch.validate().is_err());
        }
    }

    #[test]
    fn validation_bounds_lfo_oscillator_mix_depth() {
        for depth in [-1.0, 1.0] {
            let patch = Patch {
                lfo: Some(Lfo {
                    oscillator_mix_depth: depth,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            assert!(patch.validate().is_ok());
        }
        for depth in [-1.01, 1.01, f32::NAN] {
            let patch = Patch {
                lfo: Some(Lfo {
                    oscillator_mix_depth: depth,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            assert!(patch.validate().is_err());
        }
    }

    #[test]
    fn validation_bounds_phase6_velocity_and_modal_pitch_controls() {
        for exponent in [0.0, 1.0, 4.0] {
            Patch {
                velocity_exponent: exponent,
                ..Patch::default()
            }
            .validate()
            .unwrap();
        }
        for exponent in [-0.01, 4.01, f32::NAN] {
            assert!(
                Patch {
                    velocity_exponent: exponent,
                    ..Patch::default()
                }
                .validate()
                .is_err()
            );
        }
        for octaves in [-4.0, 0.0, 4.0] {
            Patch {
                velocity_filter_octaves: octaves,
                ..Patch::default()
            }
            .validate()
            .unwrap();
        }
        for octaves in [-4.01, 4.01, f32::NAN] {
            assert!(
                Patch {
                    velocity_filter_octaves: octaves,
                    ..Patch::default()
                }
                .validate()
                .is_err()
            );
        }
        for gain in [-2.0, 0.0, 2.0] {
            Patch {
                modal_partials: vec![ModalPartial {
                    pitch_gain_per_octave: gain,
                    ..ModalPartial::default()
                }],
                ..Patch::default()
            }
            .validate()
            .unwrap();
        }
        for gain in [-2.01, 2.01, f32::NAN] {
            assert!(
                Patch {
                    modal_partials: vec![ModalPartial {
                        pitch_gain_per_octave: gain,
                        ..ModalPartial::default()
                    }],
                    ..Patch::default()
                }
                .validate()
                .is_err()
            );
        }
    }

    #[test]
    fn validation_bounds_amplitude_lfo_transition_duration() {
        for transition in [0.0, 0.001, 0.1] {
            let patch = Patch {
                lfo: Some(Lfo {
                    destination: LfoDestination::Amplitude,
                    amplitude_transition_seconds: transition,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            assert!(patch.validate().is_ok());
        }
        for transition in [-0.001, 0.101, f32::NAN] {
            let patch = Patch {
                lfo: Some(Lfo {
                    destination: LfoDestination::Amplitude,
                    amplitude_transition_seconds: transition,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            assert!(patch.validate().is_err());
        }
    }
}
