mod basses;
mod experimental;
mod keys;
mod leads;
mod pads;

use crate::{
    AuxEnvelope, CENTERED_PERFORMANCE_VALUES, Delay, DelayMode, Envelope, Error, Filter,
    FilterMode, Lfo, LfoDestination, LfoPhaseSync, LfoWaveform, ModalPartial, Oscillator,
    OscillatorMode, OscillatorSync, PERFORMANCE_SOURCE_COUNT, Patch, PerformanceDestination,
    PerformancePatchbay, PerformanceRoute, PerformanceSource, Unison, VoiceMode, Waveform,
    Waveshaper,
};

pub const PRESET_NAMES: &[&str] = &[
    "laser",
    "jump",
    "coin",
    "explosion",
    "click",
    "kick",
    "lead",
    "nasty",
    "nano-303",
    "glocken",
    "bass",
    "pad",
    "binary-bell",
    "velvet-sub",
    "starlight-arp",
    "snarl-303",
    "acid-shred",
    "tractor-beam",
    "abduction-ray",
    "grav-sub",
    "amber-tines",
    "quartz-tines",
    "crypt-organ",
    "obsidian-fifth",
    "crimson-strings",
    "asylum-wash",
    "brass-mono",
    "razor-sync",
    "cobalt-square",
    "anvil-bass",
    "abyss-sub",
    "reactor-wobble",
    "prism-pluck",
    "warehouse-stab",
    "foundry-chimes",
    "stepped-seer",
    "belfry-pipes",
    "parlor-drawbars",
    "clockwork-celesta",
    "lacquer-koto",
    "tesla-clavi",
    "astral-mist",
    "hollow-gale",
    "dune-squall",
    "canyon-drone",
    "eclipse-sweep",
    "solenoid-lead",
    "ether-whistle",
    "voltage-shred",
    "furnace-lead",
    "formant-sync",
    "sync-up",
    "twin-grit-bass",
    "cellar-upright",
    "circuit-bass",
    "strobe-bass",
    "blown-cabinet",
    "grime-ring",
    "ricochet-arp",
    "saucer-beam",
    "piston-gate",
    "fm-zapper",
    "falling-down",
    "congregation",
    "unoffensive",
    "gremlins",
    "plucky-loop",
    "wah-sync",
    "restrain-order",
    "random-cue",
    "space-birdies",
    "seventies-sci-fi",
    "gasping",
    "ringleader",
    "droid-riser",
    "seismic-sub",
    "talking-growl",
    "triplet-wub",
    "tearout-screech",
    "supersaw-anthem",
    "rolling-trance-bass",
    "euphoria-pluck",
    "trance-gate-pad",
    "snes-hero-oboe",
    "brr-crystal-harp",
    "spc-velvet-strings",
    "dkc-slap-bass",
    "tape-warble-ep",
    "rainy-nylon-guitar",
    "vinyl-haze-pad",
    "mellow-fretless-bass",
    "muted-jazz-horn",
];

pub fn preset(name: &str) -> Result<Patch, Error> {
    let slug = name.to_ascii_lowercase();
    let patch = match slug.as_str() {
        "laser" => Patch {
            name: "Laser".to_owned(),
            duration_seconds: 0.22,
            gain: 0.75,
            oscillators: vec![
                oscillator(Waveform::Saw, 1_800.0, 120.0, 0.75),
                oscillator(Waveform::Square, 900.0, 60.0, 0.25),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.06,
                sustain_level: 0.55,
                release_seconds: 0.06,
            },
            filter: Some(filter(FilterMode::LowPass, 6_000.0)),
            ..Patch::default()
        },
        "jump" => Patch {
            name: "Jump".to_owned(),
            duration_seconds: 0.24,
            gain: 0.65,
            oscillators: vec![
                oscillator(Waveform::Square, 220.0, 880.0, 0.7),
                oscillator(Waveform::Triangle, 440.0, 1_760.0, 0.2),
            ],
            envelope: Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.04,
                sustain_level: 0.8,
                release_seconds: 0.05,
            },
            filter: Some(filter(FilterMode::LowPass, 5_000.0)),
            ..Patch::default()
        },
        "coin" => Patch {
            name: "Coin".to_owned(),
            duration_seconds: 0.14,
            gain: 0.6,
            oscillators: vec![
                oscillator(Waveform::Square, 988.0, 1_976.0, 0.55),
                oscillator(Waveform::Sine, 1_976.0, 1_976.0, 0.15),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.025,
                sustain_level: 0.75,
                release_seconds: 0.1,
            },
            ..Patch::default()
        },
        "lead" => Patch {
            name: "Lead".to_owned(),
            duration_seconds: 0.3,
            gain: 0.6,
            midi_program: Some(80),
            oscillators: vec![
                oscillator(Waveform::Saw, 440.0, 440.0, 0.5),
                oscillator(Waveform::Square, 220.0, 220.0, 0.2),
            ],
            envelope: Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.08,
                sustain_level: 0.75,
                release_seconds: 0.12,
            },
            filter: Some(filter(FilterMode::LowPass, 3_500.0)),
            ..Patch::default()
        },
        // Octave-scaled hard sync swept by a random-step lane and a tempo-switched
        // beat-synced saw, cleaned per voice before an asymmetric stereo cross-delay.
        "nasty" => Patch {
            name: "Max Nasty".to_owned(),
            duration_seconds: 0.35,
            gain: 0.57,
            midi_program: Some(80),
            pitch_gain_per_octave: 0.19,
            oscillators: vec![Oscillator {
                waveform: Waveform::Square,
                detune_cents: 11.0,
                ..Oscillator::default()
            }],
            oscillator_mode: OscillatorMode::Sync,
            sync: Some(OscillatorSync {
                ratio: 1.25,
                modulation_octaves: true,
                dc_block_hz: 7.5,
            }),
            envelope: Envelope {
                attack_seconds: 0.0021,
                decay_seconds: 0.29,
                sustain_level: 0.74,
                release_seconds: 0.024,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 18_000.0,
                envelope_amount: 0.0,
                resonance: 0.02,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.75,
            }),
            lfo: Some(Lfo {
                rate_hz: 10.4,
                phase_sync: LfoPhaseSync::Off,
                depth_cents: 19.3,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                ..Lfo::default()
            }),
            modulation: vec![
                Lfo {
                    rate_hz: 8.0,
                    beats_per_cycle: Some(0.25),
                    phase_sync: LfoPhaseSync::Beat,
                    destination: LfoDestination::SyncRatio,
                    waveform: LfoWaveform::RandomStep,
                    sync_ratio_depth: 0.80,
                    ..Lfo::default()
                },
                Lfo {
                    rate_hz: 6.0,
                    beats_per_cycle: Some(1.0 / 3.0),
                    phase_sync: LfoPhaseSync::Beat,
                    destination: LfoDestination::SyncRatio,
                    waveform: LfoWaveform::SawDown,
                    sync_ratio_depth: 1.95,
                    ..Lfo::default()
                },
                Lfo {
                    rate_hz: 1.0,
                    beats_per_cycle: Some(2.0),
                    phase_sync: LfoPhaseSync::Beat,
                    destination: LfoDestination::LfoRate,
                    waveform: LfoWaveform::Square,
                    target_lfo: Some(2),
                    lfo_rate_depth: 1.0 / 3.0,
                    ..Lfo::default()
                },
            ],
            delay: Some(Delay {
                time_seconds: 0.75,
                beats_per_cycle: Some(1.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.5,
                mix: 0.49,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.5,
                tail_seconds: 8.0,
            }),
            ..Patch::default()
        },
        // B14 is a ring-moded saw and pulse an octave down, driven hard, with a filter that falls for
        // 0.45 s and then holds; overlapping notes slide.
        "nano-303" => Patch {
            name: "Evil-303".to_owned(),
            duration_seconds: 0.4,
            gain: 0.144,
            midi_program: Some(38),
            pitch_gain_per_octave: 0.6,
            glide_seconds: 0.05,
            velocity_exponent: 0.32,
            voice_mode: VoiceMode::Legato,
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.671, -1_201.7),
                detuned_osc(Waveform::Square, 0.226, -1_198.3),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 2.38,
                sustain_level: 0.916,
                release_seconds: 0.0799,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_160.0,
                envelope_amount: 2.0,
                resonance: 0.195,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.448,
                sustain_level: 0.157,
                release_seconds: 0.05,
            }),
            waveshaper: Some(Waveshaper {
                drive: 20.8,
                contour: -0.68,
                level: 0.4,
            }),
            ..Patch::default()
        },
        // A09's measured near-harmonic modes use independent levels, decays, and
        // pitch response; one-shot decay continues naturally after note-off.
        "glocken" => Patch {
            name: "Iron Glocken".to_owned(),
            duration_seconds: 1.2,
            gain: 1.0,
            midi_program: Some(14),
            velocity_exponent: 0.0,
            modal_one_shot: true,
            oscillators: vec![Oscillator {
                waveform: Waveform::Sine,
                amplitude: 0.0,
                detune_cents: -11.0,
                ..Oscillator::default()
            }],
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 7.0,
            },
            modal_partials: vec![
                modal(1.0, 0.269_771_22, 1.1, 0.220_36),
                modal(1.99, 0.047_897_984, 1.2, 0.913_97),
                modal(2.995, 0.016_796_285, 1.5, 0.374_51),
                modal(3.99, 0.010_662_528, 1.7, -0.349_74),
                modal(5.0, 0.005_248_956_6, 2.5, -0.277_98),
                modal(6.0, 0.018_430_915, 1.5, -0.556_46),
                modal(8.0, 0.002_121_320_4, 2.5, -0.5),
                modal(9.095, 0.004_613_572_5, 2.0, -0.505_68),
            ],
            ..Patch::default()
        },
        "bass" => Patch {
            name: "Bass".to_owned(),
            duration_seconds: 0.35,
            gain: 0.75,
            midi_program: Some(38),
            oscillators: vec![
                oscillator(Waveform::Sine, 220.0, 220.0, 0.8),
                oscillator(Waveform::Triangle, 110.0, 110.0, 0.25),
            ],
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.1,
                sustain_level: 0.65,
                release_seconds: 0.08,
            },
            filter: Some(filter(FilterMode::LowPass, 900.0)),
            ..Patch::default()
        },
        "pad" => Patch {
            name: "Pad".to_owned(),
            duration_seconds: 0.8,
            gain: 0.5,
            midi_program: Some(89),
            oscillators: vec![
                oscillator(Waveform::Saw, 440.0, 440.0, 0.25),
                oscillator(Waveform::Triangle, 442.0, 442.0, 0.25),
                oscillator(Waveform::Sine, 220.0, 220.0, 0.2),
            ],
            envelope: Envelope {
                attack_seconds: 0.2,
                decay_seconds: 0.25,
                sustain_level: 0.75,
                release_seconds: 0.5,
            },
            filter: Some(filter(FilterMode::LowPass, 2_200.0)),
            ..Patch::default()
        },
        "explosion" => Patch {
            name: "Explosion".to_owned(),
            duration_seconds: 0.7,
            gain: 0.8,
            pitch_tracking: false,
            oscillators: vec![
                oscillator(Waveform::Noise, 100.0, 100.0, 1.0),
                oscillator(Waveform::Sine, 100.0, 35.0, 0.6),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.3,
                sustain_level: 0.25,
                release_seconds: 0.45,
            },
            filter: Some(filter(FilterMode::LowPass, 1_400.0)),
            ..Patch::default()
        },
        "click" => Patch {
            name: "Click".to_owned(),
            duration_seconds: 0.025,
            gain: 0.55,
            pitch_tracking: false,
            oscillators: vec![oscillator(Waveform::Noise, 100.0, 100.0, 1.0)],
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.006,
                sustain_level: 0.15,
                release_seconds: 0.02,
            },
            filter: Some(filter(FilterMode::HighPass, 1_800.0)),
            ..Patch::default()
        },
        "kick" => Patch {
            name: "Kick".to_owned(),
            duration_seconds: 0.2,
            gain: 0.9,
            pitch_tracking: false,
            oscillators: vec![
                oscillator(Waveform::Sine, 190.0, 42.0, 1.0),
                oscillator(Waveform::Triangle, 95.0, 42.0, 0.2),
            ],
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.07,
                sustain_level: 0.45,
                release_seconds: 0.15,
            },
            ..Patch::default()
        },
        "binary-bell" => Patch {
            name: "Binary Bell".to_owned(),
            duration_seconds: 0.5,
            gain: 0.72,
            send_gains: [0.24, 0.08],
            midi_program: Some(10),
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.84, 0.0),
                detuned_osc(Waveform::Triangle, 0.24, 0.0),
                detuned_osc(Waveform::Sine, 0.10, 2.5),
            ],
            envelope: Envelope {
                attack_seconds: 0.008,
                decay_seconds: 1.35,
                sustain_level: 0.16,
                release_seconds: 0.85,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_250.0,
                envelope_amount: 0.35,
                resonance: 0.03,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.75,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.45,
                sustain_level: 0.35,
                release_seconds: 0.6,
            }),
            lfo: Some(Lfo {
                rate_hz: 0.65,
                phase_sync: LfoPhaseSync::Off,
                depth_cents: 3.0,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::Sine,
                fade_in_seconds: 0.15,
                ..Lfo::default()
            }),
            delay: Some(Delay {
                time_seconds: 0.25,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.5),
                feedback: 0.28,
                mix: 0.22,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.0,
            }),
            ..Patch::default()
        },
        "velvet-sub" => Patch {
            name: "Velvet Sub".to_owned(),
            duration_seconds: 0.5,
            gain: 0.84,
            midi_program: Some(38),
            pitch_gain_per_octave: 0.20,
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.40, -1_200.0),
                detuned_osc(Waveform::SawSoft, 0.72, 8.0),
                detuned_osc(Waveform::Triangle, 0.22, 705.0),
                detuned_osc(Waveform::Sine, 0.18, 1_205.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.85,
                sustain_level: 0.40,
                release_seconds: 0.18,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 330.0,
                envelope_amount: 0.55,
                resonance: 0.14,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.5,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.25,
                sustain_level: 0.28,
                release_seconds: 0.15,
            }),
            ..Patch::default()
        },
        "starlight-arp" => Patch {
            name: "Starlight Arp".to_owned(),
            duration_seconds: 0.5,
            gain: 0.72,
            send_gains: [0.30, 0.18],
            midi_program: Some(98),
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.88, 0.0),
                detuned_osc(Waveform::Triangle, 0.16, 0.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.65,
                sustain_level: 0.08,
                release_seconds: 0.75,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 3_200.0,
                envelope_amount: 0.35,
                resonance: 0.04,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.5,
            }),
            delay: Some(Delay {
                time_seconds: 0.375,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.48,
                mix: 0.42,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.5,
                tail_seconds: 5.5,
            }),
            ..Patch::default()
        },
        "snarl-303" => Patch {
            name: "Snarl-303".to_owned(),
            duration_seconds: 0.4,
            gain: 0.44,
            midi_program: Some(39),
            pitch_gain_per_octave: 0.37,
            velocity_exponent: 0.0,
            velocity_filter_octaves: 0.1,
            glide_seconds: 0.05,
            voice_mode: VoiceMode::Mono,
            accent_velocity_threshold: 127,
            accent_filter_octaves: 0.0,
            accent_gain: 0.08,
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.85, -1_189.0),
                detuned_osc(Waveform::Saw, 0.38, -1_205.0),
                detuned_osc(Waveform::Triangle, 0.42, -1_189.0),
                detuned_osc(Waveform::SawOdd, 0.22, -1_189.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.002,
                decay_seconds: 0.55,
                sustain_level: 0.72,
                release_seconds: 0.06,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 960.0,
                envelope_amount: 0.54,
                resonance: 0.46,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.015,
                decay_seconds: 0.34,
                sustain_level: 0.42,
                release_seconds: 0.05,
            }),
            waveshaper: Some(Waveshaper {
                drive: 7.5,
                contour: 0.40,
                level: 0.52,
            }),
            delay: Some(Delay {
                time_seconds: 0.125,
                beats_per_cycle: Some(0.25),
                maximum_time_seconds: None,
                feedback: 0.86,
                mix: 0.04,
                mode: DelayMode::StereoCross,
                tail_seconds: 6.0,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "acid-shred" => Patch {
            name: "Acid Shred".to_owned(),
            duration_seconds: 0.4,
            gain: 0.32,
            send_gains: [0.16, 0.10],
            midi_program: Some(81),
            pitch_gain_per_octave: 0.37,
            velocity_exponent: 0.0,
            velocity_filter_octaves: 0.1,
            glide_seconds: 0.05,
            voice_mode: VoiceMode::Mono,
            unison: Some(Unison {
                voices: 2,
                detune_cents: 18.0,
            }),
            accent_velocity_threshold: 127,
            accent_filter_octaves: 0.0,
            accent_gain: 0.08,
            oscillators: vec![
                detuned_osc(Waveform::Saw, 1.0, 11.0),
                detuned_osc(Waveform::Square, 0.48, -11.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.003,
                decay_seconds: 0.45,
                sustain_level: 0.72,
                release_seconds: 0.06,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_100.0,
                envelope_amount: 0.50,
                resonance: 0.42,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 1.0,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.05,
                decay_seconds: 0.40,
                sustain_level: 0.50,
                release_seconds: 0.06,
            }),
            waveshaper: Some(Waveshaper {
                drive: 14.0,
                contour: 0.72,
                level: 0.42,
            }),
            delay: Some(Delay {
                time_seconds: 0.125,
                beats_per_cycle: Some(0.25),
                maximum_time_seconds: None,
                feedback: 0.86,
                mix: 0.04,
                mode: DelayMode::StereoCross,
                tail_seconds: 6.0,
                ..Delay::default()
            }),
            ..Patch::default()
        },
        "tractor-beam" => Patch {
            name: "Tractor Beam".to_owned(),
            duration_seconds: 0.5,
            gain: 0.54,
            send_gains: [0.24, 0.18],
            midi_program: Some(81),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.055,
            oscillators: vec![
                detuned_osc(Waveform::Saw, 0.85, 0.0),
                Oscillator {
                    waveform: Waveform::Square,
                    amplitude: 0.45,
                    detune_cents: 7.0,
                    pulse_width: 0.36,
                    ..Oscillator::default()
                },
                detuned_osc(Waveform::Triangle, 0.32, 700.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.32,
                sustain_level: 0.78,
                release_seconds: 0.16,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 680.0,
                envelope_amount: 0.65,
                resonance: 0.56,
                stages: 4,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.005,
                decay_seconds: 0.28,
                sustain_level: 0.36,
                release_seconds: 0.12,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.18,
                    sustain_level: 0.0,
                    release_seconds: 0.08,
                },
                pitch_depth_cents: 420.0,
                filter_cutoff_depth_octaves: 2.4,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 4.6667,
                beats_per_cycle: Some(0.5),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 1.55,
                fade_in_seconds: 0.14,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 2.0,
                contour: 0.10,
                level: 0.65,
            }),
            delay: Some(Delay {
                time_seconds: 0.2143,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.44,
                mix: 0.36,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.75,
                tail_seconds: 3.5,
            }),
            ..Patch::default()
        },
        "abduction-ray" => Patch {
            name: "Abduction Ray".to_owned(),
            duration_seconds: 0.5,
            gain: 0.76,
            send_gains: [0.28, 0.20],
            midi_program: Some(82),
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.09,
            unison: Some(Unison {
                voices: 2,
                detune_cents: 16.0,
            }),
            oscillator_mode: OscillatorMode::Ring,
            oscillators: vec![
                detuned_osc(Waveform::SawSoft, 0.92, 0.0),
                detuned_osc(Waveform::Triangle, 0.85, 702.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.012,
                decay_seconds: 0.30,
                sustain_level: 0.90,
                release_seconds: 0.30,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_450.0,
                envelope_amount: 0.38,
                resonance: 0.46,
                stages: 2,
                key_tracking: true,
                key_tracking_ratio: 0.85,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.010,
                decay_seconds: 0.45,
                sustain_level: 0.62,
                release_seconds: 0.20,
            }),
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.0,
                    decay_seconds: 0.95,
                    sustain_level: 0.0,
                    release_seconds: 0.20,
                },
                pitch_depth_cents: 950.0,
                filter_cutoff_depth_octaves: 1.6,
                ..AuxEnvelope::default()
            }),
            lfo: Some(Lfo {
                rate_hz: 9.3333,
                beats_per_cycle: Some(0.25),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Triangle,
                amplitude_depth: 0.46,
                amplitude_transition_seconds: 0.008,
                ..Lfo::default()
            }),
            modulation: vec![
                Lfo {
                    rate_hz: 5.8,
                    phase_sync: LfoPhaseSync::Off,
                    depth_cents: 16.0,
                    destination: LfoDestination::Pitch,
                    waveform: LfoWaveform::Sine,
                    fade_in_seconds: 0.45,
                    ..Lfo::default()
                },
                Lfo {
                    rate_hz: 9.3333,
                    beats_per_cycle: Some(0.25),
                    phase_sync: LfoPhaseSync::Beat,
                    destination: LfoDestination::FilterCutoff,
                    waveform: LfoWaveform::Triangle,
                    filter_cutoff_depth: 0.80,
                    ..Lfo::default()
                },
            ],
            waveshaper: Some(Waveshaper {
                drive: 2.4,
                contour: 0.14,
                level: 0.68,
            }),
            delay: Some(Delay {
                time_seconds: 0.3214,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.46,
                mix: 0.38,
                mode: DelayMode::StereoCross,
                right_time_ratio: 0.6667,
                tail_seconds: 4.0,
            }),
            ..Patch::default()
        },
        "grav-sub" => Patch {
            name: "Grav Sub".to_owned(),
            duration_seconds: 0.5,
            gain: 0.74,
            midi_program: Some(39),
            pitch_gain_per_octave: 0.32,
            velocity_exponent: 0.15,
            voice_mode: VoiceMode::Mono,
            glide_seconds: 0.025,
            oscillators: vec![
                detuned_osc(Waveform::Sine, 0.96, -1_200.0),
                detuned_osc(Waveform::Saw, 0.62, 0.0),
                detuned_osc(Waveform::SawOdd, 0.34, 7.0),
            ],
            envelope: Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.28,
                sustain_level: 0.88,
                release_seconds: 0.06,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 220.0,
                envelope_amount: 0.40,
                resonance: 0.22,
                stages: 3,
                key_tracking: true,
                key_tracking_ratio: 0.60,
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.004,
                decay_seconds: 0.20,
                sustain_level: 0.45,
                release_seconds: 0.05,
            }),
            lfo: Some(Lfo {
                rate_hz: 2.3333,
                beats_per_cycle: Some(1.0),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Triangle,
                filter_cutoff_depth: 0.55,
                ..Lfo::default()
            }),
            waveshaper: Some(Waveshaper {
                drive: 2.9,
                contour: 0.14,
                level: 0.68,
            }),
            ..Patch::default()
        },
        _ => keys::preset(&slug)
            .or_else(|| pads::preset(&slug))
            .or_else(|| leads::preset(&slug))
            .or_else(|| basses::preset(&slug))
            .or_else(|| experimental::preset(&slug))
            .ok_or_else(|| Error::UnknownPreset(name.to_owned()))?,
    };
    patch.validate()?;
    Ok(patch)
}

fn modal(
    ratio: f32,
    amplitude: f32,
    decay_seconds: f32,
    pitch_gain_per_octave: f32,
) -> ModalPartial {
    ModalPartial {
        ratio,
        amplitude,
        decay_seconds,
        pitch_gain_per_octave,
    }
}

fn oscillator(waveform: Waveform, start: f32, end: f32, amplitude: f32) -> Oscillator {
    Oscillator {
        waveform,
        start_frequency_hz: start,
        end_frequency_hz: end,
        amplitude,
        detune_cents: 0.0,
        pulse_width: 0.5,
        sample: None,
        sample_zones: Vec::new(),
        identity: Default::default(),
    }
}

pub(super) fn detuned_osc(waveform: Waveform, amplitude: f32, detune_cents: f32) -> Oscillator {
    Oscillator {
        waveform,
        amplitude,
        detune_cents,
        ..Oscillator::default()
    }
}

pub(super) fn performance_bay(
    values: [f32; PERFORMANCE_SOURCE_COUNT],
    routes: &[(PerformanceSource, PerformanceDestination, f32)],
) -> Option<PerformancePatchbay> {
    Some(PerformancePatchbay {
        values,
        routes: routes
            .iter()
            .map(|&(source, destination, depth)| PerformanceRoute {
                source,
                destination,
                depth,
            })
            .collect(),
    })
}

pub(super) fn filter_performance_bay(
    values: [f32; PERFORMANCE_SOURCE_COUNT],
    cutoff_depth: f32,
    resonance_depth: f32,
    xy2_x: (PerformanceDestination, f32),
    xy2_y: (PerformanceDestination, f32),
    knob: (PerformanceDestination, f32),
) -> Option<PerformancePatchbay> {
    performance_bay(
        values,
        &[
            (
                PerformanceSource::Xy1X,
                PerformanceDestination::FilterCutoff,
                cutoff_depth,
            ),
            (
                PerformanceSource::Xy1Y,
                PerformanceDestination::FilterResonance,
                resonance_depth,
            ),
            (PerformanceSource::Xy2X, xy2_x.0, xy2_x.1),
            (PerformanceSource::Xy2Y, xy2_y.0, xy2_y.1),
            (PerformanceSource::Knob, knob.0, knob.1),
        ],
    )
}

pub(super) const NEUTRAL_VALUES: [f32; PERFORMANCE_SOURCE_COUNT] = CENTERED_PERFORMANCE_VALUES;

fn filter(mode: FilterMode, cutoff_hz: f32) -> Filter {
    Filter {
        mode,
        cutoff_hz,
        envelope_amount: 0.0,
        resonance: 0.0,
        stages: 1,
        key_tracking: false,
        key_tracking_ratio: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase6_presets_use_opt_in_controls() {
        let nano = preset("nano-303").unwrap();
        assert_eq!(nano.voice_mode, VoiceMode::Legato);
        assert!(nano.glide_seconds > 0.0);
        assert!(nano.velocity_exponent < 0.5);
        assert!(nano.delay.is_none());

        let glocken = preset("glocken").unwrap();
        assert!(glocken.modal_one_shot);
        assert_eq!(glocken.modal_partials.len(), 8);
        assert!(
            glocken
                .modal_partials
                .iter()
                .any(|partial| partial.pitch_gain_per_octave != 0.0)
        );

        let nasty = preset("nasty").unwrap();
        let nasty_sync = nasty.sync.as_ref().unwrap();
        assert!(nasty_sync.modulation_octaves);
        assert!(nasty_sync.dc_block_hz > 0.0);
        let nasty_delay = nasty.delay.unwrap();
        assert_eq!(nasty_delay.tail_seconds, 8.0);
        assert_eq!(nasty_delay.beats_per_cycle, Some(1.5));
        assert_eq!(nasty_delay.maximum_time_seconds, Some(0.75));
        assert_eq!(nasty_delay.mode, DelayMode::StereoCross);
        assert_eq!(nasty_delay.right_time_ratio, 0.5);
        assert!(
            nasty
                .modulation
                .iter()
                .any(|lfo| lfo.waveform == LfoWaveform::RandomStep
                    && lfo.phase_sync == LfoPhaseSync::Beat)
        );
        assert!(
            nasty
                .modulation
                .iter()
                .any(|lfo| lfo.destination == LfoDestination::LfoRate
                    && lfo.phase_sync == LfoPhaseSync::Beat)
        );
        assert!(
            nasty
                .modulation
                .iter()
                .all(|lfo| lfo.destination != LfoDestination::Amplitude)
        );
    }

    #[test]
    fn promoted_presets_validate_and_preserve_character() {
        let bell = preset("binary-bell").unwrap();
        assert_eq!(bell.name, "Binary Bell");
        assert_eq!(
            bell.lfo.as_ref().unwrap().destination,
            LfoDestination::Pitch
        );
        assert!(bell.delay.is_some());

        let sub = preset("velvet-sub").unwrap();
        assert_eq!(sub.name, "Velvet Sub");
        assert_eq!(sub.filter.as_ref().unwrap().stages, 4);

        let arp = preset("starlight-arp").unwrap();
        assert_eq!(arp.name, "Starlight Arp");
        assert_eq!(arp.delay.unwrap().beats_per_cycle, Some(0.75));

        let snarl = preset("snarl-303").unwrap();
        assert_eq!(snarl.name, "Snarl-303");
        assert_eq!(snarl.voice_mode, VoiceMode::Mono);
        assert!(snarl.waveshaper.as_ref().unwrap().drive >= 5.0);

        let shred = preset("acid-shred").unwrap();
        assert_eq!(shred.name, "Acid Shred");
        assert_eq!(shred.unison.as_ref().unwrap().voices, 2);

        let tractor = preset("tractor-beam").unwrap();
        assert_eq!(tractor.name, "Tractor Beam");
        assert_eq!(tractor.lfo.as_ref().unwrap().phase_sync, LfoPhaseSync::Beat);
        assert!(tractor.aux_envelope.is_some());

        let ray = preset("abduction-ray").unwrap();
        assert_eq!(ray.name, "Abduction Ray");
        assert_eq!(ray.oscillator_mode, OscillatorMode::Ring);
        assert!(ray.aux_envelope.is_some());
        assert_eq!(ray.lfo.as_ref().unwrap().beats_per_cycle, Some(0.25));

        let grav = preset("grav-sub").unwrap();
        assert_eq!(grav.name, "Grav Sub");
        assert_eq!(grav.lfo.as_ref().unwrap().beats_per_cycle, Some(1.0));
    }

    const CURATED_FACTORY_SLUGS: &[&str] = &[
        "amber-tines",
        "quartz-tines",
        "crypt-organ",
        "belfry-pipes",
        "parlor-drawbars",
        "clockwork-celesta",
        "lacquer-koto",
        "tesla-clavi",
        "obsidian-fifth",
        "crimson-strings",
        "asylum-wash",
        "astral-mist",
        "hollow-gale",
        "dune-squall",
        "canyon-drone",
        "eclipse-sweep",
        "brass-mono",
        "razor-sync",
        "cobalt-square",
        "solenoid-lead",
        "ether-whistle",
        "voltage-shred",
        "furnace-lead",
        "formant-sync",
        "sync-up",
        "anvil-bass",
        "abyss-sub",
        "reactor-wobble",
        "twin-grit-bass",
        "cellar-upright",
        "circuit-bass",
        "strobe-bass",
        "blown-cabinet",
        "prism-pluck",
        "warehouse-stab",
        "foundry-chimes",
        "stepped-seer",
        "grime-ring",
        "ricochet-arp",
        "saucer-beam",
        "piston-gate",
        "fm-zapper",
        "falling-down",
        "congregation",
        "unoffensive",
        "gremlins",
        "plucky-loop",
        "wah-sync",
        "restrain-order",
        "random-cue",
        "space-birdies",
        "seventies-sci-fi",
        "gasping",
        "ringleader",
        "droid-riser",
        "seismic-sub",
        "talking-growl",
        "triplet-wub",
        "tearout-screech",
        "supersaw-anthem",
        "rolling-trance-bass",
        "euphoria-pluck",
        "trance-gate-pad",
        "snes-hero-oboe",
        "brr-crystal-harp",
        "spc-velvet-strings",
        "dkc-slap-bass",
        "tape-warble-ep",
        "rainy-nylon-guitar",
        "vinyl-haze-pad",
        "mellow-fretless-bass",
        "muted-jazz-horn",
    ];

    #[test]
    fn factory_presets_validate_round_trip_and_preserve_character() {
        use crate::performance;
        use std::collections::HashSet;

        let all_slugs: HashSet<&str> = PRESET_NAMES.iter().copied().collect();
        assert_eq!(all_slugs.len(), PRESET_NAMES.len());

        let mut display_names = HashSet::new();
        for slug in PRESET_NAMES {
            let patch = preset(slug).unwrap();
            assert!(!patch.name.trim().is_empty());
            assert!(display_names.insert(patch.name.clone()));
            assert_eq!(patch.polyphony, None);
        }

        for slug in CURATED_FACTORY_SLUGS {
            assert!(all_slugs.contains(slug), "missing {slug} in PRESET_NAMES");
            let patch = preset(slug).unwrap();
            patch.validate().unwrap();
            let json = patch.to_json_pretty().unwrap();
            assert_eq!(Patch::from_json(&json).unwrap(), patch);
        }

        let tine_keys = preset("amber-tines").unwrap();
        assert!(tine_keys.velocity_filter_octaves > 0.0);
        let fm_tines = preset("quartz-tines").unwrap();
        assert!(fm_tines.velocity_filter_octaves > 0.0);

        let organ = preset("crypt-organ").unwrap();
        assert_eq!(
            organ.lfo.as_ref().unwrap().destination,
            LfoDestination::OscillatorMix
        );
        let pipe = preset("belfry-pipes").unwrap();
        assert!(pipe.filter.is_none());

        let heaven = preset("obsidian-fifth").unwrap();
        assert!(heaven.unison.is_some());
        let stab = preset("warehouse-stab").unwrap();
        assert!(stab.unison.is_some());
        let horizon = preset("eclipse-sweep").unwrap();
        assert_eq!(horizon.filter.as_ref().unwrap().mode, FilterMode::HighPass);

        let vintage = preset("brass-mono").unwrap();
        assert_eq!(vintage.voice_mode, VoiceMode::Legato);
        let whistle = preset("ether-whistle").unwrap();
        assert_eq!(whistle.voice_mode, VoiceMode::Legato);

        let sync = preset("razor-sync").unwrap();
        assert_eq!(sync.oscillator_mode, OscillatorMode::Sync);
        assert!(sync.aux_envelope.as_ref().unwrap().sync_ratio_depth != 0.0);
        let wah = preset("formant-sync").unwrap();
        assert_eq!(wah.oscillator_mode, OscillatorMode::Sync);
        assert_eq!(wah.filter.as_ref().unwrap().mode, FilterMode::BandPass);
        for slug in PRESET_NAMES {
            let patch = preset(slug).unwrap();
            if patch.oscillator_mode == OscillatorMode::Sync {
                assert!(
                    patch.oscillators.len() == 1 || patch.oscillators[0].amplitude == 0.0,
                    "{slug} leaks an unsynced Osc A master"
                );
            }
        }

        let wobble = preset("reactor-wobble").unwrap();
        let rate_lane = &wobble.modulation[0];
        assert_eq!(rate_lane.phase_sync, LfoPhaseSync::Beat);
        assert_eq!(rate_lane.destination, LfoDestination::LfoRate);
        assert_eq!(rate_lane.target_lfo, Some(0));

        let pulsar = preset("strobe-bass").unwrap();
        let pulsar_lfo = pulsar.lfo.as_ref().unwrap();
        assert_eq!(pulsar_lfo.phase_sync, LfoPhaseSync::Beat);
        assert_eq!(pulsar_lfo.destination, LfoDestination::Amplitude);
        assert!(pulsar_lfo.amplitude_transition_seconds > 0.0);

        let steam = preset("piston-gate").unwrap();
        let steam_lfo = steam.lfo.as_ref().unwrap();
        assert_eq!(steam_lfo.phase_sync, LfoPhaseSync::Beat);
        assert_eq!(steam_lfo.destination, LfoDestination::Amplitude);
        assert!(steam_lfo.amplitude_transition_seconds > 0.0);

        let bells = preset("foundry-chimes").unwrap();
        assert_eq!(bells.oscillator_mode, OscillatorMode::Ring2);
        let dirty = preset("grime-ring").unwrap();
        assert_eq!(dirty.oscillator_mode, OscillatorMode::Ring);
        let scifi = preset("saucer-beam").unwrap();
        assert_eq!(scifi.oscillator_mode, OscillatorMode::Ring2);
        assert!(scifi.aux_envelope.as_ref().unwrap().pitch_depth_cents != 0.0);

        let sh = preset("stepped-seer").unwrap();
        let sh_lfo = sh.lfo.as_ref().unwrap();
        assert_eq!(sh_lfo.phase_sync, LfoPhaseSync::Beat);
        assert_eq!(sh_lfo.waveform, LfoWaveform::RandomStep);
        assert_eq!(sh_lfo.destination, LfoDestination::FilterCutoff);

        let zapper = preset("fm-zapper").unwrap();
        let detune_sum: f32 = zapper
            .oscillators
            .iter()
            .map(|oscillator| oscillator.detune_cents)
            .sum();
        assert!(
            detune_sum.abs() < 0.01,
            "the two stacks drift off pitch: {detune_sum}"
        );

        let falling = preset("falling-down").unwrap();
        assert!(!falling.invert_amp_envelope);
        let routes = falling.effective_performance_routes();
        assert!(
            routes
                .iter()
                .any(|route| route.source == PerformanceSource::Knob
                    && route.destination == PerformanceDestination::Send1)
        );
        let mut high = NEUTRAL_VALUES;
        high[PerformanceSource::Xy2X.index()] = 1.0;
        high[PerformanceSource::Xy2Y.index()] = 1.0;
        let modified = performance::apply_to_patch(&falling, high);
        let base_lfo = falling.lfo.as_ref().unwrap();
        let modified_lfo = modified.lfo.as_ref().unwrap();
        assert!(modified_lfo.filter_cutoff_depth < base_lfo.filter_cutoff_depth);
        assert!(
            modified_lfo.rate_hz < base_lfo.rate_hz && modified_lfo.rate_hz > 0.01,
            "rate clamped instead of slowing: {} -> {}",
            base_lfo.rate_hz,
            modified_lfo.rate_hz
        );

        let congregation = preset("congregation").unwrap();
        assert_eq!(congregation.oscillator_mode, OscillatorMode::Mix);
        assert_eq!(congregation.oscillators[0].detune_cents, 1_200.0);
        assert_eq!(congregation.oscillators[1].detune_cents, 2_400.0);
        assert!(
            congregation.oscillators[2..]
                .iter()
                .all(|oscillator| oscillator.detune_cents == -1_200.0)
        );
        assert_eq!(congregation.send_gains, [0.495, 0.0]);
        assert_eq!(congregation.filter.as_ref().unwrap().cutoff_hz, 20_000.0);
        assert_eq!(congregation.lfo.as_ref().unwrap().filter_cutoff_depth, 0.0);

        let unoffensive = preset("unoffensive").unwrap();
        let filter = unoffensive.filter.as_ref().unwrap();
        assert_eq!(filter.envelope_amount, 0.0);
        assert_eq!(filter.key_tracking_ratio, 0.0);
        assert!(unoffensive.filter_envelope.is_none());
        assert_eq!(
            unoffensive.lfo.as_ref().unwrap().waveform,
            LfoWaveform::RandomStep
        );
        assert_eq!(unoffensive.delay.as_ref().unwrap().feedback, 0.0);

        let gremlins = preset("gremlins").unwrap();
        assert!(
            gremlins
                .oscillators
                .iter()
                .all(|oscillator| (1_590.0..2_210.0).contains(&oscillator.detune_cents))
        );
        let gremlins_lfo = gremlins.lfo.as_ref().unwrap();
        assert_eq!(gremlins_lfo.waveform, LfoWaveform::Triangle);
        assert_eq!(gremlins_lfo.phase_sync, LfoPhaseSync::Beat);
        assert_eq!(gremlins_lfo.beats_per_cycle, Some(1.0));
        assert!(gremlins.filter.as_ref().unwrap().key_tracking);
        let mut low_values = NEUTRAL_VALUES;
        low_values[PerformanceSource::Xy2Y.index()] = 0.0;
        let low = performance::apply_to_patch(&gremlins, low_values);
        assert_eq!(low.lfo.as_ref().unwrap().beats_per_cycle, Some(0.625));
        let mut high_values = NEUTRAL_VALUES;
        high_values[PerformanceSource::Xy2Y.index()] = 1.0;
        let high = performance::apply_to_patch(&gremlins, high_values);
        assert_eq!(high.lfo.as_ref().unwrap().beats_per_cycle, Some(1.375));

        let plucky = preset("plucky-loop").unwrap();
        assert_eq!(plucky.envelope.release_seconds, 4.5);
        assert_eq!(plucky.filter.as_ref().unwrap().key_tracking_ratio, 0.75);
        assert_eq!(plucky.lfo.as_ref().unwrap().filter_cutoff_depth, 0.0);
        assert_eq!(plucky.delay.as_ref().unwrap().feedback, 0.0);
        assert!(
            plucky
                .oscillators
                .iter()
                .all(|oscillator| oscillator.sample.is_none())
        );

        let sync_up = preset("sync-up").unwrap();
        assert_eq!(sync_up.oscillator_mode, OscillatorMode::Sync);
        assert_eq!(sync_up.oscillators.len(), 1);
        let gate = &sync_up.modulation[0];
        assert_eq!(gate.destination, LfoDestination::SyncRatio);
        assert_eq!(gate.waveform, LfoWaveform::Square);
        let sync_up_sync = sync_up.sync.as_ref().unwrap();
        assert!(sync_up_sync.modulation_octaves);
        let open_ratio = sync_up_sync.ratio * gate.sync_ratio_depth.exp2();
        let closed_ratio = sync_up_sync.ratio / gate.sync_ratio_depth.exp2();
        assert!((2.5..3.5).contains(&open_ratio), "opens at {open_ratio}");
        assert!(closed_ratio < 0.01, "sounds while closed: {closed_ratio}");

        let wah_sync = preset("wah-sync").unwrap();
        assert_eq!(wah_sync.oscillator_mode, OscillatorMode::Sync);
        assert_eq!(wah_sync.oscillators.len(), 1);
        assert_eq!(wah_sync.voice_mode, VoiceMode::Mono);
        assert_eq!(wah_sync.filter.as_ref().unwrap().mode, FilterMode::BandPass);

        let restrain = preset("restrain-order").unwrap();
        assert_eq!(restrain.oscillator_mode, OscillatorMode::Ring);

        let random_cue = preset("random-cue").unwrap();
        assert_eq!(random_cue.voice_mode, VoiceMode::Poly);
        assert_eq!(random_cue.glide_seconds, 0.0);
        let cue_steps = random_cue.lfo.as_ref().unwrap();
        assert_eq!(cue_steps.waveform, LfoWaveform::RandomStep);
        assert_eq!(cue_steps.destination, LfoDestination::FilterCutoff);
        assert_eq!(cue_steps.beats_per_cycle, Some(0.25));

        let birdies = preset("space-birdies").unwrap();
        assert_eq!(birdies.oscillator_mode, OscillatorMode::Ring2);
        assert!(birdies.aux_envelope.is_some());

        let scifi_seventy = preset("seventies-sci-fi").unwrap();
        assert_eq!(scifi_seventy.oscillator_mode, OscillatorMode::Ring2);
        assert!(scifi_seventy.aux_envelope.is_some());

        let gasping = preset("gasping").unwrap();
        assert_eq!(gasping.filter.as_ref().unwrap().mode, FilterMode::BandPass);
        assert_eq!(gasping.oscillators[0].waveform, Waveform::Saw);

        let ringleader = preset("ringleader").unwrap();
        assert_eq!(ringleader.oscillator_mode, OscillatorMode::Ring);
        assert_eq!(ringleader.voice_mode, VoiceMode::Mono);

        let riser = preset("droid-riser").unwrap();
        assert_eq!(riser.oscillators[0].waveform, Waveform::Noise);
        assert_eq!(riser.lfo.as_ref().unwrap().beats_per_cycle, Some(1.0));
        assert!(riser.modulation.is_empty());

        let seismic_sub = preset("seismic-sub").unwrap();
        assert_eq!(seismic_sub.voice_mode, VoiceMode::Mono);
        assert!(seismic_sub.filter.as_ref().unwrap().key_tracking);

        let talking_growl = preset("talking-growl").unwrap();
        assert_eq!(talking_growl.oscillator_mode, OscillatorMode::Sync);
        assert_eq!(talking_growl.oscillators[0].amplitude, 0.0);
        assert_eq!(
            talking_growl.lfo.as_ref().unwrap().beats_per_cycle,
            Some(1.0 / 3.0)
        );

        let triplet_wub = preset("triplet-wub").unwrap();
        assert_eq!(triplet_wub.voice_mode, VoiceMode::Mono);
        assert_eq!(
            triplet_wub.lfo.as_ref().unwrap().beats_per_cycle,
            Some(2.0 / 3.0)
        );

        let tearout_screech = preset("tearout-screech").unwrap();
        assert_eq!(tearout_screech.oscillator_mode, OscillatorMode::Sync);
        assert_eq!(tearout_screech.oscillators[0].amplitude, 0.0);
        assert!(tearout_screech.unison.is_some());

        let supersaw_anthem = preset("supersaw-anthem").unwrap();
        assert_eq!(supersaw_anthem.unison.as_ref().unwrap().voices, 7);
        assert_eq!(supersaw_anthem.delay.unwrap().mode, DelayMode::PingPong);

        let rolling_trance_bass = preset("rolling-trance-bass").unwrap();
        assert_eq!(rolling_trance_bass.voice_mode, VoiceMode::Mono);
        assert_eq!(rolling_trance_bass.filter.as_ref().unwrap().stages, 4);

        let euphoria_pluck = preset("euphoria-pluck").unwrap();
        assert_eq!(euphoria_pluck.unison.as_ref().unwrap().voices, 3);
        assert!(euphoria_pluck.aux_envelope.is_some());

        let trance_gate_pad = preset("trance-gate-pad").unwrap();
        let gate_lfo = trance_gate_pad.lfo.as_ref().unwrap();
        assert_eq!(gate_lfo.phase_sync, LfoPhaseSync::Beat);
        assert_eq!(gate_lfo.destination, LfoDestination::Amplitude);
        assert_eq!(gate_lfo.beats_per_cycle, Some(0.25));

        let snes_hero_oboe = preset("snes-hero-oboe").unwrap();
        assert_eq!(snes_hero_oboe.voice_mode, VoiceMode::Legato);
        assert_eq!(snes_hero_oboe.delay.unwrap().mode, DelayMode::StereoCross);

        let brr_crystal_harp = preset("brr-crystal-harp").unwrap();
        assert_eq!(brr_crystal_harp.unison.as_ref().unwrap().voices, 2);
        assert_eq!(brr_crystal_harp.delay.unwrap().mode, DelayMode::PingPong);

        let spc_velvet_strings = preset("spc-velvet-strings").unwrap();
        assert_eq!(spc_velvet_strings.unison.as_ref().unwrap().voices, 4);
        assert_eq!(spc_velvet_strings.filter.as_ref().unwrap().stages, 4);

        let dkc_slap_bass = preset("dkc-slap-bass").unwrap();
        assert_eq!(dkc_slap_bass.voice_mode, VoiceMode::Mono);
        assert!(dkc_slap_bass.aux_envelope.is_some());

        let tape_warble_ep = preset("tape-warble-ep").unwrap();
        assert_eq!(
            tape_warble_ep.lfo.as_ref().unwrap().destination,
            LfoDestination::Pitch
        );
        assert!(tape_warble_ep.velocity_filter_octaves > 0.0);

        let rainy_nylon_guitar = preset("rainy-nylon-guitar").unwrap();
        assert_eq!(rainy_nylon_guitar.unison.as_ref().unwrap().voices, 2);
        assert!(rainy_nylon_guitar.aux_envelope.is_some());

        let vinyl_haze_pad = preset("vinyl-haze-pad").unwrap();
        assert_eq!(vinyl_haze_pad.unison.as_ref().unwrap().voices, 4);
        assert_eq!(
            vinyl_haze_pad.lfo.as_ref().unwrap().destination,
            LfoDestination::Pitch
        );

        let mellow_fretless_bass = preset("mellow-fretless-bass").unwrap();
        assert_eq!(mellow_fretless_bass.voice_mode, VoiceMode::Mono);
        assert!(mellow_fretless_bass.glide_seconds > 0.03);

        let muted_jazz_horn = preset("muted-jazz-horn").unwrap();
        assert_eq!(muted_jazz_horn.voice_mode, VoiceMode::Legato);
        assert!(muted_jazz_horn.aux_envelope.is_some());
    }

    #[test]
    fn factory_presets_render_deterministically_across_pitches_with_headroom() {
        use crate::{SynthNote, render_notes};

        for slug in CURATED_FACTORY_SLUGS {
            let patch = preset(slug).unwrap();
            for pitch in [48_u8, 60, 72] {
                let notes = [SynthNote {
                    start_seconds: 0.0,
                    duration_seconds: 0.5,
                    pitch,
                    velocity: 100,
                }];
                let first = render_notes(&patch, &notes).unwrap();
                if pitch == 60 {
                    let second = render_notes(&patch, &notes).unwrap();
                    assert_eq!(first.sample_rate, second.sample_rate);
                    assert_eq!(first.samples, second.samples);
                }
                assert!(
                    first
                        .samples
                        .iter()
                        .all(|sample| sample.is_finite() && sample.abs() <= 1.0),
                    "{slug} pitch {pitch} produced non-finite or out-of-range samples"
                );
                let held_frames = (patch.sample_rate as usize / 2).min(first.samples.len());
                let held = &first.samples[..held_frames];
                let held_rms = (held.iter().map(|sample| sample * sample).sum::<f32>()
                    / held.len() as f32)
                    .sqrt();
                // Falling Down's measured high-note onset is intentionally below the general factory level.
                let minimum_held_rms = if *slug == "falling-down" && pitch == 72 {
                    0.003
                } else {
                    0.015
                };
                assert!(
                    held_rms > minimum_held_rms,
                    "{slug} pitch {pitch} too quiet: held_rms={held_rms:.5}"
                );
                if pitch == 60 {
                    assert!(held_rms < 0.65, "{slug} C4 too hot: held_rms={held_rms:.5}");
                }
            }
        }
    }

    #[test]
    fn new_factory_presets_render_at_44100_hz() {
        use crate::{SynthNote, render_notes};

        for slug in [
            "congregation",
            "unoffensive",
            "gremlins",
            "plucky-loop",
            "sync-up",
            "wah-sync",
            "restrain-order",
            "random-cue",
            "space-birdies",
            "seventies-sci-fi",
            "gasping",
            "ringleader",
            "droid-riser",
            "seismic-sub",
            "talking-growl",
            "triplet-wub",
            "tearout-screech",
            "supersaw-anthem",
            "rolling-trance-bass",
            "euphoria-pluck",
            "trance-gate-pad",
            "snes-hero-oboe",
            "brr-crystal-harp",
            "spc-velvet-strings",
            "dkc-slap-bass",
            "tape-warble-ep",
            "rainy-nylon-guitar",
            "vinyl-haze-pad",
            "mellow-fretless-bass",
            "muted-jazz-horn",
        ] {
            let mut patch = preset(slug).unwrap();
            patch.sample_rate = 44_100;
            patch.validate().unwrap();
            let notes = [SynthNote {
                start_seconds: 0.0,
                duration_seconds: 0.5,
                pitch: 60,
                velocity: 110,
            }];
            let sound = render_notes(&patch, &notes).unwrap();
            assert_eq!(sound.sample_rate, 44_100);
            assert!(!sound.samples.is_empty());
            assert!(
                sound
                    .samples
                    .iter()
                    .all(|sample| sample.is_finite() && sample.abs() <= 1.0),
                "{slug} produced invalid samples at 44.1 kHz"
            );
            assert!(
                sound.samples.iter().any(|sample| *sample != 0.0),
                "{slug} rendered silence at 44.1 kHz"
            );
        }
    }

    #[test]
    fn droid_riser_default_duration_completes_upward_filter_sweep() {
        use crate::{SynthNote, render_notes};

        let patch = preset("droid-riser").unwrap();
        let filter_attack_seconds = patch.filter_envelope.as_ref().unwrap().attack_seconds;
        assert!(
            patch.duration_seconds >= filter_attack_seconds,
            "droid-riser duration_seconds ({}) is shorter than filter attack ({filter_attack_seconds})",
            patch.duration_seconds
        );
        let notes = [SynthNote {
            start_seconds: 0.0,
            duration_seconds: f64::from(patch.duration_seconds),
            pitch: 60,
            velocity: 100,
        }];
        let sound = render_notes(&patch, &notes).unwrap();
        assert!(
            sound
                .samples
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0),
            "droid-riser produced non-finite or out-of-range samples at default duration"
        );
        let high_frequency_ratio = |start_frame: usize, end_frame: usize| {
            let window = &sound.samples[start_frame..end_frame];
            let difference_energy: f64 = window
                .windows(2)
                .map(|pair| {
                    let delta = f64::from(pair[1]) - f64::from(pair[0]);
                    delta * delta
                })
                .sum();
            let total_energy: f64 = window
                .iter()
                .map(|sample| {
                    let value = f64::from(*sample);
                    value * value
                })
                .sum();
            difference_energy / total_energy
        };
        let sample_rate = patch.sample_rate as usize;
        // Compare two full 1-beat SawUp LFO cycles at default 120 BPM (0.5 s each).
        let early_ratio = high_frequency_ratio(0, sample_rate / 2);
        let late_ratio = high_frequency_ratio(sample_rate * 3 / 2, sample_rate * 2);
        assert!(
            late_ratio > early_ratio * 2.5,
            "droid-riser filter sweep did not brighten substantially: early={early_ratio:.5}, late={late_ratio:.5}"
        );
    }

    #[test]
    fn gremlins_lfo_follows_non_default_project_tempos() {
        use crate::{SynthNote, SynthTempoChange, render_notes_with_tempo};

        let mut patch = preset("gremlins").unwrap();
        patch.delay = None;
        let notes = [SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.5,
            pitch: 60,
            velocity: 110,
        }];
        let render_at = |bpm| {
            render_notes_with_tempo(
                &patch,
                &notes,
                &[SynthTempoChange {
                    time_seconds: 0.0,
                    bpm,
                }],
            )
            .unwrap()
            .samples
        };
        assert_ne!(render_at(90.0), render_at(180.0));
    }

    #[test]
    fn new_factory_delays_avoid_chromatic_level_and_pan_spikes() {
        use crate::{MonoTrack, StereoSound, SynthNote, mix_stereo, render_notes_dry};

        fn render(patch: &crate::Patch, notes: &[SynthNote]) -> StereoSound {
            let sound = render_notes_dry(patch, notes).unwrap();
            mix_stereo(
                &[MonoTrack {
                    sound: &sound,
                    gain: 1.0,
                    pan: 0.0,
                    waveshaper: patch.waveshaper.as_ref(),
                    delay: patch.delay.as_ref(),
                    controllers: &[],
                    automation: &[],
                    inserts: &[],
                    send_gains: [0.0; crate::SEND_COUNT],
                    dc_block: patch.uses_output_dc_block(),
                }],
                1.0,
            )
            .unwrap()
        }

        fn rms(sound: &StereoSound, start: usize, end: usize) -> f32 {
            let sum = sound.left[start..end]
                .iter()
                .chain(&sound.right[start..end])
                .map(|sample| sample * sample)
                .sum::<f32>();
            (sum / ((end - start) * 2) as f32).sqrt()
        }

        let notes: Vec<SynthNote> = (60..=75)
            .enumerate()
            .map(|(index, pitch)| SynthNote {
                start_seconds: index as f64 * 10.0,
                duration_seconds: 2.0,
                pitch,
                velocity: 110,
            })
            .collect();
        for (slug, maximum_change_db, maximum_balance_db, maximum_peak) in [
            ("gremlins", 2.0, 3.0, 0.25),
            ("plucky-loop", 1.0, 1.5, 0.60),
            ("random-cue", 2.0, 2.0, 0.95),
            ("ringleader", 2.0, 3.0, 0.95),
        ] {
            let patch = preset(slug).unwrap();
            let mut dry_patch = patch.clone();
            dry_patch.delay = None;
            let wet = render(&patch, &notes);
            let dry = render(&dry_patch, &notes);
            for (index, pitch) in (60..=75).enumerate() {
                let note_start = index * patch.sample_rate as usize * 10;
                let held_start = note_start + patch.sample_rate as usize / 2;
                let held_end = held_start + patch.sample_rate as usize;
                let wet_rms = rms(&wet, held_start, held_end);
                let dry_rms = rms(&dry, held_start, held_end);
                let change_db = 20.0 * (wet_rms / dry_rms).log10();
                assert!(
                    change_db.abs() <= maximum_change_db,
                    "{slug} pitch {pitch} changed by {change_db:.2} dB"
                );
                let left_rms = (wet.left[held_start..held_end]
                    .iter()
                    .map(|sample| sample * sample)
                    .sum::<f32>()
                    / (held_end - held_start) as f32)
                    .sqrt();
                let right_rms = (wet.right[held_start..held_end]
                    .iter()
                    .map(|sample| sample * sample)
                    .sum::<f32>()
                    / (held_end - held_start) as f32)
                    .sqrt();
                let balance_db = 20.0 * (left_rms / right_rms).log10();
                assert!(
                    balance_db.abs() <= maximum_balance_db,
                    "{slug} pitch {pitch} panned by {balance_db:.2} dB"
                );
                let tail_end = (note_start + patch.sample_rate as usize * 9).min(wet.left.len());
                let peak = wet.left[note_start..tail_end]
                    .iter()
                    .chain(&wet.right[note_start..tail_end])
                    .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
                assert!(
                    peak <= maximum_peak,
                    "{slug} pitch {pitch} peaked at {peak:.3}"
                );
            }
        }
    }

    #[test]
    fn preset_sources_contain_no_external_reference_paths() {
        let source_forbidden = [
            concat!(".", "wine"),
            concat!("Program", "Data"),
            concat!("/", "home", "/"),
            concat!(".", "bnk"),
        ];
        for source in [
            include_str!("presets.rs"),
            include_str!("presets/keys.rs"),
            include_str!("presets/pads.rs"),
            include_str!("presets/leads.rs"),
            include_str!("presets/basses.rs"),
            include_str!("presets/experimental.rs"),
        ] {
            for needle in source_forbidden {
                assert!(
                    !source.contains(needle),
                    "preset source unexpectedly contains {needle}"
                );
            }
        }
        let json_forbidden = [
            source_forbidden[0],
            source_forbidden[1],
            source_forbidden[2],
            source_forbidden[3],
            concat!(".", "wav"),
        ];
        for slug in PRESET_NAMES {
            let json = preset(slug).unwrap().to_json_pretty().unwrap();
            for needle in json_forbidden {
                assert!(
                    !json.contains(needle),
                    "serialized preset {slug} unexpectedly contains {needle}"
                );
            }
        }
    }

    #[test]
    fn curated_factory_presets_support_performance_patchbay_and_corners() {
        use crate::{PerformanceSource, SynthNote, performance, render_notes};

        for slug in CURATED_FACTORY_SLUGS {
            let patch = preset(slug).unwrap();
            assert!(
                patch.performance.is_some(),
                "{slug} missing performance patchbay"
            );
            let routes = patch.effective_performance_routes();
            assert!(
                routes
                    .iter()
                    .all(|route| route.destination.is_active_for(&patch)),
                "{slug} contains inactive performance route"
            );
            for extreme in [0.0_f32, 1.0_f32] {
                let corner = [extreme; 5];
                let applied = performance::apply_to_patch(&patch, corner);
                applied.validate().unwrap();
            }

            let notes = [SynthNote {
                start_seconds: 0.0,
                duration_seconds: 0.25,
                pitch: 60,
                velocity: 100,
            }];
            let baseline = render_notes(&patch, &notes).unwrap();
            for (axis_name, values) in [
                ("XY1", [1.0, 0.9, 0.5, 0.5, 0.5]),
                ("XY2", [0.5, 0.5, 1.0, 0.9, 0.5]),
            ] {
                let low_values = if axis_name == "XY1" {
                    [0.0, 0.1, 0.5, 0.5, 0.5]
                } else {
                    [0.5, 0.5, 0.0, 0.1, 0.5]
                };
                let high_patch = performance::apply_to_patch(&patch, values);
                let low_patch = performance::apply_to_patch(&patch, low_values);
                let audio_differs = render_notes(&high_patch, &notes).unwrap().samples
                    != render_notes(&low_patch, &notes).unwrap().samples;
                let send_differs = performance::send_gain_deltas(&patch, values)
                    != performance::send_gain_deltas(&patch, low_values);
                assert!(
                    audio_differs || send_differs,
                    "{slug} {axis_name} produced no audible or send change"
                );
            }
            let knob_high = [0.5, 0.5, 0.5, 0.5, 1.0];
            let knob_low = [0.5, 0.5, 0.5, 0.5, 0.0];
            assert!(
                routes
                    .iter()
                    .any(|route| route.source == PerformanceSource::Knob),
                "{slug} missing Knob route"
            );
            let knob_audio = render_notes(&performance::apply_to_patch(&patch, knob_high), &notes)
                .unwrap()
                .samples
                != render_notes(&performance::apply_to_patch(&patch, knob_low), &notes)
                    .unwrap()
                    .samples;
            let knob_send = performance::send_gain_deltas(&patch, knob_high)
                != performance::send_gain_deltas(&patch, knob_low);
            assert!(
                knob_audio || knob_send,
                "{slug} Knob produced no audio or send change"
            );
            assert!(baseline.samples.iter().all(|s| s.is_finite()));
        }
    }
}
