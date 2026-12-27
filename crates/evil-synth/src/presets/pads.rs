use super::{NEUTRAL_VALUES, detuned_osc, filter_performance_bay};
use crate::{
    Delay, DelayMode, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync, LfoWaveform,
    Patch, PerformanceDestination, Unison, VoiceMode, Waveform, Waveshaper,
};

pub(super) fn preset(slug: &str) -> Option<Patch> {
    let patch = match slug {
        "obsidian-fifth" => Patch {
            name: "Obsidian Fifth".to_owned(),
            duration_seconds: 0.8,
            gain: 0.52,
            send_gains: [0.55, 0.28],
            midi_program: Some(89),
            unison: Some(Unison {
                voices: 2,
                detune_cents: 10.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.58, -8.0),
                detuned_osc(Waveform::Saw, 0.50, 708.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.18,
                decay_seconds: 0.50,
                sustain_level: 0.83,
                release_seconds: 0.85,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_400.0,
                envelope_amount: 2.0,
                resonance: 0.24,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.35,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.65,
                decay_seconds: 0.57,
                sustain_level: 0.28,
                release_seconds: 1.00,
            }),
            lfo: Some(Lfo {
                rate_hz: 1.2,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.6,
                fade_in_seconds: 0.35,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 3.5,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.14,
                amplitude_transition_seconds: 0.004,
                fade_in_seconds: 0.35,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.48,
                mix: 0.36,
                mode: DelayMode::PingPong,
                tail_seconds: 4.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.60,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.65),
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.65),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        "crimson-strings" => Patch {
            name: "Crimson Strings".to_owned(),
            duration_seconds: 0.8,
            gain: 0.54,
            send_gains: [0.28, 0.20],
            midi_program: Some(50),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.56, -8.0),
                detuned_osc(Waveform::Saw, 0.48, 708.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.12,
                decay_seconds: 0.45,
                sustain_level: 0.83,
                release_seconds: 0.35,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_400.0,
                envelope_amount: 1.6,
                resonance: 0.26,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.35,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.02,
                decay_seconds: 0.28,
                sustain_level: 0.18,
                release_seconds: 0.90,
            }),
            lfo: Some(Lfo {
                rate_hz: 2.6,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 0.45,
                fade_in_seconds: 0.6,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 4.5,
                contour: 0.20,
                level: 0.78,
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.50,
                mix: 0.34,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.5,
                0.60,
                (PerformanceDestination::LfoRate { lane: 0 }, -2.0),
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "asylum-wash" => Patch {
            name: "Asylum Wash".to_owned(),
            duration_seconds: 0.8,
            gain: 0.58,
            send_gains: [0.55, 0.34],
            midi_program: Some(92),
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.56, -8.0),
                detuned_osc(Waveform::OrganDrawbar, 0.48, 8.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.24,
                decay_seconds: 0.50,
                sustain_level: 0.83,
                release_seconds: 0.85,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_200.0,
                envelope_amount: 1.8,
                resonance: 0.26,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.35,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.65,
                decay_seconds: 0.57,
                sustain_level: 0.25,
                release_seconds: 1.00,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.59,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.6,
                fade_in_seconds: 0.4,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 0.35,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Triangle,
                amplitude_depth: 0.18,
                amplitude_transition_seconds: 0.004,
                fade_in_seconds: 0.35,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.46,
                mix: 0.34,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.6667,
                tail_seconds: 4.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.60,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.65),
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.65),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        "astral-mist" => Patch {
            name: "Astral Mist".to_owned(),
            duration_seconds: 0.8,
            gain: 0.60,
            send_gains: [0.55, 0.36],
            midi_program: Some(88),
            oscillators: vec![
                detuned_osc(Waveform::FmCrystal, 0.54, -8.0),
                detuned_osc(Waveform::OrganDrawbar, 0.48, 8.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.26,
                decay_seconds: 0.50,
                sustain_level: 0.83,
                release_seconds: 0.90,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_300.0,
                envelope_amount: 1.9,
                resonance: 0.26,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.35,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.68,
                decay_seconds: 0.57,
                sustain_level: 0.28,
                release_seconds: 1.00,
            }),
            lfo: Some(Lfo {
                rate_hz: 1.1,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.5,
                fade_in_seconds: 0.35,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 2.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.15,
                amplitude_transition_seconds: 0.004,
                fade_in_seconds: 0.35,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.46,
                mix: 0.36,
                mode: DelayMode::PingPong,
                tail_seconds: 4.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.60,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.65),
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.65),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        "hollow-gale" => Patch {
            name: "Hollow Gale".to_owned(),
            duration_seconds: 0.8,
            gain: 0.68,
            send_gains: [0.60, 0.30],
            midi_program: Some(75),
            oscillators: vec![
                detuned_osc(Waveform::BassWarm, 0.30, -3.0),
                detuned_osc(Waveform::SawTriangle, 0.72, 3.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.38,
                decay_seconds: 0.73,
                sustain_level: 0.48,
                release_seconds: 0.75,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_250.0,
                envelope_amount: 1.9,
                resonance: 0.14,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.3,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.70,
                decay_seconds: 0.75,
                sustain_level: 0.12,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.75,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomRamp,
                filter_cutoff_depth: 0.90,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.30,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.37,
                feedback: 0.46,
                mix: 0.34,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 1 }, 5.0),
                (PerformanceDestination::Send1, 0.35),
            ),
            ..Patch::default()
        },
        "dune-squall" => Patch {
            name: "Dune Squall".to_owned(),
            duration_seconds: 0.8,
            gain: 0.62,
            send_gains: [0.60, 0.28],
            midi_program: Some(95),
            oscillators: vec![
                detuned_osc(Waveform::BassWarm, 0.46, 0.0),
                detuned_osc(Waveform::SawSoft, 0.56, 5.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.03,
                decay_seconds: 0.73,
                sustain_level: 0.45,
                release_seconds: 0.75,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_350.0,
                envelope_amount: 2.0,
                resonance: 0.16,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.3,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.70,
                decay_seconds: 0.75,
                sustain_level: 0.12,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 5.35,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 1.8,
                ..Lfo::default()
            }),
            modulation: vec![
                Lfo {
                    rate_hz: 1.87,
                    phase_sync: LfoPhaseSync::Off,
                    destination: LfoDestination::FilterCutoff,
                    waveform: LfoWaveform::RandomRamp,
                    filter_cutoff_depth: 0.9,
                    ..Lfo::default()
                },
                Lfo {
                    rate_hz: 4.41,
                    phase_sync: LfoPhaseSync::Off,
                    destination: LfoDestination::FilterCutoff,
                    waveform: LfoWaveform::Sine,
                    filter_cutoff_depth: 0.35,
                    ..Lfo::default()
                },
            ],
            delay: Some(Delay {
                time_seconds: 0.37,
                feedback: 0.46,
                mix: 0.34,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 2 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 2 }, 6.0),
                (PerformanceDestination::Send1, 0.35),
            ),
            ..Patch::default()
        },
        "canyon-drone" => Patch {
            name: "Canyon Drone".to_owned(),
            duration_seconds: 0.7,
            gain: 0.56,
            send_gains: [0.14, 0.0],
            midi_program: Some(111),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.02,
            oscillators: vec![
                detuned_osc(Waveform::SawTriangle, 0.70, -1_202.0),
                detuned_osc(Waveform::BassWarm, 0.42, -1_198.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.015,
                decay_seconds: 0.50,
                sustain_level: 0.83,
                release_seconds: 0.20,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 780.0,
                envelope_amount: 1.0,
                resonance: 0.22,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.87,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.50,
                sustain_level: 0.35,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 2.5,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 1.2,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 6.5,
                contour: 0.35,
                level: 0.75,
            }),
            delay: Some(Delay {
                time_seconds: 0.35,
                feedback: 0.45,
                mix: 0.25,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.70,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, 5.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "eclipse-sweep" => Patch {
            name: "Eclipse Sweep".to_owned(),
            duration_seconds: 0.8,
            gain: 0.56,
            send_gains: [0.32, 0.36],
            midi_program: Some(95),
            unison: Some(Unison {
                voices: 2,
                detune_cents: 14.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.56, -12.0),
                detuned_osc(Waveform::Saw, 0.54, 12.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.04,
                decay_seconds: 0.50,
                sustain_level: 1.0,
                release_seconds: 0.89,
            },
            filter: Some(Filter {
                mode: FilterMode::HighPass,
                cutoff_hz: 420.0,
                envelope_amount: 2.6,
                resonance: 0.14,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.5,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.78,
                decay_seconds: 0.25,
                sustain_level: 0.85,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.48,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 0.90,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.26,
                feedback: 0.43,
                mix: 0.28,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::FilterEnvelopeRelease, 1.2),
                (PerformanceDestination::LfoDepth { lane: 0 }, -0.7),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Lush four-voice unison pad with a beat-locked sixteenth-note amplitude gate
        // so modulation depth fades smoothly from an airy cathedral pad to full trance pulse.
        "trance-gate-pad" => Patch {
            name: "Trance Gate Pad".to_owned(),
            duration_seconds: 0.80,
            gain: 0.56,
            send_gains: [0.42, 0.28],
            midi_program: Some(91),
            unison: Some(Unison {
                voices: 4,
                detune_cents: 16.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.56, -7.0),
                detuned_osc(Waveform::Saw, 0.48, 7.0),
                detuned_osc(Waveform::TriangleBright, 0.34, 702.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.045,
                decay_seconds: 0.50,
                sustain_level: 0.88,
                release_seconds: 0.75,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_850.0,
                envelope_amount: 1.5,
                resonance: 0.24,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.45,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.28,
                decay_seconds: 0.60,
                sustain_level: 0.52,
                release_seconds: 0.85,
            }),
            lfo: Some(Lfo {
                rate_hz: 9.2,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Square,
                amplitude_depth: 0.78,
                amplitude_transition_seconds: 0.005,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 0.45,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.65,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.217,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.42,
                mix: 0.30,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 4.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.55,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.75),
                (PerformanceDestination::LfoBeatsPerCycle { lane: 0 }, 0.125),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        // Warm Gaussian-smoothed four-voice ensemble strings inspired by 16-bit
        // console orchestral soundtracks with gentle vibrato and stereo cross-echo.
        "spc-velvet-strings" => Patch {
            name: "Velvet 16-Bit Strings".to_owned(),
            duration_seconds: 0.80,
            gain: 0.56,
            send_gains: [0.40, 0.22],
            midi_program: Some(48),
            unison: Some(Unison {
                voices: 4,
                detune_cents: 13.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.58, -6.0),
                detuned_osc(Waveform::SawEven, 0.46, 6.0),
                detuned_osc(Waveform::TriangleSoft, 0.32, -1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.085,
                decay_seconds: 0.45,
                sustain_level: 0.88,
                release_seconds: 0.68,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_950.0,
                envelope_amount: 1.1,
                resonance: 0.14,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.50,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.16,
                decay_seconds: 0.50,
                sustain_level: 0.62,
                release_seconds: 0.72,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.9,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 9.0,
                fade_in_seconds: 0.24,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 0.65,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.35,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.242,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.32,
                mix: 0.22,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.6,
                0.50,
                (PerformanceDestination::AmpAttack, 0.40),
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.60),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        // Dusty four-voice tape pad with slow wow pitch drift and gentle low-pass
        // breathing tailored for late-night lo-fi chord beds.
        "vinyl-haze-pad" => Patch {
            name: "Vinyl Haze Pad".to_owned(),
            duration_seconds: 0.85,
            gain: 0.56,
            send_gains: [0.36, 0.20],
            midi_program: Some(89),
            unison: Some(Unison {
                voices: 4,
                detune_cents: 15.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.52, -8.0),
                detuned_osc(Waveform::TriangleSoft, 0.50, 8.0),
                detuned_osc(Waveform::OrganPipe, 0.28, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.13,
                decay_seconds: 0.55,
                sustain_level: 0.86,
                release_seconds: 0.80,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_280.0,
                envelope_amount: 0.90,
                resonance: 0.14,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.45,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.22,
                decay_seconds: 0.60,
                sustain_level: 0.58,
                release_seconds: 0.82,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.62,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 14.0,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 0.28,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.45,
                ..Lfo::default()
            }],
            waveshaper: Some(Waveshaper {
                drive: 1.8,
                contour: 0.06,
                level: 0.78,
            }),
            delay: Some(Delay {
                time_seconds: 0.366,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.34,
                mix: 0.22,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.6,
                0.45,
                (PerformanceDestination::AmpAttack, 0.40),
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.65),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        _ => return None,
    };
    Some(patch)
}
