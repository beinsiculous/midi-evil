//! Built-in deterministic drum-kit registry and family submodules.

mod acoustic;
mod analog;
mod breaks;
mod classic;
mod console;
mod dsp;
mod electronic;
mod experimental;

pub use acoustic::{acoustic_room_kit, percussion_kit};
pub use analog::{analog_808_kit, analog_909_kit};
pub use breaks::{breakbeat_kit, lofi_chillhop_kit, lofi_dust_kit};
pub use classic::{chiptune_kit, maxwell_kit};
pub use console::snes_16bit_kit;
pub use electronic::{arcade_fm_kit, dubstep_kit, synthwave_kit, trance_kit};
pub use experimental::{glitch_kit, industrial_kit};

use crate::{DrumKit, Error};

/// Append-only canonical list of built-in drum-kit slugs.
/// Existing indices must remain fixed so projects, probes, and browser order stay stable.
pub const KIT_PRESET_NAMES: &[&str] = &[
    "maxwell",
    "chiptune",
    "breakbeat",
    "analog-808",
    "analog-909",
    "acoustic-room",
    "synthwave",
    "industrial",
    "lofi-dust",
    "arcade-fm",
    "percussion",
    "glitch",
    "dubstep",
    "trance",
    "snes-16bit",
    "lofi-chillhop",
];

/// Short Sound Browser label for an exact lowercase built-in kit slug.
/// This performs no synthesis so discovery and membership checks stay free.
pub fn kit_preset_label(slug: &str) -> Option<&'static str> {
    match slug {
        "maxwell" => Some("Maxwell"),
        "chiptune" => Some("Chiptune"),
        "breakbeat" => Some("Breakbeat"),
        "analog-808" => Some("Sub 808"),
        "analog-909" => Some("Punch 909"),
        "acoustic-room" => Some("Studio Room"),
        "synthwave" => Some("Neon 80s"),
        "industrial" => Some("Foundry"),
        "lofi-dust" => Some("Lo-Fi Dust"),
        "arcade-fm" => Some("Arcade FM"),
        "percussion" => Some("Percussion"),
        "glitch" => Some("Micro Glitch"),
        "dubstep" => Some("Half-Time Dub"),
        "trance" => Some("Uplifting Trance"),
        "snes-16bit" => Some("16-Bit Console"),
        "lofi-chillhop" => Some("Chillhop Tape"),
        _ => None,
    }
}

/// Build the drum kit for an exact lowercase built-in slug.
/// Matching is case-sensitive so capitalized names still resolve as external kit files.
pub fn kit_preset(slug: &str) -> Result<DrumKit, Error> {
    match slug {
        "maxwell" => maxwell_kit(),
        "chiptune" => chiptune_kit(),
        "breakbeat" => breakbeat_kit(),
        "analog-808" => analog_808_kit(),
        "analog-909" => analog_909_kit(),
        "acoustic-room" => acoustic_room_kit(),
        "synthwave" => synthwave_kit(),
        "industrial" => industrial_kit(),
        "lofi-dust" => lofi_dust_kit(),
        "arcade-fm" => arcade_fm_kit(),
        "percussion" => percussion_kit(),
        "glitch" => glitch_kit(),
        "dubstep" => dubstep_kit(),
        "trance" => trance_kit(),
        "snes-16bit" => snes_16bit_kit(),
        "lofi-chillhop" => lofi_chillhop_kit(),
        _ => Err(Error::UnknownPreset(slug.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::path::Path;

    use crate::{DrumKit, KitHit, PAD_COUNT, SampleDirection, render_kit};

    const AUDITION_SAMPLE_RATE: u32 = 48_000;
    const BANK_SAMPLE_BUDGET: usize = 800_000;

    fn sample_rms(samples: &[f32]) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }
        let energy = samples.iter().map(|sample| sample * sample).sum::<f32>();
        (energy / samples.len() as f32).sqrt()
    }

    fn zero_crossing_rate(samples: &[f32]) -> f32 {
        if samples.len() < 2 {
            return 0.0;
        }
        let crossings = samples
            .windows(2)
            .filter(|pair| (pair[0] >= 0.0) != (pair[1] >= 0.0))
            .count();
        crossings as f32 / (samples.len() - 1) as f32
    }

    fn energy_centroid_seconds(samples: &[f32], sample_rate: u32) -> f32 {
        let mut weighted_sum = 0.0_f64;
        let mut total_energy = 0.0_f64;
        for (frame_index, &sample) in samples.iter().enumerate() {
            let energy = f64::from(sample) * f64::from(sample);
            weighted_sum += energy * frame_index as f64;
            total_energy += energy;
        }
        if total_energy == 0.0 {
            return 0.0;
        }
        (weighted_sum / total_energy / f64::from(sample_rate)) as f32
    }

    #[test]
    fn registry_is_append_only_exact_lowercase_and_free_of_external_references() {
        assert_eq!(KIT_PRESET_NAMES.len(), 16);
        assert_eq!(KIT_PRESET_NAMES[0], "maxwell");
        assert_eq!(KIT_PRESET_NAMES[1], "chiptune");
        assert_eq!(kit_preset_label("maxwell"), Some("Maxwell"));
        assert_eq!(kit_preset_label("chiptune"), Some("Chiptune"));

        for invalid in [
            "Maxwell",
            "Chiptune",
            "Breakbeat",
            "Analog-808",
            "unknown",
            "",
        ] {
            assert_eq!(kit_preset_label(invalid), None, "label for {invalid:?}");
            assert!(
                matches!(kit_preset(invalid), Err(Error::UnknownPreset(_))),
                "preset for {invalid:?}"
            );
        }

        let mut seen_slugs = HashSet::new();
        let mut seen_labels = HashSet::new();
        let source_forbidden = [
            concat!(".", "wine"),
            concat!("Program", "Data"),
            concat!("TRG ", "Banks"),
            concat!("/", "home", "/"),
            concat!("/", "Users", "/"),
            concat!("Package", ".trg"),
        ];
        for source in [
            include_str!("presets.rs"),
            include_str!("presets/dsp.rs"),
            include_str!("presets/classic.rs"),
            include_str!("presets/console.rs"),
            include_str!("presets/breaks.rs"),
            include_str!("presets/analog.rs"),
            include_str!("presets/acoustic.rs"),
            include_str!("presets/electronic.rs"),
            include_str!("presets/experimental.rs"),
        ] {
            for needle in source_forbidden {
                assert!(!source.contains(needle), "preset source contains {needle}");
            }
        }

        for &slug in KIT_PRESET_NAMES {
            assert!(seen_slugs.insert(slug), "duplicate slug {slug}");
            assert!(
                !slug.is_empty()
                    && slug.bytes().all(|byte| byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || byte == b'-'),
                "invalid slug {slug}"
            );
            let label = kit_preset_label(slug).expect("label for registered slug");
            assert!(!label.trim().is_empty());
            assert!(seen_labels.insert(label), "duplicate label {label}");

            let first = kit_preset(slug).unwrap();
            let second = kit_preset(slug).unwrap();
            assert_eq!(first, second, "{slug} must be deterministic");
            first.validate().unwrap();
            let json = first.to_json().unwrap();
            assert_eq!(
                DrumKit::from_json(&json).unwrap(),
                first,
                "{slug} JSON round-trip"
            );
            assert_eq!(
                DrumKit::from_bytes_within(json.as_bytes(), first.sample_count()).unwrap(),
                first,
                "{slug} counted byte round-trip"
            );
            assert!(
                first.sample_count() <= BANK_SAMPLE_BUDGET,
                "{slug} has {} samples",
                first.sample_count()
            );
            assert!(
                !json.contains(concat!(".", "wav")),
                "{slug} references a WAV"
            );
            for needle in source_forbidden {
                assert!(!json.contains(needle), "{slug} JSON contains {needle}");
            }

            let mut pad_names = HashSet::new();
            for (slot, maybe_pad) in first.pads.iter().enumerate() {
                let pad = maybe_pad
                    .as_ref()
                    .unwrap_or_else(|| panic!("{slug} pad {slot} is empty"));
                assert!(!pad.muted, "{slug} pad {slot} is muted");
                assert!(!pad.voice.loop_enabled, "{slug} pad {slot} loops");
                assert!(pad.gate_seconds.is_none(), "{slug} pad {slot} has gate");
                assert!(
                    !pad.voice.name.trim().is_empty(),
                    "{slug} pad {slot} unnamed"
                );
                assert!(
                    pad_names.insert(pad.voice.name.clone()),
                    "{slug} duplicate pad name {}",
                    pad.voice.name
                );

                let duration_seconds =
                    pad.voice.samples.len() as f32 / pad.voice.sample_rate as f32;
                assert!(
                    (0.030..=1.45).contains(&duration_seconds),
                    "{slug} pad {slot} ({}) duration {duration_seconds:.3}s out of bounds",
                    pad.voice.name
                );

                let all_samples = pad.voice.samples.iter().chain(
                    pad.voice
                        .right_samples
                        .iter()
                        .flat_map(|right| right.iter()),
                );
                let mut peak = 0.0_f32;
                let mut sum = 0.0_f64;
                let mut count = 0_usize;
                for &sample in all_samples {
                    assert!(
                        sample.is_finite() && (-1.0..=1.0).contains(&sample),
                        "{slug} pad {slot} sample out of bounds: {sample}"
                    );
                    peak = peak.max(sample.abs());
                    sum += f64::from(sample);
                    count += 1;
                }
                let rms = sample_rms(&pad.voice.samples);
                let mean = (sum / count as f64).abs();
                assert!(peak >= 0.15, "{slug} pad {slot} peak too quiet: {peak}");
                assert!(rms >= 0.008, "{slug} pad {slot} rms too quiet: {rms}");
                let dc_limit = if slug == "maxwell" {
                    0.30
                } else if slug == "chiptune" {
                    0.02
                } else {
                    0.005
                };
                assert!(mean < dc_limit, "{slug} pad {slot} DC offset {mean}");
            }

            if slug != "maxwell" {
                assert_eq!(
                    first.pads[2].as_ref().unwrap().choke_group,
                    1,
                    "{slug} slot 2"
                );
                assert_eq!(
                    first.pads[3].as_ref().unwrap().choke_group,
                    1,
                    "{slug} slot 3"
                );
            }
        }

        let acoustic = kit_preset("acoustic-room").unwrap();
        assert_eq!(acoustic.pads[12].as_ref().unwrap().choke_group, 1);
        assert!(acoustic.buses.iter().any(|bus| bus.filter.is_some()));
        assert!(
            acoustic
                .pads
                .iter()
                .flatten()
                .any(|pad| pad.voice.filter.is_some()
                    && pad.bus_sends.iter().any(|&send| send > 0.0))
        );

        let percussion = kit_preset("percussion").unwrap();
        assert_eq!(percussion.pads[14].as_ref().unwrap().choke_group, 2);
        assert_eq!(percussion.pads[15].as_ref().unwrap().choke_group, 2);

        let industrial = kit_preset("industrial").unwrap();
        assert!(
            industrial
                .pads
                .iter()
                .flatten()
                .any(|pad| pad.voice.direction == SampleDirection::Reverse)
        );
        let glitch = kit_preset("glitch").unwrap();
        assert!(
            glitch
                .pads
                .iter()
                .flatten()
                .any(|pad| pad.voice.direction == SampleDirection::Reverse)
        );
        assert!(glitch.pads[12].as_ref().unwrap().voice.is_stereo());
        assert!(glitch.pads[15].as_ref().unwrap().voice.is_stereo());
        assert!(
            kit_preset("analog-909").unwrap().pads[15]
                .as_ref()
                .unwrap()
                .voice
                .is_stereo()
        );

        let breakbeat = kit_preset("breakbeat").unwrap();
        let kick = &breakbeat.pads[0].as_ref().unwrap().voice;
        let early_end = (0.035 * kick.sample_rate as f32) as usize;
        let late_start = (0.100 * kick.sample_rate as f32) as usize;
        let late_end = ((0.160 * kick.sample_rate as f32) as usize).min(kick.samples.len());
        let early_rms = sample_rms(&kick.samples[..early_end]);
        let late_rms = sample_rms(&kick.samples[late_start..late_end]);
        assert!(
            early_rms > late_rms * 2.5,
            "breakbeat kick should punch immediately: early={early_rms:.4}, late={late_rms:.4}"
        );
    }

    #[test]
    fn all_factory_kits_and_pads_are_pairwise_distinct() {
        let kits = KIT_PRESET_NAMES
            .iter()
            .map(|&slug| (slug, kit_preset(slug).unwrap()))
            .collect::<Vec<_>>();

        let mut seen_buffers = HashSet::new();
        for (slug, kit) in &kits {
            for (slot, pad) in kit.pads.iter().flatten().enumerate() {
                let bytes = pad
                    .voice
                    .samples
                    .iter()
                    .flat_map(|sample| sample.to_bits().to_le_bytes())
                    .collect::<Vec<_>>();
                assert!(
                    seen_buffers.insert(bytes),
                    "duplicate audio buffer found at {slug} pad {slot}"
                );
            }
        }

        let core_slots = [0_usize, 1, 2, 3, 4, 15];
        let profiles = kits
            .iter()
            .map(|(slug, kit)| {
                let mut zero_crossing_sum = 0.0_f32;
                let mut centroid_sum = 0.0_f32;
                let mut duration_sum = 0.0_f32;
                let mut stereo_count = 0.0_f32;
                for &slot in &core_slots {
                    let voice = &kit.pads[slot].as_ref().unwrap().voice;
                    zero_crossing_sum += zero_crossing_rate(&voice.samples);
                    centroid_sum += energy_centroid_seconds(&voice.samples, voice.sample_rate);
                    duration_sum += voice.samples.len() as f32 / voice.sample_rate as f32;
                    if voice.is_stereo() {
                        stereo_count += 1.0;
                    }
                }
                let divisor = core_slots.len() as f32;
                (
                    *slug,
                    [
                        zero_crossing_sum / divisor,
                        centroid_sum / divisor,
                        duration_sum / divisor,
                        stereo_count / divisor,
                    ],
                )
            })
            .collect::<Vec<_>>();

        for first_index in 0..profiles.len() {
            for second_index in (first_index + 1)..profiles.len() {
                let (first_slug, first_profile) = profiles[first_index];
                let (second_slug, second_profile) = profiles[second_index];
                let distance = first_profile
                    .iter()
                    .zip(&second_profile)
                    .map(|(left, right)| (left - right).abs())
                    .sum::<f32>();
                assert!(
                    distance > 0.02,
                    "kits {first_slug} and {second_slug} profiles are too similar: {distance:.4}"
                );
            }
        }
    }

    fn slugify_pad_name(name: &str) -> String {
        let mut out = String::new();
        let mut last_dash = false;
        for character in name.chars() {
            if character.is_ascii_alphanumeric() {
                out.push(character.to_ascii_lowercase());
                last_dash = false;
            } else if !last_dash && !out.is_empty() {
                out.push('-');
                last_dash = true;
            }
        }
        out.trim_end_matches('-').to_owned()
    }

    fn demo_tempo_bpm(slug: &str) -> f64 {
        match slug {
            "breakbeat" => 172.0,
            "lofi-dust" => 84.0,
            "synthwave" => 104.0,
            "percussion" => 116.0,
            "analog-808" => 126.0,
            "analog-909" => 132.0,
            "industrial" => 128.0,
            "glitch" => 138.0,
            "arcade-fm" => 145.0,
            "acoustic-room" => 112.0,
            "dubstep" => 140.0,
            "trance" => 138.0,
            "snes-16bit" => 124.0,
            "lofi-chillhop" => 82.0,
            _ => 120.0,
        }
    }

    fn demo_hits(slug: &str) -> Vec<KitHit> {
        let step_seconds = 60.0 / demo_tempo_bpm(slug) / 4.0;
        let mut hits = Vec::new();
        let mut push = |pad_index: usize, step: usize, velocity: u8| {
            hits.push(KitHit {
                pad_index,
                start_seconds: step as f64 * step_seconds,
                duration_seconds: None,
                velocity,
            });
        };

        // Bar 1: groove establishing primary kick, snare, closed/open hats, and percussion.
        match slug {
            "breakbeat" => {
                for step in [0, 10, 16, 26] {
                    push(0, step, 122);
                }
                for step in [4, 12, 20, 28] {
                    push(1, step, 118);
                }
                for step in [7, 9, 15, 23, 25] {
                    push(7, step, 68);
                }
                for step in [0, 2, 4, 6, 8, 12, 16, 18, 20, 22, 24] {
                    push(2, step, if step % 4 == 0 { 96 } else { 72 });
                }
                for step in [14, 30] {
                    push(3, step, 96);
                }
                push(15, 0, 92);
                push(12, 16, 110);
                push(13, 6, 94);
                push(10, 2, 80);
                push(10, 10, 80);
                push(11, 18, 76);
                push(9, 22, 84);
                push(8, 24, 92);
                push(14, 29, 104);
                push(14, 30, 112);
                push(6, 27, 100);
                push(5, 28, 104);
                push(4, 31, 110);
            }
            "dubstep" => {
                for step in [0, 15, 16, 26] {
                    push(0, step, 124);
                }
                for step in [8, 24] {
                    push(1, step, 122);
                    push(11, step, 102);
                }
                for step in [2, 6, 10, 14, 18, 22] {
                    push(2, step, if step % 4 == 2 { 90 } else { 70 });
                }
                for step in [12, 28] {
                    push(3, step, 92);
                }
                push(15, 0, 94);
                push(12, 0, 104);
                push(8, 4, 88);
                push(9, 16, 86);
                push(10, 11, 78);
                push(13, 20, 92);
                push(14, 21, 90);
                push(7, 29, 104);
                push(7, 30, 112);
                push(6, 27, 98);
                push(5, 29, 102);
                push(4, 31, 110);
            }
            "trance" => {
                for step in [0, 4, 8, 12, 16, 20, 24, 28] {
                    push(0, step, 122);
                }
                for step in [4, 12, 20, 28] {
                    push(1, step, 118);
                    push(7, step, 96);
                }
                for step in [
                    0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15, 16, 17, 19, 20, 21, 23, 24, 25,
                ] {
                    push(2, step, if step % 4 == 3 { 84 } else { 62 });
                }
                for step in [2, 6, 10, 14, 18, 22, 26] {
                    push(3, step, 98);
                }
                for step in [1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23] {
                    push(10, step, if step % 4 == 2 { 80 } else { 68 });
                }
                for step in [0, 4, 8, 12, 16, 20, 24] {
                    push(9, step, 74);
                }
                push(15, 0, 92);
                push(12, 0, 96);
                push(11, 6, 78);
                push(11, 14, 82);
                push(13, 10, 86);
                push(13, 22, 88);
                push(14, 24, 92);
                push(6, 27, 96);
                push(5, 29, 102);
                push(4, 31, 108);
                push(8, 28, 92);
                push(8, 29, 98);
                push(8, 30, 104);
                push(8, 31, 112);
            }
            "snes-16bit" => {
                for step in [0, 6, 8, 16, 22, 24] {
                    push(0, step, 120);
                }
                for step in [4, 12, 20, 28] {
                    push(1, step, 118);
                }
                for step in [0, 2, 4, 6, 8, 10, 12, 16, 18, 20, 22, 24] {
                    push(2, step, if step % 4 == 2 { 86 } else { 64 });
                }
                push(3, 14, 92);
                push(3, 26, 94);
                push(15, 0, 90);
                push(9, 8, 78);
                push(10, 2, 72);
                push(10, 10, 74);
                push(10, 18, 72);
                push(11, 12, 80);
                push(11, 20, 82);
                push(8, 14, 84);
                push(12, 0, 92);
                push(12, 16, 94);
                push(13, 3, 92);
                push(13, 11, 94);
                push(13, 19, 96);
                push(14, 6, 86);
                push(14, 22, 88);
                push(7, 25, 90);
                push(7, 26, 98);
                push(7, 27, 106);
                push(6, 29, 100);
                push(5, 30, 106);
                push(4, 31, 112);
            }
            "lofi-chillhop" => {
                for step in [0, 7, 10, 16, 23, 26] {
                    push(0, step, 116);
                }
                for step in [4, 12, 20, 28] {
                    push(1, step, 112);
                    push(11, step, 84);
                }
                for step in [0, 2, 6, 8, 10, 14, 16, 18, 22, 24, 26] {
                    push(2, step, if step % 4 == 2 { 84 } else { 64 });
                }
                push(3, 14, 88);
                push(3, 30, 86);
                push(12, 0, 68);
                push(12, 16, 66);
                push(13, 0, 86);
                push(13, 18, 82);
                push(15, 0, 78);
                push(8, 4, 78);
                push(8, 20, 76);
                push(7, 7, 68);
                push(7, 15, 72);
                push(9, 8, 70);
                push(9, 24, 72);
                push(10, 3, 64);
                push(10, 11, 66);
                push(10, 19, 64);
                push(14, 14, 78);
                push(6, 27, 88);
                push(5, 29, 92);
                push(4, 31, 96);
            }
            "percussion" => {
                for step in [0, 6, 12, 16, 22] {
                    push(0, step, 116);
                }
                for step in [4, 10, 20, 26] {
                    push(1, step, 110);
                }
                for step in [0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26] {
                    push(2, step, if step % 4 == 0 { 92 } else { 64 });
                }
                push(3, 15, 96);
                push(3, 27, 94);
                push(4, 18, 104);
                push(5, 19, 100);
                push(6, 24, 102);
                push(7, 25, 108);
                push(8, 0, 102);
                push(8, 3, 98);
                push(8, 6, 100);
                push(8, 10, 96);
                push(8, 12, 102);
                push(9, 16, 92);
                push(10, 8, 92);
                push(11, 14, 94);
                push(12, 28, 102);
                push(13, 29, 98);
                push(14, 30, 96);
                push(15, 31, 108);
            }
            _ => {
                let kick_steps: &[usize] = if slug == "lofi-dust" {
                    &[0, 7, 10, 16, 23]
                } else {
                    &[0, 4, 8, 12, 16, 20, 24]
                };
                for &step in kick_steps {
                    push(0, step, 120);
                }
                for step in [4, 12, 20, 28] {
                    push(1, step, 116);
                }
                for step in [0, 2, 6, 8, 10, 14, 16, 18, 22, 24] {
                    push(2, step, if step % 4 == 2 { 94 } else { 72 });
                }
                for step in [14, 26] {
                    push(3, step, 96);
                }
                push(15, 0, 88);
                push(7, 12, 92);
                push(8, 18, 90);
                push(9, 6, 84);
                push(10, 10, 82);
                push(11, 22, 80);
                push(12, 16, 98);
                push(13, 24, 96);
                push(14, 27, 100);
                push(6, 28, 98);
                push(5, 29, 102);
                push(4, 30, 108);
                push(15, 31, 96);
            }
        }
        hits.sort_by(|left, right| left.start_seconds.total_cmp(&right.start_seconds));
        hits
    }

    #[test]
    #[ignore = "writes per-kit audition pattern WAVs and pad WAVs under target/drumkits"]
    fn write_factory_drumkit_audition_wavs() {
        use evil_synth::{RenderedSound, StereoSound};

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/drumkits");
        std::fs::create_dir_all(&root).unwrap();
        let gap_frames = (0.35 * AUDITION_SAMPLE_RATE as f64).round() as usize;
        let mut showcase_left = Vec::new();
        let mut showcase_right = Vec::new();
        let mut manifest_kits = Vec::new();

        for (index, &slug) in KIT_PRESET_NAMES.iter().enumerate() {
            let kit = kit_preset(slug).unwrap();
            let label = kit_preset_label(slug).unwrap();
            let directory = root.join(format!("{index:02}-{slug}"));
            let pads_directory = directory.join("pads");
            std::fs::create_dir_all(&pads_directory).unwrap();
            std::fs::write(directory.join("kit.evilkit"), kit.to_json().unwrap()).unwrap();

            let mut pad_entries = Vec::new();
            for (slot, pad) in kit.pads.iter().flatten().enumerate() {
                let file_name = format!("pad-{slot:02}-{}.wav", slugify_pad_name(&pad.voice.name));
                let path = pads_directory.join(&file_name);
                if let Some(right) = &pad.voice.right_samples {
                    StereoSound {
                        left: pad.voice.samples.to_vec(),
                        right: right.to_vec(),
                        sample_rate: pad.voice.sample_rate,
                    }
                    .write_wav(&path)
                    .unwrap();
                } else {
                    RenderedSound {
                        samples: pad.voice.samples.to_vec(),
                        sample_rate: pad.voice.sample_rate,
                    }
                    .write_wav(&path)
                    .unwrap();
                }
                pad_entries.push(serde_json::json!({
                    "slot": slot,
                    "name": pad.voice.name,
                    "file": file_name,
                    "frames": pad.voice.samples.len(),
                    "sample_rate": pad.voice.sample_rate,
                    "stereo": pad.voice.is_stereo(),
                    "pan": pad.pan,
                    "choke_group": pad.choke_group,
                }));
            }

            let hits = demo_hits(slug);
            let covered_pads = hits
                .iter()
                .map(|hit| hit.pad_index)
                .collect::<HashSet<_>>()
                .len();
            assert_eq!(covered_pads, PAD_COUNT, "{slug} demo must hit all 16 pads");

            let demo = render_kit(&kit, &hits, AUDITION_SAMPLE_RATE).unwrap();
            let unclipped_peak = demo
                .left
                .iter()
                .chain(&demo.right)
                .fold(0.0_f32, |maximum, &sample| maximum.max(sample.abs()));
            let scale = (0.94 / unclipped_peak.max(1e-6)).min(1.0);
            let scaled = StereoSound {
                left: demo.left.iter().map(|sample| sample * scale).collect(),
                right: demo.right.iter().map(|sample| sample * scale).collect(),
                sample_rate: AUDITION_SAMPLE_RATE,
            };
            scaled.write_wav(directory.join("demo.wav")).unwrap();

            let start_seconds = showcase_left.len() as f64 / f64::from(AUDITION_SAMPLE_RATE);
            showcase_left.extend_from_slice(&scaled.left);
            showcase_right.extend_from_slice(&scaled.right);
            let end_seconds = showcase_left.len() as f64 / f64::from(AUDITION_SAMPLE_RATE);
            showcase_left.resize(showcase_left.len() + gap_frames, 0.0);
            showcase_right.resize(showcase_right.len() + gap_frames, 0.0);

            let left_rms = sample_rms(&scaled.left);
            let right_rms = sample_rms(&scaled.right);
            manifest_kits.push(serde_json::json!({
                "index": index,
                "slug": slug,
                "label": label,
                "kit_name": kit.name,
                "tempo_bpm": demo_tempo_bpm(slug),
                "sample_count": kit.sample_count(),
                "unclipped_peak": unclipped_peak,
                "scale_applied": scale,
                "demo_rms": (left_rms + right_rms) * 0.5,
                "showcase_start_seconds": start_seconds,
                "showcase_end_seconds": end_seconds,
                "pads": pad_entries,
            }));
        }

        let showcase = StereoSound {
            left: showcase_left,
            right: showcase_right,
            sample_rate: AUDITION_SAMPLE_RATE,
        };
        showcase
            .write_wav(root.join("all-kits-showcase.wav"))
            .unwrap();
        let manifest = serde_json::json!({
            "schema": "midi-evil-factory-drumkits-audition-v1",
            "sample_rate": AUDITION_SAMPLE_RATE,
            "kit_count": KIT_PRESET_NAMES.len(),
            "showcase_file": "all-kits-showcase.wav",
            "showcase_duration_seconds": showcase.left.len() as f64 / f64::from(AUDITION_SAMPLE_RATE),
            "kits": manifest_kits,
        });
        std::fs::write(
            root.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
    }
}
