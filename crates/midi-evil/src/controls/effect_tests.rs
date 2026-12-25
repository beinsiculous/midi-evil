use super::*;
use crate::controls::caller_frames::Frames;
use eframe::egui::accesskit::{Action, ActionData};

fn own(effect: EffectType) -> EffectPlace {
    EffectPlace::Patch { effect }
}

#[test]
fn delay_sync_creates_and_removes_timing_and_disabled_time_rejects_actions() {
    let mut frames = Frames::new();
    let mut delay = Delay {
        beats_per_cycle: None,
        ..Delay::default()
    };
    frames.run(vec![], |ui| {
        delay_controls(ui, &mut delay, own(EffectType::Delay))
    });
    let time = delay.time_seconds;
    frames.run(vec![frames.click("Delay beat sync")], |ui| {
        delay_controls(ui, &mut delay, own(EffectType::Delay))
    });
    assert_eq!(delay.beats_per_cycle, Some(1.0));
    let events = vec![
        frames.action(
            "Delay time",
            Action::SetValue,
            Some(ActionData::NumericValue(1.5)),
        ),
        frames.action(
            "Delay time, value",
            Action::SetValue,
            Some(ActionData::NumericValue(1.5)),
        ),
    ];
    frames.run(events, |ui| {
        delay_controls(ui, &mut delay, own(EffectType::Delay))
    });
    assert_eq!(delay.time_seconds, time);
    frames.run(vec![frames.click("Delay beat sync")], |ui| {
        delay_controls(ui, &mut delay, own(EffectType::Delay))
    });
    assert_eq!(delay.beats_per_cycle, None);
}

#[test]
fn effect_steps_adjust_decibels_and_eighth_beats_without_rounding_the_readout() {
    let mut frames = Frames::new();
    let mut effect = InsertEffect::Compressor(Compressor::default());
    frames.run(vec![], |ui| {
        effect_controls(ui, &mut effect, own(EffectType::Compressor))
    });
    let InsertEffect::Compressor(before) = &effect else {
        unreachable!()
    };
    let original = before.threshold_db;
    let increment = frames.action("Compressor threshold", Action::Increment, None);
    frames.run(vec![increment], |ui| {
        effect_controls(ui, &mut effect, own(EffectType::Compressor))
    });
    let InsertEffect::Compressor(after) = &effect else {
        unreachable!()
    };
    assert!((after.threshold_db - original - 0.1).abs() < 1e-5);
    let mut delay = Delay {
        beats_per_cycle: Some(1.0),
        ..Delay::default()
    };
    frames.run(vec![], |ui| {
        delay_controls(ui, &mut delay, own(EffectType::Delay))
    });
    let increment = frames.action("Delay cycle", Action::Increment, None);
    frames.run(vec![increment], |ui| {
        delay_controls(ui, &mut delay, own(EffectType::Delay))
    });
    assert_eq!(delay.beats_per_cycle, Some(1.125));
    let readout = frames
        .output
        .platform_output
        .accesskit_update
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Delay cycle, value"))
        .unwrap()
        .1
        .value()
        .unwrap();
    assert!(readout.contains("1.125"), "{readout}");
}
