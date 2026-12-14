use super::*;
use crate::lane::edits::{LaneCommand, apply};
use crate::piano_roll::edits::EditGrid;
use evil_project::{EffectParameter, Track};

const BITS: MixerParameter = MixerParameter::Insert {
    slot: 0,
    parameter: EffectParameter::BitcrushBits,
};

/// Every parameter a lane can automate.
fn every_parameter() -> Vec<MixerParameter> {
    let mut parameters = vec![
        MixerParameter::Gain,
        MixerParameter::Pan,
        MixerParameter::SendGain { bus: 0 },
    ];
    parameters.extend(
        EffectParameter::ALL
            .into_iter()
            .map(|parameter| MixerParameter::Insert { slot: 0, parameter }),
    );
    parameters
}

#[test]
fn typed_point_edits_preserve_other_lanes_and_integer_values() {
    let mut track = Track::default();
    MixerLane::new(&mut track, MixerParameter::Gain, 0.8).insert(480, 0.75);
    let mut bits = MixerLane::new(&mut track, BITS, 8.0);
    let added = bits.insert(240, 7.5);
    assert_eq!(bits.points()[added].value, 8.0);
    let moved = bits.replace(added, 120, 8.0);
    assert_eq!(bits.points()[moved].tick, 120);
    bits.remove(moved);
    assert_eq!(track.mixer_automation.len(), 1);
    assert_eq!(track.mixer_automation[0].parameter, MixerParameter::Gain);
    assert_eq!(track.mixer_automation[0].value, 0.75);
}

#[test]
fn a_first_point_is_given_the_parameters_current_value_inside_its_range() {
    let mut track = Track::default();
    let grid = EditGrid {
        snap: 120,
        beat: 480,
        pattern_length: None,
    };
    let mut gain = MixerLane::new(&mut track, MixerParameter::Gain, 0.8);
    assert_eq!(
        apply(&mut gain, &[], None, LaneCommand::Add, grid).cursor(),
        Some(0)
    );
    assert_eq!(track.mixer_automation[0].value, 0.8);
    assert_eq!(MixerLane::new(&mut track, BITS, 7.6).resting_value(), 8.0);
    assert_eq!(MixerLane::new(&mut track, BITS, 99.0).resting_value(), 16.0);
}

#[test]
fn every_parameters_lowest_value_is_read_truly_and_one_step_changes_the_words() {
    let mut track = Track::default();
    for parameter in every_parameter() {
        let lane = MixerLane::new(&mut track, parameter, 0.0);
        let range = lane.range();
        let lowest = lane.value_words(*range.start());
        if *range.start() != 0.0 {
            assert_ne!(lowest, "value 0", "{parameter:?}");
        }
        let steps = ((range.end() - range.start()) / lane.step()).round() as u32;
        for step in 0..steps {
            let value = range.start() + f64::from(step) * lane.step();
            let next = range.start() + f64::from(step + 1) * lane.step();
            assert_ne!(
                lane.value_words(value),
                lane.value_words(next),
                "{parameter:?} from {value}"
            );
        }
        assert!(
            !lane.value_words(-0.000_000_1).contains("-0"),
            "{parameter:?}"
        );
    }
}

#[test]
fn a_parameter_the_mixer_no_longer_lists_is_shown_as_channel_gain_and_still_chosen() {
    let mut project = Project::new("Mixer");
    project.add_track(Track::default()).unwrap();
    let state = MixerAutomationState { parameter: BITS };
    let target = shown(&project, 0, &state);
    assert_eq!(target.parameter, MixerParameter::Gain);
    assert_eq!(target.title, "Channel gain");
    assert_eq!(state.parameter, BITS);
}

#[test]
fn another_parameters_events_stored_first_are_never_what_an_edit_touches() {
    let gain = MixerAutomationEvent {
        tick: 0,
        parameter: MixerParameter::Gain,
        value: 0.7,
    };
    let fresh = || Track {
        mixer_automation: vec![
            gain,
            MixerAutomationEvent {
                tick: 0,
                parameter: MixerParameter::Pan,
                value: 0.0,
            },
            MixerAutomationEvent {
                tick: 480,
                parameter: MixerParameter::Pan,
                value: 0.5,
            },
        ],
        ..Track::default()
    };
    let grid = EditGrid {
        snap: 120,
        beat: 480,
        pattern_length: None,
    };
    for command in LaneCommand::ALL {
        let mut track = fresh();
        let mut pan = MixerLane::new(&mut track, MixerParameter::Pan, 0.0);
        let points = pan.points();
        apply(&mut pan, &points, Some(1), command, grid);
        assert_eq!(
            track
                .mixer_automation
                .iter()
                .filter(|event| event.parameter == MixerParameter::Gain)
                .collect::<Vec<_>>(),
            [&gain],
            "{command:?}"
        );
    }
    let mut track = fresh();
    let mut pan = MixerLane::new(&mut track, MixerParameter::Pan, 0.0);
    let points = pan.points();
    assert_eq!(
        apply(&mut pan, &points, Some(1), LaneCommand::ValueUp, grid).cursor(),
        Some(1)
    );
    assert_eq!(track.mixer_automation[2].value, 0.52);
}
