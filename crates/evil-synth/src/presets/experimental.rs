use super::{NEUTRAL_VALUES, detuned_osc, filter_performance_bay, performance_bay};
use crate::{
    AuxEnvelope, Delay, DelayMode, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync,
    LfoWaveform, OscillatorMode, Patch, PerformanceDestination, PerformanceSource, Unison,
    Waveform, Waveshaper,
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
        "fm-zapper" => Patch {
            name: "FM Zapper".to_owned(),
            duration_seconds: 0.4,
            gain: 0.18,
            send_gains: [0.0, 0.13],
            pitch_gain_per_octave: 0.635,
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.65, -5.5),
                detuned_osc(Waveform::SawEven, 0.45, 5.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.06,
                decay_seconds: 0.20,
                sustain_level: 0.75,
                release_seconds: 0.10,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_800.0,
                envelope_amount: 1.0,
                resonance: 0.50,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.25,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.50,
                sustain_level: 0.31,
                release_seconds: 0.92,
            }),
            lfo: Some(Lfo {
                rate_hz: 5.243,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 120.0,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.50,
                feedback: 0.57,
                mix: 0.10,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 6.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, -2.5),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "falling-down" => Patch {
            name: "Falling Down".to_owned(),
            duration_seconds: 0.6,
            gain: 0.021,
            send_gains: [0.0, 0.28],
            pitch_gain_per_octave: 0.20,
            oscillators: vec![
                detuned_osc(Waveform::Noise, 0.60, 0.0),
                detuned_osc(Waveform::Noise, 0.40, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.075,
                decay_seconds: 0.30,
                sustain_level: 0.20,
                release_seconds: 0.08,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_800.0,
                envelope_amount: 2.0,
                resonance: 0.54,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 1.1,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.50,
                sustain_level: 0.89,
                release_seconds: 0.10,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.483443,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: -2.0,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.50,
                feedback: 0.79,
                mix: 0.35,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.50,
                tail_seconds: 9.0,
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
        "congregation" => Patch {
            name: "Congregation".to_owned(),
            duration_seconds: 0.4,
            gain: 0.84,
            send_gains: [0.495, 0.0],
            pitch_gain_per_octave: 0.60,
            oscillators: vec![
                detuned_osc(Waveform::SawEven, 0.65, 1_211.0),
                detuned_osc(Waveform::SawEven, 0.65, -1_189.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.40,
                sustain_level: 0.75,
                release_seconds: 0.005,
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
                time_seconds: 0.047,
                feedback: 0.95,
                mix: 0.19,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 6.0,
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
        "gremlins" => Patch {
            name: "Gremlins".to_owned(),
            duration_seconds: 0.6,
            gain: 0.32,
            pitch_gain_per_octave: 0.185,
            oscillators: vec![
                detuned_osc(Waveform::Sine3, 0.20, 2_200.0),
                detuned_osc(Waveform::SquareTriangle, 0.65, 1_600.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.020,
                decay_seconds: 0.28,
                sustain_level: 0.75,
                release_seconds: 4.50,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_250.0,
                envelope_amount: 0.0,
                resonance: 0.60,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 1.0,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 0.20,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.047,
                feedback: 0.85,
                mix: 0.15,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.73,
                tail_seconds: 6.0,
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
        _ => return None,
    };
    Some(patch)
}
