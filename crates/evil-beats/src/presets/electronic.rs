//! Retro synthwave (Neon 80s) and 16-bit multi-operator FM (Arcade FM) drum kits.

use super::dsp::{
    DeterministicNoise, FmOperatorPair, StateVariableFilter, apply_band_pass, apply_high_pass,
    apply_low_pass, apply_stereo_comb, finish_kit, frame_count, make_mono_pad, make_stereo_pad,
    metallic_square_bank, pulse, quantize_bits_and_rate, sine, soft_clip, soft_saw, swept_phase,
    synthesize_clap, synthesize_cymbal_base, synthesize_shaker, time_at, triangle,
    widen_stereo_allpass,
};
use crate::{DrumKit, Error};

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
