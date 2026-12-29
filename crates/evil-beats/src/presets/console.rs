//! 16-bit SPC700 / BRR-inspired console percussion kit blending orchestral and jungle voices.

use evil_synth::FilterMode;

use super::dsp::{
    DeterministicNoise, MembraneParameters, apply_band_pass, apply_high_pass, apply_low_pass,
    apply_stereo_comb, finish_kit, frame_count, make_mono_pad, make_stereo_pad,
    metallic_square_bank, quantize_bits_and_rate, sine, soft_clip, swept_phase,
    synthesize_cymbal_base, synthesize_membrane_modes, synthesize_shaker, time_at, triangle,
    widen_stereo_allpass, with_bus_sends,
};
use crate::{DrumBus, DrumFilter, DrumKit, Error};

fn console_filter(mode: FilterMode, cutoff_hz: f32, resonance: f32) -> DrumFilter {
    DrumFilter {
        mode,
        cutoff_hz,
        resonance,
        stages: 2,
    }
}

/// Emulate 16-bit ADPCM quantization followed by a warm four-point Gaussian-like rolloff.
fn apply_spc_brr_warmth(
    samples: &mut [f32],
    bits: u8,
    downsample_factor: usize,
    gaussian_cutoff_hz: f32,
) {
    quantize_bits_and_rate(samples, bits, downsample_factor);
    apply_low_pass(samples, gaussian_cutoff_hz);
}

fn brr_console_kick() -> Vec<f32> {
    let frames = frame_count(0.23);
    let mut noise_generator = DeterministicNoise::new(0x534e_0000);
    let mut beater = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut beater, 1_650.0, 0.34);

    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 205.0, 49.0, 0.017);
        let body = (sine(phase) + 0.24 * triangle(phase * 1.01)) * (-time / 0.088).exp();
        let snap = beater[frame_index] * 0.62 * (-time / 0.004_2).exp();
        *sample = soft_clip(body + snap, 1.50);
    }
    apply_spc_brr_warmth(&mut samples, 11, 2, 5_000.0);
    samples
}

fn spc_power_snare() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.28);
    let mut noise_generator = DeterministicNoise::new(0x534e_0001);
    let mut wires = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut wires, 1_450.0);
    apply_low_pass(&mut wires, 11_000.0);

    let mut dry = vec![0.0_f32; frames];
    for (frame_index, sample) in dry.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let shell = sine(swept_phase(time, 215.0, 164.0, 0.017)) * (-time / 0.062).exp()
            + 0.26 * triangle(328.0 * time) * (-time / 0.032).exp();
        let burst = wires[frame_index] * 0.90 * (-time / 0.088).exp();
        let crack = wires[frame_index] * 0.48 * (-time / 0.005).exp();
        *sample = soft_clip(shell * 0.85 + burst + crack, 1.38);
    }
    let (mut left, mut right) = apply_stereo_comb(&dry, 14.5, 21.2, 0.34, 3_800.0, 0.22);
    apply_spc_brr_warmth(&mut left, 11, 2, 10_400.0);
    apply_spc_brr_warmth(&mut right, 11, 2, 10_400.0);
    (left, right)
}

fn cartridge_hat(open: bool, seed: u32) -> Vec<f32> {
    let duration = if open { 0.30 } else { 0.058 };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, if open { 4_800.0 } else { 6_200.0 });
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let metallic =
            metallic_square_bank(time * 5.6, &[276.0, 412.0, 558.0, 729.0, 913.0, 1_181.0]);
        *sample = (noise[frame_index] * 0.72 + metallic * 0.38)
            * (-time / if open { 0.115 } else { 0.017 }).exp();
    }
    apply_spc_brr_warmth(&mut samples, 10, 2, if open { 10_800.0 } else { 10_400.0 });
    samples
}

fn battle_timpani(
    fundamental_hz: f32,
    duration_seconds: f32,
    cutoff_hz: f32,
    seed: u32,
) -> Vec<f32> {
    let mut samples = synthesize_membrane_modes(MembraneParameters {
        duration_seconds,
        fundamental_hz,
        pitch_bend_ratio: 1.16,
        pitch_decay_seconds: 0.028,
        base_decay_seconds: duration_seconds * 0.42,
        mode_amplitudes: [1.0, 0.46, 0.24, 0.14, 0.08],
        beater_noise_amount: 0.30,
        seed,
    });
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let kettle_bloom = 0.20 * sine(fundamental_hz * 1.5 * time) * (-time / 0.20).exp();
        *sample = soft_clip(*sample + kettle_bloom, 1.24);
    }
    apply_spc_brr_warmth(&mut samples, 10, 2, cutoff_hz);
    samples
}

fn console_tom() -> Vec<f32> {
    let frames = frame_count(0.26);
    let mut noise_generator = DeterministicNoise::new(0x534e_0006);
    let mut stick = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut stick, 1_100.0, 0.34);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 185.0, 96.0, 0.026);
        let body = (sine(phase) + 0.26 * triangle(phase * 1.5)) * (-time / 0.095).exp();
        *sample = soft_clip(
            body + stick[frame_index] * 0.30 * (-time / 0.005).exp(),
            1.32,
        );
    }
    apply_spc_brr_warmth(&mut samples, 10, 2, 4_600.0);
    samples
}

fn marching_roll_snare() -> Vec<f32> {
    let frames = frame_count(0.135);
    let mut noise_generator = DeterministicNoise::new(0x534e_0007);
    let mut wires = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut wires, 2_100.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let shell = sine(swept_phase(time, 255.0, 192.0, 0.012)) * (-time / 0.030).exp();
        let snap = wires[frame_index] * 0.88 * (-time / 0.036).exp();
        *sample = soft_clip(shell * 0.72 + snap, 1.36);
    }
    apply_spc_brr_warmth(&mut samples, 10, 2, 8_800.0);
    samples
}

fn jungle_rim_click() -> Vec<f32> {
    let frames = frame_count(0.066);
    let mut noise_generator = DeterministicNoise::new(0x534e_0008);
    let mut click = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut click, 2_250.0, 0.50);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let wood = sine(920.0 * time) * (-time / 0.011).exp()
            + 0.62 * sine(1_840.0 * time) * (-time / 0.008).exp();
        *sample = soft_clip(
            wood + click[frame_index] * 0.34 * (-time / 0.003).exp(),
            1.35,
        );
    }
    apply_spc_brr_warmth(&mut samples, 10, 2, 5_600.0);
    samples
}

fn tavern_tambourine() -> Vec<f32> {
    let frames = frame_count(0.185);
    let mut noise_generator = DeterministicNoise::new(0x534e_000b);
    let mut jingles = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut jingles, 5_400.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let brass =
            0.28 * sine(5_180.0 * time) + 0.22 * sine(7_020.0 * time) + 0.16 * sine(9_240.0 * time);
        *sample = (jingles[frame_index] * 0.72 + brass) * (-time / 0.056).exp();
    }
    apply_spc_brr_warmth(&mut samples, 10, 2, 10_800.0);
    samples
}

fn island_bongo_low() -> Vec<f32> {
    let mut samples = synthesize_membrane_modes(MembraneParameters {
        duration_seconds: 0.185,
        fundamental_hz: 210.0,
        pitch_bend_ratio: 1.22,
        pitch_decay_seconds: 0.014,
        base_decay_seconds: 0.068,
        mode_amplitudes: [1.0, 0.34, 0.16, 0.08, 0.04],
        beater_noise_amount: 0.28,
        seed: 0x534e_000c,
    });
    apply_spc_brr_warmth(&mut samples, 10, 2, 4_800.0);
    samples
}

fn island_bongo_slap() -> Vec<f32> {
    let frames = frame_count(0.145);
    let mut noise_generator = DeterministicNoise::new(0x534e_000d);
    let mut palm = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut palm, 1_500.0, 0.44);
    let membrane = synthesize_membrane_modes(MembraneParameters {
        duration_seconds: 0.145,
        fundamental_hz: 365.0,
        pitch_bend_ratio: 1.20,
        pitch_decay_seconds: 0.012,
        base_decay_seconds: 0.048,
        mode_amplitudes: [1.0, 0.36, 0.18, 0.09, 0.04],
        beater_noise_amount: 0.30,
        seed: 0x534e_100d,
    });
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        *sample = soft_clip(
            membrane[frame_index] * 0.85 + palm[frame_index] * 0.54 * (-time / 0.012).exp(),
            1.32,
        );
    }
    apply_spc_brr_warmth(&mut samples, 10, 2, 5_400.0);
    samples
}

fn forest_woodblock() -> Vec<f32> {
    let frames = frame_count(0.078);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        *sample = sine(1_040.0 * time) * (-time / 0.020).exp()
            + 0.48 * sine(1_580.0 * time) * (-time / 0.013).exp()
            + 0.18 * triangle(2_860.0 * time) * (-time / 0.004_5).exp();
    }
    apply_spc_brr_warmth(&mut samples, 10, 2, 5_200.0);
    samples
}

/// Original deterministic 16-bit SPC700 / BRR-inspired console drum kit.
pub fn snes_16bit_kit() -> Result<DrumKit, Error> {
    let (snare_left, snare_right) = spc_power_snare();
    let timpani_low_mono = battle_timpani(92.5, 0.56, 3_600.0, 0x534e_0004);
    let (timpani_left, timpani_right) = widen_stereo_allpass(&timpani_low_mono, 0x534e_1004, 0.38);

    let mut bell_cymbal =
        synthesize_cymbal_base(0.52, 4_200.0, 0.20, 1_880.0, 0.42, 0.24, 0x534e_0009);
    apply_spc_brr_warmth(&mut bell_cymbal, 10, 2, 10_600.0);

    let mut jungle_shaker =
        synthesize_shaker(0.092, 4_400.0, 7_200.0, 0.008, 0.028, 36.0, 0x534e_000a);
    apply_spc_brr_warmth(&mut jungle_shaker, 10, 2, 9_800.0);

    let mut crash_mono =
        synthesize_cymbal_base(1.18, 3_600.0, 0.42, 1_180.0, 0.18, 0.26, 0x534e_000f);
    apply_spc_brr_warmth(&mut crash_mono, 10, 2, 10_200.0);
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x534e_100f, 0.68);

    let pads = [
        with_bus_sends(
            make_mono_pad("BRR Console Kick", brr_console_kick(), 0.96, 0.90, 0.0, 0),
            [0.14, 0.04, 0.0],
        ),
        with_bus_sends(
            make_stereo_pad(
                "SPC Power Snare",
                snare_left,
                snare_right,
                0.94,
                0.84,
                0.0,
                0,
            ),
            [0.18, 0.16, 0.0],
        ),
        with_bus_sends(
            make_mono_pad(
                "Cartridge Closed Hat",
                cartridge_hat(false, 0x534e_0002),
                0.82,
                0.60,
                -0.14,
                1,
            ),
            [0.08, 0.14, 0.0],
        ),
        with_bus_sends(
            make_mono_pad(
                "Cartridge Open Hat",
                cartridge_hat(true, 0x534e_0003),
                0.84,
                0.62,
                -0.14,
                1,
            ),
            [0.10, 0.16, 0.0],
        ),
        with_bus_sends(
            make_stereo_pad(
                "Battle Timpani Low",
                timpani_left,
                timpani_right,
                0.92,
                0.82,
                -0.24,
                0,
            ),
            [0.22, 0.12, 0.0],
        ),
        with_bus_sends(
            make_mono_pad(
                "Battle Timpani High",
                battle_timpani(138.6, 0.48, 4_000.0, 0x534e_0005),
                0.92,
                0.80,
                0.22,
                0,
            ),
            [0.20, 0.12, 0.0],
        ),
        with_bus_sends(
            make_mono_pad("Console Tom", console_tom(), 0.90, 0.76, 0.04, 0),
            [0.16, 0.10, 0.0],
        ),
        with_bus_sends(
            make_mono_pad(
                "Marching Roll Snare",
                marching_roll_snare(),
                0.92,
                0.78,
                -0.06,
                0,
            ),
            [0.14, 0.14, 0.0],
        ),
        with_bus_sends(
            make_mono_pad("Jungle Rim Click", jungle_rim_click(), 0.88, 0.68, -0.12, 0),
            [0.10, 0.12, 0.0],
        ),
        with_bus_sends(
            make_mono_pad("Bell Cymbal", bell_cymbal, 0.84, 0.62, 0.24, 0),
            [0.12, 0.18, 0.0],
        ),
        with_bus_sends(
            make_mono_pad("Jungle Shaker", jungle_shaker, 0.80, 0.56, -0.20, 0),
            [0.08, 0.14, 0.0],
        ),
        with_bus_sends(
            make_mono_pad(
                "Tavern Tambourine",
                tavern_tambourine(),
                0.82,
                0.58,
                0.20,
                0,
            ),
            [0.10, 0.16, 0.0],
        ),
        with_bus_sends(
            make_mono_pad("Island Bongo Low", island_bongo_low(), 0.90, 0.76, -0.22, 0),
            [0.14, 0.08, 0.0],
        ),
        with_bus_sends(
            make_mono_pad(
                "Island Bongo Slap",
                island_bongo_slap(),
                0.90,
                0.74,
                0.18,
                0,
            ),
            [0.14, 0.10, 0.0],
        ),
        with_bus_sends(
            make_mono_pad("Forest Woodblock", forest_woodblock(), 0.88, 0.70, 0.14, 0),
            [0.12, 0.14, 0.0],
        ),
        with_bus_sends(
            make_stereo_pad(
                "Orchestral Crash",
                crash_left,
                crash_right,
                0.86,
                0.62,
                0.0,
                0,
            ),
            [0.18, 0.20, 0.0],
        ),
    ];

    let mut kit = finish_kit("16-Bit Console", 0.78, pads);
    kit.buses = [
        DrumBus {
            filter: Some(console_filter(FilterMode::LowPass, 3_600.0, 0.10)),
            gain: 0.09,
            pan: -0.35,
            muted: false,
        },
        DrumBus {
            filter: Some(console_filter(FilterMode::BandPass, 1_800.0, 0.14)),
            gain: 0.07,
            pan: 0.35,
            muted: false,
        },
        DrumBus::default(),
    ];
    kit.validate()?;
    Ok(kit)
}
