//! Shared deterministic synthesis and conditioning primitives for built-in drum kits.
//! Every oscillator, noise source, filter, and diffuser is pure math with fixed seeds.

use std::f32::consts::{PI, TAU};

use evil_synth::Envelope;

use crate::{DrumFilter, DrumKit, DrumPad, KitPad, SampleDirection};

pub(super) const SAMPLE_RATE: u32 = 48_000;
const SECONDS_PER_FRAME: f32 = 1.0 / SAMPLE_RATE as f32;
const END_FADE_SECONDS: f32 = 0.003;
const DC_BLOCK_CUTOFF_HZ: f32 = 18.0;
const MAX_TARGET_PEAK: f32 = 0.96;
const HARD_PEAK_CEILING: f32 = 0.98;

/// Deterministic xorshift32 noise generator for reproducible percussion synthesis.
#[derive(Clone, Copy)]
pub(super) struct DeterministicNoise {
    state: u32,
}

impl DeterministicNoise {
    pub(super) fn new(seed: u32) -> Self {
        let non_zero = if seed == 0 { 0x9e37_79b9 } else { seed };
        Self { state: non_zero }
    }

    /// Uniform noise sample in `[-1.0, 1.0]`.
    pub(super) fn next_signed(&mut self) -> f32 {
        let mut value = self.state;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.state = value;
        (value >> 8) as f32 / 8_388_607.5 - 1.0
    }

    /// Uniform value in `[0.0, 1.0)`.
    pub(super) fn next_unit(&mut self) -> f32 {
        (self.next_signed() + 1.0) * 0.5
    }
}

pub(super) fn frame_count(duration_seconds: f32) -> usize {
    (duration_seconds * SAMPLE_RATE as f32).round().max(1.0) as usize
}

pub(super) fn time_at(frame_index: usize) -> f32 {
    frame_index as f32 * SECONDS_PER_FRAME
}

pub(super) fn sine(phase: f32) -> f32 {
    (phase * TAU).sin()
}

pub(super) fn triangle(phase: f32) -> f32 {
    1.0 - 4.0 * (phase.fract() - 0.5).abs()
}

pub(super) fn pulse(phase: f32, width: f32) -> f32 {
    if phase.fract() < width { 1.0 } else { -1.0 }
}

/// Band-softened sawtooth using a gentle odd/even harmonic rolloff for crisp non-harsh hits.
pub(super) fn soft_saw(phase: f32) -> f32 {
    let wrapped = phase.fract();
    let raw = 2.0 * wrapped - 1.0;
    raw - 0.14 * sine(phase * 2.0)
}

/// Integral of an exponentially decaying frequency sweep `end + (start - end) * exp(-t / decay)`.
pub(super) fn swept_phase(
    time_seconds: f32,
    start_hz: f32,
    end_hz: f32,
    sweep_decay_seconds: f32,
) -> f32 {
    let safe_decay = sweep_decay_seconds.max(0.000_2);
    end_hz * time_seconds
        + (start_hz - end_hz) * safe_decay * (1.0 - (-time_seconds / safe_decay).exp())
}

/// Integral of a two-stage pitch drop common to punchy analog and techno kicks.
pub(super) fn two_stage_swept_phase(
    time_seconds: f32,
    click_start_hz: f32,
    body_start_hz: f32,
    tail_hz: f32,
    fast_decay_seconds: f32,
    slow_decay_seconds: f32,
) -> f32 {
    let safe_fast = fast_decay_seconds.max(0.000_2);
    let safe_slow = slow_decay_seconds.max(0.000_5);
    tail_hz * time_seconds
        + (click_start_hz - body_start_hz) * safe_fast * (1.0 - (-time_seconds / safe_fast).exp())
        + (body_start_hz - tail_hz) * safe_slow * (1.0 - (-time_seconds / safe_slow).exp())
}

/// Six-oscillator inharmonic square bank typical of analog metallic hi-hats and cymbals.
pub(super) fn metallic_square_bank(time_seconds: f32, frequencies_hz: &[f32; 6]) -> f32 {
    let mut sum = 0.0_f32;
    for &frequency_hz in frequencies_hz {
        sum += pulse(frequency_hz * time_seconds, 0.5);
    }
    sum / 6.0
}

/// Two-operator phase-modulation voice with deterministic self-feedback on the modulator.
pub(super) struct FmOperatorPair {
    carrier_phase: f32,
    modulator_phase: f32,
    previous_modulator: f32,
}

impl FmOperatorPair {
    pub(super) fn new() -> Self {
        Self {
            carrier_phase: 0.0,
            modulator_phase: 0.0,
            previous_modulator: 0.0,
        }
    }

    pub(super) fn next_sample(
        &mut self,
        carrier_hz: f32,
        modulator_ratio: f32,
        modulation_index: f32,
        feedback_amount: f32,
    ) -> f32 {
        let modulator =
            (self.modulator_phase * TAU + feedback_amount * self.previous_modulator).sin();
        self.previous_modulator = modulator;
        let output = (self.carrier_phase * TAU + modulation_index * modulator).sin();
        self.carrier_phase = (self.carrier_phase + carrier_hz * SECONDS_PER_FRAME).fract();
        self.modulator_phase =
            (self.modulator_phase + carrier_hz * modulator_ratio * SECONDS_PER_FRAME).fract();
        output
    }
}

/// In-place first-order low-pass filter.
pub(super) fn apply_low_pass(samples: &mut [f32], cutoff_hz: f32) {
    let clamped_cutoff = cutoff_hz.clamp(20.0, SAMPLE_RATE as f32 * 0.45);
    let time_constant = 1.0 / (TAU * clamped_cutoff);
    let coefficient = SECONDS_PER_FRAME / (time_constant + SECONDS_PER_FRAME);
    let mut state = 0.0_f32;
    for sample in samples {
        state += coefficient * (*sample - state);
        *sample = state;
    }
}

/// In-place first-order high-pass filter.
pub(super) fn apply_high_pass(samples: &mut [f32], cutoff_hz: f32) {
    let clamped_cutoff = cutoff_hz.clamp(10.0, SAMPLE_RATE as f32 * 0.45);
    let time_constant = 1.0 / (TAU * clamped_cutoff);
    let coefficient = time_constant / (time_constant + SECONDS_PER_FRAME);
    let mut previous_input = 0.0_f32;
    let mut previous_output = 0.0_f32;
    for sample in samples {
        let current_input = *sample;
        let current_output = coefficient * (previous_output + current_input - previous_input);
        previous_input = current_input;
        previous_output = current_output;
        *sample = current_output;
    }
}

/// Cytomic-style trapezoidal state-variable filter with stable high-resonance behavior.
#[derive(Clone, Copy)]
pub(super) struct StateVariableFilter {
    integrator_one: f32,
    integrator_two: f32,
    cutoff_hz: f32,
    resonance: f32,
}

impl StateVariableFilter {
    pub(super) fn new(cutoff_hz: f32, resonance: f32) -> Self {
        Self {
            integrator_one: 0.0,
            integrator_two: 0.0,
            cutoff_hz: cutoff_hz.clamp(20.0, SAMPLE_RATE as f32 * 0.44),
            resonance: resonance.clamp(0.02, 0.985),
        }
    }

    pub(super) fn set_parameters(&mut self, cutoff_hz: f32, resonance: f32) {
        self.cutoff_hz = cutoff_hz.clamp(20.0, SAMPLE_RATE as f32 * 0.44);
        self.resonance = resonance.clamp(0.02, 0.985);
    }

    pub(super) fn process(&mut self, input: f32) -> FilterOutputs {
        let tangent = (PI * self.cutoff_hz * SECONDS_PER_FRAME).tan();
        let damping = 2.0 * (1.0 - self.resonance);
        let gain_one = 1.0 / (1.0 + tangent * (tangent + damping));
        let gain_two = tangent * gain_one;
        let gain_three = tangent * gain_two;

        let difference = input - self.integrator_two;
        let band_pass = gain_one * self.integrator_one + gain_two * difference;
        let low_pass =
            self.integrator_two + gain_two * self.integrator_one + gain_three * difference;
        let _high_pass = input - damping * band_pass - low_pass;

        self.integrator_one = 2.0 * band_pass - self.integrator_one;
        self.integrator_two = 2.0 * low_pass - self.integrator_two;

        FilterOutputs {
            low_pass,
            band_pass,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct FilterOutputs {
    pub(super) low_pass: f32,
    pub(super) band_pass: f32,
}

pub(super) fn apply_band_pass(samples: &mut [f32], cutoff_hz: f32, resonance: f32) {
    let mut filter = StateVariableFilter::new(cutoff_hz, resonance);
    for sample in samples {
        *sample = filter.process(*sample).band_pass;
    }
}

/// Symmetric soft saturation using hyperbolic tangent.
pub(super) fn soft_clip(sample: f32, drive: f32) -> f32 {
    let safe_drive = drive.max(0.01);
    (sample * safe_drive).tanh() / safe_drive.tanh()
}

/// Asymmetric saturation that introduces subtle even harmonics like iron or tube stages.
pub(super) fn asymmetric_drive(sample: f32, drive: f32) -> f32 {
    let shaped = (sample * drive + 0.16 * sample * sample).tanh();
    shaped * 0.92
}

/// Triangle wavefolder for gritty industrial harmonics.
pub(super) fn wavefold(sample: f32, drive: f32) -> f32 {
    let scaled = sample * drive;
    let period = (scaled + 1.0).rem_euclid(4.0);
    if period < 2.0 {
        period - 1.0
    } else {
        3.0 - period
    }
}

/// Deterministic amplitude bit-quantizer and sample-rate reducer.
pub(super) fn quantize_bits_and_rate(samples: &mut [f32], bits: u8, downsample_factor: usize) {
    let clamped_bits = bits.clamp(2, 16);
    let levels = (1_u32 << (clamped_bits - 1)) as f32;
    let factor = downsample_factor.max(1);
    let mut held = 0.0_f32;
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        if frame_index.is_multiple_of(factor) {
            held = (*sample * levels).round() / levels;
        }
        *sample = held;
    }
}

/// Short stereo feedback-comb diffuser for gated ambience and metallic resonance.
pub(super) fn apply_stereo_comb(
    input: &[f32],
    left_delay_ms: f32,
    right_delay_ms: f32,
    feedback: f32,
    damping_cutoff_hz: f32,
    wet_mix: f32,
) -> (Vec<f32>, Vec<f32>) {
    let left_delay_frames = frame_count(left_delay_ms * 0.001).max(1);
    let right_delay_frames = frame_count(right_delay_ms * 0.001).max(1);
    let mut left_buffer = vec![0.0_f32; left_delay_frames];
    let mut right_buffer = vec![0.0_f32; right_delay_frames];
    let mut left_position = 0_usize;
    let mut right_position = 0_usize;
    let mut left_damp = 0.0_f32;
    let mut right_damp = 0.0_f32;
    let time_constant = 1.0 / (TAU * damping_cutoff_hz.clamp(200.0, SAMPLE_RATE as f32 * 0.4));
    let damp_coefficient = SECONDS_PER_FRAME / (time_constant + SECONDS_PER_FRAME);

    let mut left_output = vec![0.0_f32; input.len()];
    let mut right_output = vec![0.0_f32; input.len()];
    let safe_feedback = feedback.clamp(-0.92, 0.92);
    let dry_mix = 1.0 - wet_mix.clamp(0.0, 1.0);
    let wet = wet_mix.clamp(0.0, 1.0);

    for (frame_index, &dry) in input.iter().enumerate() {
        let delayed_left = left_buffer[left_position];
        let delayed_right = right_buffer[right_position];
        left_damp += damp_coefficient * (delayed_left - left_damp);
        right_damp += damp_coefficient * (delayed_right - right_damp);
        left_buffer[left_position] = dry + left_damp * safe_feedback;
        right_buffer[right_position] = dry + right_damp * safe_feedback;
        left_position = (left_position + 1) % left_delay_frames;
        right_position = (right_position + 1) % right_delay_frames;
        left_output[frame_index] = dry * dry_mix + delayed_left * wet;
        right_output[frame_index] = dry * dry_mix + delayed_right * wet;
    }
    (left_output, right_output)
}

/// Decorrelated multi-tap all-pass stereo widener so mono cymbals open cleanly in stereo.
pub(super) fn widen_stereo_allpass(input: &[f32], seed: u32, spread: f32) -> (Vec<f32>, Vec<f32>) {
    let mut noise_generator = DeterministicNoise::new(seed);
    let left_taps = [
        frame_count(0.004_3 + noise_generator.next_unit() * 0.001_1),
        frame_count(0.011_7 + noise_generator.next_unit() * 0.002_2),
        frame_count(0.023_1 + noise_generator.next_unit() * 0.003_4),
    ];
    let right_taps = [
        frame_count(0.005_9 + noise_generator.next_unit() * 0.001_3),
        frame_count(0.013_9 + noise_generator.next_unit() * 0.002_5),
        frame_count(0.026_7 + noise_generator.next_unit() * 0.003_7),
    ];
    let left_diffuse = apply_allpass_chain(input, &left_taps, 0.56);
    let right_diffuse = apply_allpass_chain(input, &right_taps, -0.56);
    let amount = spread.clamp(0.0, 1.0);
    let left = input
        .iter()
        .zip(left_diffuse)
        .map(|(&dry, wet)| dry * (1.0 - amount) + wet * amount)
        .collect();
    let right = input
        .iter()
        .zip(right_diffuse)
        .map(|(&dry, wet)| dry * (1.0 - amount) + wet * amount)
        .collect();
    (left, right)
}

fn apply_allpass_chain(input: &[f32], delays: &[usize], feedback: f32) -> Vec<f32> {
    let mut current = input.to_vec();
    for &delay_frames in delays {
        let safe_delay = delay_frames.max(1);
        let mut buffer = vec![0.0_f32; safe_delay];
        let mut write_index = 0_usize;
        for sample in &mut current {
            let buffered = buffer[write_index];
            let incoming = *sample;
            let output = -feedback * incoming + buffered;
            buffer[write_index] = incoming + feedback * output;
            write_index = (write_index + 1) % safe_delay;
            *sample = output;
        }
    }
    current
}

/// Remove DC offset, apply a smooth 3 ms tail fade, normalize to `target_peak`, and bound output.
pub(super) fn finalize_mono(samples: &mut [f32], target_peak: f32) {
    remove_dc_offset(samples);
    apply_end_fade(samples, END_FADE_SECONDS);
    let peak = samples
        .iter()
        .fold(0.0_f32, |maximum, &sample| maximum.max(sample.abs()));
    if peak > 0.0 {
        let gain = target_peak.min(MAX_TARGET_PEAK) / peak;
        for sample in samples.iter_mut() {
            *sample = (*sample * gain).clamp(-HARD_PEAK_CEILING, HARD_PEAK_CEILING);
        }
    }
}

/// Same conditioning as `finalize_mono`, sharing one peak scale across left and right channels.
pub(super) fn finalize_stereo(left: &mut [f32], right: &mut [f32], target_peak: f32) {
    remove_dc_offset(left);
    remove_dc_offset(right);
    apply_end_fade(left, END_FADE_SECONDS);
    apply_end_fade(right, END_FADE_SECONDS);
    let peak = left
        .iter()
        .chain(right.iter())
        .fold(0.0_f32, |maximum, &sample| maximum.max(sample.abs()));
    if peak > 0.0 {
        let gain = target_peak.min(MAX_TARGET_PEAK) / peak;
        for sample in left.iter_mut().chain(right.iter_mut()) {
            *sample = (*sample * gain).clamp(-HARD_PEAK_CEILING, HARD_PEAK_CEILING);
        }
    }
}

/// Optional micro fade-in applied to reverse sources so reversed cutoffs never pop at zero.
pub(super) fn apply_start_fade(samples: &mut [f32], duration_seconds: f32) {
    let fade_frames = frame_count(duration_seconds).min(samples.len() / 4);
    for (frame_index, sample) in samples.iter_mut().take(fade_frames).enumerate() {
        let progress = frame_index as f32 / fade_frames.max(1) as f32;
        *sample *= 0.5 - 0.5 * (progress * PI).cos();
    }
}

fn apply_end_fade(samples: &mut [f32], duration_seconds: f32) {
    let length = samples.len();
    let fade_frames = frame_count(duration_seconds).min(length / 4);
    if fade_frames == 0 {
        return;
    }
    let start_index = length - fade_frames;
    for offset in 0..fade_frames {
        let progress = offset as f32 / fade_frames.max(1) as f32;
        let window = 0.5 + 0.5 * (progress * PI).cos();
        samples[start_index + offset] *= window;
    }
    if let Some(last) = samples.last_mut() {
        *last = 0.0;
    }
}

fn remove_dc_offset(samples: &mut [f32]) {
    if samples.is_empty() {
        return;
    }
    apply_high_pass(samples, DC_BLOCK_CUTOFF_HZ);
    let mean = samples.iter().sum::<f32>() / samples.len() as f32;
    for sample in samples.iter_mut() {
        *sample -= mean;
    }
}

pub(super) fn one_shot_envelope() -> Envelope {
    Envelope {
        attack_seconds: 0.0,
        decay_seconds: 0.0,
        sustain_level: 1.0,
        release_seconds: 0.02,
    }
}

pub(super) fn make_mono_pad(
    name: &str,
    mut samples: Vec<f32>,
    target_peak: f32,
    gain: f32,
    pan: f32,
    choke_group: u8,
) -> KitPad {
    finalize_mono(&mut samples, target_peak);
    let mut voice = DrumPad::new(samples, SAMPLE_RATE);
    voice.name = name.to_owned();
    voice.gain = gain;
    voice.envelope = one_shot_envelope();
    let mut pad = KitPad::new(voice);
    pad.pan = pan;
    pad.choke_group = choke_group;
    pad
}

pub(super) fn make_stereo_pad(
    name: &str,
    mut left: Vec<f32>,
    mut right: Vec<f32>,
    target_peak: f32,
    gain: f32,
    pan: f32,
    choke_group: u8,
) -> KitPad {
    finalize_stereo(&mut left, &mut right, target_peak);
    let mut voice = DrumPad::new_stereo(left, right, SAMPLE_RATE);
    voice.name = name.to_owned();
    voice.gain = gain;
    voice.envelope = one_shot_envelope();
    let mut pad = KitPad::new(voice);
    pad.pan = pan;
    pad.choke_group = choke_group;
    pad
}

pub(super) fn with_filter(mut pad: KitPad, filter: DrumFilter) -> KitPad {
    pad.voice.filter = Some(filter);
    pad
}

pub(super) fn with_direction(mut pad: KitPad, direction: SampleDirection) -> KitPad {
    pad.voice.direction = direction;
    pad
}

pub(super) fn with_bus_sends(mut pad: KitPad, bus_sends: [f32; 3]) -> KitPad {
    pad.bus_sends = bus_sends;
    pad
}

pub(super) fn finish_kit(name: &str, gain: f32, pads: [KitPad; 16]) -> DrumKit {
    let mut kit = DrumKit::empty(name);
    kit.gain = gain;
    for (slot, pad) in kit.pads.iter_mut().zip(pads) {
        *slot = Some(pad);
    }
    kit
}

pub(super) struct MembraneParameters {
    pub(super) duration_seconds: f32,
    pub(super) fundamental_hz: f32,
    pub(super) pitch_bend_ratio: f32,
    pub(super) pitch_decay_seconds: f32,
    pub(super) base_decay_seconds: f32,
    pub(super) mode_amplitudes: [f32; 5],
    pub(super) beater_noise_amount: f32,
    pub(super) seed: u32,
}

/// Shared modal membrane helper using circular drumhead Bessel frequency ratios.
pub(super) fn synthesize_membrane_modes(parameters: MembraneParameters) -> Vec<f32> {
    const BESSEL_RATIOS: [f32; 5] = [1.0, 1.593, 2.135, 2.295, 2.653];
    let frames = frame_count(parameters.duration_seconds);
    let mut noise_generator = DeterministicNoise::new(parameters.seed);
    let mut samples = vec![0.0_f32; frames];
    let mut beater_buffer = vec![0.0_f32; frames];
    for sample in &mut beater_buffer {
        *sample = noise_generator.next_signed();
    }
    apply_band_pass(&mut beater_buffer, parameters.fundamental_hz * 5.2, 0.35);

    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pitch_factor = 1.0
            + (parameters.pitch_bend_ratio - 1.0)
                * (-time / parameters.pitch_decay_seconds.max(0.001)).exp();
        let phase_base = swept_phase(
            time,
            parameters.fundamental_hz * parameters.pitch_bend_ratio,
            parameters.fundamental_hz,
            parameters.pitch_decay_seconds,
        );
        let mut mode_sum = 0.0_f32;
        for (mode_index, &ratio) in BESSEL_RATIOS.iter().enumerate() {
            let decay = parameters.base_decay_seconds / (1.0 + mode_index as f32 * 0.72);
            mode_sum += parameters.mode_amplitudes[mode_index]
                * sine(phase_base * ratio)
                * (-time / decay.max(0.004)).exp();
        }
        let beater = beater_buffer[frame_index]
            * parameters.beater_noise_amount
            * (-time / 0.006).exp()
            * (1.0 + 0.25 * pitch_factor);
        *sample = mode_sum + beater;
    }
    samples
}

/// Shared gated multi-burst hand-clap synthesizer.
pub(super) fn synthesize_clap(
    duration_seconds: f32,
    burst_spacing_seconds: f32,
    burst_count: usize,
    band_cutoff_hz: f32,
    resonance: f32,
    tail_decay_seconds: f32,
    seed: u32,
) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = vec![0.0_f32; frames];
    for sample in &mut noise {
        *sample = noise_generator.next_signed();
    }
    apply_band_pass(&mut noise, band_cutoff_hz, resonance);

    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let mut envelope = 0.0_f32;
        for burst_index in 0..burst_count {
            let local_time = time - burst_index as f32 * burst_spacing_seconds;
            if local_time >= 0.0 {
                envelope += (-local_time / 0.0065).exp();
            }
        }
        let tail_start = time - (burst_count.saturating_sub(1)) as f32 * burst_spacing_seconds;
        let tail = if tail_start >= 0.0 {
            0.52 * (-tail_start / tail_decay_seconds.max(0.01)).exp()
        } else {
            0.0
        };
        *sample = noise[frame_index] * (envelope * 0.65 + tail);
    }
    samples
}

/// Shared multi-grain shaker or cabasa stroke generator.
pub(super) fn synthesize_shaker(
    duration_seconds: f32,
    high_pass_hz: f32,
    band_pass_hz: f32,
    attack_seconds: f32,
    decay_seconds: f32,
    grain_rate_hz: f32,
    seed: u32,
) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = vec![0.0_f32; frames];
    for sample in &mut noise {
        *sample = noise_generator.next_signed();
    }
    apply_high_pass(&mut noise, high_pass_hz);
    apply_band_pass(&mut noise, band_pass_hz, 0.25);

    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let attack = if attack_seconds > 0.0 {
            (time / attack_seconds).min(1.0).powf(1.4)
        } else {
            1.0
        };
        let decay = (-time / decay_seconds.max(0.005)).exp();
        let grain = 0.62 + 0.38 * (0.5 + 0.5 * sine(grain_rate_hz * time));
        *sample = noise[frame_index] * attack * decay * grain;
    }
    samples
}

/// Shared resonant bronze-cymbal modal shimmer combined with high-passed noise.
pub(super) fn synthesize_cymbal_base(
    duration_seconds: f32,
    high_pass_hz: f32,
    decay_seconds: f32,
    bell_hz: f32,
    bell_level: f32,
    bell_decay_seconds: f32,
    seed: u32,
) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = vec![0.0_f32; frames];
    for sample in &mut noise {
        *sample = noise_generator.next_signed();
    }
    apply_high_pass(&mut noise, high_pass_hz);

    let partials = [
        bell_hz,
        bell_hz * 1.483,
        bell_hz * 2.137,
        bell_hz * 2.741,
        bell_hz * 3.591,
        bell_hz * 4.427,
        bell_hz * 5.219,
    ];
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let wash = noise[frame_index] * (-time / decay_seconds.max(0.015)).exp();
        let mut bell = 0.0_f32;
        for (partial_index, &frequency_hz) in partials.iter().enumerate() {
            let partial_decay = bell_decay_seconds / (1.0 + partial_index as f32 * 0.42);
            let weight = if partial_index == 0 {
                1.0
            } else {
                0.55 / (1.0 + partial_index as f32 * 0.25)
            };
            bell += weight * sine(frequency_hz * time) * (-time / partial_decay.max(0.008)).exp();
        }
        let stick = noise[frame_index] * 0.45 * (-time / 0.004).exp();
        *sample = wash * 0.72 + bell * bell_level + stick;
    }
    samples
}
