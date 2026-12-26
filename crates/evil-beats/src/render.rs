use evil_synth::{RenderCancellation, StereoSound};

use crate::{
    DrumHit, DrumKit, Error, PAD_COUNT, PreparedPad,
    routing::{BusMixer, VoiceMix},
    voice::{PlaybackVoice, VOICE_LIMIT, allocate_voice},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KitHit {
    pub pad_index: usize,
    pub start_seconds: f64,
    /// An optional held-note gate. `None` uses the pad's configured gate.
    pub duration_seconds: Option<f64>,
    pub velocity: u8,
}

/// The lowest rate a kit renders at.
pub(crate) const LOWEST_SAMPLE_RATE: u32 = 8_000;

/// The longest the bus filters ring once every voice has ended.
pub(crate) const MAX_BUS_TAIL_SECONDS: u32 = 10;

/// Render a complete kit through the same voice, playback and stereo panning
/// model used by live performance.
fn append_silence(
    left: &mut Vec<f32>,
    right: &mut Vec<f32>,
    end_frame: usize,
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    cancellation.check()?;
    if end_frame > left.len() {
        left.resize(end_frame, 0.0);
        right.resize(end_frame, 0.0);
    }
    Ok(())
}

pub fn render_kit(kit: &DrumKit, hits: &[KitHit], sample_rate: u32) -> Result<StereoSound, Error> {
    render_kit_with_cancellation(kit, hits, sample_rate, &RenderCancellation::default())
}

pub fn render_kit_with_cancellation(
    kit: &DrumKit,
    hits: &[KitHit],
    sample_rate: u32,
    cancellation: &RenderCancellation,
) -> Result<StereoSound, Error> {
    cancellation.check()?;
    kit.validate()?;
    if !(LOWEST_SAMPLE_RATE..=192_000).contains(&sample_rate) {
        return Err(Error::InvalidKit(
            "render sample rate must be 8000..=192000".to_owned(),
        ));
    }
    let pads: Vec<Option<PreparedPad>> = kit
        .pads
        .iter()
        .map(|pad| pad.as_ref().map(PreparedPad::new).transpose())
        .collect::<Result<_, _>>()?;
    let mut buses = BusMixer::new(kit.buses);

    let mut scheduled: Vec<(usize, usize, PlaybackVoice)> = Vec::with_capacity(hits.len());
    let mut last_end_seconds = 0.0_f64;
    for (index, hit) in hits.iter().enumerate() {
        cancellation.check()?;
        if hit.pad_index >= PAD_COUNT {
            return Err(Error::InvalidHit(index));
        }
        DrumHit {
            start_seconds: hit.start_seconds,
            duration_seconds: hit.duration_seconds,
            velocity: hit.velocity,
        }
        .validate(index)?;
        let Some(pad) = &pads[hit.pad_index] else {
            continue;
        };
        if pad.muted {
            continue;
        }
        let voice = pad.playback(
            hit.pad_index,
            sample_rate,
            hit.velocity,
            hit.duration_seconds,
        );
        let duration = voice.duration_seconds().ok_or(Error::UngatedLoop(index))?;
        if hit.start_seconds + duration > crate::MAX_RENDER_SECONDS {
            return Err(Error::RenderTooLong);
        }
        last_end_seconds = last_end_seconds.max(hit.start_seconds + duration);
        let start_frame = (hit.start_seconds * f64::from(sample_rate)).round() as usize;
        scheduled.push((start_frame, index, voice));
    }
    scheduled.sort_by_key(|(start, index, _)| (*start, *index));

    // Room for every hit's end and the bus filters' longest ring, so the frames pushed one at a
    // time below never double the buffers.
    let ring_seconds = if kit.buses.iter().any(|bus| bus.filter.is_some()) {
        f64::from(MAX_BUS_TAIL_SECONDS)
    } else {
        0.0
    };
    let expected_frames =
        ((last_end_seconds + ring_seconds) * f64::from(sample_rate)).ceil() as usize + 2;
    let mut left = Vec::with_capacity(expected_frames);
    let mut right = Vec::with_capacity(expected_frames);
    let mut active: Vec<PlaybackVoice> = Vec::with_capacity(VOICE_LIMIT);
    let mut scheduled = scheduled.into_iter().peekable();
    let mut processed_frames = 0_usize;
    while !active.is_empty() || scheduled.peek().is_some() {
        if processed_frames.is_multiple_of(256) {
            cancellation.check()?;
        }
        active.retain(|voice| !voice.is_finished());
        if active.is_empty()
            && buses.is_quiet()
            && let Some((start, _, _)) = scheduled.peek()
            && *start > left.len()
        {
            append_silence(&mut left, &mut right, *start, cancellation)?;
        }
        let frame = left.len();
        if frame as f64 >= crate::MAX_RENDER_SECONDS * f64::from(sample_rate) {
            return Err(Error::RenderTooLong);
        }
        while scheduled
            .peek()
            .is_some_and(|(start, _, _)| *start == frame)
        {
            let (_, _, voice) = scheduled.next().unwrap();
            allocate_voice(&mut active, voice);
        }
        let mut voice_mix = VoiceMix::default();
        for voice in &mut active {
            if let Some(frame) = voice.next_frame() {
                voice_mix.add(pads[voice.slot].as_ref().unwrap(), frame);
            }
        }
        let mixed = buses.mix(voice_mix, kit.gain, sample_rate);
        left.push(mixed[0]);
        right.push(mixed[1]);
        active.retain(|voice| !voice.is_finished());
        processed_frames += 1;
    }

    let tail_limit = (MAX_BUS_TAIL_SECONDS * sample_rate) as usize;
    let mut tail_frames = 0;
    while !buses.is_quiet() && tail_frames < tail_limit {
        if tail_frames.is_multiple_of(256) {
            cancellation.check()?;
        }
        if left.len() as f64 >= crate::MAX_RENDER_SECONDS * f64::from(sample_rate) {
            return Err(Error::RenderTooLong);
        }
        let mixed = buses.mix(VoiceMix::default(), kit.gain, sample_rate);
        left.push(mixed[0]);
        right.push(mixed[1]);
        tail_frames += 1;
    }
    cancellation.check()?;
    Ok(StereoSound {
        left,
        right,
        sample_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DrumPad, KitPad};

    /// The frames past the last hit's start a render of `kit` makes, against those its tail
    /// allows, at `sample_rate`.
    fn frames_past_the_last_hit(kit: &DrumKit, sample_rate: u32) -> (usize, f64) {
        let last_start_seconds = 0.3;
        let hits: Vec<KitHit> = (0..PAD_COUNT)
            .flat_map(|pad_index| {
                [0.0, last_start_seconds].map(|start_seconds| KitHit {
                    pad_index,
                    start_seconds,
                    duration_seconds: None,
                    velocity: 127,
                })
            })
            .collect();
        let rendered = render_kit(kit, &hits, sample_rate).unwrap().left.len();
        let last_start_frame = (last_start_seconds * f64::from(sample_rate)).round() as usize;
        (
            rendered - last_start_frame,
            kit.tail_seconds() * f64::from(sample_rate),
        )
    }

    #[test]
    fn a_kits_tail_holds_its_longest_pad_and_its_bus_filters_ring() {
        let mut kit = crate::maxwell_kit().unwrap();
        let mut tuned_down = KitPad::new(DrumPad::new(vec![0.5; 4_800], 48_000));
        tuned_down.voice.tuning_semitones = -24.0;
        tuned_down.voice.envelope.release_seconds = 1.5;
        kit.pads[0] = Some(tuned_down);
        let mut gated = KitPad::new(DrumPad::new(vec![0.5; 480], 48_000));
        gated.gate_seconds = Some(0.75);
        kit.pads[1] = Some(gated);
        let mut muted = KitPad::new(DrumPad::new(vec![0.5; 480_000], 48_000));
        muted.muted = true;
        kit.pads[2] = Some(muted);
        for sample_rate in [8_000, 44_100, 192_000] {
            let (rendered, allowed) = frames_past_the_last_hit(&kit, sample_rate);
            assert!(rendered as f64 <= allowed, "{rendered} > {allowed}");
            // The tuned-down pad sounds 0.4 s at its tuning and releases for 1.5 s.
            assert!(rendered as f64 >= 1.9 * f64::from(sample_rate) - 2.0);
        }
        kit.buses[2].filter = Some(crate::DrumFilter {
            resonance: 1.0,
            ..crate::DrumFilter::default()
        });
        for pad in kit.pads.iter_mut().flatten() {
            pad.bus_sends[2] = 1.0;
        }
        for sample_rate in [8_000, 48_000] {
            let (rendered, allowed) = frames_past_the_last_hit(&kit, sample_rate);
            assert!(rendered as f64 <= allowed, "{rendered} > {allowed}");
        }
        assert!((kit.tail_seconds() - (1.9 + f64::from(MAX_BUS_TAIL_SECONDS))).abs() < 0.01);
    }

    #[test]
    fn no_factory_kits_render_runs_past_its_tail() {
        for &slug in crate::KIT_PRESET_NAMES {
            let kit = crate::kit_preset(slug).unwrap();
            let rates: &[u32] = match slug {
                "maxwell" | "chiptune" | "acoustic-room" => &[8_000, 48_000, 192_000],
                _ => &[8_000, 48_000],
            };
            for &sample_rate in rates {
                let (rendered, allowed) = frames_past_the_last_hit(&kit, sample_rate);
                assert!(
                    rendered as f64 <= allowed,
                    "{} ({slug}) at {sample_rate} Hz: {rendered} > {allowed}",
                    kit.name
                );
            }
        }
    }

    #[test]
    fn sparse_hit_silence_jump_checks_cancellation_without_changing_output() {
        let cancellation = RenderCancellation::default();
        cancellation.cancel();
        let mut left = vec![1.0];
        let mut right = vec![-1.0];
        assert!(append_silence(&mut left, &mut right, 257, &cancellation).is_err());
        assert_eq!(left, [1.0]);
        assert_eq!(right, [-1.0]);

        let mut kit = DrumKit::empty("Sparse");
        let mut pad = KitPad::new(DrumPad::new(vec![0.5, 0.5], 48_000));
        pad.voice.envelope.release_seconds = 0.0;
        kit.pads[0] = Some(pad);
        let hit = KitHit {
            pad_index: 0,
            start_seconds: 0.001,
            duration_seconds: None,
            velocity: 127,
        };
        let first = render_kit(&kit, &[hit], 48_000).unwrap();
        let second = render_kit(&kit, &[hit], 48_000).unwrap();
        assert_eq!(first.left, second.left);
        assert_eq!(first.right, second.right);
        assert!(first.left[..48].iter().all(|sample| *sample == 0.0));
        assert!(first.right[..48].iter().all(|sample| *sample == 0.0));
        assert_ne!(first.left[48], 0.0);
        assert_ne!(first.right[48], 0.0);
    }

    #[test]
    fn native_parity_sixteen_pad_portable_wav_workflow() {
        let directory = tempfile::tempdir().unwrap();
        let mut kit = DrumKit::empty("Portable audit");
        kit.gain = 0.5;
        let mut source_paths = Vec::new();
        for (index, slot) in kit.pads.iter_mut().enumerate() {
            let path = directory.path().join(format!("pad-{index}.wav"));
            let stereo = index % 2 == 1;
            let mut writer = hound::WavWriter::create(
                &path,
                hound::WavSpec {
                    channels: if stereo { 2 } else { 1 },
                    sample_rate: 48_000,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .unwrap();
            for frame in 0..96 {
                let left = (((frame * (index as i32 + 1) * 37) % 12_000) - 6_000) as i16;
                if stereo {
                    writer.write_sample(left).unwrap();
                    writer.write_sample(-left / 2).unwrap();
                } else {
                    writer.write_sample(left).unwrap();
                }
            }
            writer.finalize().unwrap();
            source_paths.push(path.clone());

            let mut voice = DrumPad::read_wav(&path).unwrap();
            assert_eq!(voice.samples.len(), 96);
            voice.tuning_semitones = index as f32 - 7.5;
            voice.gain = 0.15;
            voice.envelope.attack_seconds = 0.001;
            voice.envelope.decay_seconds = 0.01;
            voice.envelope.sustain_level = 0.6;
            voice.envelope.release_seconds = 0.01;
            let mut pad = KitPad::new(voice);
            pad.pan = -1.0 + index as f32 * 2.0 / (PAD_COUNT - 1) as f32;
            pad.gate_seconds = Some(0.04);
            *slot = Some(pad);
        }

        let kit_path = directory.path().join("portable.evilkit");
        std::fs::write(&kit_path, kit.to_json().unwrap()).unwrap();
        for path in source_paths {
            std::fs::remove_file(path).unwrap();
        }
        let moved_path = directory.path().join("moved.evilkit");
        std::fs::rename(&kit_path, &moved_path).unwrap();
        let reloaded = DrumKit::read(&moved_path).unwrap();
        assert_eq!(reloaded, kit);
        assert!(reloaded.pads.iter().all(Option::is_some));

        let hits: Vec<_> = (0..64)
            .map(|index| KitHit {
                pad_index: index % PAD_COUNT,
                start_seconds: index as f64 * 0.001,
                duration_seconds: Some(0.025),
                velocity: 40 + ((index * 3) % 88) as u8,
            })
            .collect();
        let direct = render_kit(&kit, &hits, 48_000).unwrap();
        let portable = render_kit(&reloaded, &hits, 48_000).unwrap();
        assert_eq!(portable.sample_rate, direct.sample_rate);
        assert_eq!(portable.left, direct.left);
        assert_eq!(portable.right, direct.right);
        assert!(portable.left.len() > 4_000);
        assert!(portable.left.iter().any(|sample| *sample != 0.0));
        assert!(portable.left != portable.right);
        assert!(
            portable
                .left
                .iter()
                .chain(&portable.right)
                .all(|sample| sample.is_finite())
        );
    }

    #[test]
    fn kit_render_maps_hits_to_stereo_pads_and_resamples() {
        let mut kit = DrumKit::empty("Render");
        let mut left_pad = KitPad::new(DrumPad::new(vec![0.5; 480], 48_000));
        left_pad.voice.envelope.release_seconds = 0.0;
        left_pad.pan = -1.0;
        kit.pads[0] = Some(left_pad);
        let mut right_pad = KitPad::new(DrumPad::new(vec![0.25; 240], 24_000));
        right_pad.voice.envelope.release_seconds = 0.0;
        right_pad.pan = 1.0;
        kit.pads[1] = Some(right_pad);
        let hits = [
            KitHit {
                pad_index: 0,
                start_seconds: 0.0,
                duration_seconds: None,
                velocity: 127,
            },
            KitHit {
                pad_index: 1,
                start_seconds: 0.0,
                duration_seconds: None,
                velocity: 127,
            },
            KitHit {
                pad_index: 0,
                start_seconds: 0.0,
                duration_seconds: None,
                velocity: 127,
            },
        ];
        let first = render_kit(&kit, &hits, 48_000).unwrap();
        let second = render_kit(&kit, &hits, 48_000).unwrap();
        assert_eq!(first.left, second.left);
        assert_eq!(first.right, second.right);
        assert!(first.left[0] > first.right[0]);
        assert!(first.right[0] > 0.0);
        let downsampled = render_kit(&kit, &hits, 24_000).unwrap();
        assert_eq!(downsampled.sample_rate, 24_000);
        assert!(downsampled.left.len() < first.left.len());
    }

    #[test]
    fn kit_render_honors_mute_and_rejects_unknown_pads() {
        let mut kit = DrumKit::empty("Muted");
        let mut pad = KitPad::new(DrumPad::new(vec![0.5; 10], 48_000));
        pad.muted = true;
        kit.pads[0] = Some(pad);
        let hit = KitHit {
            pad_index: 0,
            start_seconds: 0.0,
            duration_seconds: None,
            velocity: 127,
        };
        let output = render_kit(&kit, &[hit], 48_000).unwrap();
        assert!(output.left.is_empty());
        assert!(
            render_kit(
                &kit,
                &[KitHit {
                    pad_index: 16,
                    ..hit
                }],
                48_000
            )
            .is_err()
        );
    }

    #[test]
    fn choke_groups_and_the_shared_voice_limit_apply_across_pads() {
        let mut kit = DrumKit::empty("Groups");
        kit.gain = 1.0;
        for (slot, group) in [(0, 1), (1, 1), (2, 2)] {
            let mut pad = KitPad::new(DrumPad::new(vec![1.0; 64], 48_000));
            pad.voice.gain = if slot == 1 { 0.5 } else { 1.0 };
            pad.voice.envelope.release_seconds = 0.0;
            pad.pan = -1.0;
            pad.choke_group = group;
            kit.pads[slot] = Some(pad);
        }
        let hit = |pad_index, start_seconds| KitHit {
            pad_index,
            start_seconds,
            duration_seconds: None,
            velocity: 127,
        };
        let output = render_kit(
            &kit,
            &[hit(0, 0.0), hit(2, 0.0), hit(1, 2.0 / 48_000.0)],
            48_000,
        )
        .unwrap();
        let left_gain = 1.0;
        assert!((output.left[0] - 2.0 * left_gain).abs() < 1e-6);
        assert!((output.left[1] - 2.0 * left_gain).abs() < 1e-6);
        assert!((output.left[2] - 1.5 * left_gain).abs() < 1e-6);

        let mut short_tail = kit.clone();
        short_tail.pads[2] = None;
        short_tail.pads[1].as_mut().unwrap().gate_seconds = Some(4.0 / 48_000.0);
        let choked =
            render_kit(&short_tail, &[hit(0, 0.0), hit(1, 2.0 / 48_000.0)], 48_000).unwrap();
        assert_eq!(choked.left.len(), 6);

        let hits: Vec<_> = (0..VOICE_LIMIT + 1)
            .map(|index| hit(index % 2, 0.0))
            .collect();
        let limited = render_kit(&kit, &hits, 48_000).unwrap();
        // Each group-1 hit chokes its predecessor, leaving the final full-gain voice.
        assert!((limited.left[0] - left_gain).abs() < 1e-6);
        kit.pads[2].as_mut().unwrap().choke_group = 0;
        let independent: Vec<_> = (0..VOICE_LIMIT + 1).map(|_| hit(2, 0.0)).collect();
        let limited = render_kit(&kit, &independent, 48_000).unwrap();
        assert!((limited.left[0] - VOICE_LIMIT as f32 * left_gain).abs() < 1e-5);
    }

    #[test]
    fn unfiltered_sends_route_post_pad_gain_to_three_buses() {
        let mut kit = DrumKit::empty("Sends");
        kit.gain = 0.5;
        let mut pad = KitPad::new(DrumPad::new(vec![1.0], 48_000));
        pad.voice.gain = 0.8;
        pad.voice.envelope.release_seconds = 0.0;
        pad.pan = -1.0;
        pad.bus_sends = [0.5, 0.25, 0.125];
        kit.pads[0] = Some(pad);
        kit.buses[0].gain = 0.5;
        kit.buses[0].pan = -1.0;
        kit.buses[1].pan = 1.0;
        kit.buses[2].gain = 0.5;
        let output = render_kit(
            &kit,
            &[KitHit {
                pad_index: 0,
                start_seconds: 0.0,
                duration_seconds: None,
                velocity: 127,
            }],
            48_000,
        )
        .unwrap();
        let center = std::f32::consts::FRAC_PI_4.cos();
        assert_eq!(output.left.len(), 1);
        assert!((output.left[0] - (0.5 + 0.025 * center)).abs() < 1e-6);
        assert!((output.right[0] - (0.1 + 0.025 * center)).abs() < 1e-6);

        kit.buses[1].muted = true;
        let muted = render_kit(
            &kit,
            &[KitHit {
                pad_index: 0,
                start_seconds: 0.0,
                duration_seconds: None,
                velocity: 127,
            }],
            48_000,
        )
        .unwrap();
        assert!((muted.right[0] - 0.025 * center).abs() < 1e-6);
    }

    #[test]
    fn pad_and_bus_filters_match_live_with_deterministic_bounded_tails() {
        use crate::{DrumFilter, DrumMachine};
        use evil_synth::FilterMode;

        let mut kit = DrumKit::empty("Filtered routing");
        kit.gain = 0.9;
        let mut pad = KitPad::new(DrumPad::new(vec![1.0, 0.5, -0.25, 0.0], 48_000));
        pad.voice.gain = 0.7;
        pad.voice.envelope.release_seconds = 0.0;
        pad.voice.filter = Some(DrumFilter {
            mode: FilterMode::LowPass,
            cutoff_hz: 1_000.0,
            resonance: 0.2,
            stages: 2,
        });
        pad.bus_sends = [1.0, 0.5, 0.0];
        kit.pads[0] = Some(pad);
        kit.buses[0].filter = Some(DrumFilter {
            mode: FilterMode::HighPass,
            cutoff_hz: 800.0,
            resonance: 0.3,
            stages: 4,
        });
        kit.buses[0].gain = 0.7;
        kit.buses[0].pan = 1.0;
        kit.buses[1].filter = Some(DrumFilter {
            mode: FilterMode::LowPass,
            cutoff_hz: 600.0,
            resonance: 0.1,
            stages: 2,
        });
        kit.buses[1].gain = 0.4;
        kit.buses[1].pan = -1.0;
        let hits = [
            KitHit {
                pad_index: 0,
                start_seconds: 0.0,
                duration_seconds: None,
                velocity: 100,
            },
            KitHit {
                pad_index: 0,
                start_seconds: 8.0 / 48_000.0,
                duration_seconds: None,
                velocity: 80,
            },
        ];
        let offline = render_kit(&kit, &hits, 48_000).unwrap();
        let repeated = render_kit(&kit, &hits, 48_000).unwrap();
        assert_eq!(offline.left, repeated.left);
        assert_eq!(offline.right, repeated.right);
        assert!(offline.left.len() > 12);
        assert!(offline.left.len() < 48_000);
        assert!(offline.left.iter().all(|sample| sample.is_finite()));
        assert!(offline.right.iter().all(|sample| sample.is_finite()));

        let mut live = DrumMachine::default();
        live.set_gain(kit.gain);
        live.set_buses(kit.buses);
        live.set_pad(
            0,
            Some(PreparedPad::new(kit.pads[0].as_ref().unwrap()).unwrap()),
        );
        live.set_input(1, 100, None, 120.0).unwrap();
        for frame in 0..offline.left.len() {
            if frame == 8 {
                live.set_input(0, 80, None, 120.0).unwrap();
                live.set_input(1, 80, None, 120.0).unwrap();
            }
            let actual = live.next_frame().map(f32::atanh);
            assert!((actual[0] - offline.left[frame]).abs() < 1e-5);
            assert!((actual[1] - offline.right[frame]).abs() < 1e-5);
        }
    }

    #[test]
    fn trimmed_reverse_loops_match_live_playback_sample_for_sample() {
        use crate::{DrumMachine, SampleDirection};

        let mut kit = DrumKit::empty("Live parity");
        kit.gain = 1.0;
        let mut pad = KitPad::new(DrumPad::new(vec![0.0, 0.25, 0.5, 0.75, 1.0], 48_000));
        pad.voice.gain = 0.8;
        pad.voice.envelope.release_seconds = 0.0;
        pad.voice.playback_start_frame = 1;
        pad.voice.playback_end_frame = Some(4);
        pad.voice.direction = SampleDirection::Reverse;
        pad.voice.loop_enabled = true;
        pad.gate_seconds = Some(8.0 / 48_000.0);
        pad.pan = -1.0;
        kit.pads[0] = Some(pad);
        let offline = render_kit(
            &kit,
            &[KitHit {
                pad_index: 0,
                start_seconds: 0.0,
                duration_seconds: None,
                velocity: 100,
            }],
            48_000,
        )
        .unwrap();

        let mut live = DrumMachine::default();
        live.set_gain(kit.gain);
        live.set_pad(
            0,
            Some(PreparedPad::new(kit.pads[0].as_ref().unwrap()).unwrap()),
        );
        live.set_input(1, 100, None, 120.0).unwrap();
        for expected in offline.left {
            let actual = live.next_frame()[0].atanh();
            assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
        }
    }

    #[test]
    fn stereo_pads_and_trg_buses_match_live_playback_sample_for_sample() {
        use crate::{DrumBus, DrumFilter, DrumMachine};

        let mut kit = DrumKit::empty("Stereo TRG");
        kit.gain = 0.9;
        kit.buses[0] = DrumBus {
            filter: Some(DrumFilter {
                cutoff_hz: 1_500.0,
                resonance: 0.3,
                ..DrumFilter::default()
            }),
            gain: 0.6,
            pan: 0.0,
            muted: false,
        };
        let mut pad = KitPad::new(DrumPad::new_stereo(
            vec![0.6, 0.2, -0.4, 0.1],
            vec![-0.3, 0.5, 0.2, -0.6],
            48_000,
        ));
        pad.voice.gain = 0.75;
        pad.voice.envelope.release_seconds = 0.0;
        pad.voice.filter = Some(DrumFilter {
            cutoff_hz: 2_500.0,
            ..DrumFilter::default()
        });
        pad.bus_sends[0] = 0.5;
        kit.pads[0] = Some(pad);

        let offline = render_kit(
            &kit,
            &[KitHit {
                pad_index: 0,
                start_seconds: 0.0,
                duration_seconds: None,
                velocity: 110,
            }],
            48_000,
        )
        .unwrap();
        assert_ne!(offline.left, offline.right);

        let mut live = DrumMachine::default();
        live.set_gain(kit.gain);
        live.set_buses(kit.buses);
        live.set_pad(
            0,
            Some(PreparedPad::new(kit.pads[0].as_ref().unwrap()).unwrap()),
        );
        live.set_input(1, 110, None, 120.0).unwrap();
        for frame in 0..offline.left.len() {
            let actual = live.next_frame().map(f32::atanh);
            assert!(
                (actual[0] - offline.left[frame]).abs() < 1e-5,
                "left mismatch at {frame}"
            );
            assert!(
                (actual[1] - offline.right[frame]).abs() < 1e-5,
                "right mismatch at {frame}"
            );
        }
    }
}
