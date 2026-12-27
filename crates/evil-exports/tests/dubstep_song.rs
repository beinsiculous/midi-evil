use std::path::Path;

use evil_project::Project;
use evil_render::{MemorySources, render_project_range};

fn window_rms(left: &[f32], right: &[f32], start: usize, end: usize) -> f64 {
    let count = end.saturating_sub(start).max(1);
    let energy: f64 = left[start..end]
        .iter()
        .zip(&right[start..end])
        .map(|(left_sample, right_sample)| {
            f64::from(*left_sample) * f64::from(*left_sample)
                + f64::from(*right_sample) * f64::from(*right_sample)
        })
        .sum();
    (energy / (count * 2) as f64).sqrt()
}

#[test]
fn dubstep_example_validates_exports_midi_and_drops_cleanly() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/songs/maxwells-voltage-drop.evil");
    let project = Project::load(&path).unwrap();
    project.validate().unwrap();
    assert_eq!(project.tempo_bpm, 140.0);
    assert_eq!(project.tracks.len(), 9);
    assert!(!project.patterns.is_empty());
    assert!(project.tracks.iter().any(|track| !track.parts.is_empty()));
    assert!(
        project
            .tracks
            .iter()
            .any(|track| !track.pitch_bends.is_empty())
    );
    assert!(
        project
            .tracks
            .iter()
            .any(|track| !track.controllers.is_empty())
    );
    assert!(
        project
            .tracks
            .iter()
            .any(|track| !track.mixer_automation.is_empty())
    );

    let midi = evil_exports::export_native_project(&project, &MemorySources::default()).unwrap();
    assert_eq!(midi.track_count, 9);
    assert!(!midi.data.is_empty());

    // Render bar 12 beat 3 through bar 14 end to test pre-drop breath -> Drop A impact.
    let bar_ticks = 4 * u64::from(project.ticks_per_quarter);
    let quarter_ticks = u64::from(project.ticks_per_quarter);
    let gap_start_tick = 11 * bar_ticks + quarter_ticks * 2;
    let gap_end_tick = 12 * bar_ticks;
    let drum_gap_end_tick = gap_start_tick + quarter_ticks;

    for (track_index, track) in project.tracks.iter().enumerate() {
        let window_end = if track_index == 0 {
            drum_gap_end_tick
        } else {
            gap_end_tick
        };
        for direct_note in &track.notes {
            let note_start = direct_note.start_tick;
            let note_end = direct_note.start_tick + direct_note.duration_ticks;
            assert!(
                note_start >= window_end || note_end <= gap_start_tick,
                "Track {track_index} ({}) has direct note overlapping pre-drop breath: [{note_start}, {note_end})",
                track.name
            );
        }
        for part in &track.parts {
            let pattern = &project.patterns[part.pattern];
            let part_start = part.start_tick;
            let part_end = part.start_tick + part.length_ticks;
            if part_start >= window_end || part_end <= gap_start_tick {
                continue;
            }
            let mut repetition_offset = 0_u64;
            while repetition_offset < part.length_ticks {
                for pattern_note in &pattern.notes {
                    let note_start = part_start + repetition_offset + pattern_note.start_tick;
                    let note_end = note_start + pattern_note.duration_ticks;
                    assert!(
                        note_start >= part_end
                            || note_start >= window_end
                            || note_end <= gap_start_tick,
                        "Track {track_index} ({}) pattern '{}' has note overlapping pre-drop breath: [{note_start}, {note_end})",
                        track.name,
                        pattern.name
                    );
                }
                repetition_offset += pattern.length_ticks;
            }
        }
    }

    let start_tick = gap_start_tick;
    let end_tick = 14 * bar_ticks;
    let rendered = render_project_range(
        &project,
        &MemorySources::default(),
        start_tick,
        Some(end_tick),
    )
    .unwrap();
    assert_eq!(rendered.skipped_drum_notes, 0);
    assert_eq!(rendered.unsupported_controller_events, 0);
    assert_eq!(rendered.unsupported_mixer_automation_events, 0);
    assert_eq!(rendered.mix_analysis.clipped_frames, 0);
    assert!(
        rendered
            .sound
            .left
            .iter()
            .chain(&rendered.sound.right)
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
    );

    let sample_rate = rendered.sound.sample_rate as usize;
    let gap_rms = window_rms(
        &rendered.sound.left,
        &rendered.sound.right,
        sample_rate / 10,
        sample_rate * 2 / 5,
    );
    let drop_start = (2.0 * 60.0 / 140.0 * sample_rate as f64).round() as usize;
    let drop_rms = window_rms(
        &rendered.sound.left,
        &rendered.sound.right,
        drop_start,
        rendered.sound.left.len(),
    );
    assert!(drop_rms > 0.05, "Drop A too quiet: rms={drop_rms:.5}");
    assert!(
        gap_rms < 0.025,
        "Pre-drop breath tail too loud: gap_rms={gap_rms:.5}"
    );
    assert!(
        drop_rms > gap_rms * 5.0,
        "Drop A did not slam past pre-drop breath: drop={drop_rms:.5}, gap={gap_rms:.5}"
    );
}
