//! Modal acoustic room drum kit and auxiliary world percussion kit.

use evil_synth::FilterMode;

use super::dsp::{
    DeterministicNoise, MembraneParameters, apply_band_pass, apply_high_pass, apply_low_pass,
    finish_kit, frame_count, make_mono_pad, make_stereo_pad, sine, soft_clip, swept_phase,
    synthesize_cymbal_base, synthesize_membrane_modes, synthesize_shaker, time_at, triangle,
    widen_stereo_allpass, with_bus_sends, with_filter,
};
use crate::{DrumBus, DrumFilter, DrumKit, Error};

fn room_filter(mode: FilterMode, cutoff_hz: f32, resonance: f32) -> DrumFilter {
    DrumFilter {
        mode,
        cutoff_hz,
        resonance,
        stages: 2,
    }
}

fn acoustic_snare(ghost: bool, rimshot: bool, seed: u32) -> Vec<f32> {
    let duration = if ghost { 0.14 } else { 0.27 };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut wires = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut wires, 1_900.0);
    apply_low_pass(&mut wires, 12_500.0);

    let head = synthesize_membrane_modes(MembraneParameters {
        duration_seconds: duration,
        fundamental_hz: if rimshot { 212.0 } else { 188.0 },
        pitch_bend_ratio: if rimshot { 1.38 } else { 1.24 },
        pitch_decay_seconds: 0.015,
        base_decay_seconds: if ghost { 0.036 } else { 0.068 },
        mode_amplitudes: [1.0, 0.42, 0.28, 0.18, 0.12],
        beater_noise_amount: if ghost { 0.22 } else { 0.48 },
        seed: seed ^ 0x55aa,
    });

    let mut samples = vec![0.0_f32; frames];
    let wire_level = if ghost { 0.48 } else { 0.78 };
    let wire_decay = if ghost { 0.042 } else { 0.095 };
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let hoop = if rimshot {
            0.52 * sine(1_420.0 * time) * (-time / 0.014).exp()
                + 0.36 * triangle(2_780.0 * time) * (-time / 0.008).exp()
        } else {
            0.0
        };
        *sample = soft_clip(
            head[frame_index] * 0.78
                + wires[frame_index] * wire_level * (-time / wire_decay).exp()
                + hoop,
            1.28,
        );
    }
    samples
}

fn acoustic_hat(open: bool, pedal: bool, seed: u32) -> Vec<f32> {
    let duration = if open {
        0.42
    } else if pedal {
        0.095
    } else {
        0.072
    };
    let frames = frame_count(duration);
    let mut noise_generator = DeterministicNoise::new(seed);
    let mut shimmer = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut shimmer, if pedal { 3_400.0 } else { 5_200.0 });
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let attack = if pedal { (time / 0.006).min(1.0) } else { 1.0 };
        let decay = if open {
            0.145
        } else if pedal {
            0.025
        } else {
            0.019
        };
        let bronze =
            0.24 * sine(4_130.0 * time) + 0.19 * sine(6_340.0 * time) + 0.15 * sine(8_570.0 * time);
        *sample = (shimmer[frame_index] * 0.78 + bronze) * attack * (-time / decay).exp();
    }
    samples
}

fn cross_stick() -> Vec<f32> {
    let frames = frame_count(0.068);
    let mut noise_generator = DeterministicNoise::new(0x4143_0008);
    let mut stick = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut stick, 2_200.0, 0.55);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let wood = sine(860.0 * time) * (-time / 0.012).exp()
            + 0.68 * sine(1_690.0 * time) * (-time / 0.009).exp()
            + 0.34 * sine(3_050.0 * time) * (-time / 0.004_5).exp();
        *sample = wood + stick[frame_index] * 0.28 * (-time / 0.003).exp();
    }
    samples
}

fn studio_tambourine() -> Vec<f32> {
    let frames = frame_count(0.24);
    let mut noise_generator = DeterministicNoise::new(0x4143_000e);
    let mut noise = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_high_pass(&mut noise, 5_600.0);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let brass =
            0.26 * sine(5_420.0 * time) + 0.22 * sine(7_290.0 * time) + 0.16 * sine(9_860.0 * time);
        *sample = (noise[frame_index] * 0.72 + brass) * (-time / 0.068).exp();
    }
    samples
}

/// Original deterministic modal acoustic drum kit using per-pad and room-bus filtering.
pub fn acoustic_room_kit() -> Result<DrumKit, Error> {
    let crash_mono = synthesize_cymbal_base(1.20, 3_400.0, 0.44, 920.0, 0.18, 0.30, 0x4143_000f);
    let (crash_left, crash_right) = widen_stereo_allpass(&crash_mono, 0x4143_100f, 0.64);

    let pads = [
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Studio Kick",
                    synthesize_membrane_modes(MembraneParameters {
                        duration_seconds: 0.32,
                        fundamental_hz: 56.0,
                        pitch_bend_ratio: 2.15,
                        pitch_decay_seconds: 0.022,
                        base_decay_seconds: 0.108,
                        mode_amplitudes: [1.0, 0.36, 0.22, 0.12, 0.08],
                        beater_noise_amount: 0.46,
                        seed: 0x4143_0000,
                    }),
                    0.95,
                    0.90,
                    0.0,
                    0,
                ),
                room_filter(FilterMode::LowPass, 3_800.0, 0.10),
            ),
            [0.20, 0.04, 0.24],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Snare Drum",
                    acoustic_snare(false, false, 0x4143_0001),
                    0.94,
                    0.84,
                    -0.04,
                    0,
                ),
                room_filter(FilterMode::LowPass, 12_500.0, 0.06),
            ),
            [0.18, 0.16, 0.16],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Closed Hi-Hat",
                    acoustic_hat(false, false, 0x4143_0002),
                    0.82,
                    0.62,
                    -0.22,
                    1,
                ),
                room_filter(FilterMode::HighPass, 520.0, 0.05),
            ),
            [0.06, 0.18, 0.0],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Open Hi-Hat",
                    acoustic_hat(true, false, 0x4143_0003),
                    0.84,
                    0.64,
                    -0.22,
                    1,
                ),
                room_filter(FilterMode::HighPass, 450.0, 0.05),
            ),
            [0.10, 0.22, 0.0],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Floor Tom",
                    synthesize_membrane_modes(MembraneParameters {
                        duration_seconds: 0.44,
                        fundamental_hz: 82.0,
                        pitch_bend_ratio: 1.48,
                        pitch_decay_seconds: 0.026,
                        base_decay_seconds: 0.155,
                        mode_amplitudes: [1.0, 0.42, 0.26, 0.14, 0.09],
                        beater_noise_amount: 0.34,
                        seed: 0x4143_0004,
                    }),
                    0.92,
                    0.80,
                    0.34,
                    0,
                ),
                room_filter(FilterMode::LowPass, 4_600.0, 0.08),
            ),
            [0.18, 0.08, 0.22],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Rack Tom Mid",
                    synthesize_membrane_modes(MembraneParameters {
                        duration_seconds: 0.36,
                        fundamental_hz: 116.0,
                        pitch_bend_ratio: 1.44,
                        pitch_decay_seconds: 0.024,
                        base_decay_seconds: 0.125,
                        mode_amplitudes: [1.0, 0.40, 0.24, 0.14, 0.08],
                        beater_noise_amount: 0.32,
                        seed: 0x4143_0005,
                    }),
                    0.92,
                    0.78,
                    0.08,
                    0,
                ),
                room_filter(FilterMode::LowPass, 5_400.0, 0.08),
            ),
            [0.16, 0.10, 0.20],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Rack Tom High",
                    synthesize_membrane_modes(MembraneParameters {
                        duration_seconds: 0.30,
                        fundamental_hz: 156.0,
                        pitch_bend_ratio: 1.40,
                        pitch_decay_seconds: 0.020,
                        base_decay_seconds: 0.102,
                        mode_amplitudes: [1.0, 0.38, 0.22, 0.13, 0.08],
                        beater_noise_amount: 0.30,
                        seed: 0x4143_0006,
                    }),
                    0.90,
                    0.76,
                    -0.18,
                    0,
                ),
                room_filter(FilterMode::LowPass, 6_200.0, 0.08),
            ),
            [0.14, 0.12, 0.18],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Ghost Snare",
                    acoustic_snare(true, false, 0x4143_0007),
                    0.84,
                    0.56,
                    -0.04,
                    0,
                ),
                room_filter(FilterMode::LowPass, 9_000.0, 0.05),
            ),
            [0.12, 0.12, 0.10],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad("Cross-Stick", cross_stick(), 0.88, 0.68, -0.08, 0),
                room_filter(FilterMode::BandPass, 1_650.0, 0.18),
            ),
            [0.14, 0.14, 0.08],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Ride Bow",
                    synthesize_cymbal_base(0.76, 4_200.0, 0.28, 1_960.0, 0.26, 0.22, 0x4143_0009),
                    0.84,
                    0.62,
                    0.30,
                    0,
                ),
                room_filter(FilterMode::HighPass, 380.0, 0.05),
            ),
            [0.10, 0.22, 0.04],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Ride Bell",
                    synthesize_cymbal_base(0.64, 3_600.0, 0.22, 2_540.0, 0.58, 0.30, 0x4143_000a),
                    0.86,
                    0.64,
                    0.32,
                    0,
                ),
                room_filter(FilterMode::HighPass, 500.0, 0.05),
            ),
            [0.12, 0.22, 0.05],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Studio Shaker",
                    synthesize_shaker(0.105, 3_800.0, 6_600.0, 0.012, 0.032, 28.0, 0x4143_000b),
                    0.80,
                    0.56,
                    -0.28,
                    0,
                ),
                room_filter(FilterMode::HighPass, 2_200.0, 0.05),
            ),
            [0.08, 0.16, 0.0],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Pedal Hi-Hat",
                    acoustic_hat(false, true, 0x4143_000c),
                    0.82,
                    0.58,
                    -0.22,
                    1,
                ),
                room_filter(FilterMode::HighPass, 420.0, 0.06),
            ),
            [0.08, 0.14, 0.04],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad(
                    "Studio Rimshot",
                    acoustic_snare(false, true, 0x4143_000d),
                    0.94,
                    0.82,
                    -0.04,
                    0,
                ),
                room_filter(FilterMode::LowPass, 13_500.0, 0.06),
            ),
            [0.20, 0.18, 0.18],
        ),
        with_bus_sends(
            with_filter(
                make_mono_pad("Studio Tamb", studio_tambourine(), 0.84, 0.60, 0.24, 0),
                room_filter(FilterMode::HighPass, 1_800.0, 0.05),
            ),
            [0.10, 0.20, 0.0],
        ),
        with_bus_sends(
            with_filter(
                make_stereo_pad("Room Crash", crash_left, crash_right, 0.86, 0.62, -0.26, 0),
                room_filter(FilterMode::HighPass, 350.0, 0.05),
            ),
            [0.16, 0.24, 0.06],
        ),
    ];

    let mut kit = finish_kit("Studio Room", 0.76, pads);
    kit.buses = [
        DrumBus {
            filter: Some(room_filter(FilterMode::LowPass, 3_400.0, 0.12)),
            gain: 0.22,
            pan: -0.45,
            muted: false,
        },
        DrumBus {
            filter: Some(room_filter(FilterMode::HighPass, 1_200.0, 0.08)),
            gain: 0.18,
            pan: 0.45,
            muted: false,
        },
        DrumBus {
            filter: Some(room_filter(FilterMode::BandPass, 420.0, 0.16)),
            gain: 0.16,
            pan: 0.0,
            muted: false,
        },
    ];
    kit.validate()?;
    Ok(kit)
}

fn conga_slap() -> Vec<f32> {
    let frames = frame_count(0.135);
    let mut noise_generator = DeterministicNoise::new(0x5045_0001);
    let mut palm = (0..frames)
        .map(|_| noise_generator.next_signed())
        .collect::<Vec<_>>();
    apply_band_pass(&mut palm, 1_450.0, 0.45);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let phase = swept_phase(time, 390.0, 210.0, 0.015);
        let skin =
            sine(phase) * (-time / 0.032).exp() + 0.48 * sine(phase * 1.92) * (-time / 0.018).exp();
        *sample = soft_clip(
            skin + palm[frame_index] * 0.72 * (-time / 0.014).exp(),
            1.35,
        );
    }
    samples
}

fn timbale(fundamental_hz: f32, duration_seconds: f32, rim_accent: f32, seed: u32) -> Vec<f32> {
    let head = synthesize_membrane_modes(MembraneParameters {
        duration_seconds,
        fundamental_hz,
        pitch_bend_ratio: 1.18,
        pitch_decay_seconds: 0.014,
        base_decay_seconds: duration_seconds * 0.34,
        mode_amplitudes: [1.0, 0.56, 0.34, 0.24, 0.16],
        beater_noise_amount: 0.44,
        seed,
    });
    let mut samples = vec![0.0_f32; head.len()];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let brass_shell = 0.26 * sine(fundamental_hz * 3.18 * time) * (-time / 0.095).exp()
            + rim_accent * sine(fundamental_hz * 6.4 * time) * (-time / 0.015).exp();
        *sample = head[frame_index] + brass_shell;
    }
    samples
}

fn wood_bar(frequency_hz: f32, secondary_hz: f32, duration_seconds: f32) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let body = sine(frequency_hz * time) * (-time / (duration_seconds * 0.28)).exp()
            + 0.42 * sine(secondary_hz * time) * (-time / (duration_seconds * 0.16)).exp()
            + 0.16 * triangle(frequency_hz * 2.75 * time) * (-time / 0.004).exp();
        *sample = body;
    }
    samples
}

fn metallic_bell(
    frequency_hz: f32,
    overtone_ratio: f32,
    duration_seconds: f32,
    damping: f32,
) -> Vec<f32> {
    let frames = frame_count(duration_seconds);
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let bell = sine(frequency_hz * time) * (-time / damping).exp()
            + 0.56 * sine(frequency_hz * overtone_ratio * time) * (-time / (damping * 0.62)).exp()
            + 0.24 * triangle(frequency_hz * 2.76 * time) * (-time / (damping * 0.25)).exp();
        *sample = bell;
    }
    samples
}

fn guiro_scrape() -> Vec<f32> {
    let frames = frame_count(0.28);
    let mut noise_generator = DeterministicNoise::new(0x5045_000d);
    let mut excitation = vec![0.0_f32; frames];
    let mut ridge_phase = 0.0_f32;
    for (frame_index, sample) in excitation.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let rate_hz = 28.0 + 18.0 * (time / 0.28);
        let previous = ridge_phase;
        ridge_phase = (ridge_phase + rate_hz / super::dsp::SAMPLE_RATE as f32).fract();
        let impulse = if ridge_phase < previous {
            0.85 + 0.15 * noise_generator.next_signed()
        } else {
            0.0
        };
        let scrape = noise_generator.next_signed() * 0.08 * (0.5 + 0.5 * sine(rate_hz * time));
        *sample = (impulse + scrape) * (time / 0.015).min(1.0) * (1.0 - time / 0.29).max(0.0);
    }
    let mut low_body = excitation.clone();
    apply_band_pass(&mut low_body, 690.0, 0.72);
    apply_band_pass(&mut excitation, 1_920.0, 0.68);
    excitation
        .into_iter()
        .zip(low_body)
        .map(|(high, low)| high * 0.68 + low * 0.58)
        .collect()
}

fn triangle_bar(open: bool) -> Vec<f32> {
    let duration = if open { 0.88 } else { 0.090 };
    let decay = if open { 0.34 } else { 0.022 };
    let frames = frame_count(duration);
    let partials = [3_140.0, 4_790.0, 6_610.0, 8_940.0, 11_320.0];
    let mut samples = vec![0.0_f32; frames];
    for (frame_index, sample) in samples.iter_mut().enumerate() {
        let time = time_at(frame_index);
        let mut ring = 0.0_f32;
        for (partial_index, &frequency_hz) in partials.iter().enumerate() {
            let weight = 1.0 / (1.0 + partial_index as f32 * 0.45);
            let partial_decay = decay / (1.0 + partial_index as f32 * 0.35);
            ring += weight * sine(frequency_hz * time) * (-time / partial_decay).exp();
        }
        *sample = ring;
    }
    samples
}

/// Original deterministic auxiliary and world percussion 16-pad kit.
pub fn percussion_kit() -> Result<DrumKit, Error> {
    let pads = [
        make_mono_pad(
            "Low Conga",
            synthesize_membrane_modes(MembraneParameters {
                duration_seconds: 0.34,
                fundamental_hz: 115.0,
                pitch_bend_ratio: 1.24,
                pitch_decay_seconds: 0.020,
                base_decay_seconds: 0.135,
                mode_amplitudes: [1.0, 0.38, 0.16, 0.09, 0.05],
                beater_noise_amount: 0.28,
                seed: 0x5045_0000,
            }),
            0.94,
            0.86,
            -0.06,
            0,
        ),
        make_mono_pad("Conga Slap", conga_slap(), 0.92, 0.80, 0.06, 0),
        make_mono_pad(
            "World Shaker",
            synthesize_shaker(0.080, 4_600.0, 7_400.0, 0.008, 0.024, 34.0, 0x5045_0002),
            0.82,
            0.62,
            -0.18,
            1,
        ),
        make_mono_pad(
            "Cabasa",
            synthesize_shaker(0.215, 5_000.0, 8_600.0, 0.024, 0.068, 52.0, 0x5045_0003),
            0.84,
            0.64,
            -0.18,
            1,
        ),
        make_mono_pad(
            "Bongo Low",
            synthesize_membrane_modes(MembraneParameters {
                duration_seconds: 0.195,
                fundamental_hz: 225.0,
                pitch_bend_ratio: 1.18,
                pitch_decay_seconds: 0.015,
                base_decay_seconds: 0.072,
                mode_amplitudes: [1.0, 0.32, 0.15, 0.08, 0.04],
                beater_noise_amount: 0.24,
                seed: 0x5045_0004,
            }),
            0.90,
            0.76,
            -0.22,
            0,
        ),
        make_mono_pad(
            "Bongo High",
            synthesize_membrane_modes(MembraneParameters {
                duration_seconds: 0.150,
                fundamental_hz: 380.0,
                pitch_bend_ratio: 1.16,
                pitch_decay_seconds: 0.012,
                base_decay_seconds: 0.052,
                mode_amplitudes: [1.0, 0.30, 0.14, 0.07, 0.04],
                beater_noise_amount: 0.24,
                seed: 0x5045_0005,
            }),
            0.90,
            0.74,
            0.18,
            0,
        ),
        make_mono_pad(
            "Timbale Low",
            timbale(192.0, 0.33, 0.14, 0x5045_0006),
            0.90,
            0.78,
            -0.28,
            0,
        ),
        make_mono_pad(
            "Timbale High",
            timbale(285.0, 0.28, 0.28, 0x5045_0007),
            0.90,
            0.76,
            0.26,
            0,
        ),
        make_mono_pad(
            "Wood Clave",
            wood_bar(2_520.0, 1_190.0, 0.068),
            0.88,
            0.70,
            -0.10,
            0,
        ),
        make_mono_pad(
            "Hand Cowbell",
            metallic_bell(560.0, 1.51, 0.21, 0.072),
            0.86,
            0.68,
            0.12,
            0,
        ),
        make_mono_pad(
            "Agogo Low",
            metallic_bell(660.0, 1.46, 0.26, 0.095),
            0.86,
            0.66,
            -0.20,
            0,
        ),
        make_mono_pad(
            "Agogo High",
            metallic_bell(940.0, 1.49, 0.23, 0.086),
            0.86,
            0.66,
            0.20,
            0,
        ),
        make_mono_pad(
            "Woodblock",
            wood_bar(1_120.0, 620.0, 0.080),
            0.88,
            0.70,
            -0.14,
            0,
        ),
        make_mono_pad("Guiro Scrape", guiro_scrape(), 0.86, 0.66, 0.16, 0),
        make_mono_pad("Muted Triangle", triangle_bar(false), 0.84, 0.62, 0.24, 2),
        make_mono_pad("Open Triangle", triangle_bar(true), 0.84, 0.62, 0.24, 2),
    ];

    let kit = finish_kit("Percussion", 0.80, pads);
    kit.validate()?;
    Ok(kit)
}
