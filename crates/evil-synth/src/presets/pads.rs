use super::detuned_osc;
use crate::{
    Delay, DelayMode, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync, LfoWaveform,
    Patch, Unison, VoiceMode, Waveform, Waveshaper,
};

pub(super) fn preset(slug: &str) -> Option<Patch> {
    let patch = match slug {
        "fifth-heaven" => Patch {
            name: "Fifth Heaven".to_owned(),
            duration_seconds: 0.8,
            gain: 0.52,
            send_gains: [0.32, 0.50],
            midi_program: Some(89),
            unison: Some(Unison {
                voices: 2,
                detune_cents: 10.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.60, -8.0),
                detuned_osc(Waveform::Saw, 0.50, 708.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.08,
                decay_seconds: 0.60,
                sustain_level: 0.83,
                release_seconds: 0.95,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_100.0,
                envelope_amount: 1.6,
                resonance: 0.08,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.85,
                decay_seconds: 1.10,
                sustain_level: 0.35,
                release_seconds: 1.20,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 4.0,
                fade_in_seconds: 0.35,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.48,
                mix: 0.36,
                mode: DelayMode::PingPong,
                tail_seconds: 4.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "saw-strings" => Patch {
            name: "Saw Strings".to_owned(),
            duration_seconds: 0.8,
            gain: 0.52,
            send_gains: [0.32, 0.20],
            midi_program: Some(50),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.58, -8.0),
                detuned_osc(Waveform::Saw, 0.46, 708.0),
                detuned_osc(Waveform::SawSoft, 0.36, -1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.04,
                decay_seconds: 0.50,
                sustain_level: 0.83,
                release_seconds: 0.25,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_600.0,
                envelope_amount: 0.9,
                resonance: 0.24,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.9,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.02,
                decay_seconds: 0.30,
                sustain_level: 0.15,
                release_seconds: 0.50,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.18,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 0.35,
                fade_in_seconds: 1.5,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 2.2,
                contour: -0.2,
                level: 0.78,
            }),
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.42,
                mix: 0.28,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
            }),
            ..Patch::default()
        },
        "padded-cell" => Patch {
            name: "Padded Cell".to_owned(),
            duration_seconds: 0.8,
            gain: 0.56,
            send_gains: [0.34, 0.52],
            midi_program: Some(92),
            oscillators: vec![
                detuned_osc(Waveform::SawOdd, 0.55, -8.0),
                detuned_osc(Waveform::Sine5, 0.36, 8.0),
                detuned_osc(Waveform::TriangleSoft, 0.40, -1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.14,
                decay_seconds: 0.60,
                sustain_level: 0.83,
                release_seconds: 1.00,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_450.0,
                envelope_amount: 1.2,
                resonance: 0.06,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.90,
                decay_seconds: 0.95,
                sustain_level: 0.35,
                release_seconds: 1.30,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.55,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomRamp,
                filter_cutoff_depth: 0.45,
                fade_in_seconds: 0.6,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 4.0,
                fade_in_seconds: 0.35,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.45,
                mix: 0.34,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.6667,
                tail_seconds: 4.0,
            }),
            ..Patch::default()
        },
        "velvet-cloud" => Patch {
            name: "Velvet Cloud".to_owned(),
            duration_seconds: 0.8,
            gain: 0.60,
            send_gains: [0.36, 0.52],
            midi_program: Some(88),
            oscillators: vec![
                detuned_osc(Waveform::Sine5, 0.42, -8.0),
                detuned_osc(Waveform::TriangleSoft, 0.50, 8.0),
                detuned_osc(Waveform::Sine, 0.38, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.12,
                decay_seconds: 0.55,
                sustain_level: 0.83,
                release_seconds: 0.90,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_350.0,
                envelope_amount: 1.2,
                resonance: 0.08,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.75,
                decay_seconds: 0.85,
                sustain_level: 0.30,
                release_seconds: 1.10,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.2,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 4.0,
                fade_in_seconds: 0.40,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.48,
                mix: 0.36,
                mode: DelayMode::PingPong,
                tail_seconds: 4.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "windpipe-pad" => Patch {
            name: "Windpipe Pad".to_owned(),
            duration_seconds: 0.8,
            gain: 0.68,
            send_gains: [0.30, 0.55],
            midi_program: Some(75),
            oscillators: vec![
                detuned_osc(Waveform::Parabola, 0.58, 0.0),
                detuned_osc(Waveform::Triangle, 0.44, 4.0),
                detuned_osc(Waveform::Noise, 0.18, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.26,
                decay_seconds: 0.70,
                sustain_level: 0.58,
                release_seconds: 0.85,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 820.0,
                envelope_amount: 1.4,
                resonance: 0.24,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.55,
                decay_seconds: 0.75,
                sustain_level: 0.20,
                release_seconds: 0.80,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.70,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomRamp,
                filter_cutoff_depth: 0.65,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 0.27,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomRamp,
                filter_cutoff_depth: 0.45,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.22,
                feedback: 0.46,
                mix: 0.34,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "sandstorm-sweep" => Patch {
            name: "Sandstorm Sweep".to_owned(),
            duration_seconds: 0.8,
            gain: 0.60,
            send_gains: [0.28, 0.48],
            midi_program: Some(95),
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.54, 0.0),
                detuned_osc(Waveform::Pulse30, 0.42, 5.0),
                detuned_osc(Waveform::Noise, 0.22, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.02,
                decay_seconds: 0.70,
                sustain_level: 0.48,
                release_seconds: 0.75,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 760.0,
                envelope_amount: 1.5,
                resonance: 0.26,
                stages: 2,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.60,
                decay_seconds: 0.75,
                sustain_level: 0.18,
                release_seconds: 0.80,
            }),
            lfo: Some(Lfo {
                rate_hz: 5.3,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 1.4,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 1.9,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomRamp,
                filter_cutoff_depth: 0.8,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.24,
                feedback: 0.48,
                mix: 0.34,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "desert-drone" => Patch {
            name: "Desert Drone".to_owned(),
            duration_seconds: 0.7,
            gain: 0.56,
            midi_program: Some(111),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.04,
            oscillators: vec![
                detuned_osc(Waveform::SawFundamental, 0.72, -1_202.0),
                detuned_osc(Waveform::Sine, 0.50, -1_198.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.45,
                sustain_level: 0.83,
                release_seconds: 0.14,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 260.0,
                envelope_amount: 0.5,
                resonance: 0.55,
                stages: 4,
                key_tracking: false,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.02,
                decay_seconds: 0.50,
                sustain_level: 0.35,
                release_seconds: 0.25,
            }),
            lfo: Some(Lfo {
                rate_hz: 2.0,
                beats_per_cycle: Some(1.0),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 1.5,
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
                drive: 4.5,
                contour: 0.20,
                level: 0.62,
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.42,
                mix: 0.24,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            ..Patch::default()
        },
        "falling-horizon" => Patch {
            name: "Falling Horizon".to_owned(),
            duration_seconds: 0.8,
            gain: 0.56,
            send_gains: [0.32, 0.36],
            midi_program: Some(95),
            unison: Some(Unison {
                voices: 2,
                detune_cents: 14.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.58, -12.0),
                detuned_osc(Waveform::Saw, 0.54, 12.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.04,
                decay_seconds: 0.50,
                sustain_level: 0.90,
                release_seconds: 0.95,
            },
            filter: Some(Filter {
                mode: FilterMode::HighPass,
                cutoff_hz: 260.0,
                envelope_amount: 2.2,
                resonance: 0.16,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.80,
                decay_seconds: 0.45,
                sustain_level: 0.65,
                release_seconds: 1.00,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 5.0,
                fade_in_seconds: 0.30,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.42,
                mix: 0.28,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
            }),
            ..Patch::default()
        },
        _ => return None,
    };
    Some(patch)
}
