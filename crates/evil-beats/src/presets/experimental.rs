//! Industrial foundry percussion and IDM micro-glitch drum kits.

use super::dsp::{
    DeterministicNoise, FmOperatorPair, StateVariableFilter, apply_band_pass, apply_high_pass,
    apply_low_pass, apply_start_fade, apply_stereo_comb, asymmetric_drive, finish_kit, frame_count,
    make_mono_pad, make_stereo_pad, quantize_bits_and_rate, sine, soft_clip, swept_phase, time_at,
    triangle, wavefold, widen_stereo_allpass, with_direction,
};
use crate::{DrumKit, Error, SampleDirection};

fn anvil_kick() -> Vec<f32> {
    let frames = frame_count(0.28);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 210.0, 44.0, 0.018);
        let hammer = sine(phase) * (-time / 0.105).exp();
        let anvil =
            (0.45 * sine(740.0 * time) + 0.34 * sine(1_412.0 * time) + 0.25 * sine(2_390.0 * time))
                * (-time / 0.022).exp();
        *sample = asymmetric_drive(wavefold(hammer + anvil * 0.55, 1.35), 1.85);
    }
    samples
}

fn clang_snare() -> Vec<f32> {
    let frames = frame_count(0.26);
    let mut noise_generator = DeterministicNoise::new(0x494e_0001);
    let mut blast = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut blast, 1_400.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let clang = (sine(286.0 * time)
            + 0.72 * sine(614.0 * time)
            + 0.54 * sine(1_172.0 * time)
            + 0.36 * sine(1_986.0 * time))
            * (-time / 0.072).exp();
        let wire = blast[frame_index] * 0.85 * (-time / 0.088).exp();
        *sample = soft_clip(clang * 0.48 + wire, 2.2);
    }
    samples
}

fn steam_hat(open: bool, seed: u32) -> Vec<f32> {
    let duration = if open { 0.39 } else { 0.068 };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut steam = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut steam, 4_800.0, 0.22);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let valve = 0.55 * sine(1_840.0 * time) * (-time / 0.004_5).exp();
        let hiss = steam[frame_index] * (-time / if open { 0.145 } else { 0.022 }).exp();
        *sample = soft_clip(valve + hiss * 1.15, 1.65);
    }
    apply_high_pass(&mut samples, 2_400.0);
    samples
}

fn pipe_strike(base_hz: f32, duration_seconds: f32, plate_spread: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let ratios = [1.0, 2.756 * plate_spread, 5.404, 8.933 * plate_spread];
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let mut modes = 0.0_f32;
        for (mode_index, &ratio) in ratios.iter().enumerate() {
            let decay = (duration_seconds * 0.36) / (1.0 + mode_index as f32 * 0.52);
            let weight = 1.0 / (1.0 + mode_index as f32 * 0.35);
            modes += weight * sine(base_hz * ratio * time) * (-time / decay).exp();
        }
        *sample = soft_clip(modes, 1.5);
    }
    samples
}

fn bitcrush_clank() -> Vec<f32> {
    let mut raw = pipe_strike(415.0, 0.175, 1.21);
    quantize_bits_and_rate(&mut raw, 5, 4);
    raw
}

fn reverse_machinery() -> Vec<f32> {
    let frames = frame_count(0.42);
    let mut noise_generator = DeterministicNoise::new(0x494e_000e);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut noise, 1_800.0, 0.45);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let clang = sine(185.0 * time)
            + 0.68 * sine(463.0 * time)
            + 0.52 * sine(1_120.0 * time)
            + 0.44 * noise[frame_index];
        *sample = soft_clip(clang * (-time / 0.145).exp(), 1.9);
    }
    apply_start_fade(&mut samples, 0.002);
    samples
}

/// Original deterministic industrial foundry 16-pad kit.
pub fn industrial_kit() -> Result<DrumKit, Error> {
    let forge_mono = {
        let frames = frame_count(0.48);
        let mut noise_generator = DeterministicNoise::new(0x494e_000d);
        let mut debris = (0..frames)
            .map(|_| noise_generator.next_signed())
            .collect::<Vec<_>>();
        apply_low_pass(&mut debris, 3_200.0);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let impact = sine(swept_phase(time, 165.0, 38.0, 0.04)) * (-time / 0.18).exp()
                + 0.48 * debris[frame_index] * (-time / 0.11).exp();
            *sample = wavefold(impact, 1.65);
        }
        samples
    };
    let (forge_left, forge_right) = apply_stereo_comb(&forge_mono, 11.3, 17.9, 0.68, 2_800.0, 0.58);

    let crash_mono = {
        let frames = frame_count(1.15);
        let mut noise_generator = DeterministicNoise::new(0x494e_000f);
        let mut noise = (0..frames)
            .map(|_| noise_generator.next_signed())
            .collect::<Vec<_>>();
        apply_high_pass(&mut noise, 2_100.0);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let plate = 0.35 * sine(512.0 * time)
                + 0.28 * sine(986.0 * time)
                + 0.22 * sine(1_674.0 * time)
                + noise[frame_index] * 0.92;
            *sample = soft_clip(plate * (-time / 0.42).exp(), 2.4);
        }
        samples
    };
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x494e_100f, 0.68);

    let grinder_stab = {
        let frames = frame_count(0.24);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let ring = triangle(142.0 * time) * sine(397.0 * time);
            *sample = wavefold(ring * (-time / 0.088).exp(), 2.1);
        }
        samples
    };

    let piston_exhaust = {
        let frames = frame_count(0.15);
        let mut noise_generator = DeterministicNoise::new(0x494e_000b);
        let mut air = (0..frames)
            .map(|_| noise_generator.next_signed())
            .collect::<Vec<_>>();
        apply_band_pass(&mut air, 2_900.0, 0.35);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let envelope = (time / 0.012).min(1.0) * (-time / 0.048).exp();
            let chug = 0.5 + 0.5 * sine(32.0 * time);
            *sample = air[frame_index] * envelope * chug;
        }
        samples
    };

    let chain_shaker = {
        let frames = frame_count(0.13);
        let mut noise_generator = DeterministicNoise::new(0x494e_000a);
        let mut rattle = (0..frames)
            .map(|_| noise_generator.next_signed())
            .collect::<Vec<_>>();
        apply_high_pass(&mut rattle, 4_200.0);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let burst = 0.55 + 0.45 * sine(74.0 * time);
            *sample = rattle[frame_index] * burst * (-time / 0.042).exp();
        }
        quantize_bits_and_rate(&mut samples, 8, 2);
        samples
    };

    let rivet_click = {
        let frames = frame_count(0.055);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let impulse = sine(swept_phase(time, 3_600.0, 480.0, 0.004)) * (-time / 0.008).exp();
            *sample = soft_clip(impulse, 3.2);
        }
        samples
    };

    let pads = [
        make_mono_pad("Anvil Kick", anvil_kick(), 0.95, 0.88, 0.0, 0),
        make_mono_pad("Clang Snare", clang_snare(), 0.94, 0.84, 0.0, 0),
        make_mono_pad(
            "Steam Closed Hat",
            steam_hat(false, 0x494e_0002),
            0.82,
            0.62,
            -0.15,
            1,
        ),
        make_mono_pad(
            "Steam Open Hat",
            steam_hat(true, 0x494e_0003),
            0.84,
            0.64,
            -0.15,
            1,
        ),
        make_mono_pad(
            "Low Pipe Strike",
            pipe_strike(176.0, 0.36, 1.0),
            0.90,
            0.78,
            -0.28,
            0,
        ),
        make_mono_pad(
            "Mid Pipe Strike",
            pipe_strike(274.0, 0.31, 1.04),
            0.90,
            0.76,
            0.0,
            0,
        ),
        make_mono_pad(
            "Steel Plate",
            pipe_strike(388.0, 0.34, 1.38),
            0.90,
            0.74,
            0.28,
            0,
        ),
        make_mono_pad("Bitcrush Clank", bitcrush_clank(), 0.88, 0.72, 0.12, 0),
        make_mono_pad("Rivet Click", rivet_click, 0.86, 0.66, -0.18, 0),
        make_mono_pad(
            "Girder Bell",
            pipe_strike(612.0, 0.42, 1.19),
            0.86,
            0.66,
            0.22,
            0,
        ),
        make_mono_pad("Chain Shaker", chain_shaker, 0.82, 0.60, -0.22, 0),
        make_mono_pad("Piston Exhaust", piston_exhaust, 0.84, 0.62, 0.18, 0),
        make_mono_pad("Grinder Stab", grinder_stab, 0.88, 0.70, -0.12, 0),
        make_stereo_pad("Forge Slam", forge_left, forge_right, 0.94, 0.82, 0.0, 0),
        with_direction(
            make_mono_pad(
                "Reverse Machinery",
                reverse_machinery(),
                0.90,
                0.72,
                0.10,
                0,
            ),
            SampleDirection::Reverse,
        ),
        make_stereo_pad("Impact Crash", crash_left, crash_right, 0.88, 0.64, 0.0, 0),
    ];

    let kit = finish_kit("Foundry", 0.78, pads);
    kit.validate()?;
    Ok(kit)
}

fn sub_pop_kick() -> Vec<f32> {
    let frames = frame_count(0.135);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 240.0, 47.0, 0.009);
        let pop = sine(phase) * (-time / 0.044).exp();
        let click = if frame_index < 12 {
            (1.0 - frame_index as f32 / 12.0) * 0.52
        } else {
            0.0
        };
        *sample = soft_clip(pop + click, 1.25);
    }
    samples
}

fn micro_burst_snare() -> Vec<f32> {
    let frames = frame_count(0.145);
    let mut noise_generator = DeterministicNoise::new(0x474c_0001);
    let mut static_noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut static_noise, 2_800.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let gate = if (time > 0.022 && time < 0.032) || (time > 0.056 && time < 0.068) {
            0.12
        } else {
            1.0
        };
        let snap = sine(260.0 * time) * (-time / 0.022).exp();
        let burst = static_noise[frame_index] * gate * (-time / 0.042).exp();
        *sample = soft_clip(snap + burst * 0.92, 1.5);
    }
    samples
}

fn glitch_hat(open: bool, seed: u32) -> Vec<f32> {
    let duration = if open { 0.23 } else { 0.045 };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    if open {
        quantize_bits_and_rate(&mut noise, 6, 3);
    }
    apply_high_pass(&mut noise, 6_200.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let envelope = if open {
            let chop = if (time * 42.0).fract() < 0.72 {
                1.0
            } else {
                0.2
            };
            chop * (-time / 0.082).exp()
        } else {
            (-time / 0.0085).exp()
        };
        *sample = noise[frame_index] * envelope;
    }
    samples
}

fn filter_ping(cutoff_hz: f32, duration_seconds: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut filter = StateVariableFilter::new(cutoff_hz, 0.965);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let impulse = if frame_index == 0 {
            1.0
        } else if frame_index == 1 {
            -0.5
        } else {
            0.0
        };
        *sample = filter.process(impulse).band_pass * 4.2;
    }
    samples
}

fn bitcrush_stutter() -> Vec<f32> {
    let frames = frame_count(0.19);
    let mut noise_generator = DeterministicNoise::new(0x474c_0007);
    let mut samples = vec![0.0_f32; frames];
    let repeat_frames = frame_count(0.032);
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let local_frame = frame_index % repeat_frames.max(1);
        let local_time = time_at(local_frame);
        let total_time = time_at(frame_index);
        let tone = sine(swept_phase(local_time, 1_120.0, 210.0, 0.014))
            + 0.35 * noise_generator.next_signed();
        *sample = tone * (-local_time / 0.015).exp() * (-total_time / 0.12).exp();
    }
    quantize_bits_and_rate(&mut samples, 4, 5);
    samples
}

fn fm_chirp(start_hz: f32, end_hz: f32, ratio: f32, duration_seconds: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pitch_hz = end_hz + (start_hz - end_hz) * (-time / (duration_seconds * 0.25)).exp();
        let index = 4.2 * (-time / (duration_seconds * 0.4)).exp();
        *sample = pair.next_sample(pitch_hz, ratio, index, 0.6)
            * (-time / (duration_seconds * 0.34)).exp();
    }
    samples
}

fn comb_transient() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.31);
    let mut noise_generator = DeterministicNoise::new(0x474c_000c);
    let mut excitation = vec![0.0_f32; frames];
    for sample in excitation.iter_mut().take(frame_count(0.008)) {
        *sample = noise_generator.next_signed();
    }
    apply_stereo_comb(&excitation, 5.2, 6.9, 0.88, 5_800.0, 0.92)
}

fn modem_stutter() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.21);
    let pitches = [1_280.0, 2_140.0, 960.0, 2_980.0, 1_640.0, 3_420.0];
    let mut mono = vec![0.0_f32; frames];
    for (frame_index, sample) in mono.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let step = ((time / 0.035) as usize).min(pitches.len() - 1);
        *sample = (sine(pitches[step] * time) + 0.35 * triangle(pitches[step] * 1.41 * time))
            * (-time / 0.11).exp();
    }
    quantize_bits_and_rate(&mut mono, 6, 3);
    apply_stereo_comb(&mono, 8.5, 13.2, 0.52, 7_200.0, 0.45)
}

fn reverse_zip() -> Vec<f32> {
    let frames = frame_count(0.24);
    let mut pair = FmOperatorPair::new();
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let pitch_hz = 180.0 + 3_200.0 * (-time / 0.075).exp();
        *sample = pair.next_sample(pitch_hz, 1.93, 3.6 * (-time / 0.09).exp(), 0.72)
            * (-time / 0.092).exp();
    }
    apply_start_fade(&mut samples, 0.002);
    samples
}

fn stereo_delay_hit() -> (Vec<f32>, Vec<f32>) {
    let frames = frame_count(0.85);
    let mut noise_generator = DeterministicNoise::new(0x474c_000f);
    let mut source = vec![0.0_f32; frames];
    for (frame_index, sample) in source.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let hit = (sine(880.0 * time)
            + 0.65 * sine(1_975.0 * time)
            + 0.55 * noise_generator.next_signed())
            * (-time / 0.028).exp();
        *sample = hit;
    }
    let left_delay = frame_count(0.042);
    let right_delay = frame_count(0.063);
    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];
    for frame_index in 0..frames {
        let dry = source[frame_index];
        let cross_from_right = if frame_index >= left_delay {
            right[frame_index - left_delay] * 0.62
        } else {
            0.0
        };
        let cross_from_left = if frame_index >= right_delay {
            left[frame_index - right_delay] * 0.58
        } else {
            0.0
        };
        left[frame_index] = dry + cross_from_right;
        right[frame_index] = dry * 0.45 + cross_from_left;
    }
    (left, right)
}

/// Original deterministic IDM micro-glitch 16-pad kit.
pub fn glitch_kit() -> Result<DrumKit, Error> {
    let (comb_left, comb_right) = comb_transient();
    let (modem_left, modem_right) = modem_stutter();
    let (delay_left, delay_right) = stereo_delay_hit();

    let micro_click = {
        let frames = frame_count(0.045);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let center = time - 0.004;
            let gaussian = (-center * center / (2.0 * 0.001_4 * 0.001_4)).exp();
            *sample = sine(2_450.0 * time) * gaussian;
        }
        samples
    };

    let grain_ticker = {
        let frames = frame_count(0.095);
        let mut noise_generator = DeterministicNoise::new(0x474c_000a);
        let mut samples = vec![0.0_f32; frames];
        for (frame_index, sample) in samples.iter_mut().enumerate() {
            let time = time_at(frame_index);
            let grain_gate = if (frame_index % 480) < 96 { 1.0 } else { 0.0 };
            *sample = (noise_generator.next_signed() * 0.7 + sine(4_100.0 * time) * 0.3)
                * grain_gate
                * (-time / 0.042).exp();
        }
        samples
    };

    let pads = [
        make_mono_pad("Sub-Pop Kick", sub_pop_kick(), 0.95, 0.88, 0.0, 0),
        make_mono_pad("Micro-Burst Snare", micro_burst_snare(), 0.92, 0.82, 0.0, 0),
        make_mono_pad(
            "Razor Click Hat",
            glitch_hat(false, 0x474c_0002),
            0.82,
            0.62,
            -0.16,
            1,
        ),
        make_mono_pad(
            "Static Open Hat",
            glitch_hat(true, 0x474c_0003),
            0.84,
            0.64,
            -0.16,
            1,
        ),
        make_mono_pad(
            "Filter Ping Low",
            filter_ping(135.0, 0.22),
            0.90,
            0.76,
            -0.26,
            0,
        ),
        make_mono_pad(
            "Filter Ping Mid",
            filter_ping(270.0, 0.185),
            0.90,
            0.74,
            0.04,
            0,
        ),
        make_mono_pad(
            "Filter Ping High",
            filter_ping(540.0, 0.155),
            0.90,
            0.72,
            0.28,
            0,
        ),
        make_mono_pad("Bitcrush Stutter", bitcrush_stutter(), 0.88, 0.72, -0.12, 0),
        make_mono_pad("Micro Click", micro_click, 0.84, 0.64, 0.14, 0),
        make_mono_pad(
            "FM Chirp High",
            fm_chirp(3_800.0, 420.0, 2.13, 0.095),
            0.86,
            0.66,
            0.22,
            0,
        ),
        make_mono_pad("Grain Ticker", grain_ticker, 0.82, 0.60, -0.22, 0),
        make_mono_pad(
            "FM Chirp Low",
            fm_chirp(860.0, 145.0, 1.71, 0.120),
            0.86,
            0.68,
            0.18,
            0,
        ),
        make_stereo_pad("Comb Transient", comb_left, comb_right, 0.90, 0.74, 0.0, 0),
        make_stereo_pad(
            "Modem Stutter",
            modem_left,
            modem_right,
            0.88,
            0.70,
            -0.20,
            0,
        ),
        with_direction(
            make_mono_pad("Reverse Zip", reverse_zip(), 0.88, 0.68, 0.20, 0),
            SampleDirection::Reverse,
        ),
        make_stereo_pad(
            "Stereo Delay Hit",
            delay_left,
            delay_right,
            0.90,
            0.72,
            0.0,
            0,
        ),
    ];

    let kit = finish_kit("Micro Glitch", 0.79, pads);
    kit.validate()?;
    Ok(kit)
}
