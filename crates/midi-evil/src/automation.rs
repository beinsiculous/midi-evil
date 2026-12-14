//! The Notes view's Automation panel: the choice of lane, its controls and warnings, and "Ramp
//! to next". The lane itself — canvas, cursor, commands and inspector — is the shared lane
//! editor's; this module builds the adapter it edits through, for the MIDI lanes here and for the
//! mixer's in `mixer_automation`.

use eframe::egui::{self, Color32};
use evil_project::{EventSequence, Project};

use crate::accessibility::{Accessible, Refusable};
use crate::announcer::Announcer;
use crate::controls::{ListItems, ShowList};
use crate::lane::{self, LaneContext, LaneEditor, LaneKind, LanePoints, ShownLane, edits};
use crate::mixer_automation::{MixerAutomationState, MixerLane, MixerTarget};
use crate::piano_roll::{self, EditedSequence, RollState, cursor::SequenceContext};
use crate::{speech, theme};

mod points;

use points::{MidiKind, MidiLane, ramp_grid};

const WARNING_COLOR: Color32 = Color32::from_rgb(255, 190, 90);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lane {
    PitchBend,
    ChannelAftertouch,
    PolyAftertouch,
    Controller,
    Mixer,
}

impl Lane {
    fn label(self) -> &'static str {
        match self {
            Self::PitchBend => "Pitch bend",
            Self::ChannelAftertouch => "Channel aftertouch",
            Self::PolyAftertouch => "Poly aftertouch",
            Self::Controller => "Controller (CC/RPN)",
            Self::Mixer => "Mixer (native)",
        }
    }
}

#[derive(Debug)]
pub struct AutomationState {
    lane: Lane,
    mixer: MixerAutomationState,
    controller: u8,
    poly_note: u8,
    ramp_division: u8,
    /// The lane editor: its cursor, its canvas and its focus.
    pub editor: LaneEditor,
}

impl Default for AutomationState {
    fn default() -> Self {
        Self {
            lane: Lane::PitchBend,
            mixer: MixerAutomationState::default(),
            controller: 1,
            poly_note: 60,
            ramp_division: 16,
            editor: LaneEditor::default(),
        }
    }
}

impl AutomationState {
    pub fn clear_selection(&mut self) {
        self.editor.clear();
    }

    /// What a MIDI lane automates, as its name says it; a mixer lane's is its target's title.
    fn midi_title(&self) -> String {
        match self.lane {
            Lane::Controller => format!("CC {}", self.controller),
            _ => self.lane.label().to_owned(),
        }
    }

    /// Chooses the lane as its controls would.
    #[cfg(test)]
    pub(crate) fn choose(&mut self, lane: LaneKind) {
        self.lane = match lane {
            LaneKind::PitchBend => Lane::PitchBend,
            LaneKind::ChannelAftertouch => Lane::ChannelAftertouch,
            LaneKind::PolyAftertouch { note } => {
                self.poly_note = note;
                Lane::PolyAftertouch
            }
            LaneKind::Controller { number } => {
                self.controller = number;
                Lane::Controller
            }
            LaneKind::Mixer(parameter) => {
                self.mixer = MixerAutomationState::choosing(parameter);
                Lane::Mixer
            }
        };
        self.clear_selection();
    }

    /// The MIDI lane chosen, when the lane chosen is not the mixer's.
    fn midi_kind(&self) -> Option<MidiKind> {
        match self.lane {
            Lane::PitchBend => Some(MidiKind::PitchBend),
            Lane::ChannelAftertouch => Some(MidiKind::ChannelAftertouch),
            Lane::PolyAftertouch => Some(MidiKind::PolyAftertouch(self.poly_note)),
            Lane::Controller => Some(MidiKind::Controller(self.controller)),
            Lane::Mixer => None,
        }
    }
}

/// The mixer parameter the panel shows on its mixer lane. One that is no longer there — removed
/// by a redo or in the Mixer view — is shown as channel gain, so no lane is built over a
/// parameter the track's mixer does not list.
fn mixer_target(
    project: &Project,
    context: SequenceContext,
    state: &AutomationState,
) -> Option<MixerTarget> {
    (state.lane == Lane::Mixer)
        .then(|| crate::mixer_automation::shown(project, context.track, &state.mixer))
}

/// What the lane the panel shows over the sequence `context` names automates.
fn lane_kind(state: &AutomationState, mixer: Option<&MixerTarget>) -> Option<LaneKind> {
    match (state.midi_kind(), mixer) {
        (Some(midi), _) => Some(midi.lane_kind()),
        (None, Some(target)) => Some(LaneKind::Mixer(target.parameter)),
        (None, None) => None,
    }
}

/// The context the lane's cursor is kept in, as undo stores it.
pub fn lane_context(
    project: &Project,
    context: SequenceContext,
    state: &AutomationState,
) -> Option<LaneContext> {
    project.tracks.get(context.track)?;
    let mixer = mixer_target(project, context, state);
    Some(LaneContext {
        sequence: context,
        lane: lane_kind(state, mixer.as_ref())?,
    })
}

/// The lane the panel shows, over the sequence `context` names: the one function that builds
/// the adapter, for the draw and the key dispatch alike, so a key arriving before the draw edits
/// the lane the draw is about to show.
pub fn shown_lane<'a>(
    project: &'a mut Project,
    context: SequenceContext,
    state: &AutomationState,
) -> Option<ShownLane<'a>> {
    project.tracks.get(context.track)?;
    let mixer = mixer_target(project, context, state);
    let lane = lane_kind(state, mixer.as_ref())?;
    let edited = EditedSequence::new(project, context);
    let ticks_per_quarter = project.ticks_per_quarter.max(1);
    let sequence = piano_roll::sequence_mut(project, context)?;
    let timeline_ticks = edited
        .grid
        .pattern_length
        .unwrap_or_else(|| piano_roll::timeline_ticks(&*sequence, ticks_per_quarter));
    let (adapter, kind, automates): (Box<dyn LanePoints + 'a>, &'static str, String) =
        match (mixer, state.midi_kind()) {
            (Some(target), _) => (
                Box::new(MixerLane::new(
                    sequence,
                    target.parameter,
                    f64::from(target.value),
                )),
                speech::MIXER_AUTOMATION_LANE,
                target.title,
            ),
            (None, Some(midi)) => (
                Box::new(MidiLane::new(sequence, midi)),
                speech::AUTOMATION_LANE,
                state.midi_title(),
            ),
            (None, None) => return None,
        };
    Some(ShownLane {
        adapter,
        context: LaneContext {
            sequence: context,
            lane,
        },
        kind,
        automates,
        edited,
        timeline_ticks,
    })
}

/// Shows the panel: the lane's controls, its canvas and its inspector. Returns the status line
/// when the points changed.
pub fn show(
    ui: &mut egui::Ui,
    project: &mut Project,
    state: &mut AutomationState,
    roll: &RollState,
    document: u64,
    announcer: &mut Announcer,
) -> Option<String> {
    let context = piano_roll::sequence_context(project, roll, document);
    if project.tracks.get(context.track).is_none() {
        state.clear_selection();
        return None;
    }
    show_lane_controls(ui, state);
    let command_key = speech::platform_command_key();
    let particulars = if state.lane == Lane::Mixer {
        crate::mixer_automation::show_parameter_choice(
            ui,
            project,
            context.track,
            &mut state.mixer,
        );
        "Linear ramps · Gain/pan export as CC 7/10; effect/send lanes stay in .evil"
    } else {
        if let Some(sequence) = piano_roll::sequence_mut(project, context) {
            show_warnings(ui, sequence, state);
        }
        "Shares piano-roll zoom"
    };
    ui.label(
        egui::RichText::new(speech::lane_hint(command_key, particulars))
            .small()
            .color(theme::MUTED),
    );
    let pixels_per_tick = roll.pixels_per_tick(project.ticks_per_quarter.max(1));
    // Not "automation-lane": that is the lane kind's list, and a scroll area with its id
    // would take its focus.
    let scroll_salt = if state.lane == Lane::Mixer {
        "mixer-automation-lane"
    } else {
        "midi-automation-lane"
    };
    let ramp_division = (state.lane == Lane::Controller).then_some(state.ramp_division);
    let mut shown = shown_lane(project, context, state)?;
    let editor = &mut state.editor;
    let mut changed = lane::show(
        ui,
        &mut shown,
        editor,
        announcer,
        pixels_per_tick,
        scroll_salt,
    );
    changed |= lane::show_inspector(ui, &mut shown, editor, announcer);
    if let Some(division) = ramp_division {
        changed |= show_ramp(ui, &mut shown, editor, division, announcer);
    }
    if !changed {
        return None;
    }
    let (lane, automates) = (shown.context.lane, shown.automates.clone());
    drop(shown);
    let sequence = piano_roll::sequence_mut(project, context)?;
    Some(edit_status(lane, &automates, sequence))
}

fn show_warnings(ui: &mut egui::Ui, sequence: &dyn EventSequence, state: &AutomationState) {
    let unsupported = unsupported_controller_count(sequence);
    if unsupported > 0 {
        ui.colored_label(
            WARNING_COLOR,
            format!(
                "{} CC/RPN event(s) preserved for MIDI export but not rendered by the synth",
                unsupported
            ),
        );
    } else if state.lane == Lane::Controller
        && !evil_project::controller_is_rendered(state.controller)
    {
        ui.colored_label(
            WARNING_COLOR,
            format!(
                "CC {} has no synth render mapping; points are preserved for MIDI export",
                state.controller
            ),
        );
    }
}

/// "Ramp to next": the lane's own command, over the adapter's operations. The cursor stays on
/// the point it ramped from.
fn show_ramp(
    ui: &mut egui::Ui,
    shown: &mut ShownLane,
    editor: &mut LaneEditor,
    division: u8,
    announcer: &mut Announcer,
) -> bool {
    let points = shown.adapter.points();
    let cursor = editor.cursor.index(shown.context);
    let grid = ramp_grid(shown.edited.meter.ticks_per_quarter.max(1), division);
    let refused = match cursor {
        None => Some(speech::Unavailable::NoPointSelected),
        Some(_) if !edits::can_ramp(&points, cursor, grid) => {
            Some(speech::Unavailable::NothingToRampTo)
        }
        Some(_) => None,
    };
    let button = Refusable::add(ui, refused, egui::Button::new("Ramp to next")).on_hover_text(
        "Replace this CC segment with linearly interpolated points on the ramp grid",
    );
    if let Some(reason) = button.refusal() {
        announcer.announce(reason);
    }
    let Some(position) = cursor.filter(|_| button.clicked()) else {
        return false;
    };
    let Some(added) = edits::ramp_to_next(shown.adapter.as_mut(), &points, position, grid) else {
        return false;
    };
    editor
        .cursor
        .set(shown.context, Some(position), &shown.adapter.points());
    announcer.announce(speech::ramped(added, shown.edited.origin));
    added > 0
}

/// The status line after an edit: what the lane automates, as its name says it, and for a MIDI
/// lane how many controller events export keeps that the renderer does not play.
pub fn edit_status(lane: LaneKind, automates: &str, sequence: &dyn EventSequence) -> String {
    let unsupported = match lane {
        LaneKind::Mixer(_) => 0,
        _ => unsupported_controller_count(sequence),
    };
    if unsupported > 0 {
        format!(
            "{automates} automation edited; {unsupported} CC/RPN event(s) preserved for MIDI \
             export but not rendered"
        )
    } else {
        format!("{automates} automation edited")
    }
}

pub fn render_status(
    mut status: String,
    unsupported_controller_events: usize,
    unsupported_mixer_automation_events: usize,
    skipped_drum_notes: usize,
) -> String {
    if unsupported_controller_events > 0 {
        status = format!(
            "{status}; {unsupported_controller_events} CC/RPN event(s) preserved for MIDI export but not rendered"
        );
    }
    if unsupported_mixer_automation_events > 0 {
        status = format!(
            "{status}; {unsupported_mixer_automation_events} mixer automation event(s) target missing or different inserts and were not rendered"
        );
    }
    if skipped_drum_notes > 0 {
        status = format!(
            "{status}; {skipped_drum_notes} drum note(s) outside the kit mapping or on empty pads"
        );
    }
    status
}

pub fn midi_export_status(mut status: String, native_only_events: usize) -> String {
    if native_only_events > 0 {
        status = format!(
            "{status}; {native_only_events} typed effect/send automation event(s) remain in the .evil project and are not MIDI events"
        );
    }
    status
}

fn show_lane_controls(ui: &mut egui::Ui, state: &mut AutomationState) {
    ui.horizontal_wrapped(|ui| {
        theme::label(ui, "AUTOMATION");
        let previous_lane = state.lane;
        let kinds = egui::ComboBox::from_id_salt("automation-lane")
            .selected_text(state.lane.label())
            .show_list(ui, |ui| {
                ui.list_value(&mut state.lane, Lane::PitchBend, "Pitch bend");
                ui.list_value(
                    &mut state.lane,
                    Lane::ChannelAftertouch,
                    "Channel aftertouch",
                );
                ui.list_value(&mut state.lane, Lane::PolyAftertouch, "Poly aftertouch");
                ui.list_value(&mut state.lane, Lane::Controller, "Controller (CC/RPN)");
                ui.list_value(&mut state.lane, Lane::Mixer, "Mixer (native)");
            })
            .response
            .named("Automation lane kind");
        crate::accessibility::name_menu(ui.ctx(), &kinds, "Lane kinds");
        if state.lane != previous_lane {
            state.clear_selection();
        }
        match state.lane {
            Lane::PolyAftertouch => {
                ui.label("Note");
                if ui
                    .add(egui::DragValue::new(&mut state.poly_note).range(0..=127))
                    .named("Poly aftertouch note")
                    .changed()
                {
                    state.clear_selection();
                }
            }
            Lane::Controller => {
                let previous = state.controller;
                let controllers = egui::ComboBox::from_id_salt("automation-controller")
                    .selected_text(controller_name(state.controller).unwrap_or("Custom controller"))
                    .show_list(ui, |ui| {
                        for controller in [1, 11, 20, 21, 22, 23, 24, 25, 64, 6, 38, 100, 101] {
                            ui.list_value(
                                &mut state.controller,
                                controller,
                                format!(
                                    "CC {controller} · {}",
                                    controller_name(controller).unwrap()
                                ),
                            );
                        }
                    })
                    .response
                    .named("Controller");
                crate::accessibility::name_menu(ui.ctx(), &controllers, "Controllers");
                if state.controller != previous {
                    state.clear_selection();
                }
                ui.label("CC");
                if ui
                    .add(egui::DragValue::new(&mut state.controller).range(0..=127))
                    .named("Controller number")
                    .changed()
                {
                    state.clear_selection();
                }
                ui.label("Ramp grid");
                let grid = egui::ComboBox::from_id_salt("automation-ramp-grid")
                    .selected_text(format!("1/{}", state.ramp_division))
                    .show_list(ui, |ui| {
                        for division in [4, 8, 16, 32, 64] {
                            ui.list_value(
                                &mut state.ramp_division,
                                division,
                                format!("1/{division}"),
                            );
                        }
                    })
                    .response
                    .named("Ramp grid")
                    .on_hover_text("Note grid for points inserted by Ramp to next");
                crate::accessibility::name_menu(ui.ctx(), &grid, "Ramp grids");
            }
            _ => {}
        }
    });
}

fn unsupported_controller_count(track: &dyn EventSequence) -> usize {
    track
        .controllers()
        .iter()
        .filter(|event| !evil_project::controller_is_rendered(event.controller))
        .count()
}

fn controller_name(controller: u8) -> Option<&'static str> {
    match controller {
        0 => Some("Bank select MSB · not rendered"),
        1 => Some("Modulation · rendered"),
        2 => Some("Breath · not rendered"),
        6 => Some("RPN data MSB · not rendered"),
        7 => Some("Channel volume · not rendered as automation"),
        10 => Some("Pan · not rendered as automation"),
        11 => Some("Expression · rendered"),
        evil_synth::WAVESHAPER_DRIVE_CC => Some("Waveshaper drive"),
        evil_synth::WAVESHAPER_CONTOUR_CC => Some("Waveshaper contour"),
        evil_synth::WAVESHAPER_LEVEL_CC => Some("Waveshaper level"),
        evil_synth::DELAY_TIME_CC => Some("Delay time"),
        evil_synth::DELAY_FEEDBACK_CC => Some("Delay feedback"),
        evil_synth::DELAY_MIX_CC => Some("Delay wet mix"),
        32 => Some("Bank select LSB · not rendered"),
        38 => Some("RPN data LSB · not rendered"),
        64 => Some("Sustain · not rendered"),
        98 => Some("NRPN LSB · not rendered"),
        99 => Some("NRPN MSB · not rendered"),
        100 => Some("RPN LSB · not rendered"),
        101 => Some("RPN MSB · not rendered"),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
