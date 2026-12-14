//! The "Mixer (native)" lane: which mixer parameter it automates, and the adapter the shared
//! lane editor edits its typed automation events through.

use std::ops::RangeInclusive;

use eframe::egui;
use evil_project::{EventSequence, MixerAutomationEvent, MixerParameter, Project};

use crate::accessibility::Accessible;
use crate::controls::{ListItems, ShowList};
use crate::lane::projection::{self, LaneEvent};
use crate::lane::{Join, LanePoint, LanePoints, fit};
use crate::{effect_ui::EffectType, speech, theme};

#[derive(Debug)]
pub struct MixerAutomationState {
    parameter: MixerParameter,
}

impl Default for MixerAutomationState {
    fn default() -> Self {
        Self {
            parameter: MixerParameter::Gain,
        }
    }
}

impl MixerAutomationState {
    #[cfg(test)]
    pub(crate) fn choosing(parameter: MixerParameter) -> Self {
        Self { parameter }
    }
}

#[derive(Clone)]
pub struct MixerTarget {
    pub(crate) parameter: MixerParameter,
    pub(crate) title: String,
    /// The parameter's value now, which a first point is given.
    pub(crate) value: f32,
}

pub fn targets(project: &Project, track_index: usize) -> Vec<MixerTarget> {
    let mut targets = vec![
        MixerTarget {
            parameter: MixerParameter::Gain,
            title: "Channel gain".to_owned(),
            value: 0.8,
        },
        MixerTarget {
            parameter: MixerParameter::Pan,
            title: "Channel pan".to_owned(),
            value: 0.0,
        },
        MixerTarget {
            parameter: MixerParameter::SendGain { bus: 0 },
            title: "Send A gain".to_owned(),
            value: 0.0,
        },
        MixerTarget {
            parameter: MixerParameter::SendGain { bus: 1 },
            title: "Send B gain".to_owned(),
            value: 0.0,
        },
    ];
    let Ok(instrument) = project.instrument_for_track(track_index) else {
        return targets;
    };
    targets[0].value = instrument.gain;
    targets[1].value = instrument.pan;
    targets[2].value = instrument.send_gains[0];
    targets[3].value = instrument.send_gains[1];
    for (slot, effect) in instrument.inserts.iter().enumerate() {
        for parameter in effect.automatable_parameters() {
            let parameter = *parameter;
            targets.push(MixerTarget {
                parameter: MixerParameter::Insert {
                    slot: slot as u8,
                    parameter,
                },
                title: format!(
                    "Insert {} · {} · {}",
                    slot + 1,
                    EffectType::of(effect).label(),
                    parameter.label()
                ),
                value: evil_synth::effect_parameter(effect, parameter).unwrap_or(0.0),
            });
        }
    }
    targets
}

/// The parameter chosen when the track's mixer still lists it, else channel gain, which it
/// always lists. The choice itself is kept, so a redo that brings its insert back shows it again.
fn settled<'t>(targets: &'t [MixerTarget], state: &MixerAutomationState) -> &'t MixerTarget {
    targets
        .iter()
        .find(|target| target.parameter == state.parameter)
        .unwrap_or(&targets[0])
}

/// The parameter the lane shows, with its title and its value now.
pub(crate) fn shown(
    project: &Project,
    track_index: usize,
    state: &MixerAutomationState,
) -> MixerTarget {
    settled(&targets(project, track_index), state).clone()
}

pub(crate) fn show_parameter_choice(
    ui: &mut egui::Ui,
    project: &Project,
    track_index: usize,
    state: &mut MixerAutomationState,
) {
    let targets = targets(project, track_index);
    let shown = settled(&targets, state);
    let (selected_title, shown_parameter) = (shown.title.clone(), shown.parameter);
    ui.horizontal_wrapped(|ui| {
        theme::label(ui, "NATIVE MIXER PARAMETER");
        let parameters = egui::ComboBox::from_id_salt("mixer-automation-parameter")
            .selected_text(selected_title)
            .show_list(ui, |ui| {
                for target in &targets {
                    if ui
                        .list_label(target.parameter == shown_parameter, &target.title)
                        .clicked()
                    {
                        state.parameter = target.parameter;
                    }
                }
            })
            .response
            .named("Mixer parameter");
        crate::accessibility::name_menu(ui.ctx(), &parameters, "Mixer parameters");
    });
}

impl LaneEvent for MixerAutomationEvent {
    fn tick(&self) -> u64 {
        self.tick
    }
    fn value(&self) -> f64 {
        f64::from(self.value)
    }
    fn placed(self, tick: u64, value: f64) -> Self {
        Self {
            tick,
            value: value as f32,
            ..self
        }
    }
}

/// How many decimals a parameter's value is read with: enough that one ordinary step tells a
/// value from the next, and that the range's lowest value is read truly rather than as zero.
pub(crate) fn decimals(parameter: MixerParameter) -> usize {
    if parameter.is_integer() {
        return 0;
    }
    let range = parameter.range();
    let lowest = f64::from(*range.start());
    let step = (f64::from(*range.end()) - lowest) / 100.0;
    (0..=6)
        .find(|&decimals| {
            let scale = 10_f64.powi(decimals);
            let tells_steps_apart = step * scale >= 1.0 - 1e-9;
            let reads_the_lowest = ((lowest * scale).round() - lowest * scale).abs() < 1e-4;
            tells_steps_apart && reads_the_lowest
        })
        .unwrap_or(6) as usize
}

/// The mixer lane of one parameter over the sequence it is in.
pub(crate) struct MixerLane<'a> {
    sequence: &'a mut dyn EventSequence,
    parameter: MixerParameter,
    resting: f64,
}

impl<'a> MixerLane<'a> {
    pub(crate) fn new(
        sequence: &'a mut dyn EventSequence,
        parameter: MixerParameter,
        resting: f64,
    ) -> Self {
        Self {
            sequence,
            parameter,
            resting,
        }
    }

    fn belongs(&self) -> impl Fn(&MixerAutomationEvent) -> bool + use<> {
        let parameter = self.parameter;
        move |event| event.parameter == parameter
    }
}

impl LanePoints for MixerLane<'_> {
    fn points(&self) -> Vec<LanePoint> {
        projection::points(self.sequence.mixer_automation(), self.belongs())
    }

    fn insert(&mut self, tick: u64, value: f64) -> usize {
        let event = MixerAutomationEvent {
            tick,
            parameter: self.parameter,
            value: fit(value, self.range(), self.is_whole()) as f32,
        };
        let belongs = self.belongs();
        projection::insert(self.sequence.mixer_automation_mut(), belongs, event)
    }

    fn replace(&mut self, position: usize, tick: u64, value: f64) -> usize {
        let value = fit(value, self.range(), self.is_whole());
        let belongs = self.belongs();
        projection::replace(
            self.sequence.mixer_automation_mut(),
            belongs,
            position,
            tick,
            value,
        )
    }

    fn remove(&mut self, position: usize) {
        let belongs = self.belongs();
        projection::remove(self.sequence.mixer_automation_mut(), belongs, position);
    }

    fn range(&self) -> RangeInclusive<f64> {
        let range = self.parameter.range();
        f64::from(*range.start())..=f64::from(*range.end())
    }

    fn step(&self) -> f64 {
        if self.is_whole() {
            return 1.0;
        }
        let range = self.range();
        (range.end() - range.start()) / 100.0
    }

    fn large_step(&self) -> f64 {
        if self.is_whole() {
            return 4.0;
        }
        let range = self.range();
        (range.end() - range.start()) / 10.0
    }

    fn is_whole(&self) -> bool {
        self.parameter.is_integer()
    }

    fn resting_value(&self) -> f64 {
        fit(self.resting, self.range(), self.is_whole())
    }

    fn joined_by(&self) -> Join {
        Join::Linear
    }

    fn value_words(&self, value: f64) -> String {
        speech::lane_value_words(value, decimals(self.parameter))
    }
}

#[cfg(test)]
mod tests;
