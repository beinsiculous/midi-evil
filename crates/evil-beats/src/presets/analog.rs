//! Classic analog drum-machine kits (Sub 808 and Punch 909) built from pure DSP.

use super::dsp::{
    DeterministicNoise, apply_band_pass, apply_high_pass, apply_low_pass, apply_stereo_comb,
    asymmetric_drive, finish_kit, frame_count, make_mono_pad, make_stereo_pad,
    metallic_square_bank, pulse, sine, soft_clip, soft_saw, swept_phase, synthesize_clap,
    synthesize_cymbal_base, synthesize_shaker, time_at, triangle, two_stage_swept_phase,
    widen_stereo_allpass,
};
use crate::{DrumKit, Error};

const ANALOG_METALLIC_BASE_HZ: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

fn kick_808() -> Vec<f32> {
    let frames = frame_count(0.72);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 138.0, 46.0, 0.028);
        let sub_body = sine(phase) * (-time / 0.30).exp();
        let trigger =
            (0.42 * sine(360.0 * time) + 0.18 * triangle(920.0 * time)) * (-time / 0.004_5).exp();
        *sample = asymmetric_drive(sub_body + trigger, 1.38);
    }
    samples
}

fn snare_808() -> Vec<f32> {
    let frames = frame_count(0.24);
    let mut noise_generator = DeterministicNoise::new(0x3830_3801);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 1_900.0);
    apply_low_pass(&mut noise, 11_500.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let tone = 0.72 * sine(180.0 * time) * (-time / 0.044).exp()
            + 0.44 * sine(330.0 * time) * (-time / 0.032).exp();
        let snappy = noise[frame_index] * 0.78 * (-time / 0.088).exp();
        *sample = soft_clip(tone + snappy, 1.25);
    }
    samples
}

fn metallic_hat_808(open: bool) -> Vec<f32> {
    let duration = if open { 0.36 } else { 0.058 };
    let frames = frame_count(duration);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        *sample = metallic_square_bank(time * 4.0, &ANALOG_METALLIC_BASE_HZ);
    }
    apply_band_pass(&mut samples, 9_200.0, 0.38);
    apply_high_pass(&mut samples, 6_600.0);
    let decay = if open { 0.135 } else { 0.017 };
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        *sample *= (-time / decay).exp();
    }
    samples
}

fn conga_or_tom_808(start_hz: f32, end_hz: f32, duration_seconds: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, start_hz, end_hz, 0.032);
        let body = sine(phase) * (-time / (duration_seconds * 0.38)).exp();
        let attack = 0.18 * sine(start_hz * 2.2 * time) * (-time / 0.008).exp();
        *sample = body + attack;
    }
    apply_low_pass(&mut samples, end_hz * 9.0);
    samples
}

fn rim_808() -> Vec<f32> {
    let frames = frame_count(0.045);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let low = triangle(520.0 * time) * (-time / 0.011).exp();
        let high = sine(1_680.0 * time) * (-time / 0.008).exp();
        *sample = soft_clip(low + 0.65 * high, 1.55);
    }
    samples
}

fn cowbell_808(low_hz: f32, high_hz: f32, duration_seconds: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pair = 0.55 * pulse(low_hz * time, 0.5) + 0.45 * pulse(high_hz * time, 0.5);
        let envelope = 0.65 * (-time / 0.018).exp() + 0.35 * (-time / 0.11).exp();
        *sample = pair * envelope;
    }
    apply_band_pass(&mut samples, 680.0, 0.58);
    samples
}

fn clave_808() -> Vec<f32> {
    let frames = frame_count(0.048);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let tone = sine(2_480.0 * time) * (-time / 0.012).exp()
            + 0.22 * sine(2_480.0 * 1.98 * time) * (-time / 0.006).exp();
        *sample = tone;
    }
    samples
}

fn sizzle_cymbal_808() -> Vec<f32> {
    let frames = frame_count(1.15);
    let mut noise_generator = DeterministicNoise::new(0x3830_380f);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 5_600.0);

    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let metallic = metallic_square_bank(time * 4.0, &ANALOG_METALLIC_BASE_HZ);
        let sizzle = (metallic * 0.72 + noise[frame_index] * 0.34) * (-time / 0.42).exp();
        *sample = sizzle;
    }
    apply_band_pass(&mut samples, 7_800.0, 0.25);
    apply_high_pass(&mut samples, 4_200.0);
    samples
}

/// Original deterministic long-sub analog drum-machine 16-pad kit.
pub fn analog_808_kit() -> Result<DrumKit, Error> {
    let pads = [
        make_mono_pad("Sub 808 Kick", kick_808(), 0.95, 0.88, 0.0, 0),
        make_mono_pad("Analog Snare", snare_808(), 0.92, 0.84, 0.0, 0),
        make_mono_pad(
            "Closed 808 Hat",
            metallic_hat_808(false),
            0.80,
            0.62,
            -0.10,
            1,
        ),
        make_mono_pad("Open 808 Hat", metallic_hat_808(true), 0.82, 0.64, -0.10, 1),
        make_mono_pad(
            "Low Conga",
            conga_or_tom_808(195.0, 130.0, 0.28),
            0.90,
            0.78,
            -0.25,
            0,
        ),
        make_mono_pad(
            "Mid Conga",
            conga_or_tom_808(285.0, 195.0, 0.24),
            0.90,
            0.76,
            0.0,
            0,
        ),
        make_mono_pad(
            "High Conga",
            conga_or_tom_808(410.0, 290.0, 0.20),
            0.90,
            0.74,
            0.25,
            0,
        ),
        make_mono_pad(
            "Analog Clap",
            synthesize_clap(0.26, 0.010, 4, 1_120.0, 0.44, 0.088, 0x3830_3807),
            0.90,
            0.76,
            0.05,
            0,
        ),
        make_mono_pad("Analog Rim", rim_808(), 0.86, 0.68, -0.14, 0),
        make_mono_pad(
            "Dual Cowbell",
            cowbell_808(540.0, 800.0, 0.24),
            0.86,
            0.66,
            0.15,
            0,
        ),
        make_mono_pad(
            "Maraca",
            synthesize_shaker(0.065, 5_500.0, 8_200.0, 0.008, 0.019, 44.0, 0x3830_380a),
            0.80,
            0.58,
            -0.18,
            0,
        ),
        make_mono_pad(
            "Low Tom 808",
            conga_or_tom_808(115.0, 72.0, 0.34),
            0.90,
            0.78,
            -0.16,
            0,
        ),
        make_mono_pad("Clave 808", clave_808(), 0.86, 0.68, 0.12, 0),
        make_mono_pad(
            "Mid Tom 808",
            conga_or_tom_808(165.0, 108.0, 0.29),
            0.90,
            0.76,
            0.08,
            0,
        ),
        make_mono_pad(
            "High Tom 808",
            conga_or_tom_808(235.0, 158.0, 0.25),
            0.90,
            0.74,
            0.22,
            0,
        ),
        make_mono_pad("Sizzle Cymbal", sizzle_cymbal_808(), 0.82, 0.60, 0.18, 0),
    ];

    let kit = finish_kit("Sub 808", 0.78, pads);
    kit.validate()?;
    Ok(kit)
}

fn kick_909(drive: f32, duration_seconds: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(0x3930_3901);
    let mut click = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut click, 1_400.0);
    apply_low_pass(&mut click, 7_500.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = two_stage_swept_phase(time, 280.0, 86.0, 50.0, 0.008, 0.055);
        let body = sine(phase) * (-time / 0.115).exp();
        let pulse_click = (0.55 * sine(swept_phase(time, 3_400.0, 420.0, 0.001_5))
            + 0.35 * click[frame_index])
            * (-time / 0.003).exp();
        *sample = soft_clip(body + pulse_click, drive);
    }
    samples
}

fn snare_909(duration_seconds: f32, body_low_hz: f32, body_high_hz: f32, seed: u32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 1_650.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let body = 0.65 * triangle(body_low_hz * time) * (-time / 0.042).exp()
            + 0.45 * sine(body_high_hz * time) * (-time / 0.030).exp();
        let crisp = noise[frame_index] * 0.85 * (-time / 0.095).exp();
        *sample = soft_clip(body + crisp, 1.38);
    }
    samples
}

fn hat_909(open: bool, seed: u32) -> Vec<f32> {
    let duration = if open { 0.38 } else { 0.065 };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 6_800.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let metallic =
            metallic_square_bank(time * 5.2, &[318.0, 443.0, 567.0, 742.0, 916.0, 1_181.0]);
        let envelope = (-time / if open { 0.14 } else { 0.019 }).exp();
        *sample = (noise[frame_index] * 0.68 + metallic * 0.42) * envelope;
    }
    apply_high_pass(&mut samples, 5_800.0);
    samples
}

fn tom_909(start_hz: f32, end_hz: f32, duration_seconds: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut noise_generator = DeterministicNoise::new(0x3930_3904);
    let mut slap = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut slap, 1_200.0, 0.32);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, start_hz, end_hz, 0.036);
        let body = (sine(phase) + 0.22 * triangle(phase * 1.5)) * (-time / 0.12).exp();
        *sample = soft_clip(body + slap[frame_index] * 0.22 * (-time / 0.008).exp(), 1.3);
    }
    samples
}

fn techno_chord_stab() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.29);
    let frequencies = [146.83, 174.61, 220.0, 261.63];
    let mut mono = vec![0.0_f32; frames];
    for (frame_index, sample) in mono.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let mut chord = 0.0_f32;
        for &frequency_hz in &frequencies {
            chord += soft_saw(frequency_hz * time) + 0.5 * soft_saw(frequency_hz * 1.006 * time);
        }
        let envelope = (time / 0.003).min(1.0) * (-time / 0.095).exp();
        *sample = soft_clip(chord * 0.18 * envelope, 1.35);
    }
    apply_low_pass(&mut mono, 1_950.0);
    apply_stereo_comb(&mono, 18.0, 27.0, 0.42, 3_600.0, 0.36)
}

/// Original deterministic punchy techno 909-inspired 16-pad kit.
pub fn analog_909_kit() -> Result<DrumKit, Error> {
    let clap_mono = synthesize_clap(0.27, 0.011, 3, 1_450.0, 0.36, 0.092, 0x3930_3907);
    let (clap_left, clap_right) = widen_stereo_allpass(&clap_mono, 0x3930_1907, 0.36);

    let (chord_left, chord_right) = techno_chord_stab();

    let crash_mono = synthesize_cymbal_base(1.15, 4_200.0, 0.42, 1_240.0, 0.16, 0.25, 0x3930_390f);
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x3930_190f, 0.72);

    let rim_samples = {
        let frames = frame_count(0.060);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let tone = pulse(490.0 * time, 0.4) * (-time / 0.009).exp()
                + 0.75 * triangle(1_720.0 * time) * (-time / 0.006).exp();
            *sample = soft_clip(tone, 2.0);
        }
        apply_high_pass(&mut samples, 320.0);
        samples
    };

    let pads = [
        make_mono_pad("Techno 909 Kick", kick_909(1.75, 0.30), 0.96, 0.90, 0.0, 0),
        make_mono_pad(
            "Punch 909 Snare",
            snare_909(0.23, 185.0, 335.0, 0x3930_3902),
            0.94,
            0.84,
            0.0,
            0,
        ),
        make_mono_pad(
            "Crisp Closed Hat",
            hat_909(false, 0x3930_3903),
            0.82,
            0.62,
            -0.12,
            1,
        ),
        make_mono_pad(
            "Crisp Open Hat",
            hat_909(true, 0x3930_3913),
            0.84,
            0.64,
            -0.12,
            1,
        ),
        make_mono_pad(
            "Low Techno Tom",
            tom_909(160.0, 74.0, 0.32),
            0.90,
            0.78,
            -0.28,
            0,
        ),
        make_mono_pad(
            "Mid Techno Tom",
            tom_909(220.0, 108.0, 0.28),
            0.90,
            0.76,
            0.0,
            0,
        ),
        make_mono_pad(
            "High Techno Tom",
            tom_909(310.0, 156.0, 0.24),
            0.90,
            0.74,
            0.28,
            0,
        ),
        make_stereo_pad(
            "Bright 909 Clap",
            clap_left,
            clap_right,
            0.90,
            0.76,
            0.06,
            0,
        ),
        make_mono_pad("Rimshot 909", rim_samples, 0.88, 0.68, -0.16, 0),
        make_mono_pad(
            "Ride Bow",
            synthesize_cymbal_base(0.68, 4_800.0, 0.26, 2_180.0, 0.22, 0.19, 0x3930_3909),
            0.84,
            0.60,
            0.24,
            0,
        ),
        make_mono_pad(
            "Ride Bell",
            synthesize_cymbal_base(0.56, 3_600.0, 0.20, 2_690.0, 0.56, 0.26, 0x3930_390a),
            0.86,
            0.64,
            0.28,
            0,
        ),
        make_mono_pad(
            "Techno Shaker",
            synthesize_shaker(0.085, 5_200.0, 8_400.0, 0.006, 0.025, 40.0, 0x3930_390b),
            0.80,
            0.56,
            -0.20,
            0,
        ),
        make_mono_pad("Warehouse Kick", kick_909(2.65, 0.26), 0.95, 0.84, 0.0, 0),
        make_mono_pad(
            "Fill Snare",
            snare_909(0.12, 218.0, 385.0, 0x3930_390d),
            0.90,
            0.72,
            0.08,
            0,
        ),
        make_stereo_pad(
            "Techno Chord",
            chord_left,
            chord_right,
            0.88,
            0.68,
            -0.10,
            0,
        ),
        make_stereo_pad("Stereo Crash", crash_left, crash_right, 0.86, 0.62, 0.0, 0),
    ];

    let kit = finish_kit("Punch 909", 0.77, pads);
    kit.validate()?;
    Ok(kit)
}
