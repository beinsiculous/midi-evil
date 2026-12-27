//! Breakbeat/DnB and warm lo-fi drum kits synthesized deterministically.

use evil_synth::FilterMode;

use super::dsp::{
    DeterministicNoise, MembraneParameters, apply_band_pass, apply_high_pass, apply_low_pass,
    apply_start_fade, finish_kit, frame_count, make_mono_pad, make_stereo_pad,
    metallic_square_bank, quantize_bits_and_rate, sine, soft_clip, soft_saw, swept_phase,
    synthesize_clap, synthesize_cymbal_base, synthesize_membrane_modes, synthesize_shaker, time_at,
    triangle, widen_stereo_allpass, with_direction, with_filter,
};
use crate::{DrumFilter, DrumKit, Error, SampleDirection};

const BREAK_METALLIC_HZ: [f32; 6] = [292.0, 417.5, 523.4, 711.8, 864.2, 1_197.0];

fn break_kick() -> Vec<f32> {
    // Immediate click and rapid pitch drop keep transient energy front-loaded
    // for fast breakbeat grooves instead of swelling late in the body.
    let frames = frame_count(0.24);
    let mut noise_generator = DeterministicNoise::new(0x4252_0001);
    let mut click_noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut click_noise, 1_900.0, 0.35);

    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 195.0, 52.0, 0.014);
        let body = sine(phase) * (-time / 0.072).exp();
        let punch = triangle(phase * 1.01) * 0.28 * (-time / 0.022).exp();
        let beater = (0.48 * sine(swept_phase(time, 2_100.0, 520.0, 0.002_5))
            + 0.42 * click_noise[frame_index])
            * (-time / 0.003_2).exp();
        *sample = soft_clip(body + punch + beater, 1.55);
    }
    samples
}

struct BreakSnareParameters {
    duration_seconds: f32,
    shell_start_hz: f32,
    shell_end_hz: f32,
    shell_decay_seconds: f32,
    wire_cutoff_hz: f32,
    wire_decay_seconds: f32,
    wire_amount: f32,
    seed: u32,
}

fn break_snare(parameters: BreakSnareParameters) -> Vec<f32> {
    let frames = frame_count(parameters.duration_seconds);
    let mut noise_generator = DeterministicNoise::new(parameters.seed);
    let mut wire = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut wire, parameters.wire_cutoff_hz);
    apply_low_pass(&mut wire, 13_500.0);

    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(
            time,
            parameters.shell_start_hz,
            parameters.shell_end_hz,
            0.016,
        );
        let shell = (sine(phase) + 0.35 * sine(phase * 1.62))
            * (-time / parameters.shell_decay_seconds).exp();
        let rattle = wire[frame_index]
            * parameters.wire_amount
            * (-time / parameters.wire_decay_seconds).exp();
        let crack = wire[frame_index] * 0.45 * (-time / 0.004).exp();
        *sample = soft_clip(shell * 0.85 + rattle + crack, 1.35);
    }
    samples
}

fn break_hat(open: bool, seed: u32) -> Vec<f32> {
    let duration = if open { 0.26 } else { 0.055 };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, if open { 5_400.0 } else { 7_400.0 });
    apply_low_pass(&mut noise, 15_500.0);

    let decay = if open { 0.095 } else { 0.016 };
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let metallic = metallic_square_bank(time * 8.2, &BREAK_METALLIC_HZ);
        let envelope = (-time / decay).exp();
        *sample = (noise[frame_index] * 0.72 + metallic * 0.36) * envelope;
    }
    apply_high_pass(&mut samples, if open { 4_800.0 } else { 6_600.0 });
    samples
}

fn break_tom(start_hz: f32, end_hz: f32, duration_seconds: f32, seed: u32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut stick = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut stick, start_hz * 6.0, 0.35);

    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, start_hz, end_hz, 0.025);
        let body = sine(phase) + 0.25 * triangle(phase * 1.48);
        let envelope = (-time / (duration_seconds * 0.36)).exp();
        *sample = soft_clip(
            body * envelope + stick[frame_index] * 0.28 * (-time / 0.005).exp(),
            1.2,
        );
    }
    samples
}

fn break_rim() -> Vec<f32> {
    let frames = frame_count(0.068);
    let mut noise_generator = DeterministicNoise::new(0x4252_0008);
    let mut transient = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut transient, 2_800.0, 0.45);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let modes = sine(492.0 * time) * (-time / 0.011).exp()
            + 0.72 * triangle(1_410.0 * time) * (-time / 0.007).exp()
            + 0.48 * sine(2_640.0 * time) * (-time / 0.004_5).exp();
        *sample = soft_clip(
            modes + transient[frame_index] * 0.35 * (-time / 0.003).exp(),
            1.5,
        );
    }
    samples
}

fn shuffle_tambourine() -> Vec<f32> {
    let frames = frame_count(0.21);
    let mut noise_generator = DeterministicNoise::new(0x4252_000a);
    let mut jingles = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut jingles, 6_200.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pre = (-time / 0.012).exp() * 0.42;
        let main_time = time - 0.022;
        let main = if main_time >= 0.0 {
            (-main_time / 0.052).exp()
        } else {
            0.0
        };
        let shimmer =
            0.65 + 0.35 * sine(5_980.0 * time) * sine(7_640.0 * time) + 0.16 * sine(9_420.0 * time);
        *sample = jingles[frame_index] * (pre + main) * shimmer;
    }
    apply_high_pass(&mut samples, 4_400.0);
    samples
}

fn sub_drop() -> Vec<f32> {
    let frames = frame_count(0.68);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 96.0, 34.0, 0.22);
        let envelope = (time / 0.004).min(1.0) * (-time / 0.29).exp();
        *sample = soft_clip((sine(phase) + 0.18 * sine(phase * 2.0)) * envelope, 1.35);
    }
    samples
}

fn rave_stab() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.28);
    let chord_hz = [220.0, 261.63, 329.63, 392.0];
    let mut mono = vec![0.0_f32; frames];
    for (frame_index, sample) in mono.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let mut chord = 0.0_f32;
        for (voice_index, &base_hz) in chord_hz.iter().enumerate() {
            let detune = 1.0 + (voice_index as f32 - 1.5) * 0.004;
            chord += soft_saw(base_hz * detune * time) + 0.45 * soft_saw(base_hz * 0.994 * time);
        }
        let envelope = (time / 0.003).min(1.0) * (-time / 0.088).exp();
        *sample = soft_clip(chord * 0.16 * envelope, 1.3);
    }
    apply_low_pass(&mut mono, 2_800.0);
    widen_stereo_allpass(&mono, 0x4252_000d, 0.48)
}

/// Original deterministic breakbeat / drum-and-bass 16-pad kit.
pub fn breakbeat_kit() -> Result<DrumKit, Error> {
    let (stab_left, stab_right) = rave_stab();
    let crash_mono = synthesize_cymbal_base(0.96, 3_600.0, 0.34, 1_120.0, 0.12, 0.19, 0x4252_000f);
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x4252_100f, 0.52);

    let pads = [
        make_mono_pad("Break Kick", break_kick(), 0.95, 0.88, 0.0, 0),
        make_mono_pad(
            "Break Snare",
            break_snare(BreakSnareParameters {
                duration_seconds: 0.21,
                shell_start_hz: 232.0,
                shell_end_hz: 168.0,
                shell_decay_seconds: 0.048,
                wire_cutoff_hz: 2_100.0,
                wire_decay_seconds: 0.072,
                wire_amount: 0.92,
                seed: 0x4252_0002,
            }),
            0.94,
            0.84,
            0.0,
            0,
        ),
        make_mono_pad(
            "Tight Hat",
            break_hat(false, 0x4252_0003),
            0.82,
            0.62,
            -0.12,
            1,
        ),
        make_mono_pad(
            "Sizzle Hat",
            break_hat(true, 0x4252_0004),
            0.84,
            0.64,
            -0.12,
            1,
        ),
        make_mono_pad(
            "Low Break Tom",
            break_tom(158.0, 78.0, 0.28, 0x4252_0005),
            0.90,
            0.78,
            -0.25,
            0,
        ),
        make_mono_pad(
            "Mid Break Tom",
            break_tom(226.0, 118.0, 0.24, 0x4252_0006),
            0.90,
            0.76,
            0.04,
            0,
        ),
        make_mono_pad(
            "High Break Tom",
            break_tom(318.0, 174.0, 0.20, 0x4252_0007),
            0.90,
            0.74,
            0.26,
            0,
        ),
        make_mono_pad(
            "Ghost Snare",
            break_snare(BreakSnareParameters {
                duration_seconds: 0.115,
                shell_start_hz: 260.0,
                shell_end_hz: 195.0,
                shell_decay_seconds: 0.024,
                wire_cutoff_hz: 2_800.0,
                wire_decay_seconds: 0.036,
                wire_amount: 0.78,
                seed: 0x4252_0009,
            }),
            0.84,
            0.54,
            0.04,
            0,
        ),
        make_mono_pad("Break Rim", break_rim(), 0.86, 0.66, -0.15, 0),
        make_mono_pad(
            "Break Ride",
            synthesize_cymbal_base(0.58, 4_600.0, 0.21, 2_480.0, 0.24, 0.16, 0x4252_000b),
            0.84,
            0.60,
            0.25,
            0,
        ),
        make_mono_pad("Shuffle Tamb", shuffle_tambourine(), 0.84, 0.62, 0.18, 0),
        make_mono_pad(
            "Break Shaker",
            synthesize_shaker(0.095, 4_800.0, 7_600.0, 0.008, 0.028, 38.0, 0x4252_000c),
            0.80,
            0.56,
            -0.18,
            0,
        ),
        make_mono_pad("Sub Drop", sub_drop(), 0.94, 0.80, 0.0, 0),
        make_stereo_pad("Rave Stab", stab_left, stab_right, 0.88, 0.70, -0.08, 0),
        make_mono_pad(
            "Roller Snare",
            break_snare(BreakSnareParameters {
                duration_seconds: 0.145,
                shell_start_hz: 315.0,
                shell_end_hz: 224.0,
                shell_decay_seconds: 0.032,
                wire_cutoff_hz: 3_000.0,
                wire_decay_seconds: 0.048,
                wire_amount: 0.86,
                seed: 0x4252_000e,
            }),
            0.90,
            0.72,
            0.08,
            0,
        ),
        make_stereo_pad("Break Crash", crash_left, crash_right, 0.86, 0.64, 0.20, 0),
    ];

    let kit = finish_kit("Breakbeat", 0.78, pads);
    kit.validate()?;
    Ok(kit)
}

fn lofi_kick() -> Vec<f32> {
    let frames = frame_count(0.24);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 125.0, 49.0, 0.022);
        let body = sine(phase) + 0.18 * triangle(phase);
        let envelope = (time / 0.002).min(1.0) * (-time / 0.085).exp();
        *sample = soft_clip(body * envelope, 1.45);
    }
    apply_low_pass(&mut samples, 1_450.0);
    quantize_bits_and_rate(&mut samples, 12, 1);
    samples
}

fn lofi_rim_snare() -> Vec<f32> {
    let frames = frame_count(0.195);
    let mut noise_generator = DeterministicNoise::new(0x4c4f_0002);
    let mut brush = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut brush, 1_550.0, 0.42);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let wood = sine(swept_phase(time, 420.0, 290.0, 0.01)) * (-time / 0.025).exp()
            + 0.45 * sine(195.0 * time) * (-time / 0.042).exp();
        let noise = brush[frame_index] * 0.92 * (-time / 0.058).exp();
        *sample = soft_clip(wood * 0.65 + noise, 1.25);
    }
    quantize_bits_and_rate(&mut samples, 11, 2);
    samples
}

fn lofi_hat(open: bool, seed: u32) -> Vec<f32> {
    let duration = if open { 0.33 } else { 0.072 };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 3_600.0);
    apply_low_pass(&mut noise, 8_200.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let attack = (time / 0.004_5).min(1.0);
        let decay = (-time / if open { 0.115 } else { 0.022 }).exp();
        *sample = noise[frame_index] * attack * decay;
    }
    quantize_bits_and_rate(&mut samples, 10, 2);
    samples
}

fn lofi_wood_click() -> Vec<f32> {
    let frames = frame_count(0.058);
    let mut noise_generator = DeterministicNoise::new(0x4c4f_0008);
    let mut dust = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut dust, 1_900.0, 0.55);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let knock = sine(915.0 * time) * (-time / 0.011).exp()
            + 0.48 * sine(1_430.0 * time) * (-time / 0.006).exp();
        *sample = knock + dust[frame_index] * 0.25 * (-time / 0.004).exp();
    }
    apply_low_pass(&mut samples, 4_200.0);
    samples
}

fn lofi_vinyl_pop() -> Vec<f32> {
    let frames = frame_count(0.12);
    let mut noise_generator = DeterministicNoise::new(0x4c4f_000b);
    let mut crackle = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut crackle, 1_800.0);
    apply_low_pass(&mut crackle, 7_200.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pop = sine(swept_phase(time, 3_200.0, 380.0, 0.003)) * (-time / 0.004).exp();
        let impulse = if frame_index == frame_count(0.036) || frame_index == frame_count(0.072) {
            0.55
        } else {
            0.0
        };
        let dust = crackle[frame_index] * 0.22 * (-time / 0.045).exp();
        *sample = pop + impulse + dust;
    }
    samples
}

fn lofi_chord_stab() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.45);
    let notes_hz = [174.61, 207.65, 261.63, 311.13, 392.0];
    let mut mono = vec![0.0_f32; frames];
    for (frame_index, sample) in mono.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let wow = 1.0 + 0.004 * sine(2.3 * time);
        let mut chord = 0.0_f32;
        for &note_hz in &notes_hz {
            let frequency = note_hz * wow;
            chord += sine(frequency * time)
                + 0.26 * sine(frequency * 2.0 * time) * (-time / 0.09).exp()
                + 0.14 * triangle(frequency * 3.0 * time) * (-time / 0.04).exp();
        }
        let envelope = (time / 0.008).min(1.0) * (-time / 0.17).exp();
        *sample = soft_clip(chord * 0.16 * envelope, 1.25);
    }
    apply_low_pass(&mut mono, 2_200.0);
    quantize_bits_and_rate(&mut mono, 12, 1);
    widen_stereo_allpass(&mono, 0x4c4f_000c, 0.42)
}

fn lofi_wooden_mallet() -> Vec<f32> {
    let frames = frame_count(0.31);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let bar = sine(392.0 * time) * (-time / 0.11).exp()
            + 0.34 * sine(1_568.0 * time) * (-time / 0.025).exp()
            + 0.16 * triangle(784.0 * time) * (-time / 0.055).exp();
        *sample = bar;
    }
    apply_low_pass(&mut samples, 2_600.0);
    samples
}

fn lofi_reverse_tine() -> Vec<f32> {
    let frames = frame_count(0.36);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let tone = sine(440.0 * time)
            + 0.38 * sine(659.25 * time)
            + 0.22 * sine(1_318.5 * time) * (-time / 0.06).exp();
        *sample = tone * (-time / 0.125).exp();
    }
    apply_low_pass(&mut samples, 2_400.0);
    apply_start_fade(&mut samples, 0.002);
    samples
}

/// Original deterministic dusty lo-fi percussion 16-pad kit.
pub fn lofi_dust_kit() -> Result<DrumKit, Error> {
    let (chord_left, chord_right) = lofi_chord_stab();
    let sizzle_base = synthesize_cymbal_base(0.98, 2_600.0, 0.36, 980.0, 0.14, 0.24, 0x4c4f_000f);
    let (mut sizzle_left, mut sizzle_right) = widen_stereo_allpass(&sizzle_base, 0x4c4f_100f, 0.45);
    apply_low_pass(&mut sizzle_left, 5_600.0);
    apply_low_pass(&mut sizzle_right, 5_600.0);

    let mut mellow_clap = synthesize_clap(0.22, 0.014, 3, 1_100.0, 0.34, 0.065, 0x4c4f_0007);
    apply_low_pass(&mut mellow_clap, 4_600.0);

    let pads = [
        with_filter(
            make_mono_pad("Dusty Kick", lofi_kick(), 0.94, 0.88, 0.0, 0),
            DrumFilter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_600.0,
                resonance: 0.08,
                stages: 2,
            },
        ),
        with_filter(
            make_mono_pad("Band Rim Snare", lofi_rim_snare(), 0.92, 0.84, 0.02, 0),
            DrumFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 1_550.0,
                resonance: 0.22,
                stages: 2,
            },
        ),
        make_mono_pad(
            "Brushed Closed Hat",
            lofi_hat(false, 0x4c4f_0003),
            0.80,
            0.60,
            -0.14,
            1,
        ),
        make_mono_pad(
            "Brushed Open Hat",
            lofi_hat(true, 0x4c4f_0004),
            0.82,
            0.62,
            -0.14,
            1,
        ),
        make_mono_pad(
            "Muted Low Tom",
            synthesize_membrane_modes(MembraneParameters {
                duration_seconds: 0.24,
                fundamental_hz: 92.0,
                pitch_bend_ratio: 1.32,
                pitch_decay_seconds: 0.022,
                base_decay_seconds: 0.072,
                mode_amplitudes: [1.0, 0.32, 0.14, 0.08, 0.04],
                beater_noise_amount: 0.22,
                seed: 0x4c4f_0005,
            }),
            0.88,
            0.78,
            -0.24,
            0,
        ),
        make_mono_pad(
            "Muted Mid Tom",
            synthesize_membrane_modes(MembraneParameters {
                duration_seconds: 0.21,
                fundamental_hz: 132.0,
                pitch_bend_ratio: 1.28,
                pitch_decay_seconds: 0.020,
                base_decay_seconds: 0.064,
                mode_amplitudes: [1.0, 0.30, 0.12, 0.07, 0.03],
                beater_noise_amount: 0.22,
                seed: 0x4c4f_0006,
            }),
            0.88,
            0.76,
            0.04,
            0,
        ),
        make_mono_pad(
            "Muted High Tom",
            synthesize_membrane_modes(MembraneParameters {
                duration_seconds: 0.185,
                fundamental_hz: 182.0,
                pitch_bend_ratio: 1.25,
                pitch_decay_seconds: 0.018,
                base_decay_seconds: 0.056,
                mode_amplitudes: [1.0, 0.28, 0.12, 0.06, 0.03],
                beater_noise_amount: 0.22,
                seed: 0x4c4f_0016,
            }),
            0.88,
            0.74,
            0.26,
            0,
        ),
        make_mono_pad("Mellow Clap", mellow_clap, 0.88, 0.72, 0.10, 0),
        make_mono_pad("Foley Wood Click", lofi_wood_click(), 0.84, 0.64, -0.18, 0),
        with_filter(
            make_mono_pad(
                "Muted Ride",
                synthesize_cymbal_base(0.52, 3_200.0, 0.19, 1_820.0, 0.22, 0.15, 0x4c4f_0009),
                0.82,
                0.58,
                0.24,
                0,
            ),
            DrumFilter {
                mode: FilterMode::LowPass,
                cutoff_hz: 5_200.0,
                resonance: 0.05,
                stages: 2,
            },
        ),
        make_mono_pad(
            "Mellow Shaker",
            synthesize_shaker(0.10, 3_400.0, 5_400.0, 0.014, 0.034, 24.0, 0x4c4f_000a),
            0.78,
            0.54,
            -0.20,
            0,
        ),
        make_mono_pad("Vinyl Pop Click", lofi_vinyl_pop(), 0.80, 0.56, 0.16, 0),
        make_stereo_pad(
            "Warm Chord Stab",
            chord_left,
            chord_right,
            0.86,
            0.68,
            -0.08,
            0,
        ),
        make_mono_pad("Wooden Mallet", lofi_wooden_mallet(), 0.88, 0.72, 0.14, 0),
        with_direction(
            make_mono_pad("Dusty Reverse", lofi_reverse_tine(), 0.86, 0.66, -0.12, 0),
            SampleDirection::Reverse,
        ),
        make_stereo_pad(
            "Vintage Sizzle",
            sizzle_left,
            sizzle_right,
            0.84,
            0.60,
            0.18,
            0,
        ),
    ];

    let kit = finish_kit("Lo-Fi Dust", 0.80, pads);
    kit.validate()?;
    Ok(kit)
}
