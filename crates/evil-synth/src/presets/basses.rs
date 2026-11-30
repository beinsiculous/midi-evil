use super::detuned_osc;
use crate::{
    AuxEnvelope, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync, LfoWaveform,
    Patch, VoiceMode, Waveform, Waveshaper,
};

pub(super) fn preset(slug: &str) -> Option<Patch> {
    let patch = match slug {
        "square-bass" => Patch {
            name: "Square Bass".to_owned(),
            duration_seconds: 0.45,
            gain: 0.72,
            midi_program: Some(38),
            pitch_gain_per_octave: 0.22,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.035,
            oscillators: vec![
                detuned_osc(Waveform::Square, 0.72, -1_204.5),
                detuned_osc(Waveform::Sine, 0.58, -1_195.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.38,
                sustain_level: 0.88,
                release_seconds: 0.16,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 420.0,
                envelope_amount: 2.6,
                resonance: 0.10,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.24,
                sustain_level: 0.05,
                release_seconds: 0.20,
            }),
            waveshaper: Some(Waveshaper {
                drive: 3.4,
                contour: 0.17,
                level: 0.68,
            }),
            ..Patch::default()
        },
        "jungle-sub" => Patch {
            name: "Jungle Sub".to_owned(),
            duration_seconds: 0.55,
            gain: 0.76,
            midi_program: Some(39),
            pitch_gain_per_octave: 0.25,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.08,
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.82, -1_200.0),
                detuned_osc(Waveform::Triangle, 0.46, -1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.75,
                sustain_level: 0.12,
                release_seconds: 0.45,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 240.0,
                envelope_amount: 1.4,
                resonance: 0.05,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.65,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.18,
                sustain_level: 0.0,
                release_seconds: 0.30,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.08,
                    sustain_level: 0.0,
                    release_seconds: 0.05,
                },
                pitch_depth_cents: 240.0,
                ..AuxEnvelope::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 3.8,
                contour: -0.15,
                level: 0.72,
            }),
            ..Patch::default()
        },
        "wobble-bass" => Patch {
            name: "Wobble Bass".to_owned(),
            duration_seconds: 0.55,
            gain: 0.68,
            send_gains: [0.14, 0.08],
            midi_program: Some(39),
            pitch_gain_per_octave: 0.20,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.06,
            oscillators: vec![
                detuned_osc(Waveform::SawFundamental, 0.70, -1_193.0),
                detuned_osc(Waveform::Pulse20, 0.58, -2_407.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.40,
                sustain_level: 0.82,
                release_seconds: 0.12,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 200.0,
                envelope_amount: 0.5,
                resonance: 0.35,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.65,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.35,
                sustain_level: 0.20,
                release_seconds: 0.20,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::SawUp,
                filter_cutoff_depth: 2.8,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 1.0,
                beats_per_cycle: Some(2.0),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::LfoRate,
                waveform: LfoWaveform::Square,
                target_lfo: Some(0),
                lfo_rate_depth: 0.5,
                ..Lfo::default()
            }],
            waveshaper: Some(Waveshaper {
                drive: 6.0,
                contour: 0.30,
                level: 0.60,
            }),
            ..Patch::default()
        },
        "detuned-bass" => Patch {
            name: "Detuned Bass".to_owned(),
            duration_seconds: 0.5,
            gain: 0.62,
            midi_program: Some(38),
            pitch_gain_per_octave: 0.20,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.08,
            oscillators: vec![
                detuned_osc(Waveform::Triangle, 0.60, -1_214.0),
                detuned_osc(Waveform::Saw, 0.56, -1_186.0),
                detuned_osc(Waveform::SawSoft, 0.38, -1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.40,
                sustain_level: 0.90,
                release_seconds: 0.22,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_650.0,
                envelope_amount: 1.2,
                resonance: 0.08,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.29,
                sustain_level: 0.10,
                release_seconds: 0.25,
            }),
            waveshaper: Some(Waveshaper {
                drive: 4.8,
                contour: 0.15,
                level: 0.62,
            }),
            ..Patch::default()
        },
        "wood-bass" => Patch {
            name: "Wood Bass".to_owned(),
            duration_seconds: 0.5,
            gain: 0.72,
            midi_program: Some(32),
            pitch_gain_per_octave: 0.24,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.05,
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.58, -1_207.0),
                detuned_osc(Waveform::TriangleFundamental, 0.56, -1_193.0),
                detuned_osc(Waveform::Triangle, 0.22, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.55,
                sustain_level: 0.45,
                release_seconds: 0.24,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 680.0,
                envelope_amount: 1.9,
                resonance: 0.06,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.80,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.36,
                sustain_level: 0.0,
                release_seconds: 0.30,
            }),
            waveshaper: Some(Waveshaper {
                drive: 2.8,
                contour: -0.25,
                level: 0.72,
            }),
            ..Patch::default()
        },
        "electro-bass" => Patch {
            name: "Electro Bass".to_owned(),
            duration_seconds: 0.45,
            gain: 0.68,
            midi_program: Some(39),
            pitch_gain_per_octave: 0.22,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.025,
            oscillators: vec![
                detuned_osc(Waveform::Pulse20, 0.66, -1_207.0),
                detuned_osc(Waveform::SquareTriangle, 0.52, -1_193.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.001,
                decay_seconds: 0.35,
                sustain_level: 0.48,
                release_seconds: 0.18,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 360.0,
                envelope_amount: 2.8,
                resonance: 0.18,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.001,
                decay_seconds: 0.22,
                sustain_level: 0.22,
                release_seconds: 0.22,
            }),
            waveshaper: Some(Waveshaper {
                drive: 4.6,
                contour: 0.22,
                level: 0.64,
            }),
            ..Patch::default()
        },
        "pulsar-bass" => Patch {
            name: "Pulsar Bass".to_owned(),
            duration_seconds: 0.55,
            gain: 0.68,
            midi_program: Some(39),
            pitch_gain_per_octave: 0.20,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.06,
            oscillators: vec![
                detuned_osc(Waveform::Square, 0.68, -1_209.0),
                detuned_osc(Waveform::Saw, 0.52, 9.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.40,
                sustain_level: 0.92,
                release_seconds: 0.22,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 520.0,
                envelope_amount: 1.6,
                resonance: 0.12,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.30,
                sustain_level: 0.10,
                release_seconds: 0.24,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Triangle,
                amplitude_depth: 0.72,
                amplitude_transition_seconds: 0.004,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 4.2,
                contour: 0.20,
                level: 0.65,
            }),
            ..Patch::default()
        },
        "broken-cones" => Patch {
            name: "Broken Cones".to_owned(),
            duration_seconds: 0.5,
            gain: 0.66,
            midi_program: Some(39),
            pitch_gain_per_octave: 0.18,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.04,
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.72, -1_205.0),
                detuned_osc(Waveform::SineRectified, 0.58, 5.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.36,
                sustain_level: 0.42,
                release_seconds: 0.18,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 720.0,
                envelope_amount: 0.8,
                resonance: 0.28,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.75,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.24,
                sustain_level: 0.50,
                release_seconds: 0.20,
            }),
            waveshaper: Some(Waveshaper {
                drive: 12.0,
                contour: 0.65,
                level: 0.48,
            }),
            ..Patch::default()
        },
        _ => return None,
    };
    Some(patch)
}
