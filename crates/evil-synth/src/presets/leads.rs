use super::{NEUTRAL_VALUES, detuned_osc, filter_performance_bay};
use crate::{
    AuxEnvelope, Delay, DelayMode, Envelope, Filter, FilterMode, Lfo, LfoDestination, LfoPhaseSync,
    LfoWaveform, OscillatorMode, OscillatorSync, Patch, PerformanceDestination, Unison, VoiceMode,
    Waveform, Waveshaper,
};

pub(super) fn preset(slug: &str) -> Option<Patch> {
    let patch = match slug {
        "brass-mono" => Patch {
            name: "Brass Mono".to_owned(),
            duration_seconds: 0.5,
            gain: 0.62,
            send_gains: [0.30, 0.22],
            midi_program: Some(80),
            voice_mode: VoiceMode::Legato,
            glide_seconds: 0.04,
            oscillators: vec![
                detuned_osc(Waveform::Pulse30, 0.55, -5.5),
                detuned_osc(Waveform::SquareTriangle, 0.49, 1_205.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.55,
                sustain_level: 0.83,
                release_seconds: 0.20,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_200.0,
                envelope_amount: 2.2,
                resonance: 0.24,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.44,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.04,
                decay_seconds: 0.65,
                sustain_level: 0.34,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.8,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 12.0,
                fade_in_seconds: 0.40,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                feedback: 0.28,
                mix: 0.26,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.65),
                (PerformanceDestination::LfoRate { lane: 0 }, 5.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Silent Osc A master clock resetting the fifth-tuned synced saw slave.
        "razor-sync" => Patch {
            name: "Razor Sync".to_owned(),
            duration_seconds: 0.5,
            gain: 0.58,
            send_gains: [0.24, 0.20],
            midi_program: Some(81),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.08,
            oscillator_mode: OscillatorMode::Sync,
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.0, -6.0),
                detuned_osc(Waveform::Saw, 0.82, 706.0),
            ],
            sync: Some(OscillatorSync {
                ratio: 2.15,
                modulation_octaves: true,
                dc_block_hz: 15.0,
            }),
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.50,
                sustain_level: 1.0,
                release_seconds: 0.45,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_300.0,
                envelope_amount: 2.4,
                resonance: 0.30,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.5,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.52,
                sustain_level: 0.06,
                release_seconds: 0.85,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.30,
                    decay_seconds: 0.65,
                    sustain_level: 0.85,
                    release_seconds: 0.45,
                },
                sync_ratio_depth: 1.2,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 6.83,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 10.0,
                fade_in_seconds: 0.50,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 2.4,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::Sine,
                sync_ratio_depth: 0.55,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.35,
                feedback: 0.18,
                mix: 0.28,
                mode: DelayMode::PingPong,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.60,
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 1 }, 5.0),
                (PerformanceDestination::OscSyncRatio, 3.0),
            ),
            ..Patch::default()
        },
        "cobalt-square" => Patch {
            name: "Cobalt Square".to_owned(),
            duration_seconds: 0.5,
            gain: 0.56,
            send_gains: [0.15, 0.18],
            midi_program: Some(80),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.06,
            oscillators: vec![
                detuned_osc(Waveform::Square, 0.54, 1_193.5),
                detuned_osc(Waveform::Sine, 0.52, 1_206.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.015,
                decay_seconds: 0.40,
                sustain_level: 1.0,
                release_seconds: 0.29,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_900.0,
                envelope_amount: 2.2,
                resonance: 0.12,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.6,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.33,
                sustain_level: 0.75,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.43,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 9.0,
                fade_in_seconds: 0.25,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.41,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.35,
                ..Lfo::default()
            }],
            waveshaper: Some(Waveshaper {
                drive: 6.5,
                contour: 0.24,
                level: 0.78,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 1 }, 5.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "solenoid-lead" => Patch {
            name: "Solenoid Lead".to_owned(),
            duration_seconds: 0.55,
            gain: 0.58,
            send_gains: [0.48, 0.28],
            midi_program: Some(81),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.06,
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.56, -6.0),
                detuned_osc(Waveform::Brass, 0.54, 6.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.006,
                decay_seconds: 0.50,
                sustain_level: 0.82,
                release_seconds: 0.65,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_900.0,
                envelope_amount: 1.7,
                resonance: 0.14,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.3,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.62,
                sustain_level: 0.62,
                release_seconds: 0.85,
            }),
            lfo: Some(Lfo {
                rate_hz: 3.69,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 10.0,
                fade_in_seconds: 0.50,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 3.13,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::OscillatorMix,
                waveform: LfoWaveform::Sine,
                oscillator_mix_depth: 0.35,
                ..Lfo::default()
            }],
            delay: Some(Delay {
                time_seconds: 0.35,
                feedback: 0.18,
                mix: 0.28,
                mode: DelayMode::PingPong,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.65,
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.65),
                (PerformanceDestination::LfoRate { lane: 1 }, 5.0),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        "ether-whistle" => Patch {
            name: "Ether Whistle".to_owned(),
            duration_seconds: 0.5,
            gain: 0.64,
            send_gains: [0.24, 0.14],
            midi_program: Some(78),
            voice_mode: VoiceMode::Legato,
            glide_seconds: 0.08,
            oscillators: vec![detuned_osc(Waveform::Sine, 0.86, 1_200.0)],
            envelope: Envelope {
                attack_seconds: 0.012,
                decay_seconds: 0.08,
                sustain_level: 1.0,
                release_seconds: 0.20,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_200.0,
                envelope_amount: 0.8,
                resonance: 0.14,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.15,
                sustain_level: 1.0,
                release_seconds: 0.45,
            }),
            lfo: Some(Lfo {
                rate_hz: 5.22,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 20.0,
                fade_in_seconds: 0.22,
                ..Lfo::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.5,
                0.65,
                (PerformanceDestination::AmpAttack, 0.35),
                (PerformanceDestination::AmpDecay, 0.35),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Silent octave-up Osc A master clock resetting the synced slave before waveshaping.
        "voltage-shred" => Patch {
            name: "Voltage Shred".to_owned(),
            duration_seconds: 0.55,
            gain: 0.58,
            send_gains: [0.36, 0.22],
            midi_program: Some(30),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.12,
            oscillator_mode: OscillatorMode::Sync,
            oscillators: vec![
                detuned_osc(Waveform::SquareTriangle, 0.0, 1_195.0),
                detuned_osc(Waveform::ElectricPianoBright, 0.78, 5.0),
            ],
            sync: Some(OscillatorSync {
                ratio: 1.85,
                modulation_octaves: true,
                dc_block_hz: 15.0,
            }),
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.50,
                sustain_level: 0.62,
                release_seconds: 0.27,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_100.0,
                envelope_amount: 2.0,
                resonance: 0.27,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.65,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.85,
                sustain_level: 0.43,
                release_seconds: 0.65,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.45,
                    sustain_level: 0.20,
                    release_seconds: 0.25,
                },
                sync_ratio_depth: 1.0,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 4.8,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 10.0,
                fade_in_seconds: 0.35,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 5.5,
                contour: 0.40,
                level: 0.72,
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.45,
                mix: 0.34,
                mode: DelayMode::PingPong,
                tail_seconds: 3.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.60,
                (PerformanceDestination::FilterEnvelopeAttack, 0.6),
                (PerformanceDestination::FilterEnvelopeRelease, 0.9),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        "furnace-lead" => Patch {
            name: "Furnace Lead".to_owned(),
            duration_seconds: 0.55,
            gain: 0.56,
            send_gains: [0.22, 0.16],
            midi_program: Some(81),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.03,
            oscillators: vec![
                detuned_osc(Waveform::ElectricPiano, 0.56, -1_203.0),
                detuned_osc(Waveform::ElectricPianoBright, 0.54, 3.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.008,
                decay_seconds: 0.85,
                sustain_level: 0.79,
                release_seconds: 0.25,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_600.0,
                envelope_amount: 1.2,
                resonance: 0.38,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.45,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.77,
                sustain_level: 0.55,
                release_seconds: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 3.5,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 0.35,
                fade_in_seconds: 0.25,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 9.5,
                contour: 0.49,
                level: 0.74,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.55,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 0 }, 5.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Silent Osc A master clock resetting the bandpass-filtered synced saw slave.
        "formant-sync" => Patch {
            name: "Formant Sync".to_owned(),
            duration_seconds: 0.55,
            gain: 0.70,
            send_gains: [0.20, 0.12],
            midi_program: Some(81),
            glide_seconds: 0.06,
            oscillator_mode: OscillatorMode::Sync,
            oscillators: vec![
                detuned_osc(Waveform::SquareTriangle, 0.0, -8.0),
                detuned_osc(Waveform::Saw, 0.85, 8.0),
            ],
            sync: Some(OscillatorSync {
                ratio: 2.05,
                modulation_octaves: true,
                dc_block_hz: 15.0,
            }),
            envelope: Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.50,
                sustain_level: 0.75,
                release_seconds: 0.24,
            },
            filter: Some(Filter {
                mode: FilterMode::BandPass,
                cutoff_hz: 1_050.0,
                envelope_amount: 2.5,
                resonance: 0.42,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.45,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.24,
                decay_seconds: 0.34,
                sustain_level: 0.54,
                release_seconds: 0.85,
            }),
            lfo: Some(Lfo {
                rate_hz: 2.2,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::Sine,
                sync_ratio_depth: 0.75,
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
                feedback: 0.21,
                mix: 0.32,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 2.5,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.55,
                (PerformanceDestination::LfoDepth { lane: 1 }, 0.7),
                (PerformanceDestination::LfoRate { lane: 1 }, 5.0),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Single-slave hard-synced saw tuned into the upper formant range without
        // an unsynced master oscillator, shaped by a resonant tracked LPF and swell.
        "sync-up" => Patch {
            name: "Sync Up".to_owned(),
            duration_seconds: 0.85,
            gain: 0.52,
            send_gains: [0.15, 0.10],
            midi_program: Some(81),
            glide_seconds: 0.065,
            oscillator_mode: OscillatorMode::Sync,
            oscillators: vec![detuned_osc(Waveform::Saw, 0.86, 0.0)],
            sync: Some(OscillatorSync {
                ratio: 8.5,
                modulation_octaves: true,
                dc_block_hz: 15.0,
            }),
            envelope: Envelope {
                attack_seconds: 0.16,
                decay_seconds: 0.65,
                sustain_level: 0.78,
                release_seconds: 0.45,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_200.0,
                envelope_amount: 1.4,
                resonance: 0.30,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.55,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.18,
                decay_seconds: 0.65,
                sustain_level: 0.55,
                release_seconds: 0.85,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.20,
                    decay_seconds: 0.60,
                    sustain_level: 0.35,
                    release_seconds: 0.45,
                },
                sync_ratio_depth: 0.35,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 8.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::Sine,
                sync_ratio_depth: 0.22,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 4.0,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::RandomStep,
                filter_cutoff_depth: 0.45,
                ..Lfo::default()
            }],
            waveshaper: Some(Waveshaper {
                drive: 2.2,
                contour: 0.0,
                level: 0.52,
            }),
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.38,
                mix: 0.36,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 5.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                3.0,
                0.55,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::LfoBeatsPerCycle { lane: 0 }, 0.25),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Single-slave mono hard-sync lead/bass so no unsynced master wave bleeds into the wah sweep.
        "wah-sync" => Patch {
            name: "Wah Sync".to_owned(),
            duration_seconds: 0.55,
            gain: 0.46,
            send_gains: [0.04, 0.0],
            midi_program: Some(81),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.03,
            velocity_filter_octaves: 1.4,
            oscillator_mode: OscillatorMode::Sync,
            oscillators: vec![detuned_osc(Waveform::Saw, 0.85, 4.0)],
            sync: Some(OscillatorSync {
                ratio: 2.35,
                modulation_octaves: true,
                dc_block_hz: 16.0,
            }),
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.26,
                sustain_level: 0.52,
                release_seconds: 0.08,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_550.0,
                envelope_amount: 1.45,
                resonance: 0.44,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.50,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.22,
                sustain_level: 0.36,
                release_seconds: 0.10,
            }),
            lfo: Some(Lfo {
                rate_hz: 8.0,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::RandomStep,
                sync_ratio_depth: 1.15,
                ..Lfo::default()
            }),
            modulation: vec![
                Lfo {
                    rate_hz: 8.0,
                    beats_per_cycle: Some(0.25),
                    phase_sync: LfoPhaseSync::Beat,
                    destination: LfoDestination::FilterCutoff,
                    waveform: LfoWaveform::RandomStep,
                    filter_cutoff_depth: 0.55,
                    ..Lfo::default()
                },
                Lfo {
                    rate_hz: 0.17,
                    phase_sync: LfoPhaseSync::Off,
                    destination: LfoDestination::FilterCutoff,
                    waveform: LfoWaveform::Sine,
                    filter_cutoff_depth: 0.25,
                    ..Lfo::default()
                },
            ],
            delay: Some(Delay {
                time_seconds: 0.018,
                feedback: 0.0,
                mix: 0.16,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 0.1,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.8,
                0.45,
                (PerformanceDestination::OscSyncRatio, 2.0),
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.7),
                (PerformanceDestination::Send1, 0.5),
            ),
            ..Patch::default()
        },
        // Silent Osc A master clock driving unison crystal/even-saw hard-sync stabs
        // with an upward pitch whip for high-mid dubstep tearout accents.
        "tearout-screech" => Patch {
            name: "Tearout Screech".to_owned(),
            duration_seconds: 0.50,
            gain: 0.52,
            send_gains: [0.24, 0.18],
            midi_program: Some(81),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.035,
            unison: Some(Unison {
                voices: 3,
                detune_cents: 15.0,
            }),
            oscillator_mode: OscillatorMode::Sync,
            oscillators: vec![
                detuned_osc(Waveform::SquareTriangle, 0.0, 0.0),
                detuned_osc(Waveform::FmCrystal, 0.74, -5.0),
                detuned_osc(Waveform::SawEven, 0.46, 5.0),
            ],
            sync: Some(OscillatorSync {
                ratio: 5.8,
                modulation_octaves: true,
                dc_block_hz: 20.0,
            }),
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.30,
                sustain_level: 0.76,
                release_seconds: 0.22,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_600.0,
                envelope_amount: 1.8,
                resonance: 0.40,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.50,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.24,
                sustain_level: 0.52,
                release_seconds: 0.26,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.002,
                    decay_seconds: 0.055,
                    sustain_level: 0.0,
                    release_seconds: 0.06,
                },
                pitch_depth_cents: 700.0,
                sync_ratio_depth: 1.4,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 9.33,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::Sine,
                sync_ratio_depth: 0.9,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 7.2,
                contour: -0.15,
                level: 0.64,
            }),
            delay: Some(Delay {
                time_seconds: 0.32,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.28,
                mix: 0.24,
                mode: DelayMode::PingPong,
                tail_seconds: 2.5,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.5,
                0.50,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.8),
                (PerformanceDestination::WaveshaperDrive, 6.0),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        // Seven-voice detuned saw stack with an octave-up even-saw shimmer
        // and dotted-eighth ping-pong delay for uplifting trance leads.
        "supersaw-anthem" => Patch {
            name: "Supersaw Anthem".to_owned(),
            duration_seconds: 0.65,
            gain: 0.48,
            send_gains: [0.34, 0.24],
            midi_program: Some(81),
            voice_mode: VoiceMode::Poly,
            unison: Some(Unison {
                voices: 7,
                detune_cents: 24.0,
            }),
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.56, -8.0),
                detuned_osc(Waveform::Saw, 0.54, 8.0),
                detuned_osc(Waveform::SawEven, 0.34, 1_204.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.008,
                decay_seconds: 0.45,
                sustain_level: 0.86,
                release_seconds: 0.48,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_600.0,
                envelope_amount: 1.8,
                resonance: 0.20,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.55,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.50,
                sustain_level: 0.68,
                release_seconds: 0.52,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.8,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 7.5,
                fade_in_seconds: 0.16,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 2.2,
                contour: 0.08,
                level: 0.72,
            }),
            delay: Some(Delay {
                time_seconds: 0.326,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.38,
                mix: 0.26,
                mode: DelayMode::PingPong,
                tail_seconds: 4.0,
                ..Delay::default()
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.8,
                0.55,
                (PerformanceDestination::OscDetune, 35.0),
                (PerformanceDestination::WaveshaperDrive, 5.0),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        // Legato console woodwind combining reed and narrow pulse harmonics with
        // delayed vibrato and warm stereo cross-echo for 16-bit RPG melodies.
        "snes-hero-oboe" => Patch {
            name: "Heroic Woodwind".to_owned(),
            duration_seconds: 0.60,
            gain: 0.62,
            send_gains: [0.32, 0.28],
            midi_program: Some(68),
            voice_mode: VoiceMode::Legato,
            glide_seconds: 0.032,
            oscillators: vec![
                detuned_osc(Waveform::Reed, 0.68, -3.0),
                detuned_osc(Waveform::Pulse20, 0.36, 3.0),
                detuned_osc(Waveform::TriangleBright, 0.24, 1_200.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.018,
                decay_seconds: 0.35,
                sustain_level: 0.86,
                release_seconds: 0.24,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 2_450.0,
                envelope_amount: 1.3,
                resonance: 0.24,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.65,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.025,
                decay_seconds: 0.38,
                sustain_level: 0.62,
                release_seconds: 0.30,
            }),
            lfo: Some(Lfo {
                rate_hz: 5.4,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 16.0,
                fade_in_seconds: 0.22,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.242,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.36,
                mix: 0.26,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.6,
                0.50,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.65),
                (PerformanceDestination::AmpAttack, 0.35),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        // Warm legato Harmon-muted jazz horn combining brass and reed formants
        // with delayed breath vibrato and intimate stereo cross-echo.
        "muted-jazz-horn" => Patch {
            name: "Muted Jazz Horn".to_owned(),
            duration_seconds: 0.62,
            gain: 0.60,
            send_gains: [0.26, 0.18],
            midi_program: Some(59),
            voice_mode: VoiceMode::Legato,
            glide_seconds: 0.038,
            velocity_filter_octaves: 0.65,
            oscillators: vec![
                detuned_osc(Waveform::Brass, 0.62, -3.0),
                detuned_osc(Waveform::Reed, 0.46, 3.0),
                detuned_osc(Waveform::TriangleBright, 0.22, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.026,
                decay_seconds: 0.42,
                sustain_level: 0.78,
                release_seconds: 0.22,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_380.0,
                envelope_amount: 1.85,
                resonance: 0.24,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.55,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.032,
                decay_seconds: 0.30,
                sustain_level: 0.52,
                release_seconds: 0.26,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.035,
                    decay_seconds: 0.24,
                    sustain_level: 0.0,
                    release_seconds: 0.14,
                },
                filter_cutoff_depth_octaves: 0.75,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 4.9,
                phase_sync: LfoPhaseSync::Off,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                depth_cents: 11.0,
                fade_in_seconds: 0.22,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 2.5,
                contour: 0.10,
                level: 0.76,
            }),
            delay: Some(Delay {
                time_seconds: 0.366,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.26,
                mix: 0.18,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            performance: filter_performance_bay(
                NEUTRAL_VALUES,
                2.6,
                0.50,
                (PerformanceDestination::LfoDepth { lane: 0 }, 0.65),
                (PerformanceDestination::WaveshaperDrive, 4.5),
                (PerformanceDestination::Send1, 0.45),
            ),
            ..Patch::default()
        },
        _ => return None,
    };
    Some(patch)
}
