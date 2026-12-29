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
fn lofi_example_validates_exports_midi_and_enters_chorus_cleanly() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/songs/midnight-rain-on-cassette.evil");
    let project = Project::load(&path).unwrap();
    project.validate().unwrap();
    assert_eq!(project.tempo_bpm, 82.0);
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

    // Render bar 22 beat 3 through bar 24 end to test breath pause -> Golden Hour Chorus B.
    let bar_ticks = 4 * u64::from(project.ticks_per_quarter);
    let start_tick = 21 * bar_ticks + u64::from(project.ticks_per_quarter) * 2;
    let end_tick = 24 * bar_ticks;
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
        sample_rate * 3 / 20,
        sample_rate * 9 / 20,
    );
    let chorus_start = (2.0 * 60.0 / 82.0 * sample_rate as f64).round() as usize;
    let chorus_rms = window_rms(
        &rendered.sound.left,
        &rendered.sound.right,
        chorus_start,
        rendered.sound.left.len(),
    );
    assert!(
        chorus_rms > 0.04,
        "Golden Hour Chorus B too quiet: rms={chorus_rms:.5}"
    );
    assert!(
        gap_rms < 0.015,
        "Breath pause tail too loud: gap_rms={gap_rms:.5}"
    );
    assert!(
        chorus_rms > gap_rms * 5.0,
        "Golden Hour Chorus B did not lift past breath pause: chorus={chorus_rms:.5}, gap={gap_rms:.5}"
    );
}
