use super::*;
use crate::controls::caller_frames::Frames;
use egui::accesskit::{Action, ActionData};

#[test]
fn filter_and_unison_switches_create_and_remove_the_existing_options() {
    let mut frames = Frames::new();
    let mut patch = Patch {
        filter: None,
        unison: None,
        ..Patch::default()
    };
    frames.run(vec![], |ui| {
        show_voice(ui, &mut patch);
        show_shape(ui, &mut patch);
    });
    let events = vec![frames.click("Enable filter"), frames.click("Enable unison")];
    frames.run(events, |ui| {
        show_voice(ui, &mut patch);
        show_shape(ui, &mut patch);
    });
    assert!(patch.filter.is_some());
    assert!(patch.unison.is_some());
    let events = vec![frames.click("Enable filter"), frames.click("Enable unison")];
    frames.run(events, |ui| {
        show_voice(ui, &mut patch);
        show_shape(ui, &mut patch);
    });
    assert!(patch.filter.is_none());
    assert!(patch.unison.is_none());
}

#[test]
fn sample_loop_switch_preserves_direction_reset_and_envelope_owners_are_separate() {
    let mut frames = Frames::new();
    let mut sample = SampleOscillator::new(vec![0.0; 128], 8_000);
    sample.loop_enabled = true;
    sample.direction = SampleDirection::ForwardReverse;
    frames.run(vec![], |ui| show_sample_controls(ui, &mut sample));
    frames.run(vec![frames.click("Loop")], |ui| {
        show_sample_controls(ui, &mut sample)
    });
    assert!(!sample.loop_enabled);
    assert_eq!(sample.direction, SampleDirection::Forward);
    let mut patch = Patch {
        filter_envelope: Some(Envelope::default()),
        aux_envelope: Some(AuxEnvelope::default()),
        ..Default::default()
    };
    frames.run(vec![], |ui| {
        show_shape(ui, &mut patch);
        show_motion(ui, &mut patch);
    });
    let amplitude = frames.node("amplitude envelope attack (s)");
    let filter = frames.node("filter envelope attack (s)");
    let auxiliary = frames.node("auxiliary 1 envelope attack (s)");
    assert_ne!(amplitude, filter);
    assert_ne!(filter, auxiliary);
    let edit = frames.action(
        "filter envelope attack (s)",
        Action::SetValue,
        Some(ActionData::NumericValue(0.123)),
    );
    let before = patch.envelope.attack_seconds;
    frames.run(vec![edit], |ui| {
        show_shape(ui, &mut patch);
        show_motion(ui, &mut patch);
    });
    assert_eq!(patch.envelope.attack_seconds, before);
    assert_eq!(patch.filter_envelope.unwrap().attack_seconds, 0.123);
}

#[test]
fn oscillator_dial_changes_the_live_draft_without_saving_and_idle_preserves_high_frequency() {
    let mut frames = Frames::new();
    let mut lab = PatchLab::new(Patch::default(), "draft.json".into(), 0);
    lab.patch.oscillators[0].start_frequency_hz = 30_000.0;
    lab.patch.sample_rate = 8_000;
    frames.run(vec![], |ui| show_voice(ui, &mut lab.patch));
    assert_eq!(lab.patch.oscillators[0].start_frequency_hz, 30_000.0);
    let original = lab.original_patch.clone();
    let change = frames.action(
        "Oscillator 1 amplitude",
        Action::SetValue,
        Some(ActionData::NumericValue(0.37)),
    );
    frames.run(vec![change], |ui| show_voice(ui, &mut lab.patch));
    assert_eq!(lab.patch.oscillators[0].amplitude, 0.37);
    assert_eq!(lab.original_patch, original);
    assert!(lab.has_unsaved_changes());
}
