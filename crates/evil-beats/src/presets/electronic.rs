//! Electronic drum kits: synthwave (Neon 80s), 16-bit FM (Arcade FM), dubstep, and trance.

use super::dsp::{
    DeterministicNoise, FmOperatorPair, StateVariableFilter, apply_band_pass, apply_high_pass,
    apply_low_pass, apply_start_fade, apply_stereo_comb, asymmetric_drive, finish_kit, frame_count,
    make_mono_pad, make_stereo_pad, metallic_square_bank, pulse, quantize_bits_and_rate, sine,
    soft_clip, soft_saw, swept_phase, synthesize_clap, synthesize_cymbal_base, synthesize_shaker,
    time_at, triangle, two_stage_swept_phase, widen_stereo_allpass, with_direction,
};
use crate::{DrumKit, Error, SampleDirection};

fn neon_kick() -> Vec<f32> {
    let frames = frame_count(0.25);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 175.0, 54.0, 0.020);
        let body = sine(phase) + 0.22 * soft_saw(phase * 0.5 + 0.25) * (-time / 0.032).exp();
        let snap = 0.42 * triangle(1_850.0 * time) * (-time / 0.004).exp();
        *sample = soft_clip((body + snap) * (-time / 0.095).exp(), 1.5);
    }
    apply_low_pass(&mut samples, 3_600.0);
    quantize_bits_and_rate(&mut samples, 12, 1);
    samples
}

fn gated_snare() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.34);
    let mut noise_generator = DeterministicNoise::new(0x5357_0001);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 1_100.0);
    let mut dry = vec![0.0_f32; frames];
    for (frame_index, sample) in dry.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let body = sine(swept_phase(time, 238.0, 162.0, 0.018)) * (-time / 0.068).exp();
        let crack = noise[frame_index] * (-time / 0.14).exp();
        *sample = soft_clip(body * 0.72 + crack * 0.92, 1.4);
    }
    let (mut left, mut right) = apply_stereo_comb(&dry, 13.7, 19.3, 0.62, 6_400.0, 0.54);
    for (frame_index, (left_sample, right_sample)) in
        left.iter_mut().zip(right.iter_mut()).enumerate()
    {
        let time = time_at(frame_index);
        let gate = if time < 0.22 {
            1.0
        } else {
            (1.0 - (time - 0.22) / 0.032).clamp(0.0, 1.0).powi(2)
        };
        *left_sample *= gate;
        *right_sample *= gate;
    }
    (left, right)
}

fn simmons_tom(start_hz: f32, end_hz: f32, duration_seconds: f32, seed: u32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut slap = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut slap, 2_400.0, 0.35);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, start_hz, end_hz, 0.038);
        let tone = (triangle(phase) + 0.34 * soft_saw(phase)) * (-time / 0.12).exp();
        let click = slap[frame_index] * 0.38 * (-time / 0.008).exp();
        *sample = soft_clip(tone + click, 1.25);
    }
    samples
}

fn synth_tom_accent() -> Vec<f32> {
    let frames = frame_count(0.33);
    let mut filter = StateVariableFilter::new(1_800.0, 0.62);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 260.0, 62.0, 0.048);
        let cutoff = 280.0 + 2_200.0 * (-time / 0.065).exp();
        filter.set_parameters(cutoff, 0.62);
        let raw = soft_saw(phase) * (-time / 0.13).exp();
        *sample = filter.process(raw).low_pass * 1.1;
    }
    samples
}

fn laser_accent() -> Vec<f32> {
    let frames = frame_count(0.24);
    let mut operator_pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let frequency_hz = 95.0 + 2_305.0 * (-time / 0.042).exp();
        let index = 2.4 * (-time / 0.055).exp();
        let tone = operator_pair.next_sample(frequency_hz, 1.5, index, 0.25)
            + 0.32 * soft_saw(swept_phase(time, 2_400.0, 95.0, 0.042));
        *sample = tone * (-time / 0.088).exp();
    }
    samples
}

fn electro_hat(open: bool) -> Vec<f32> {
    let duration = if open { 0.35 } else { 0.062 };
    let frames = frame_count(duration);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let metal = metallic_square_bank(time * 4.8, &[264.0, 381.0, 492.0, 673.0, 819.0, 1_061.0]);
        *sample = metal * (-time / if open { 0.13 } else { 0.018 }).exp();
    }
    apply_high_pass(&mut samples, 5_600.0);
    quantize_bits_and_rate(&mut samples, 12, 1);
    samples
}

/// Original deterministic retro 1980s synthwave 16-pad kit.
pub fn synthwave_kit() -> Result<DrumKit, Error> {
    let (snare_left, snare_right) = gated_snare();
    let clap_mono = synthesize_clap(0.20, 0.009, 3, 1_320.0, 0.42, 0.068, 0x5357_0007);
    let (clap_left, clap_right) = widen_stereo_allpass(&clap_mono, 0x5357_1007, 0.38);

    let power_tom_mono = simmons_tom(360.0, 88.0, 0.35, 0x5357_000e);
    let (power_left, power_right) =
        apply_stereo_comb(&power_tom_mono, 14.0, 21.0, 0.56, 4_800.0, 0.48);

    let crash_mono = synthesize_cymbal_base(1.10, 4_400.0, 0.40, 1_380.0, 0.14, 0.22, 0x5357_000f);
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x5357_100f, 0.62);

    let cowbell = {
        let frames = frame_count(0.195);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            *sample = (0.55 * pulse(587.0 * time, 0.5) + 0.45 * pulse(880.0 * time, 0.5))
                * (-time / 0.056).exp();
        }
        apply_band_pass(&mut samples, 740.0, 0.52);
        samples
    };

    let retro_rim = {
        let frames = frame_count(0.065);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            *sample =
                (sine(620.0 * time) + 0.65 * triangle(1_910.0 * time)) * (-time / 0.012).exp();
        }
        samples
    };

    let pads = [
        make_mono_pad("Neon Kick", neon_kick(), 0.95, 0.88, 0.0, 0),
        make_stereo_pad("Gated Snare", snare_left, snare_right, 0.94, 0.84, 0.0, 0),
        make_mono_pad(
            "Electro Closed Hat",
            electro_hat(false),
            0.82,
            0.62,
            -0.14,
            1,
        ),
        make_mono_pad("Electro Open Hat", electro_hat(true), 0.84, 0.64, -0.14, 1),
        make_mono_pad(
            "Simmons Low Tom",
            simmons_tom(320.0, 78.0, 0.36, 0x5357_0004),
            0.90,
            0.78,
            -0.32,
            0,
        ),
        make_mono_pad(
            "Simmons Mid Tom",
            simmons_tom(440.0, 115.0, 0.32, 0x5357_0005),
            0.90,
            0.76,
            0.0,
            0,
        ),
        make_mono_pad(
            "Simmons High Tom",
            simmons_tom(600.0, 165.0, 0.28, 0x5357_0006),
            0.90,
            0.74,
            0.32,
            0,
        ),
        make_stereo_pad("Tight 80s Clap", clap_left, clap_right, 0.88, 0.74, 0.10, 0),
        make_mono_pad("Retro Rim", retro_rim, 0.86, 0.68, -0.15, 0),
        make_mono_pad("Neon Cowbell", cowbell, 0.86, 0.66, 0.18, 0),
        make_mono_pad(
            "Retro Cabasa",
            synthesize_shaker(0.11, 5_200.0, 8_400.0, 0.014, 0.036, 48.0, 0x5357_000a),
            0.80,
            0.58,
            -0.22,
            0,
        ),
        make_mono_pad(
            "Electro Tamb",
            synthesize_shaker(0.175, 6_000.0, 9_600.0, 0.002, 0.055, 62.0, 0x5357_000b),
            0.82,
            0.60,
            0.22,
            0,
        ),
        make_mono_pad("Synth Tom Accent", synth_tom_accent(), 0.90, 0.76, -0.18, 0),
        make_mono_pad("Laser Accent", laser_accent(), 0.88, 0.70, 0.18, 0),
        make_stereo_pad(
            "Gated Power Tom",
            power_left,
            power_right,
            0.90,
            0.76,
            0.08,
            0,
        ),
        make_stereo_pad(
            "Bright 80s Crash",
            crash_left,
            crash_right,
            0.86,
            0.62,
            0.20,
            0,
        ),
    ];

    let kit = finish_kit("Neon 80s", 0.78, pads);
    kit.validate()?;
    Ok(kit)
}

fn fm_kick() -> Vec<f32> {
    let frames = frame_count(0.23);
    let mut main_pair = FmOperatorPair::new();
    let mut sub_pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pitch_hz = 48.0 + 122.0 * (-time / 0.016).exp();
        let index = 3.8 * (-time / 0.011).exp();
        let body = main_pair.next_sample(pitch_hz, 2.0, index, 0.45) * (-time / 0.088).exp();
        let sub = sub_pair.next_sample(pitch_hz * 1.0, 1.0, 0.4 * (-time / 0.02).exp(), 0.0)
            * (-time / 0.095).exp();
        *sample = soft_clip(body * 0.76 + sub * 0.42, 1.35);
    }
    samples
}

fn fm_snare() -> Vec<f32> {
    let frames = frame_count(0.21);
    let mut shell_pair = FmOperatorPair::new();
    let mut crunch_pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let shell_hz = 165.0 + 95.0 * (-time / 0.014).exp();
        let shell = shell_pair.next_sample(shell_hz, 2.37, 2.8 * (-time / 0.024).exp(), 0.65)
            * (-time / 0.058).exp();
        let crunch = crunch_pair.next_sample(520.0, 3.71, 6.2 * (-time / 0.068).exp(), 1.85)
            * (-time / 0.068).exp();
        *sample = soft_clip(shell * 0.65 + crunch * 0.78, 1.25);
    }
    samples
}

fn fm_metallic_hat(open: bool) -> Vec<f32> {
    let duration = if open { 0.33 } else { 0.058 };
    let frames = frame_count(duration);
    let mut pair_a = FmOperatorPair::new();
    let mut pair_b = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    let decay = if open { 0.118 } else { 0.016 };
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let index = 5.4 * (-time / (decay * 1.15)).exp() + 1.4;
        let voice_a = pair_a.next_sample(1_860.0, 1.414, index, 1.55);
        let voice_b = pair_b.next_sample(2_930.0, 2.732, index * 0.85, 1.32);
        *sample = (voice_a + voice_b) * 0.5 * (-time / decay).exp();
    }
    apply_high_pass(&mut samples, if open { 4_600.0 } else { 6_200.0 });
    samples
}

fn fm_tom(start_hz: f32, end_hz: f32, duration_seconds: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pitch_hz = end_hz + (start_hz - end_hz) * (-time / 0.028).exp();
        let index = 2.6 * (-time / 0.022).exp() + 0.3;
        *sample = pair.next_sample(pitch_hz, 1.52, index, 0.35) * (-time / 0.072).exp();
    }
    samples
}

fn fm_clap() -> Vec<f32> {
    let frames = frame_count(0.18);
    let mut pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let burst = [0.0, 0.009, 0.018]
            .into_iter()
            .map(|offset| {
                let local = time - offset;
                if local >= 0.0 {
                    (-local / 0.006).exp()
                } else {
                    0.0
                }
            })
            .sum::<f32>()
            + 0.45 * (-time / 0.056).exp();
        let noisy_fm = pair.next_sample(780.0, 3.17, 7.4, 2.05);
        *sample = noisy_fm * burst;
    }
    apply_band_pass(&mut samples, 1_900.0, 0.32);
    samples
}

fn fm_arcade_hit() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.31);
    let ratios = [196.0, 293.66, 392.0, 466.16];
    let mut pairs = [
        FmOperatorPair::new(),
        FmOperatorPair::new(),
        FmOperatorPair::new(),
        FmOperatorPair::new(),
    ];
    let mut mono = vec![0.0_f32; frames];
    for (frame_index, sample) in mono.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let index = 3.2 * (-time / 0.065).exp() + 0.5;
        let mut chord = 0.0_f32;
        for (pair, &pitch_hz) in pairs.iter_mut().zip(&ratios) {
            chord += pair.next_sample(pitch_hz, 2.0, index, 0.42);
        }
        *sample = soft_clip(chord * 0.28 * (-time / 0.11).exp(), 1.25);
    }
    widen_stereo_allpass(&mono, 0x464d_000c, 0.50)
}

fn fm_power_chime() -> Vec<f32> {
    let frames = frame_count(0.29);
    let mut pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pitch_hz = if time < 0.085 { 987.77 } else { 1_318.51 };
        let local = if time < 0.085 { time } else { time - 0.085 };
        let index = 2.6 * (-local / 0.048).exp();
        *sample = pair.next_sample(pitch_hz, 3.0, index, 0.18) * (-local / 0.082).exp();
    }
    samples
}

fn fm_bell_voice(carrier_hz: f32, ratio: f32, duration_seconds: f32, decay: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let index = 3.6 * (-time / (decay * 0.85)).exp() + 0.45;
        *sample = pair.next_sample(carrier_hz, ratio, index, 0.22) * (-time / decay).exp();
    }
    samples
}

/// Original deterministic 16-bit multi-operator FM 16-pad arcade percussion kit.
pub fn arcade_fm_kit() -> Result<DrumKit, Error> {
    let (hit_left, hit_right) = fm_arcade_hit();

    let crash_mono = {
        let frames = frame_count(1.05);
        let mut pair_a = FmOperatorPair::new();
        let mut pair_b = FmOperatorPair::new();
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let index = 6.5 * (-time / 0.36).exp() + 1.8;
            let voice = pair_a.next_sample(1_420.0, 1.732, index, 1.72)
                + pair_b.next_sample(2_310.0, 2.618, index * 0.9, 1.48);
            *sample = voice * 0.5 * (-time / 0.36).exp();
        }
        apply_high_pass(&mut samples, 3_000.0);
        samples
    };
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x464d_100f, 0.62);

    let arcade_zap = {
        let frames = frame_count(0.21);
        let mut pair = FmOperatorPair::new();
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let pitch_hz = 110.0 + 1_980.0 * (-time / 0.032).exp();
            let index = 5.2 * (-time / 0.045).exp();
            *sample = pair.next_sample(pitch_hz, 2.5, index, 0.55) * (-time / 0.072).exp();
        }
        samples
    };

    let pads = [
        make_mono_pad("FM Bass Drum", fm_kick(), 0.95, 0.88, 0.0, 0),
        make_mono_pad("FM Crunch Snare", fm_snare(), 0.94, 0.84, 0.0, 0),
        make_mono_pad(
            "Glassy Closed Hat",
            fm_metallic_hat(false),
            0.82,
            0.62,
            -0.12,
            1,
        ),
        make_mono_pad(
            "Glassy Open Hat",
            fm_metallic_hat(true),
            0.84,
            0.64,
            -0.12,
            1,
        ),
        make_mono_pad(
            "FM Low Tom",
            fm_tom(165.0, 82.0, 0.22),
            0.90,
            0.78,
            -0.28,
            0,
        ),
        make_mono_pad(
            "FM Mid Tom",
            fm_tom(235.0, 118.0, 0.195),
            0.90,
            0.76,
            0.0,
            0,
        ),
        make_mono_pad(
            "FM High Tom",
            fm_tom(330.0, 170.0, 0.170),
            0.90,
            0.74,
            0.28,
            0,
        ),
        make_mono_pad("FM Burst Clap", fm_clap(), 0.90, 0.74, 0.08, 0),
        make_mono_pad(
            "Arcade Rim",
            fm_bell_voice(640.0, 2.62, 0.055, 0.012),
            0.86,
            0.68,
            -0.16,
            0,
        ),
        make_mono_pad(
            "FM Cowbell",
            fm_bell_voice(565.0, 1.48, 0.20, 0.064),
            0.86,
            0.66,
            0.18,
            0,
        ),
        make_mono_pad(
            "FM Ride",
            fm_bell_voice(2_140.0, 1.714, 0.58, 0.20),
            0.84,
            0.60,
            0.26,
            0,
        ),
        make_mono_pad(
            "FM Agogo",
            fm_bell_voice(880.0, 2.41, 0.19, 0.068),
            0.86,
            0.64,
            -0.20,
            0,
        ),
        make_stereo_pad("Arcade Hit", hit_left, hit_right, 0.90, 0.74, 0.0, 0),
        make_mono_pad("Arcade Zap", arcade_zap, 0.88, 0.70, 0.16, 0),
        make_mono_pad("Power Chime", fm_power_chime(), 0.86, 0.66, -0.16, 0),
        make_stereo_pad(
            "FM Shimmer Crash",
            crash_left,
            crash_right,
            0.86,
            0.62,
            0.15,
            0,
        ),
    ];

    let kit = finish_kit("Arcade FM", 0.79, pads);
    kit.validate()?;
    Ok(kit)
}

fn dubstep_kick() -> Vec<f32> {
    // Tight two-stage chest punch clears quickly so sustained sub-bass stays clean.
    let frames = frame_count(0.215);
    let mut noise_generator = DeterministicNoise::new(0x4455_0000);
    let mut click = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut click, 2_700.0, 0.35);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = two_stage_swept_phase(time, 265.0, 104.0, 49.0, 0.006_5, 0.038);
        let body = (sine(phase) + 0.18 * triangle(phase)) * (-time / 0.092).exp();
        let snap = (0.58 * sine(swept_phase(time, 2_850.0, 460.0, 0.001_8))
            + 0.42 * click[frame_index])
            * (-time / 0.003_5).exp();
        *sample = asymmetric_drive(body + snap, 1.68);
    }
    samples
}

fn dubstep_half_time_snare() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.36);
    let mut noise_generator = DeterministicNoise::new(0x4455_0001);
    let mut crack_noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut crack_noise, 1_550.0);
    let mut mid_noise = crack_noise.clone();
    apply_band_pass(&mut mid_noise, 2_400.0, 0.34);

    let mut dry = vec![0.0_f32; frames];
    for (frame_index, sample) in dry.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let shell = sine(swept_phase(time, 225.0, 196.0, 0.015)) * (-time / 0.082).exp()
            + 0.32 * triangle(392.0 * time) * (-time / 0.034).exp();
        let wires = (crack_noise[frame_index] * 0.72 + mid_noise[frame_index] * 0.65)
            * (-time / 0.115).exp();
        let attack_crack = mid_noise[frame_index] * 0.68 * (-time / 0.006).exp();
        *sample = soft_clip(shell * 1.00 + wires + attack_crack, 1.58);
    }
    let (comb_left, comb_right) = apply_stereo_comb(&dry, 12.8, 18.4, 0.44, 6_200.0, 0.40);
    let (mut left, mut right) = widen_stereo_allpass(&dry, 0x4455_1001, 0.46);
    for ((out_left, out_right), (tail_left, tail_right)) in left
        .iter_mut()
        .zip(right.iter_mut())
        .zip(comb_left.into_iter().zip(comb_right))
    {
        *out_left = soft_clip(*out_left * 0.78 + tail_left * 0.32, 1.25);
        *out_right = soft_clip(*out_right * 0.78 + tail_right * 0.32, 1.25);
    }
    (left, right)
}

fn dubstep_hat(open: bool, seed: u32) -> Vec<f32> {
    let duration = if open { 0.32 } else { 0.052 };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, if open { 5_800.0 } else { 7_800.0 });
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let metallic =
            metallic_square_bank(time * 6.4, &[312.0, 467.0, 619.0, 793.0, 991.0, 1_327.0]);
        *sample = (noise[frame_index] * 0.72 + metallic * 0.38)
            * (-time / if open { 0.115 } else { 0.015 }).exp();
    }
    apply_high_pass(&mut samples, if open { 5_000.0 } else { 7_000.0 });
    samples
}

fn dubstep_tom(start_hz: f32, end_hz: f32, duration_seconds: f32, seed: u32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut stick = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut stick, start_hz * 5.0, 0.38);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, start_hz, end_hz, 0.028);
        let body = (sine(phase) + 0.30 * triangle(phase * 1.49))
            * (-time / (duration_seconds * 0.38)).exp();
        *sample = soft_clip(
            body + stick[frame_index] * 0.32 * (-time / 0.006).exp(),
            1.38,
        );
    }
    samples
}

fn dubstep_build_snare() -> Vec<f32> {
    // Tighter envelope keeps accelerating 16th and 32nd buildup rolls articulated.
    let frames = frame_count(0.13);
    let mut noise_generator = DeterministicNoise::new(0x4455_0007);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 2_300.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let shell = sine(swept_phase(time, 295.0, 220.0, 0.011)) * (-time / 0.028).exp();
        let snap = noise[frame_index] * 0.88 * (-time / 0.036).exp();
        *sample = soft_clip(shell * 0.72 + snap, 1.42);
    }
    samples
}

fn dubstep_sub_impact() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(1.05);
    let mut noise_generator = DeterministicNoise::new(0x4455_000c);
    let mut wash = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut wash, 1_800.0);
    apply_low_pass(&mut wash, 6_800.0);
    let mut sub_layer = vec![0.0_f32; frames];
    let mut metal_layer = vec![0.0_f32; frames];
    for (frame_index, (sub, metal)) in sub_layer.iter_mut().zip(metal_layer.iter_mut()).enumerate()
    {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 108.0, 32.0, 0.16);
        *sub = soft_clip(
            (sine(phase) + 0.24 * triangle(phase * 1.0)) * (-time / 0.44).exp(),
            1.32,
        );
        *metal = (wash[frame_index] * 0.65 + 0.25 * sine(512.0 * time) * sine(1_430.0 * time))
            * (-time / 0.34).exp();
    }
    let (metal_left, metal_right) = widen_stereo_allpass(&metal_layer, 0x4455_100c, 0.72);
    let left = sub_layer
        .iter()
        .zip(metal_left)
        .map(|(sub, metal)| soft_clip(sub * 0.78 + metal * 0.38, 1.2))
        .collect();
    let right = sub_layer
        .iter()
        .zip(metal_right)
        .map(|(sub, metal)| soft_clip(sub * 0.78 + metal * 0.38, 1.2))
        .collect();
    (left, right)
}

fn dubstep_reverse_suction() -> Vec<f32> {
    // Roughly one beat at 140 BPM so reversed playback pulls tightly into beat 3 or downbeats.
    let frames = frame_count(0.425);
    let mut noise_generator = DeterministicNoise::new(0x4455_000e);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 1_400.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let tone = 0.36 * sine(swept_phase(time, 340.0, 1_620.0, 0.08))
            + 0.24 * sine(swept_phase(time, 880.0, 220.0, 0.06));
        *sample = soft_clip(
            (noise[frame_index] * 0.85 + tone) * (-time / 0.145).exp(),
            1.48,
        );
    }
    apply_start_fade(&mut samples, 0.002);
    samples
}

/// Original deterministic 140 BPM half-time dubstep 16-pad kit.
pub fn dubstep_kit() -> Result<DrumKit, Error> {
    let (snare_left, snare_right) = dubstep_half_time_snare();
    let clap_mono = synthesize_clap(0.24, 0.011, 4, 1_480.0, 0.36, 0.086, 0x4455_000b);
    let (clap_left, clap_right) = widen_stereo_allpass(&clap_mono, 0x4455_100b, 0.56);
    let (impact_left, impact_right) = dubstep_sub_impact();
    let crash_mono = synthesize_cymbal_base(1.20, 3_600.0, 0.44, 1_080.0, 0.16, 0.26, 0x4455_000f);
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x4455_100f, 0.74);

    let hollow_rim = {
        let frames = frame_count(0.072);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let wood = sine(418.0 * time) * (-time / 0.016).exp()
                + 0.62 * triangle(1_180.0 * time) * (-time / 0.010).exp()
                + 0.35 * sine(2_460.0 * time) * (-time / 0.006).exp();
            *sample = soft_clip(wood, 1.45);
        }
        apply_band_pass(&mut samples, 1_120.0, 0.30);
        samples
    };

    let laser_downer = {
        let frames = frame_count(0.24);
        let mut operator_pair = FmOperatorPair::new();
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let pitch_hz = 66.0 + 2_734.0 * (-time / 0.044).exp();
            let index = 4.6 * (-time / 0.068).exp() + 0.4;
            *sample = soft_clip(
                operator_pair.next_sample(pitch_hz, 1.62, index, 0.55) * (-time / 0.088).exp(),
                1.45,
            );
        }
        samples
    };

    let pads = [
        make_mono_pad("Dubstep Kick", dubstep_kick(), 0.96, 0.92, 0.0, 0),
        make_stereo_pad(
            "Half-Time Snare",
            snare_left,
            snare_right,
            0.96,
            0.90,
            0.0,
            0,
        ),
        make_mono_pad(
            "Tight Dub Hat",
            dubstep_hat(false, 0x4455_0002),
            0.82,
            0.60,
            -0.12,
            1,
        ),
        make_mono_pad(
            "Splash Open Hat",
            dubstep_hat(true, 0x4455_0003),
            0.84,
            0.62,
            -0.12,
            1,
        ),
        make_mono_pad(
            "Impact Low Tom",
            dubstep_tom(155.0, 64.0, 0.32, 0x4455_0004),
            0.90,
            0.78,
            -0.28,
            0,
        ),
        make_mono_pad(
            "Impact Mid Tom",
            dubstep_tom(215.0, 96.0, 0.28, 0x4455_0005),
            0.90,
            0.76,
            0.0,
            0,
        ),
        make_mono_pad(
            "Impact High Tom",
            dubstep_tom(300.0, 142.0, 0.24, 0x4455_0006),
            0.90,
            0.74,
            0.28,
            0,
        ),
        make_mono_pad("Build Snare", dubstep_build_snare(), 0.92, 0.78, 0.04, 0),
        make_mono_pad("Hollow Rim", hollow_rim, 0.86, 0.68, -0.16, 0),
        make_mono_pad(
            "Dark Ride",
            synthesize_cymbal_base(0.58, 4_100.0, 0.22, 2_040.0, 0.26, 0.18, 0x4455_0009),
            0.84,
            0.58,
            0.24,
            0,
        ),
        make_mono_pad(
            "Triplet Shaker",
            synthesize_shaker(0.088, 5_000.0, 8_200.0, 0.006, 0.025, 42.0, 0x4455_000a),
            0.80,
            0.54,
            -0.20,
            0,
        ),
        make_stereo_pad("Whip Clap", clap_left, clap_right, 0.90, 0.72, 0.10, 0),
        make_stereo_pad("Sub Impact", impact_left, impact_right, 0.94, 0.84, 0.0, 0),
        make_mono_pad("Laser Downer", laser_downer, 0.88, 0.68, 0.16, 0),
        with_direction(
            make_mono_pad(
                "Reverse Suction",
                dubstep_reverse_suction(),
                0.88,
                0.70,
                -0.08,
                0,
            ),
            SampleDirection::Reverse,
        ),
        make_stereo_pad("Drop Crash", crash_left, crash_right, 0.86, 0.62, 0.0, 0),
    ];

    let kit = finish_kit("Half-Time Dub", 0.78, pads);
    kit.validate()?;
    Ok(kit)
}

fn trance_kick() -> Vec<f32> {
    // Crisp transient punch and tight decay keep four-on-the-floor beats clear over rolling 16th bass.
    let frames = frame_count(0.24);
    let mut noise_generator = DeterministicNoise::new(0x5452_0000);
    let mut click = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut click, 3_300.0, 0.34);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = two_stage_swept_phase(time, 250.0, 105.0, 52.0, 0.005_5, 0.036);
        let body = (sine(phase) + 0.16 * triangle(phase)) * (-time / 0.095).exp();
        let transient = (0.60 * sine(swept_phase(time, 3_300.0, 520.0, 0.001_6))
            + 0.40 * click[frame_index])
            * (-time / 0.002_8).exp();
        *sample = asymmetric_drive(body + transient, 1.60);
    }
    samples
}

fn trance_clap_snare() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.30);
    let mut noise_generator = DeterministicNoise::new(0x5452_0001);
    let mut air_noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut air_noise, 1_700.0);
    let clap_layer = synthesize_clap(0.30, 0.008_5, 4, 1_850.0, 0.38, 0.095, 0x5452_1001);
    let mut dry = vec![0.0_f32; frames];
    for (frame_index, sample) in dry.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let body = sine(swept_phase(time, 215.0, 178.0, 0.016)) * (-time / 0.062).exp();
        let sizzle = air_noise[frame_index] * 0.52 * (-time / 0.105).exp();
        *sample = soft_clip(body * 0.80 + clap_layer[frame_index] * 0.85 + sizzle, 1.44);
    }
    let (wide_left, wide_right) = widen_stereo_allpass(&dry, 0x5452_1002, 0.52);
    let (comb_left, comb_right) = apply_stereo_comb(&dry, 11.4, 16.9, 0.36, 7_200.0, 0.30);
    let left = wide_left
        .into_iter()
        .zip(comb_left)
        .map(|(wide, comb)| soft_clip(wide * 0.78 + comb * 0.30, 1.22))
        .collect();
    let right = wide_right
        .into_iter()
        .zip(comb_right)
        .map(|(wide, comb)| soft_clip(wide * 0.78 + comb * 0.30, 1.22))
        .collect();
    (left, right)
}

fn trance_closed_hat() -> Vec<f32> {
    let frames = frame_count(0.056);
    let mut noise_generator = DeterministicNoise::new(0x5452_0002);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 7_600.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let metallic =
            metallic_square_bank(time * 6.8, &[298.0, 443.0, 587.0, 761.0, 953.0, 1_289.0]);
        *sample = (noise[frame_index] * 0.74 + metallic * 0.36) * (-time / 0.016).exp();
    }
    apply_high_pass(&mut samples, 6_800.0);
    samples
}

fn trance_open_hat() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.34);
    let mut noise_generator = DeterministicNoise::new(0x5452_0003);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 5_400.0);
    let mut mono = vec![0.0_f32; frames];
    for (frame_index, sample) in mono.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let metallic =
            metallic_square_bank(time * 6.6, &[298.0, 443.0, 587.0, 761.0, 953.0, 1_289.0]);
        *sample = (noise[frame_index] * 0.68 + metallic * 0.42) * (-time / 0.135).exp();
    }
    apply_high_pass(&mut mono, 4_800.0);
    widen_stereo_allpass(&mono, 0x5452_1003, 0.34)
}

fn trance_tom(start_hz: f32, end_hz: f32, duration_seconds: f32, seed: u32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut attack_noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut attack_noise, start_hz * 4.8, 0.35);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, start_hz, end_hz, 0.026);
        let body = (sine(phase) + 0.28 * triangle(phase * 1.5))
            * (-time / (duration_seconds * 0.36)).exp();
        *sample = soft_clip(
            body + attack_noise[frame_index] * 0.30 * (-time / 0.005).exp(),
            1.35,
        );
    }
    samples
}

fn trance_roll_snare() -> Vec<f32> {
    let frames = frame_count(0.125);
    let mut noise_generator = DeterministicNoise::new(0x5452_0008);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 2_500.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let shell = sine(swept_phase(time, 280.0, 205.0, 0.012)) * (-time / 0.026).exp();
        let snap = noise[frame_index] * 0.90 * (-time / 0.032).exp();
        *sample = soft_clip(shell * 0.70 + snap, 1.40);
    }
    samples
}

fn trance_horizon_impact() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(1.15);
    let mut noise_generator = DeterministicNoise::new(0x5452_000c);
    let mut shimmer = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut shimmer, 2_200.0);
    apply_low_pass(&mut shimmer, 8_400.0);
    let mut sub_layer = vec![0.0_f32; frames];
    let mut wash_layer = vec![0.0_f32; frames];
    for (frame_index, (sub, wash)) in sub_layer.iter_mut().zip(wash_layer.iter_mut()).enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 98.0, 34.0, 0.17);
        *sub = soft_clip(
            (sine(phase) + 0.22 * triangle(phase)) * (-time / 0.46).exp(),
            1.30,
        );
        *wash = (shimmer[frame_index] * 0.72 + 0.20 * sine(660.0 * time) * sine(1_320.0 * time))
            * (-time / 0.42).exp();
    }
    let (wash_left, wash_right) = widen_stereo_allpass(&wash_layer, 0x5452_100c, 0.76);
    let left = sub_layer
        .iter()
        .zip(wash_left)
        .map(|(sub, wash)| soft_clip(sub * 0.76 + wash * 0.42, 1.22))
        .collect();
    let right = sub_layer
        .iter()
        .zip(wash_right)
        .map(|(sub, wash)| soft_clip(sub * 0.76 + wash * 0.42, 1.22))
        .collect();
    (left, right)
}

fn trance_reverse_swell() -> Vec<f32> {
    // Sized to roughly two beats at 138 BPM so reversed playback lifts cleanly into downbeats.
    let frames = frame_count(0.87);
    let mut noise_generator = DeterministicNoise::new(0x5452_000e);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 2_400.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let harmonic = 0.24 * sine(swept_phase(time, 1_760.0, 880.0, 0.22))
            + 0.16 * sine(swept_phase(time, 1_320.0, 440.0, 0.26));
        *sample = soft_clip(
            (noise[frame_index] * 0.88 + harmonic) * (-time / 0.28).exp(),
            1.38,
        );
    }
    apply_start_fade(&mut samples, 0.003);
    samples
}

/// Original deterministic 138 BPM uplifting trance 16-pad kit.
pub fn trance_kit() -> Result<DrumKit, Error> {
    let (snare_left, snare_right) = trance_clap_snare();
    let (open_hat_left, open_hat_right) = trance_open_hat();
    let clap_mono = synthesize_clap(0.22, 0.009, 4, 1_900.0, 0.36, 0.078, 0x5452_0007);
    let (clap_left, clap_right) = widen_stereo_allpass(&clap_mono, 0x5452_1007, 0.62);
    let ride_mono = synthesize_cymbal_base(0.62, 4_600.0, 0.23, 2_180.0, 0.24, 0.19, 0x5452_0009);
    let (ride_left, ride_right) = widen_stereo_allpass(&ride_mono, 0x5452_1009, 0.56);
    let (impact_left, impact_right) = trance_horizon_impact();
    let crash_mono = synthesize_cymbal_base(1.30, 3_800.0, 0.48, 1_240.0, 0.16, 0.28, 0x5452_000f);
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x5452_100f, 0.78);

    let tribal_wood_perc = {
        let frames = frame_count(0.075);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let modal = sine(540.0 * time) * (-time / 0.020).exp()
                + 0.58 * sine(1_420.0 * time) * (-time / 0.011).exp()
                + 0.26 * triangle(2_640.0 * time) * (-time / 0.006).exp();
            *sample = soft_clip(modal, 1.38);
        }
        apply_band_pass(&mut samples, 1_050.0, 0.28);
        samples
    };

    let pads = [
        make_mono_pad("Trance Punch Kick", trance_kick(), 0.96, 0.90, 0.0, 0),
        make_stereo_pad(
            "Stadium Clap Snare",
            snare_left,
            snare_right,
            0.94,
            0.84,
            0.0,
            0,
        ),
        make_mono_pad(
            "Crisp Closed Hat",
            trance_closed_hat(),
            0.82,
            0.58,
            -0.10,
            1,
        ),
        make_stereo_pad(
            "Offbeat Open Hat",
            open_hat_left,
            open_hat_right,
            0.84,
            0.62,
            -0.10,
            1,
        ),
        make_mono_pad(
            "Club Low Tom",
            trance_tom(150.0, 68.0, 0.29, 0x5452_0004),
            0.90,
            0.76,
            -0.26,
            0,
        ),
        make_mono_pad(
            "Club Mid Tom",
            trance_tom(210.0, 98.0, 0.25, 0x5452_0005),
            0.90,
            0.74,
            0.0,
            0,
        ),
        make_mono_pad(
            "Club High Tom",
            trance_tom(290.0, 138.0, 0.22, 0x5452_0006),
            0.90,
            0.72,
            0.26,
            0,
        ),
        make_stereo_pad(
            "Wide Trance Clap",
            clap_left,
            clap_right,
            0.88,
            0.72,
            0.08,
            0,
        ),
        make_mono_pad("Roll Snare", trance_roll_snare(), 0.92, 0.76, 0.04, 0),
        make_stereo_pad("Euphoric Ride", ride_left, ride_right, 0.84, 0.58, 0.22, 0),
        make_mono_pad(
            "Sixteenth Shaker",
            synthesize_shaker(0.085, 5_600.0, 9_000.0, 0.005, 0.024, 46.0, 0x5452_000a),
            0.80,
            0.54,
            -0.18,
            0,
        ),
        make_mono_pad(
            "Air Tambourine",
            synthesize_shaker(0.165, 6_400.0, 10_200.0, 0.002, 0.052, 64.0, 0x5452_000b),
            0.82,
            0.56,
            0.18,
            0,
        ),
        make_stereo_pad(
            "Horizon Impact",
            impact_left,
            impact_right,
            0.94,
            0.82,
            0.0,
            0,
        ),
        make_mono_pad("Tribal Wood Perc", tribal_wood_perc, 0.86, 0.66, -0.15, 0),
        with_direction(
            make_mono_pad(
                "Reverse Cymbal Swell",
                trance_reverse_swell(),
                0.88,
                0.68,
                0.0,
                0,
            ),
            SampleDirection::Reverse,
        ),
        make_stereo_pad(
            "Euphoric Crash",
            crash_left,
            crash_right,
            0.86,
            0.60,
            0.0,
            0,
        ),
    ];

    let kit = finish_kit("Uplifting Trance", 0.78, pads);
    kit.validate()?;
    Ok(kit)
}
