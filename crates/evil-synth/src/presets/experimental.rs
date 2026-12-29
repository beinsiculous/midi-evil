use super::{NEUTRAL_VALUES, detuned_osc, filter_performance_bay, performance_bay};
use crate::{
    AuxEnvelope, Delay, DelayMode, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync,
    LfoWaveform, OscillatorMode, Patch, PerformanceDestination, PerformanceSource, Unison,
    VoiceMode, Waveform, Waveshaper,
};

pub(super) fn preset(slug: &str) -> Option<Patch> {
    let patch = match slug {
        "prism-pluck" => Patch {
            name: "Prism Pluck".to_owned(),
            duration_seconds: 0.5,
            gain: 0.68,
            send_gains: [0.45, 0.40],
            midi_program: Some(98),
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.59, -1_200.0),
                detuned_osc(Waveform::SquareTriangle, 0.44, -500.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.41,
                sustain_level: 0.0,
                release_seconds: 0.68,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_550.0,
                envelope_amount: 2.6,
                resonance: 0.16,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.6,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.65,
                sustain_level: 0.35,
                release_seconds: 0.85,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.18,
                    sustain_level: 0.0,
                    release_seconds: 0.35,
                },
                filter_cutoff_depth_octaves: 1.4,
                ..AuxEnvelope::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 4.8,
                contour: 0.05,
                level: 0.78,
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                feedback: 0.32,
                mix: 0.34,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::FilterEnvelopeAttack, 0.5),
                (PerformanceDestination::FilterEnvelopeDecay, 0.8),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "warehouse-stab" => Patch {
            name: "Warehouse Stab".to_owned(),
            duration_seconds: 0.5,
            gain: 0.54,
            send_gains: [0.38, 0.32],
            midi_program: Some(81),
            unison: Some(Unison {
                voices: 3,
                detune_cents: 20.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.54, -18.0),
                detuned_osc(Waveform::Saw, 0.52, 18.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.012,
                decay_seconds: 0.42,
                sustain_level: 0.85,
                release_seconds: 0.28,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_800.0,
                envelope_amount: 1.8,
                resonance: 0.24,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.35,
                sustain_level: 0.28,
                release_seconds: 0.60,
            }),
            lfo: Some(Lfo {
                rate_hz: 5.24,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 10.0,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Square,
                filter_cutoff_depth: 1.2,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.35,
                feedback: 0.29,
                mix: 0.30,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.4,
                0.60,
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 1 }, -3.5),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "foundry-chimes" => Patch {
            name: "Foundry Chimes".to_owned(),
            duration_seconds: 0.6,
            gain: 0.68,
            send_gains: [0.45, 0.24],
            midi_program: Some(14),
            oscillator_mode: OscillatorMode::Ring2,
            oscillators: vec![
                detuned_osc(Waveform::FmCrystal, 0.88, 1_188.0),
                detuned_osc(Waveform::SquareTriangle, 0.86, 712.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.55,
                sustain_level: 0.25,
                release_seconds: 0.75,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_800.0,
                envelope_amount: 2.2,
                resonance: 0.12,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.5,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.28,
                sustain_level: 0.57,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 3.2,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Triangle,
                amplitude_depth: 0.20,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                feedback: 0.55,
                mix: 0.36,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 4.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, 5.0),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        "stepped-seer" => Patch {
            name: "Stepped Seer".to_owned(),
            duration_seconds: 0.6,
            gain: 0.60,
            send_gains: [0.45, 0.30],
            midi_program: Some(99),
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.60, -8.0),
                detuned_osc(Waveform::OrganPipe, 0.48, 8.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.50,
                sustain_level: 0.83,
                release_seconds: 0.28,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_050.0,
                envelope_amount: 1.6,
                resonance: 0.34,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.25,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.35,
                sustain_level: 0.25,
                release_seconds: 0.85,
            }),
            lfo: Some(Lfo {
                rate_hz: 8.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomStep,
                filter_cutoff_depth: 2.2,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 3.0,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.16,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.48,
                mix: 0.36,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 4.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.60,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.65),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        "grime-ring" => Patch {
            name: "Grime Ring".to_owned(),
            duration_seconds: 0.55,
            gain: 0.66,
            send_gains: [0.45, 0.20],
            midi_program: Some(81),
            oscillator_mode: OscillatorMode::Ring,
            oscillators: vec![
                detuned_osc(Waveform::BassWarm, 0.86, -500.0),
                detuned_osc(Waveform::BassHollow, 0.86, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.50,
                sustain_level: 0.90,
                release_seconds: 0.25,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_350.0,
                envelope_amount: 1.9,
                resonance: 0.22,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.5,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.35,
                sustain_level: 0.32,
                release_seconds: 0.65,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.20,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 6.5,
                contour: 0.33,
                level: 0.74,
            }),
            delay: Some(Delay {
                time_seconds: 0.42,
                feedback: 0.38,
                mix: 0.32,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.0,
                0.65,
                (PerformanceDestination::LfoRate { lane: 0 }, -3.5),
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        "ricochet-arp" => Patch {
            name: "Ricochet Arp".to_owned(),
            duration_seconds: 0.55,
            gain: 0.66,
            send_gains: [0.18, 0.24],
            midi_program: Some(82),
            oscillators: vec![
                detuned_osc(Waveform::Square, 0.58, -1_204.5),
                detuned_osc(Waveform::Clavinet, 0.54, 4.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.50,
                sustain_level: 0.75,
                release_seconds: 0.20,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_550.0,
                envelope_amount: 2.4,
                resonance: 0.22,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.78,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.02,
                decay_seconds: 0.45,
                sustain_level: 0.70,
                release_seconds: 0.65,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Square,
                amplitude_depth: -0.68,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.1875,
                beats_per_cycle: Some(0.375),
                maximum_time_seconds: Some(0.75),
                feedback: 0.48,
                mix: 0.32,
                mode: DelayMode::PingPong,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.6),
                (PerformanceDestination::LfoBeatsPerCycle { lane: 0 }, 1.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "saucer-beam" => Patch {
            name: "Saucer Beam".to_owned(),
            duration_seconds: 0.6,
            gain: 0.68,
            send_gains: [0.44, 0.22],
            midi_program: Some(102),
            oscillator_mode: OscillatorMode::Ring2,
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.88, 0.0),
                detuned_osc(Waveform::ElectricPianoBright, 0.86, 500.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.87,
                sustain_level: 0.90,
                release_seconds: 0.25,
            },
            filter: None,
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.44,
                    decay_seconds: 0.69,
                    sustain_level: 0.70,
                    release_seconds: 0.40,
                },
                pitch_depth_cents: 650.0,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 8.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::RandomRamp,
                depth_cents: 180.0,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 3.5,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.22,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.25,
                feedback: 0.41,
                mix: 0.48,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            performance: performance_bay(
                NEUTRAL_VALUES,
                &[
                    (PerformanceSource::Xy1X, PerformanceDestination::Send2, 0.55),
                    (
                        PerformanceSource::Xy1Y,
                        PerformanceDestination::DelayFeedback,
                        0.45,
                    ),
                    (
                        PerformanceSource::Xy2X,
                        PerformanceDestination::LfoDepth { lane: 1 },
                        0.7,
                    ),
                    (
                        PerformanceSource::Xy2Y,
                        PerformanceDestination::LfoRate { lane: 1 },
                        -2.5,
                    ),
                    (PerformanceSource::Knob, PerformanceDestination::Send1, 0.5),
                ],
            ),
            ..Patch::default()
        },
        "piston-gate" => Patch {
            name: "Piston Gate".to_owned(),
            duration_seconds: 0.6,
            gain: 0.66,
            send_gains: [0.24, 0.16],
            midi_program: Some(99),
            oscillators: vec![
                detuned_osc(Waveform::BassWarm, 0.76, -1_200.0),
                detuned_osc(Waveform::Noise, 0.18, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.20,
                sustain_level: 1.0,
                release_seconds: 0.29,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 960.0,
                envelope_amount: 2.2,
                resonance: 0.22,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.25,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.36,
                sustain_level: 0.85,
                release_seconds: 0.65,
            }),
            lfo: Some(Lfo {
                rate_hz: 8.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Square,
                amplitude_depth: 0.78,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 6.0,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Square,
                filter_cutoff_depth: 1.8,
                ..Lfo::default()
            }],
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 1 }, 6.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Two additive harmonic stacks under a low-pass that zaps downward every sixteenth.
        "fm-zapper" => Patch {
            name: "FM Zapper".to_owned(),
            duration_seconds: 0.4,
            gain: 0.03,
            send_gains: [0.0, 0.13],
            pitch_gain_per_octave: 0.245,
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.451, -6.3),
                detuned_osc(Waveform::Sine4, 0.319, -6.3),
                detuned_osc(Waveform::Sine6, 0.358, -6.3),
                detuned_osc(Waveform::Sine7, 0.358, -6.3),
                detuned_osc(Waveform::Sine, 0.386, 6.3),
                detuned_osc(Waveform::Sine2, 0.687, 6.3),
                detuned_osc(Waveform::Sine3, 0.386, 6.3),
                detuned_osc(Waveform::Sine4, 0.307, 6.3),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 2.44,
                sustain_level: 0.949,
                release_seconds: 0.265,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 219.0,
                envelope_amount: 2.42,
                resonance: 0.786,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.99,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 5.49,
                sustain_level: 0.035,
                release_seconds: 1.5,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::SawDown,
                filter_cutoff_depth: 2.7,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 5.24,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                fade_in_seconds: 2.0,
                depth_cents: 21.6,
                ..Lfo::default()
            }],
            waveshaper: Some(Waveshaper {
                drive: 2.67,
                contour: 0.0,
                level: 0.5,
            }),
            delay: Some(Delay {
                time_seconds: 0.0101,
                feedback: 0.123,
                mix: 0.391,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.761,
                tail_seconds: 1.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoBeatsPerCycle { lane: 0 }, 0.25),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Two saws beating through a high-pass whose cutoff sinks over the first seconds of the note,
        // so the low harmonics arrive late. The first lane belongs to XY pad 2.
        "falling-down" => Patch {
            name: "Falling Down".to_owned(),
            duration_seconds: 0.6,
            gain: 0.959,
            send_gains: [0.0, 0.28],
            pitch_gain_per_octave: 0.2,
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.988, -19.6),
                detuned_osc(Waveform::Saw, 0.847, 19.6),
            ],
            envelope: Envelope {
                attack_seconds: 0.0156,
                decay_seconds: 0.191,
                sustain_level: 0.743,
                release_seconds: 1.93,
            },
            filter: Some(Filter {
                mode: FilterMode::HighPass,
                cutoff_hz: 8_270.0,
                envelope_amount: -6.14,
                resonance: 0.084,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.656,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 5.62,
                decay_seconds: 0.07,
                sustain_level: 1.0,
                release_seconds: 4.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.483,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: -0.05,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 0.483,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Triangle,
                depth_cents: 9.43,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.0088,
                feedback: 0.438,
                mix: 0.476,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.686,
                tail_seconds: 1.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, -0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, -0.4),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // An additive organ stack with a sine an octave up and a quiet saw two octaves up, no filter
        // movement, and a very short feedback echo for the body.
        "congregation" => Patch {
            name: "Congregation".to_owned(),
            duration_seconds: 0.4,
            gain: 0.384,
            send_gains: [0.495, 0.0],
            pitch_gain_per_octave: 0.273,
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.839, 1_200.0),
                detuned_osc(Waveform::Saw, 0.645, 2_400.0),
                detuned_osc(Waveform::Sine, 0.856, -1_200.0),
                detuned_osc(Waveform::Sine2, 0.271, -1_200.0),
                detuned_osc(Waveform::Sine3, 0.171, -1_200.0),
                detuned_osc(Waveform::Sine4, 0.0429, -1_200.0),
                detuned_osc(Waveform::Sine5, 0.0606, -1_200.0),
                detuned_osc(Waveform::Sine6, 0.341, -1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 1.99,
                sustain_level: 0.741,
                release_seconds: 0.139,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 20_000.0,
                envelope_amount: 0.0,
                resonance: 0.0,
                stages: 1,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomStep,
                filter_cutoff_depth: 0.0,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.0068,
                feedback: 0.675,
                mix: 0.043,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.515,
                tail_seconds: 1.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, 0.4),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "unoffensive" => Patch {
            name: "Unoffensive".to_owned(),
            duration_seconds: 0.6,
            gain: 0.743,
            pitch_gain_per_octave: 0.40,
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.72, 0.0),
                detuned_osc(Waveform::Sine3, 0.48, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.020,
                decay_seconds: 0.50,
                sustain_level: 0.75,
                release_seconds: 5.50,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_000.0,
                envelope_amount: 0.0,
                resonance: 0.30,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomStep,
                filter_cutoff_depth: 0.20,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.020,
                feedback: 0.0,
                mix: 0.10,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 0.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, -0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, -0.4),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // High additive partials over a pulse, both wavering in pitch and smeared by a short echo.
        "gremlins" => Patch {
            name: "Gremlins".to_owned(),
            duration_seconds: 0.6,
            gain: 0.29,
            pitch_gain_per_octave: 0.411,
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.14, 2_200.0),
                detuned_osc(Waveform::Sine2, 0.394, 2_200.0),
                detuned_osc(Waveform::Sine3, 0.313, 2_200.0),
                detuned_osc(Waveform::Sine4, 0.221, 2_200.0),
                detuned_osc(Waveform::Sine5, 0.0785, 2_200.0),
                detuned_osc(Waveform::Pulse40, 0.848, 1_603.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.884,
                sustain_level: 0.904,
                release_seconds: 1.58,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 173.0,
                envelope_amount: 3.42,
                resonance: 0.0551,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.904,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.22,
                sustain_level: 0.575,
                release_seconds: 3.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                beats_per_cycle: Some(1.0),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 0.33,
                ..Lfo::default()
            }),
            modulation: vec![
                Lfo {
                    rate_hz: 4.41,
                    phase_sync: LfoPhaseSync::Off,
                    destination: LfoDestination::Pitch,
                    waveform: LfoWaveform::Sine,
                    depth_cents: 13.7,
                    ..Lfo::default()
                },
                Lfo {
                    rate_hz: 1.13,
                    phase_sync: LfoPhaseSync::Off,
                    destination: LfoDestination::Pitch,
                    waveform: LfoWaveform::Sine,
                    depth_cents: 38.6,
                    ..Lfo::default()
                },
            ],
            delay: Some(Delay {
                time_seconds: 0.0381,
                feedback: 0.0122,
                mix: 0.35,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.714,
                tail_seconds: 1.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoBeatsPerCycle { lane: 0 }, 0.375),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "plucky-loop" => Patch {
            name: "Plucky Loop".to_owned(),
            duration_seconds: 0.6,
            gain: 0.65,
            pitch_gain_per_octave: 0.10,
            oscillators: vec![
                detuned_osc(Waveform::SawEven, 0.60, -1_200.0),
                detuned_osc(Waveform::Sine, 0.20, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.50,
                sustain_level: 0.75,
                release_seconds: 4.50,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_800.0,
                envelope_amount: 0.0,
                resonance: 0.35,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomStep,
                filter_cutoff_depth: 0.0,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.020,
                feedback: 0.0,
                mix: 0.10,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 0.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, 0.4),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Two saws a fifth apart, ring-modulated and driven, opening over two thirds of a second.
        "restrain-order" => Patch {
            name: "Restrain Order".to_owned(),
            duration_seconds: 0.6,
            gain: 0.307,
            send_gains: [0.18, 0.28],
            midi_program: Some(99),
            pitch_gain_per_octave: -0.0107,
            oscillators: vec![
                detuned_osc(Waveform::SawFundamental, 1.0, 683.4),
                detuned_osc(Waveform::SawSoft, 1.0, 0.0),
            ],
            oscillator_mode: OscillatorMode::Ring,
            envelope: Envelope {
                attack_seconds: 0.0301,
                decay_seconds: 0.382,
                sustain_level: 0.803,
                release_seconds: 0.681,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 220.0,
                envelope_amount: 4.0,
                resonance: 0.0314,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 1.03,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.664,
                decay_seconds: 5.7,
                sustain_level: 0.64,
                release_seconds: 4.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 6.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Square,
                depth_cents: 0.0,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 9.69,
                contour: -0.839,
                level: 1.0,
            }),
            delay: Some(Delay {
                time_seconds: 0.75,
                beats_per_cycle: Some(1.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.477,
                mix: 0.272,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.5,
                tail_seconds: 5.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.8,
                0.45,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoBeatsPerCycle { lane: 0 }, 0.5),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // A resonant filter that jumps somewhere new every sixteenth: the sample-and-hold voice.
        "random-cue" => Patch {
            name: "Random Cue".to_owned(),
            duration_seconds: 0.6,
            gain: 0.237,
            send_gains: [0.16, 0.24],
            midi_program: Some(101),
            pitch_gain_per_octave: 0.0745,
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.5, -13.5),
                detuned_osc(Waveform::Saw, 0.5, 13.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 1.53,
                sustain_level: 0.918,
                release_seconds: 1.95,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 938.0,
                envelope_amount: 1.48,
                resonance: 0.54,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 3.58,
                decay_seconds: 1.85,
                sustain_level: 0.245,
                release_seconds: 3.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomStep,
                fade_in_seconds: 0.771,
                filter_cutoff_depth: 3.75,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::RandomStep,
                depth_cents: 2.06,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.0131,
                feedback: 0.166,
                mix: 0.25,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.54,
                tail_seconds: 0.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.42,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoBeatsPerCycle { lane: 0 }, 0.25),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Ring modulation against a fixed-pitch sine, with a wide vibrato over a long fall.
        "space-birdies" => Patch {
            name: "Space Birdies".to_owned(),
            duration_seconds: 0.6,
            gain: 0.9,
            send_gains: [0.26, 0.22],
            midi_program: Some(123),
            pitch_gain_per_octave: 0.245,
            oscillators: vec![
                detuned_osc(Waveform::SawFundamental, 1.0, 2_200.0),
                detuned_osc(Waveform::Sine, 1.0, 3_505.8),
            ],
            oscillator_mode: OscillatorMode::Ring2,
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 1.32,
                sustain_level: 0.397,
                release_seconds: 1.35,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 610.0,
                envelope_amount: 3.81,
                resonance: 0.018,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.22,
                sustain_level: 0.575,
                release_seconds: 3.0,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 2.35,
                    decay_seconds: 1.0,
                    sustain_level: 1.0,
                    release_seconds: 4.2,
                },
                pitch_depth_cents: -1_630.0,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 3.93,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 660.0,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.0219,
                feedback: 0.568,
                mix: 0.152,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.862,
                tail_seconds: 1.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.8,
                0.4,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, 6.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Ring modulation against a fixed low tone while the pitch steps at random every sixteenth.
        "seventies-sci-fi" => Patch {
            name: "70s Sci-Fi".to_owned(),
            duration_seconds: 0.6,
            gain: 0.9,
            send_gains: [0.22, 0.2],
            midi_program: Some(102),
            pitch_gain_per_octave: 0.245,
            oscillators: vec![
                detuned_osc(Waveform::SawFundamental, 1.0, 0.0),
                detuned_osc(Waveform::BassWarm, 1.0, -1_156.8),
            ],
            oscillator_mode: OscillatorMode::Ring2,
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.345,
                sustain_level: 0.56,
                release_seconds: 1.5,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 17_000.0,
                envelope_amount: 0.0,
                resonance: 0.0,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 4.8,
                    decay_seconds: 1.2,
                    sustain_level: 1.0,
                    release_seconds: 4.2,
                },
                pitch_depth_cents: -1_600.0,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::RandomStep,
                depth_cents: 1_410.0,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.0316,
                feedback: 0.0673,
                mix: 0.35,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.409,
                tail_seconds: 1.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.8,
                0.45,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoBeatsPerCycle { lane: 0 }, 0.25),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // A saw and sine an octave down through a driven band-pass, drifting slowly in pitch.
        "gasping" => Patch {
            name: "Gasping".to_owned(),
            duration_seconds: 0.6,
            gain: 0.9,
            send_gains: [0.24, 0.14],
            midi_program: Some(122),
            pitch_gain_per_octave: 0.0975,
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.7, -1_206.0),
                detuned_osc(Waveform::Sine, 0.533, -1_194.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 2.66,
                sustain_level: 0.615,
                release_seconds: 1.89,
            },
            filter: Some(Filter {
                mode: FilterMode::BandPass,
                cutoff_hz: 879.0,
                envelope_amount: -0.65,
                resonance: 0.0729,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.919,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 2.2,
                sustain_level: 0.675,
                release_seconds: 3.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 1.71,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 24.1,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 8.05,
                contour: -0.675,
                level: 1.0,
            }),
            delay: Some(Delay {
                time_seconds: 0.0095,
                feedback: 0.624,
                mix: 0.132,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.553,
                tail_seconds: 1.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.4,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, 0.4),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // A square ring-modulated by an octave-up parabola, with a slow resonant swell.
        "ringleader" => Patch {
            name: "Ringleader".to_owned(),
            duration_seconds: 0.6,
            gain: 0.948,
            send_gains: [0.2, 0.24],
            midi_program: Some(81),
            pitch_gain_per_octave: -0.0458,
            glide_seconds: 0.18,
            voice_mode: VoiceMode::Mono,
            oscillators: vec![
                detuned_osc(Waveform::Square, 1.0, 0.0),
                detuned_osc(Waveform::Parabola, 1.0, 1_216.1),
            ],
            oscillator_mode: OscillatorMode::Ring,
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.266,
                sustain_level: 0.826,
                release_seconds: 0.0555,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_800.0,
                envelope_amount: 2.98,
                resonance: 0.337,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.459,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.411,
                decay_seconds: 1.14,
                sustain_level: 0.34,
                release_seconds: 3.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 8.58,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                fade_in_seconds: 0.5,
                depth_cents: 2.54,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.41,
                beats_per_cycle: Some(1.0),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.0967,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.0152,
                feedback: 0.0767,
                mix: 0.2,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.829,
                tail_seconds: 1.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.8,
                0.45,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, 5.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Noise opening smoothly from 750 Hz to 11 kHz while the level alone pumps on the beat.
        "droid-riser" => Patch {
            name: "Droid Riser".to_owned(),
            duration_seconds: 2.4,
            gain: 0.42,
            send_gains: [0.26, 0.20],
            midi_program: Some(122),
            oscillators: vec![detuned_osc(Waveform::Noise, 0.95, 0.0)],
            envelope: Envelope {
                attack_seconds: 0.05,
                decay_seconds: 0.40,
                sustain_level: 0.95,
                release_seconds: 0.35,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 750.0,
                envelope_amount: 3.9,
                resonance: 0.22,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.5,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 2.20,
                decay_seconds: 0.40,
                sustain_level: 1.0,
                release_seconds: 0.35,
            }),
            lfo: Some(Lfo {
                rate_hz: 2.0,
                beats_per_cycle: Some(1.0),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::SawUp,
                amplitude_depth: 0.52,
                amplitude_transition_seconds: 0.008,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.42,
                mix: 0.32,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.30,
                (PerformanceDestination::FilterEnvelopeAttack, 1.5),
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.45),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        _ => return None,
    };
    Some(patch)
}
