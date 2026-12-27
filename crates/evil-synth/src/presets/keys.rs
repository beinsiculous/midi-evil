use super::{NEUTRAL_VALUES, detuned_osc, filter_performance_bay, performance_bay};
use crate::{
    AuxEnvelope, Delay, DelayMode, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync,
    LfoWaveform, Patch, PerformanceDestination, PerformanceSource, Unison, Waveform, Waveshaper,
};

pub(super) fn preset(slug: &str) -> Option<Patch> {
    let patch = match slug {
        "amber-tines" => Patch {
            name: "Amber Tines".to_owned(),
            duration_seconds: 0.5,
            gain: 0.72,
            send_gains: [0.18, 0.06],
            midi_program: Some(4),
            velocity_exponent: 0.7,
            velocity_filter_octaves: 0.6,
            oscillators: vec![
                detuned_osc(Waveform::ElectricPiano, 0.66, -3.0),
                detuned_osc(Waveform::ElectricPianoBright, 0.44, 3.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.008,
                decay_seconds: 1.5,
                sustain_level: 0.28,
                release_seconds: 0.28,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_200.0,
                envelope_amount: 1.4,
                resonance: 0.08,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.25,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.77,
                sustain_level: 0.28,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.2,
                phase_sync: LfoPhaseSync::Off,
                depth_cents: 4.5,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                fade_in_seconds: 0.25,
                ..Lfo::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::FilterEnvelopeRelease, 1.5),
                (PerformanceDestination::Send2, 0.5),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "quartz-tines" => Patch {
            name: "Quartz Tines".to_owned(),
            duration_seconds: 0.5,
            gain: 0.68,
            send_gains: [0.25, 0.08],
            midi_program: Some(5),
            velocity_exponent: 0.75,
            velocity_filter_octaves: 0.55,
            oscillators: vec![
                detuned_osc(Waveform::FmBell, 0.60, -3.0),
                detuned_osc(Waveform::FmCrystal, 0.48, 3.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.005,
                decay_seconds: 1.35,
                sustain_level: 0.37,
                release_seconds: 0.28,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_400.0,
                envelope_amount: 1.4,
                resonance: 0.06,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.6,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.77,
                sustain_level: 0.55,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.20,
                phase_sync: LfoPhaseSync::Off,
                depth_cents: 2.5,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                ..Lfo::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::FilterEnvelopeAttack, 0.6),
                (PerformanceDestination::FilterEnvelopeRelease, 1.2),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "crypt-organ" => Patch {
            name: "Crypt Organ".to_owned(),
            duration_seconds: 0.6,
            gain: 0.58,
            send_gains: [0.34, 0.12],
            midi_program: Some(19),
            oscillators: vec![
                detuned_osc(Waveform::OrganPipe, 0.58, -2_400.0),
                detuned_osc(Waveform::OrganDrawbar, 0.54, -1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.006,
                decay_seconds: 0.25,
                sustain_level: 1.0,
                release_seconds: 0.26,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_800.0,
                envelope_amount: 1.8,
                resonance: 0.06,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.7,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.17,
                sustain_level: 0.69,
                release_seconds: 0.79,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.75,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::OscillatorMix,
                waveform: LfoWaveform::Sine,
                oscillator_mix_depth: 0.40,
                fade_in_seconds: 0.8,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 5.73,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 5.5,
                fade_in_seconds: 0.6,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.25,
                feedback: 0.38,
                mix: 0.26,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.6),
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.6),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "belfry-pipes" => Patch {
            name: "Belfry Pipes".to_owned(),
            duration_seconds: 0.6,
            gain: 0.58,
            send_gains: [0.46, 0.14],
            midi_program: Some(19),
            oscillators: vec![
                detuned_osc(Waveform::Clavinet, 0.44, 1_200.0),
                detuned_osc(Waveform::OrganPipe, 0.62, -1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.012,
                decay_seconds: 0.30,
                sustain_level: 1.0,
                release_seconds: 0.28,
            },
            filter: None,
            lfo: Some(Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.12,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.35,
                feedback: 0.42,
                mix: 0.30,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
                ..Delay::default()
            }),
            performance: performance_bay(
                NEUTRAL_VALUES,
                &[
                    (
                        PerformanceSource::Xy1X,
                        PerformanceDestination::DelayMix,
                        0.45,
                    ),
                    (
                        PerformanceSource::Xy1Y,
                        PerformanceDestination::DelayFeedback,
                        0.45,
                    ),
                    (
                        PerformanceSource::Xy2X,
                        PerformanceDestination::LfoDepth { lane: 0 },
                        0.65,
                    ),
                    (
                        PerformanceSource::Xy2Y,
                        PerformanceDestination::LfoRate { lane: 0 },
                        6.0,
                    ),
                    (PerformanceSource::Knob, PerformanceDestination::Send1, 0.5),
                ],
            ),
            ..Patch::default()
        },
        "parlor-drawbars" => Patch {
            name: "Parlor Drawbars".to_owned(),
            duration_seconds: 0.6,
            gain: 0.62,
            send_gains: [0.34, 0.36],
            midi_program: Some(17),
            oscillators: vec![
                detuned_osc(Waveform::OrganDrawbar, 0.72, -6.0),
                detuned_osc(Waveform::Noise, 0.14, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.006,
                decay_seconds: 0.48,
                sustain_level: 0.83,
                release_seconds: 0.62,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_900.0,
                envelope_amount: 1.5,
                resonance: 0.24,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.45,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.45,
                decay_seconds: 0.57,
                sustain_level: 0.25,
                release_seconds: 0.85,
            }),
            lfo: Some(Lfo {
                rate_hz: 2.88,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::OscillatorMix,
                waveform: LfoWaveform::Sine,
                oscillator_mix_depth: 0.24,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.16,
                amplitude_transition_seconds: 0.004,
                fade_in_seconds: 0.20,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.18,
                mix: 0.28,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.60,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.6),
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.6),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "clockwork-celesta" => Patch {
            name: "Clockwork Celesta".to_owned(),
            duration_seconds: 0.55,
            gain: 0.66,
            send_gains: [0.30, 0.25],
            midi_program: Some(11),
            oscillators: vec![
                detuned_osc(Waveform::ElectricPianoBright, 0.68, 1_197.0),
                detuned_osc(Waveform::Clavinet, 0.34, 703.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.50,
                sustain_level: 0.65,
                release_seconds: 0.34,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_600.0,
                envelope_amount: 1.6,
                resonance: 0.36,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.6,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.04,
                decay_seconds: 0.90,
                sustain_level: 0.43,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 7.0,
                fade_in_seconds: 0.12,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.35,
                feedback: 0.45,
                mix: 0.34,
                mode: DelayMode::PingPong,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.50,
                (PerformanceDestination::FilterEnvelopeAttack, 0.8),
                (PerformanceDestination::FilterEnvelopeRelease, 1.2),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "lacquer-koto" => Patch {
            name: "Lacquer Koto".to_owned(),
            duration_seconds: 0.5,
            gain: 0.72,
            send_gains: [0.36, 0.22],
            midi_program: Some(107),
            oscillators: vec![
                detuned_osc(Waveform::BassWarm, 0.62, 0.0),
                detuned_osc(Waveform::FmBell, 0.46, 700.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.62,
                sustain_level: 0.0,
                release_seconds: 0.60,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_500.0,
                envelope_amount: 2.8,
                resonance: 0.14,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.68,
                sustain_level: 0.28,
                release_seconds: 0.70,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.16,
                    sustain_level: 0.0,
                    release_seconds: 0.20,
                },
                filter_cutoff_depth_octaves: 1.6,
                ..AuxEnvelope::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::FilterEnvelopeAttack, 0.6),
                (PerformanceDestination::FilterEnvelopeRelease, 0.9),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "tesla-clavi" => Patch {
            name: "Tesla Clavi".to_owned(),
            duration_seconds: 0.5,
            gain: 0.64,
            send_gains: [0.16, 0.20],
            midi_program: Some(98),
            glide_seconds: 0.09,
            oscillators: vec![
                detuned_osc(Waveform::FmCrystal, 0.58, -11.0),
                detuned_osc(Waveform::FmBell, 0.52, 11.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.48,
                sustain_level: 0.75,
                release_seconds: 0.31,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_750.0,
                envelope_amount: 3.0,
                resonance: 0.14,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.65,
                sustain_level: 0.05,
                release_seconds: 0.55,
            }),
            lfo: Some(Lfo {
                rate_hz: 5.24,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 12.0,
                fade_in_seconds: 0.30,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Square,
                filter_cutoff_depth: 1.6,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.35,
                feedback: 0.29,
                mix: 0.30,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.65),
                (PerformanceDestination::LfoRate { lane: 1 }, -3.5),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Unison saw/pulse/crystal pluck with a fast filter snap and dotted-eighth
        // ping-pong delay tailored for uplifting trance arpeggios.
        "euphoria-pluck" => Patch {
            name: "Euphoria Pluck".to_owned(),
            duration_seconds: 0.55,
            gain: 0.62,
            send_gains: [0.32, 0.28],
            midi_program: Some(98),
            velocity_filter_octaves: 0.70,
            unison: Some(Unison {
                voices: 3,
                detune_cents: 14.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.64, -5.0),
                detuned_osc(Waveform::Pulse40, 0.46, 5.0),
                detuned_osc(Waveform::FmCrystal, 0.26, 1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.42,
                sustain_level: 0.22,
                release_seconds: 0.36,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_350.0,
                envelope_amount: 2.8,
                resonance: 0.20,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.65,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.22,
                sustain_level: 0.16,
                release_seconds: 0.34,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.09,
                    sustain_level: 0.0,
                    release_seconds: 0.12,
                },
                filter_cutoff_depth_octaves: 1.4,
                ..AuxEnvelope::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 2.4,
                contour: 0.06,
                level: 0.78,
            }),
            delay: Some(Delay {
                time_seconds: 0.326,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.40,
                mix: 0.30,
                mode: DelayMode::PingPong,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.55,
                (PerformanceDestination::FilterEnvelopeDecay, 0.55),
                (PerformanceDestination::OscDetune, 25.0),
                (PerformanceDestination::Send1, 0.50),
            ),
            ..Patch::default()
        },
        // Shimmering 16-bit prelude harp blending bright triangle, electric piano,
        // and octave FM bell over a dotted-eighth ping-pong console echo.
        "brr-crystal-harp" => Patch {
            name: "Crystal Prelude Harp".to_owned(),
            duration_seconds: 0.60,
            gain: 0.66,
            send_gains: [0.36, 0.32],
            midi_program: Some(46),
            velocity_filter_octaves: 0.65,
            unison: Some(Unison {
                voices: 2,
                detune_cents: 7.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::TriangleBright, 0.66, -2.0),
                detuned_osc(Waveform::ElectricPiano, 0.44, 2.0),
                detuned_osc(Waveform::FmBell, 0.24, 1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.58,
                sustain_level: 0.20,
                release_seconds: 0.52,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_300.0,
                envelope_amount: 2.1,
                resonance: 0.12,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.65,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.34,
                sustain_level: 0.22,
                release_seconds: 0.48,
            }),
            delay: Some(Delay {
                time_seconds: 0.363,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.46,
                mix: 0.34,
                mode: DelayMode::PingPong,
                tail_seconds: 4.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.8,
                0.50,
                (PerformanceDestination::FilterEnvelopeDecay, 0.60),
                (PerformanceDestination::OscDetune, 20.0),
                (PerformanceDestination::Send1, 0.50),
            ),
            ..Patch::default()
        },
        // Warm cassette-warbled electric piano blending tine body, sine warmth,
        // and faint octave bell shimmer with slow wow drift and subtle saturation.
        "tape-warble-ep" => Patch {
            name: "Tape Warble EP".to_owned(),
            duration_seconds: 0.65,
            gain: 0.64,
            send_gains: [0.24, 0.14],
            midi_program: Some(4),
            velocity_exponent: 0.75,
            velocity_filter_octaves: 0.75,
            oscillators: vec![
                detuned_osc(Waveform::ElectricPiano, 0.68, -4.0),
                detuned_osc(Waveform::Sine, 0.34, 0.0),
                detuned_osc(Waveform::FmBell, 0.16, 1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.006,
                decay_seconds: 1.15,
                sustain_level: 0.32,
                release_seconds: 0.38,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_480.0,
                envelope_amount: 1.5,
                resonance: 0.10,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.45,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.48,
                sustain_level: 0.28,
                release_seconds: 0.45,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.85,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 11.0,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.6,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 3.5,
                fade_in_seconds: 0.12,
                ..Lfo::default()
            }],
            waveshaper: Some(Waveshaper {
                drive: 2.1,
                contour: 0.08,
                level: 0.78,
            }),
            delay: Some(Delay {
                time_seconds: 0.274,
                beats_per_cycle: Some(0.375),
                maximum_time_seconds: Some(0.75),
                feedback: 0.22,
                mix: 0.16,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.5,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.6,
                0.45,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.65),
                (PerformanceDestination::WaveshaperDrive, 4.0),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        // Intimate lo-fi nylon pluck with a short fingernail filter transient,
        // soft unison shimmer, and gentle cassette drift for chillhop arpeggios.
        "rainy-nylon-guitar" => Patch {
            name: "Rainy Nylon Guitar".to_owned(),
            duration_seconds: 0.58,
            gain: 0.66,
            send_gains: [0.26, 0.16],
            midi_program: Some(24),
            velocity_filter_octaves: 0.65,
            unison: Some(Unison {
                voices: 2,
                detune_cents: 5.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::TriangleBright, 0.64, -2.0),
                detuned_osc(Waveform::SawSoft, 0.36, 2.0),
                detuned_osc(Waveform::Sine2, 0.24, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.64,
                sustain_level: 0.18,
                release_seconds: 0.42,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_420.0,
                envelope_amount: 2.0,
                resonance: 0.14,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.60,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.001,
                decay_seconds: 0.24,
                sustain_level: 0.18,
                release_seconds: 0.36,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.045,
                    sustain_level: 0.0,
                    release_seconds: 0.06,
                },
                filter_cutoff_depth_octaves: 1.4,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 0.95,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 6.5,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.366,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.26,
                mix: 0.20,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.6,
                0.45,
                (PerformanceDestination::FilterEnvelopeDecay, 0.55),
                (PerformanceDestination::OscDetune, 16.0),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        _ => return None,
    };
    Some(patch)
}
