use super::detuned_osc;
use crate::{
    AuxEnvelope, Delay, DelayMode, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync,
    LfoWaveform, OscillatorMode, Patch, Unison, Waveform, Waveshaper,
};

pub(super) fn preset(slug: &str) -> Option<Patch> {
    let patch = match slug {
        "crystal-pluck" => Patch {
            name: "Crystal Pluck".to_owned(),
            duration_seconds: 0.5,
            gain: 0.66,
            send_gains: [0.45, 0.40],
            midi_program: Some(98),
            oscillators: vec![
                detuned_osc(Waveform::Pulse30, 0.58, -1_200.0),
                detuned_osc(Waveform::SawEven, 0.54, -500.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.48,
                sustain_level: 0.0,
                release_seconds: 0.72,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_200.0,
                envelope_amount: 2.5,
                resonance: 0.08,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.55,
                sustain_level: 0.25,
                release_seconds: 0.75,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.18,
                    sustain_level: 0.0,
                    release_seconds: 0.35,
                },
                filter_cutoff_depth_octaves: 1.5,
                ..AuxEnvelope::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 1.8,
                contour: -0.3,
                level: 0.85,
            }),
            delay: Some(Delay {
                time_seconds: 0.18,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.36,
                mix: 0.32,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            ..Patch::default()
        },
        "rave-stab" => Patch {
            name: "Rave Stab".to_owned(),
            duration_seconds: 0.5,
            gain: 0.50,
            send_gains: [0.38, 0.32],
            midi_program: Some(81),
            unison: Some(Unison {
                voices: 3,
                detune_cents: 22.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.55, 0.0),
                detuned_osc(Waveform::Saw, 0.42, 18.0),
                detuned_osc(Waveform::SawSoft, 0.36, -18.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.012,
                decay_seconds: 0.42,
                sustain_level: 0.78,
                release_seconds: 0.28,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_100.0,
                envelope_amount: 2.8,
                resonance: 0.14,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.26,
                sustain_level: 0.22,
                release_seconds: 0.45,
            }),
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.34,
                mix: 0.30,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            ..Patch::default()
        },
        "metallic-bells" => Patch {
            name: "Metallic Bells".to_owned(),
            duration_seconds: 0.6,
            gain: 0.68,
            send_gains: [0.24, 0.44],
            midi_program: Some(14),
            oscillator_mode: OscillatorMode::Ring2,
            oscillators: vec![
                detuned_osc(Waveform::Sine3, 0.88, 1_188.0),
                detuned_osc(Waveform::TriangleEven, 0.88, 712.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.95,
                sustain_level: 0.18,
                release_seconds: 0.95,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 900.0,
                envelope_amount: 2.6,
                resonance: 0.12,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.40,
                sustain_level: 0.45,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomStep,
                filter_cutoff_depth: 0.6,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.56,
                mix: 0.38,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 4.5,
            }),
            ..Patch::default()
        },
        "sample-hold" => Patch {
            name: "Sample & Hold".to_owned(),
            duration_seconds: 0.6,
            gain: 0.58,
            send_gains: [0.22, 0.34],
            midi_program: Some(99),
            oscillators: vec![
                detuned_osc(Waveform::SawOdd, 0.64, -8.0),
                detuned_osc(Waveform::Sine6, 0.42, 8.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.50,
                sustain_level: 0.83,
                release_seconds: 0.26,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 680.0,
                envelope_amount: 1.0,
                resonance: 0.44,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.35,
                sustain_level: 0.25,
                release_seconds: 0.50,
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
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::RandomStep,
                depth_cents: 12.0,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.48,
                mix: 0.40,
                mode: DelayMode::PingPong,
                tail_seconds: 4.0,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "dirty-ring" => Patch {
            name: "Dirty Ring".to_owned(),
            duration_seconds: 0.55,
            gain: 0.64,
            send_gains: [0.16, 0.28],
            midi_program: Some(81),
            oscillator_mode: OscillatorMode::Ring,
            oscillators: vec![
                detuned_osc(Waveform::SawOdd, 0.88, -500.0),
                detuned_osc(Waveform::SawTriangle, 0.86, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.48,
                sustain_level: 0.90,
                release_seconds: 0.25,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 960.0,
                envelope_amount: 2.0,
                resonance: 0.36,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.35,
                sustain_level: 0.32,
                release_seconds: 0.30,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.42,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.8,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 6.0,
                ..Lfo::default()
            }],
            waveshaper: Some(Waveshaper {
                drive: 4.2,
                contour: 0.25,
                level: 0.60,
            }),
            delay: Some(Delay {
                time_seconds: 0.24,
                feedback: 0.36,
                mix: 0.26,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "ping-pong-arp" => Patch {
            name: "Ping Pong Arp".to_owned(),
            duration_seconds: 0.55,
            gain: 0.64,
            send_gains: [0.18, 0.24],
            midi_program: Some(82),
            oscillators: vec![
                detuned_osc(Waveform::Square, 0.68, -1_204.5),
                detuned_osc(Waveform::Sine5, 0.46, 4.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.48,
                sustain_level: 0.78,
                release_seconds: 0.18,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 760.0,
                envelope_amount: 2.6,
                resonance: 0.56,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.30,
                decay_seconds: 0.50,
                sustain_level: 0.80,
                release_seconds: 0.35,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::SawUp,
                filter_cutoff_depth: 1.4,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 8.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Triangle,
                amplitude_depth: 0.65,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.48,
                mix: 0.36,
                mode: DelayMode::PingPong,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "scifi-ray" => Patch {
            name: "Sci-Fi Ray".to_owned(),
            duration_seconds: 0.6,
            gain: 0.68,
            send_gains: [0.22, 0.32],
            midi_program: Some(102),
            oscillator_mode: OscillatorMode::Ring2,
            oscillators: vec![
                detuned_osc(Waveform::SawOdd, 0.88, 0.0),
                detuned_osc(Waveform::Sine4, 0.86, 500.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.70,
                sustain_level: 0.90,
                release_seconds: 0.24,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 4_600.0,
                envelope_amount: 1.2,
                resonance: 0.14,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.30,
                decay_seconds: 0.60,
                sustain_level: 0.80,
                release_seconds: 0.40,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.45,
                    decay_seconds: 0.50,
                    sustain_level: 0.70,
                    release_seconds: 0.40,
                },
                pitch_depth_cents: 720.0,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 8.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::RandomStep,
                depth_cents: 360.0,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.18,
                feedback: 0.44,
                mix: 0.44,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "steam-gate" => Patch {
            name: "Steam Gate".to_owned(),
            duration_seconds: 0.6,
            gain: 0.64,
            send_gains: [0.28, 0.28],
            midi_program: Some(99),
            oscillators: vec![
                detuned_osc(Waveform::SawFundamental, 0.68, -1_205.0),
                detuned_osc(Waveform::Pulse30, 0.50, 5.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.35,
                sustain_level: 0.95,
                release_seconds: 0.28,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_150.0,
                envelope_amount: 2.0,
                resonance: 0.34,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.55,
                decay_seconds: 0.36,
                sustain_level: 0.85,
                release_seconds: 0.40,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::SawDown,
                amplitude_depth: 0.82,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 8.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::SawDown,
                filter_cutoff_depth: 1.2,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.38,
                mix: 0.28,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            ..Patch::default()
        },
        _ => return None,
    };
    Some(patch)
}
