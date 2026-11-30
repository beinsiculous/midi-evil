use super::detuned_osc;
use crate::{
    AuxEnvelope, Delay, DelayMode, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync,
    LfoWaveform, Patch, Waveform,
};

pub(super) fn preset(slug: &str) -> Option<Patch> {
    let patch = match slug {
        "tine-keys" => Patch {
            name: "Tine Keys".to_owned(),
            duration_seconds: 0.5,
            gain: 0.72,
            send_gains: [0.18, 0.06],
            midi_program: Some(4),
            velocity_exponent: 0.7,
            velocity_filter_octaves: 0.6,
            oscillators: vec![
                detuned_osc(Waveform::TriangleBright, 0.68, -3.0),
                detuned_osc(Waveform::TriangleFundamental, 0.42, 3.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.008,
                decay_seconds: 1.6,
                sustain_level: 0.28,
                release_seconds: 0.28,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_900.0,
                envelope_amount: 0.45,
                resonance: 0.12,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.85,
                sustain_level: 0.25,
                release_seconds: 0.35,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.22,
                phase_sync: LfoPhaseSync::Off,
                depth_cents: 2.5,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                ..Lfo::default()
            }),
            ..Patch::default()
        },
        "fm-tines" => Patch {
            name: "FM Tines".to_owned(),
            duration_seconds: 0.5,
            gain: 0.68,
            send_gains: [0.20, 0.08],
            midi_program: Some(5),
            velocity_exponent: 0.75,
            velocity_filter_octaves: 0.5,
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.62, 0.0),
                detuned_osc(Waveform::Sine4, 0.26, -3.0),
                detuned_osc(Waveform::HalfSine, 0.30, 3.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 1.4,
                sustain_level: 0.37,
                release_seconds: 0.30,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 4_800.0,
                envelope_amount: 0.5,
                resonance: 0.04,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.8,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.65,
                sustain_level: 0.35,
                release_seconds: 0.30,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.18,
                phase_sync: LfoPhaseSync::Off,
                depth_cents: 2.0,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                ..Lfo::default()
            }),
            ..Patch::default()
        },
        "cathedral-organ" => Patch {
            name: "Cathedral Organ".to_owned(),
            duration_seconds: 0.6,
            gain: 0.58,
            send_gains: [0.48, 0.08],
            midi_program: Some(19),
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.55, 0.0),
                detuned_osc(Waveform::Sine2, 0.42, -1_200.0),
                detuned_osc(Waveform::Sine3, 0.28, 0.0),
                detuned_osc(Waveform::Sine4, 0.22, 1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.006,
                decay_seconds: 0.25,
                sustain_level: 1.0,
                release_seconds: 0.22,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_600.0,
                envelope_amount: 0.45,
                resonance: 0.04,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.9,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.22,
                sustain_level: 0.70,
                release_seconds: 0.35,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.75,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::OscillatorMix,
                waveform: LfoWaveform::Sine,
                oscillator_mix_depth: 0.45,
                fade_in_seconds: 1.2,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 5.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 4.5,
                fade_in_seconds: 0.8,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.16,
                feedback: 0.26,
                mix: 0.18,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.0,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "pipe-choir" => Patch {
            name: "Pipe Choir".to_owned(),
            duration_seconds: 0.6,
            gain: 0.56,
            send_gains: [0.46, 0.14],
            midi_program: Some(19),
            oscillators: vec![
                detuned_osc(Waveform::Sine6, 0.30, 1_200.0),
                detuned_osc(Waveform::Sine5, 0.42, -1_200.0),
                detuned_osc(Waveform::TriangleBright, 0.54, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.008,
                decay_seconds: 0.25,
                sustain_level: 1.0,
                release_seconds: 0.24,
            },
            filter: None,
            delay: Some(Delay {
                time_seconds: 0.22,
                feedback: 0.44,
                mix: 0.28,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "drawbar-pulse" => Patch {
            name: "Drawbar Pulse".to_owned(),
            duration_seconds: 0.6,
            gain: 0.56,
            send_gains: [0.34, 0.44],
            midi_program: Some(17),
            oscillators: vec![
                detuned_osc(Waveform::SawEven, 0.56, -8.0),
                detuned_osc(Waveform::SquareTriangle, 0.48, 8.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.50,
                sustain_level: 0.83,
                release_seconds: 0.65,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_500.0,
                envelope_amount: 1.2,
                resonance: 0.08,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.40,
                decay_seconds: 0.55,
                sustain_level: 0.30,
                release_seconds: 0.80,
            }),
            lfo: Some(Lfo {
                rate_hz: 1.0,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.18,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 4.0,
                fade_in_seconds: 0.30,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.34,
                mix: 0.28,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            ..Patch::default()
        },
        "simple-chime" => Patch {
            name: "Simple Chime".to_owned(),
            duration_seconds: 0.55,
            gain: 0.64,
            send_gains: [0.30, 0.25],
            midi_program: Some(11),
            oscillators: vec![
                detuned_osc(Waveform::TriangleBright, 0.68, 1_197.0),
                detuned_osc(Waveform::Sine7, 0.36, 703.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.55,
                sustain_level: 0.55,
                release_seconds: 0.36,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 4_200.0,
                envelope_amount: 0.8,
                resonance: 0.04,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.15,
                decay_seconds: 0.85,
                sustain_level: 0.45,
                release_seconds: 0.40,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 5.0,
                fade_in_seconds: 0.15,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.28,
                feedback: 0.46,
                mix: 0.34,
                mode: DelayMode::PingPong,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "dojo-pluck" => Patch {
            name: "Dojo Pluck".to_owned(),
            duration_seconds: 0.5,
            gain: 0.70,
            send_gains: [0.38, 0.22],
            midi_program: Some(107),
            oscillators: vec![
                detuned_osc(Waveform::SawTriangle, 0.64, 0.0),
                detuned_osc(Waveform::Sine4, 0.46, 700.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.001,
                decay_seconds: 0.65,
                sustain_level: 0.0,
                release_seconds: 0.68,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 780.0,
                envelope_amount: 2.8,
                resonance: 0.06,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.60,
                sustain_level: 0.30,
                release_seconds: 0.70,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.14,
                    sustain_level: 0.0,
                    release_seconds: 0.20,
                },
                filter_cutoff_depth_octaves: 1.6,
                ..AuxEnvelope::default()
            }),
            ..Patch::default()
        },
        "fm-zapper" => Patch {
            name: "FM Zapper".to_owned(),
            duration_seconds: 0.5,
            gain: 0.64,
            send_gains: [0.16, 0.20],
            midi_program: Some(98),
            oscillators: vec![
                detuned_osc(Waveform::Sine5, 0.60, -11.0),
                detuned_osc(Waveform::Sine4, 0.54, 11.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.001,
                decay_seconds: 0.50,
                sustain_level: 0.70,
                release_seconds: 0.32,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 720.0,
                envelope_amount: 3.2,
                resonance: 0.48,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.001,
                decay_seconds: 0.42,
                sustain_level: 0.04,
                release_seconds: 0.45,
            }),
            lfo: Some(Lfo {
                rate_hz: 5.2,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 6.0,
                fade_in_seconds: 0.50,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.22,
                feedback: 0.28,
                mix: 0.26,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        _ => return None,
    };
    Some(patch)
}
