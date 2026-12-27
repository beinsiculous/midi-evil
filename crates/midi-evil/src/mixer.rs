//! The Mixer view: a strip a channel and one for the output, then the selected channel's inserts
//! and the project's sends. Where focus goes after each of its commands is decided here, from
//! what the command did; nothing a slot held carries focus or a fold's state once its insert has
//! moved.

use crate::{
    accessibility::{Accessible, Refusable},
    announcer::Announcer,
    controls::{self, Fader, Knob, ListItems, ShowList, Unit},
    regions::{self, Region},
    speech::{
        Unavailable,
        mixer::{self as speech, EffectPlace, Reading, StripControl},
    },
};
use eframe::egui::{self, Color32, Pos2, Response, RichText, Stroke, vec2};
use evil_project::{Instrument, InstrumentSource, MixerParameter, Project, Track};
use evil_synth::{ChannelMeter, INSERT_LIMIT, MixAnalysis, SEND_COUNT};
use std::collections::{BTreeSet, HashMap};

use crate::{
    effect_ui::{self, EffectType},
    preview_output::MeterSnapshot,
    theme,
};

/// Whether `after` is not the same tracks as `before` in the same places: a track added or
/// taken away, or the same tracks, each compared whole, in another order. A track's own edit is
/// neither; two tracks equal in everything trading places need not be, since their readings are
/// the same.
pub fn tracks_rearranged(before: &[Track], after: &[Track]) -> bool {
    if before.len() != after.len() {
        return true;
    }
    if before == after {
        return false;
    }
    let mut unmatched: Vec<&Track> = before.iter().collect();
    after.iter().all(|track| {
        unmatched
            .iter()
            .position(|candidate| *candidate == track)
            .map(|found| unmatched.swap_remove(found))
            .is_some()
    })
}

#[derive(Default)]
pub struct MixerState {
    pub last_analysis: Option<MixAnalysis>,
    last_channel_meters: Vec<(usize, ChannelMeter)>,
    /// How many times the tracks' arrangement has changed; see `tracks_rearranged`.
    arrangement: u64,
    /// The arrangement the last render was asked for in: its channel readings are shown and said
    /// only while the arrangement is still that one.
    rendered_arrangement: u64,
    /// An undo or a redo ran while the view was shown: if it changed the shown inserts, focus
    /// goes to the one control sure to be there.
    pub history_moved: bool,
    /// The selected track and its inserts as last drawn.
    shown_inserts: Option<(usize, Vec<ShownInsert>)>,
    /// Which of each instrument's inserts are folded away, by the insert's id, so a fold stays
    /// with its insert through a move and through the undo of one.
    hidden_inserts: HashMap<usize, BTreeSet<u8>>,
    hidden_sends: [bool; SEND_COUNT],
    /// The channel whose strip was last brought into view for being selected.
    shown_channel: Option<usize>,
    /// Where focus goes the next time the view is drawn.
    focus: Option<FocusTarget>,
}

impl MixerState {
    /// A render's readings, which belong to the arrangement it was asked for in.
    pub fn rendered(
        &mut self,
        analysis: MixAnalysis,
        channels: Vec<(usize, ChannelMeter)>,
        arrangement: u64,
    ) {
        self.last_analysis = Some(analysis);
        self.last_channel_meters = channels;
        self.rendered_arrangement = arrangement;
    }

    /// The selected track was chosen again: its strip comes into sight, wherever the view was
    /// scrolled to.
    pub fn show_the_channel_again(&mut self) {
        self.shown_channel = None;
    }

    /// The tracks' arrangement now, which a render asked for now belongs to.
    pub fn arrangement(&self) -> u64 {
        self.arrangement
    }

    /// Counts a change of the tracks from `before` to `after` that rearranges them.
    pub fn tracks_changed(&mut self, before: &[Track], after: &[Track]) {
        if tracks_rearranged(before, after) {
            self.arrangement += 1;
        }
    }

    /// Starts again for a new document: it has played nothing, nothing in it is folded, and no
    /// render asked for in the last one measures its tracks.
    pub fn start_a_document(&mut self) {
        *self = Self {
            arrangement: self.arrangement + 1,
            rendered_arrangement: self.arrangement + 1,
            ..Self::default()
        };
    }

    /// The last render's reading of a channel, while the tracks are the ones it measured.
    fn channel_meter(&self, index: usize) -> Option<&ChannelMeter> {
        (self.last_analysis.is_some() && self.rendered_arrangement == self.arrangement)
            .then(|| {
                self.last_channel_meters
                    .iter()
                    .find(|(track, _)| *track == index)
                    .map(|(_, meter)| meter)
            })
            .flatten()
    }

    /// What a channel sounds like now, from what is playing: it names each channel by its track's
    /// place in the render, so once the tracks are rearranged it says nothing of any.
    pub(crate) fn live_meter(
        &self,
        playing: &[(usize, MeterSnapshot)],
        index: usize,
    ) -> Option<MeterSnapshot> {
        playing
            .iter()
            .filter(|_| self.rendered_arrangement == self.arrangement)
            .find(|(track, _)| *track == index)
            .map(|(_, meter)| *meter)
    }

    /// What a channel's levels button reads.
    fn channel_reading(&self, index: usize) -> Reading {
        if self.last_analysis.is_none() {
            return Reading::NothingPlayed;
        }
        if self.rendered_arrangement != self.arrangement {
            return Reading::TracksChanged;
        }
        self.channel_meter(index).map_or(
            Reading::Peaks {
                peaks: [0.0; 2],
                clipped_frames: 0,
            },
            |meter| Reading::Peaks {
                peaks: meter.pre_sum_peak,
                clipped_frames: meter.clipped_frames,
            },
        )
    }

    /// What the output's levels button reads.
    fn output_reading(&self) -> Reading {
        self.last_analysis
            .as_ref()
            .map_or(Reading::NothingPlayed, |analysis| Reading::Peaks {
                peaks: analysis.pre_saturator_peak,
                clipped_frames: analysis.clipped_frames,
            })
    }
}

/// An insert as the view knows it: its id, and its effect.
type ShownInsert = (u8, EffectType);

fn shown_inserts(instrument: &Instrument) -> Vec<ShownInsert> {
    instrument
        .inserts
        .iter()
        .enumerate()
        .map(|(slot, effect)| (instrument.insert_id(slot), EffectType::of(effect)))
        .collect()
}

/// A control focus is sent to once the view's command has changed what is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusTarget {
    Move { slot: usize, later: bool },
    Remove { slot: usize },
    AddInsert,
    Fold { slot: usize },
}

/// What the view's commands ask of the application, which owns the selection, the track mute's
/// sentence and the status line.
#[derive(Debug, Default, PartialEq)]
pub struct MixerOutcome {
    pub chosen_channel: Option<usize>,
    pub mute_toggled: Option<usize>,
    pub said: Option<String>,
    pub refusal: Option<&'static str>,
}

pub fn mixer(
    ui: &mut egui::Ui,
    project: &mut Project,
    selected: usize,
    state: &mut MixerState,
    announcer: &mut Announcer,
    meter: MeterSnapshot,
    channel_meters: &[(usize, MeterSnapshot)],
) -> MixerOutcome {
    let mut outcome = MixerOutcome::default();
    let fader = fader_height(ui);
    let scroll = egui::ScrollArea::vertical()
        .id_salt("mixer-editor")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            crate::accessibility::following_the_focus(ui, |ui| {
                mixer_content(
                    ui,
                    project,
                    selected,
                    state,
                    announcer,
                    meter,
                    channel_meters,
                    fader,
                    &mut outcome,
                );
            });
        });
    crate::accessibility::name_scroll_bars(ui.ctx(), scroll.id, speech::MIXER);
    outcome
}

/// The height the strips' faders have: what the view's leaves once the rest of a strip and the
/// headings under the strips are in sight, and never less than can be worked.
fn fader_height(ui: &egui::Ui) -> f32 {
    const LEAST: f32 = 64.0;
    const MOST: f32 = 260.0;
    /// The name, what plays, the peak, Mute, Levels and the row of knobs, with their gaps, the
    /// strip's edges and the fader's own number; and under the strips their scroll bar, the gap
    /// and a heading.
    const REST: f32 = 325.0;
    /// The five of those that a finger's size makes higher.
    const HIGHER: f32 = 5.0;
    let layout = crate::layout::of(ui.ctx());
    if layout.is_phone() {
        /// On a phone the fader leaves room for the name, its own number and Mute, and the gaps
        /// of a strip with those four in it.
        const IN_SIGHT: f32 = 3.0;
        const GAPS: f32 = 38.0;
        /// What plays, said under the name.
        const SOURCE: f32 = 18.0;
        const LEAST: f32 = 48.0;
        const MOST: f32 = 180.0;
        let source = if layout.sideways { 0.0 } else { SOURCE };
        let rest = IN_SIGHT * layout.target() + GAPS + source;
        return (ui.available_height() - rest).clamp(LEAST, MOST);
    }
    let higher = layout.target() - crate::layout::MOUSE_TARGET;
    (ui.available_height() - REST - HIGHER * higher).clamp(LEAST, MOST)
}

#[allow(clippy::too_many_arguments)]
fn mixer_content(
    ui: &mut egui::Ui,
    project: &mut Project,
    selected: usize,
    state: &mut MixerState,
    announcer: &mut Announcer,
    meter: MeterSnapshot,
    channel_meters: &[(usize, MeterSnapshot)],
    fader: f32,
    outcome: &mut MixerOutcome,
) {
    let just_selected = state.shown_channel.replace(selected) != Some(selected);
    let channels_scroll = egui::ScrollArea::horizontal()
        .id_salt("mixer-channels")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                strips(
                    ui,
                    project,
                    selected,
                    just_selected,
                    state,
                    announcer,
                    channel_meters,
                    fader,
                    outcome,
                );
                output_strip(ui, project, state, announcer, meter, fader, outcome);
            });
        });
    crate::accessibility::name_scroll_bars(ui.ctx(), channels_scroll.id, speech::MIXER_CHANNELS);
    if just_selected {
        // The strips' own scroll area takes what is asked for inside it, both ways, and moves only
        // sideways.
        let strips = channels_scroll.inner_rect;
        ui.scroll_to_rect_animation(strips, None, egui::style::ScrollAnimation::none());
    }

    if project.tracks.is_empty() {
        return;
    }
    let track_index = selected.min(project.tracks.len() - 1);
    let instrument_index = project.tracks[track_index].instrument;
    let shown = (
        track_index,
        shown_inserts(&project.instruments[instrument_index]),
    );
    if std::mem::take(&mut state.history_moved) && state.shown_inserts.as_ref() != Some(&shown) {
        state.focus = Some(the_one_sure_to_be_there(ui.ctx(), shown.1.len()));
    }
    let shared_tracks = project
        .tracks
        .iter()
        .filter(|track| track.instrument == instrument_index)
        .count();
    ui.add_space(14.0);
    let inserts = |ui: &mut egui::Ui,
                   project: &mut Project,
                   state: &mut MixerState,
                   outcome: &mut MixerOutcome| {
        crate::layout::part(ui, "inserts", |ui| {
            insert_editor(ui, project, track_index, shared_tracks, state, outcome);
        });
    };
    if crate::layout::of(ui.ctx()).is_wide() {
        ui.columns(2, |columns| {
            columns[0].set_min_width(360.0);
            columns[1].set_min_width(320.0);
            inserts(&mut columns[0], project, state, outcome);
            crate::layout::part(&mut columns[1], "sends", |ui| {
                send_editor(ui, project, state, outcome);
            });
        });
    } else {
        inserts(ui, project, state, outcome);
        ui.add_space(14.0);
        crate::layout::part(ui, "sends", |ui| send_editor(ui, project, state, outcome));
    }
    state.shown_inserts = Some((
        track_index,
        shown_inserts(&project.instruments[instrument_index]),
    ));
}

#[allow(clippy::too_many_arguments)]
fn strips(
    ui: &mut egui::Ui,
    project: &mut Project,
    selected: usize,
    just_selected: bool,
    state: &MixerState,
    announcer: &mut Announcer,
    channel_meters: &[(usize, MeterSnapshot)],
    fader: f32,
    outcome: &mut MixerOutcome,
) {
    let names: Vec<String> = project
        .tracks
        .iter()
        .map(|track| track.name.clone())
        .collect();
    let name_references: Vec<&str> = names.iter().map(String::as_str).collect();
    for (index, channel) in speech::channels(&name_references).into_iter().enumerate() {
        let instrument_index = project.tracks[index].instrument;
        let track = &mut project.tracks[index];
        let instrument = &mut project.instruments[instrument_index];
        ui.push_id(index, |ui| {
            let frame = strip(ui, theme::track_color(index), |ui| {
                let mut controls = Vec::new();
                let width = ui.available_width();
                let name = format!("{:02}  {}", index + 1, track.name);
                let name_button = ui
                    .add_sized(
                        [width, 28.0],
                        egui::Button::new(name)
                            .selected(selected == index)
                            .truncate(),
                    )
                    .named(speech::channel_button_name(channel));
                if selected == index {
                    regions::prefer_stop(ui.ctx(), Region::Editor, name_button.id);
                }
                if name_button.clicked() {
                    outcome.chosen_channel = Some(index);
                }
                controls.push(name_button);
                if !crate::layout::of(ui.ctx()).sideways {
                    ui.add(
                        egui::Label::new(
                            RichText::new(instrument_source(&instrument.source))
                                .small()
                                .color(theme::MUTED),
                        )
                        .truncate(),
                    );
                }
                let live = state.live_meter(channel_meters, index);
                let last = state.channel_meter(index);
                let peaks = live.map_or_else(
                    || last.map_or([0.0; 2], |meter| meter.pre_sum_peak),
                    |meter| meter.peak,
                );
                controls::owner(ui, ("mixer-fader", index, instrument_index), |ui| {
                    controls.push(beside_its_meters(
                        ui,
                        fader,
                        live.map_or([0.0; 2], |meter| meter.level),
                        peaks,
                        |ui| {
                            small_level(ui, "", peaks[0].max(peaks[1]));
                            if let Some(meter) = last {
                                clip_label(ui, meter.clipped_frames > 0);
                            }
                        },
                        Fader::new(
                            &mut instrument.gain,
                            0.0..=1.0,
                            "gain",
                            &speech::strip_control_name(channel, StripControl::Gain),
                        )
                        .unit(Unit::Percent),
                    ));
                });
                let mute = controls::switch(
                    ui,
                    ("mixer-mute", index),
                    &mut track.muted,
                    "MUTE",
                    &speech::strip_control_name(channel, StripControl::Mute),
                );
                if mute.changed() {
                    outcome.mute_toggled = Some(index);
                }
                controls.push(mute);
                controls.push(levels_button(
                    ui,
                    egui::Id::unique(("mixer-levels", index)),
                    announcer,
                    speech::strip_control_name(channel, StripControl::Levels),
                    state.channel_reading(index),
                ));
                controls::owner(ui, ("mixer-instrument", index, instrument_index), |ui| {
                    ui.horizontal(|ui| {
                        const GAP: f32 = 3.0;
                        ui.spacing_mut().item_spacing.x = GAP;
                        let knob = ((width - 2.0 * GAP) / 3.0).floor();
                        controls.push(
                            ui.add(
                                Knob::new(
                                    &mut instrument.pan,
                                    -1.0..=1.0,
                                    "pan",
                                    "PAN",
                                    &speech::strip_control_name(channel, StripControl::Pan),
                                )
                                .narrow(knob),
                            ),
                        );
                        let sends = instrument.send_gains.iter_mut().enumerate();
                        for (bus, send_gain) in sends.take(SEND_COUNT) {
                            let name = speech::strip_control_name(channel, StripControl::Send(bus));
                            let caption = format!("SEND {}", speech::send_letter(bus));
                            let send =
                                Knob::new(send_gain, 0.0..=1.0, ("send", bus), &caption, &name)
                                    .unit(Unit::Percent)
                                    .narrow(knob);
                            controls.push(ui.add(send));
                        }
                    });
                });
                controls
            });
            if frame.inner.iter().any(Response::gained_focus)
                || (just_selected && selected == index)
            {
                // Tab walks the strips one control at a time; the strip it reaches is shown, and
                // so is the one chosen in the rack.
                frame
                    .response
                    .scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
            }
        });
    }
}

fn output_strip(
    ui: &mut egui::Ui,
    project: &mut Project,
    state: &MixerState,
    announcer: &mut Announcer,
    meter: MeterSnapshot,
    fader: f32,
    outcome: &mut MixerOutcome,
) {
    let frame = strip(ui, theme::IVORY, |ui| {
        let mut controls = Vec::new();
        ui.add_sized(
            [ui.available_width(), 28.0],
            egui::Label::new(RichText::new("OUTPUT").strong().color(theme::IVORY)),
        );
        ui.label(RichText::new("Master gain").small().color(theme::MUTED));
        controls::owner(ui, "master-fader", |ui| {
            controls.push(beside_its_meters(
                ui,
                fader,
                meter.level,
                meter.peak,
                |ui| {
                    for (side, peak) in ["L ", "R "].into_iter().zip(meter.peak) {
                        small_level(ui, side, peak);
                    }
                },
                Fader::new(
                    &mut project.master_gain,
                    0.0..=1.0,
                    "gain",
                    speech::MASTER_GAIN,
                )
                .unit(Unit::Percent),
            ));
        });
        controls.push(levels_button(
            ui,
            egui::Id::unique("mixer-output-levels"),
            announcer,
            speech::OUTPUT_LEVELS.to_owned(),
            state.output_reading(),
        ));
        theme::label(ui, "SAMPLE RATE");
        let rate_before = project.sample_rate;
        let rates = egui::ComboBox::from_id_salt("mix-sample-rate")
            .width(105.0)
            .selected_text(speech::sample_rate_item(project.sample_rate))
            .show_list(ui, speech::SAMPLE_RATE, speech::SAMPLE_RATES, |ui| {
                for rate in [22_050, 44_100, 48_000, 96_000] {
                    ui.list_value(
                        &mut project.sample_rate,
                        rate,
                        speech::sample_rate_item(rate),
                    );
                }
            });
        if project.sample_rate != rate_before {
            outcome.said = Some(speech::sample_rate_chosen(project.sample_rate));
        }
        controls.push(rates.response);
        last_render(ui, state.last_analysis.as_ref());
        controls
    });
    if frame.inner.iter().any(Response::gained_focus) {
        frame
            .response
            .scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
    }
}

/// A levels button: its name carries the reading, brought up to date when it is pressed, so a
/// screen reader hears the levels on demand and never while they change.
fn levels_button(
    ui: &mut egui::Ui,
    id: egui::Id,
    announcer: &mut Announcer,
    button: String,
    reading: Reading,
) -> Response {
    // The meters above gain and lose lines with a render. An id counted from them would change
    // then, and the focus would be lost as the reading arrives.
    let response = ui
        .scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
            ui.add_sized([ui.available_width(), 24.0], egui::Button::new("Levels"))
        })
        .inner;
    let name = announcer.on_demand_name(
        response.id,
        response.has_focus(),
        speech::levels_name(&button, reading),
        response.clicked(),
    );
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label(name);
        node.set_description(speech::LEVELS_HELP);
    });
    response.on_hover_text(speech::LEVELS_HELP)
}

/// Whether automation that a track playing through this instrument carries — on its own timeline
/// or in a pattern it plays — addresses the insert with this id.
fn insert_automated(project: &Project, instrument: usize, id: u8) -> bool {
    let addresses = |events: &[evil_project::MixerAutomationEvent]| {
        events.iter().any(
            |event| matches!(event.parameter, MixerParameter::Insert { slot, .. } if slot == id),
        )
    };
    project
        .tracks
        .iter()
        .filter(|track| track.instrument == instrument)
        .any(|track| {
            addresses(&track.mixer_automation)
                || track.parts.iter().any(|part| {
                    project
                        .patterns
                        .get(part.pattern)
                        .is_some_and(|pattern| addresses(&pattern.mixer_automation))
                })
        })
}

/// A command on one insert, carried out once every insert has been drawn.
enum InsertCommand {
    Move { slot: usize, later: bool },
    Remove { slot: usize },
}

fn insert_editor(
    ui: &mut egui::Ui,
    project: &mut Project,
    track_index: usize,
    shared_tracks: usize,
    state: &mut MixerState,
    outcome: &mut MixerOutcome,
) {
    let instrument_index = project.tracks[track_index].instrument;
    let focus = state.focus.take();
    theme::section(ui, "CHANNEL INSERTS", theme::PURPLE, |ui| {
        ui.label(
            RichText::new(format!(
                "{} / {}{}",
                project.tracks[track_index].name,
                project.instruments[instrument_index].name,
                if shared_tracks > 1 {
                    format!(" · shared by {shared_tracks} tracks")
                } else {
                    String::new()
                }
            ))
            .color(theme::MUTED),
        );
        let instrument = &mut project.instruments[instrument_index];
        let hidden = state.hidden_inserts.entry(instrument_index).or_default();
        let mut command = None;
        let count = instrument.inserts.len();
        for slot in 0..count {
            let id = instrument.insert_id(slot);
            let effect = EffectType::of(&instrument.inserts[slot]);
            controls::owner(ui, ("channel-insert", instrument_index, slot), |ui| {
                ui.push_id(("channel-insert", instrument_index, slot), |ui| {
                    let shown = !hidden.contains(&id);
                    let fold = ui
                        .add(egui::Button::new(format!(
                            "{} Insert {} · {}",
                            if shown { "▾" } else { "▸" },
                            slot + 1,
                            effect.label()
                        )))
                        .named(speech::insert_fold(slot, effect, shown));
                    ui.ctx()
                        .accesskit_node_builder(fold.id, |node| node.set_expanded(shown));
                    if focus == Some(FocusTarget::Fold { slot }) {
                        fold.request_focus();
                    }
                    if fold.clicked() {
                        if shown {
                            hidden.insert(id);
                        } else {
                            hidden.remove(&id);
                        }
                    }
                    if !shown {
                        return;
                    }
                    ui.horizontal(|ui| {
                        for later in [false, true] {
                            let refused = match later {
                                false if slot == 0 => Some(Unavailable::AlreadyTheFirstInsert),
                                true if slot + 1 == count => {
                                    Some(Unavailable::AlreadyTheLastInsert)
                                }
                                _ => None,
                            };
                            let button = Refusable::add(
                                ui,
                                refused,
                                egui::Button::new(if later {
                                    "↓ Move later"
                                } else {
                                    "↑ Move earlier"
                                }),
                            )
                            .named(speech::move_insert(slot, effect, later));
                            if focus == Some(FocusTarget::Move { slot, later }) {
                                button.response.request_focus();
                            }
                            if button.clicked() {
                                command = Some(InsertCommand::Move { slot, later });
                            }
                            if let Some(reason) = button.refusal() {
                                outcome.refusal = Some(reason);
                            }
                        }
                        let remove = ui
                            .button("Remove")
                            .named(speech::remove_insert(slot, effect));
                        if focus == Some(FocusTarget::Remove { slot }) {
                            remove.request_focus();
                        }
                        if remove.clicked() {
                            command = Some(InsertCommand::Remove { slot });
                        }
                    });
                    effect_ui::effect_controls(
                        ui,
                        &mut instrument.inserts[slot],
                        EffectPlace::Insert { slot, effect },
                    );
                });
            });
        }
        let mut added = None;
        let add_list = add_insert_list(ui, count, |kind| added = Some(kind));
        if focus == Some(FocusTarget::AddInsert) {
            add_list.response.request_focus();
        }
        if let Some(reason) = add_list.refusal() {
            outcome.refusal = Some(reason);
        }
        if let Some(kind) = added {
            project.add_insert(instrument_index, kind.default_effect());
            // An insert removed earlier may have left its id, and its fold with it.
            hidden.remove(&project.instruments[instrument_index].insert_id(count));
            outcome.said = Some(speech::insert_added(kind, count, count + 1));
            // The list gives the focus back to its own button, which the desktop disables once
            // every slot is in use: the insert just added takes the focus instead. A pointer's
            // choice moves no focus, as in every list.
            if add_list_is_disabled(ui.ctx(), count + 1)
                && !ui.input(|input| input.pointer.any_click())
            {
                state.focus = Some(FocusTarget::Fold { slot: count });
                ui.ctx().request_repaint();
            }
        }
        match command {
            Some(InsertCommand::Move { slot, later }) => {
                let to = if later { slot + 1 } else { slot - 1 };
                let instrument = &mut project.instruments[instrument_index];
                let effect = EffectType::of(&instrument.inserts[slot]);
                instrument.move_insert(slot, to);
                // At an end its own button in that direction is refused; the other one moves it
                // back.
                let at_the_end = if later { to + 1 == count } else { to == 0 };
                state.focus = Some(FocusTarget::Move {
                    slot: to,
                    later: later != at_the_end,
                });
                outcome.said = Some(speech::insert_moved(effect, to, count));
            }
            Some(InsertCommand::Remove { slot }) => {
                let id = project.instruments[instrument_index].insert_id(slot);
                let automated = insert_automated(project, instrument_index, id);
                let effect = EffectType::of(&project.remove_insert(instrument_index, slot));
                hidden.remove(&id);
                let instrument = &project.instruments[instrument_index];
                let left = instrument.inserts.len();
                // The insert that takes the slot, else the one before; shown, so focus is never
                // sent into a folded insert.
                let target = if slot < left {
                    Some(slot)
                } else {
                    slot.checked_sub(1)
                };
                state.focus = Some(match target {
                    Some(slot) => {
                        hidden.remove(&instrument.insert_id(slot));
                        FocusTarget::Remove { slot }
                    }
                    None => the_one_sure_to_be_there(ui.ctx(), left),
                });
                outcome.said = Some(speech::insert_removed(slot, effect, left, automated));
            }
            None => {}
        }
    });
}

/// Where focus goes when the control that had it may be gone: the Add insert list, there
/// whatever the count — or, with `count` inserts filling every slot where a refused control is
/// disabled and keeps no focus, the first insert's fold button.
fn the_one_sure_to_be_there(context: &egui::Context, count: usize) -> FocusTarget {
    if add_list_is_disabled(context, count) {
        FocusTarget::Fold { slot: 0 }
    } else {
        FocusTarget::AddInsert
    }
}

/// Whether the Add insert list takes no focus with `count` inserts: refused, on a platform that
/// disables a refused control.
fn add_list_is_disabled(context: &egui::Context, count: usize) -> bool {
    count >= INSERT_LIMIT && !crate::platform::of(context).keeps_unavailable_controls_reachable()
}

/// The Add insert list, there whatever the count, so focus has somewhere to go. With every slot
/// in use it is refused, and says why when pressed. `chosen` is told the effect chosen.
fn add_insert_list(
    ui: &mut egui::Ui,
    count: usize,
    mut chosen: impl FnMut(EffectType),
) -> Refusable {
    let shown = speech::add_insert_shown(count, INSERT_LIMIT);
    let refused = (count >= INSERT_LIMIT).then_some(Unavailable::AllInsertSlotsInUse);
    // A combo box makes its salt into an `IdSalt` before salting its id with it; the refused
    // list's id is made the same way, so the two are one control and keep one focus.
    let salt = "add-channel-insert";
    let list_id = ui.make_persistent_id(egui::IdSalt::new(salt));
    Refusable::add(ui, refused, |ui: &mut egui::Ui| {
        if refused.is_some() {
            return refused_list(ui, list_id, &shown);
        }
        egui::ComboBox::from_id_salt(salt)
            .selected_text(shown.as_str())
            .show_list(ui, speech::ADD_INSERT, speech::INSERT_EFFECTS, |ui| {
                for kind in EffectType::ALL {
                    if ui.list_label(false, kind.label()).clicked() {
                        chosen(kind);
                    }
                }
            })
            .response
    })
    .named(speech::ADD_INSERT)
}

/// A list's button drawn with no list behind it, under the list's own id, so a control that had
/// focus as a list keeps it once refused.
fn refused_list(ui: &mut egui::Ui, id: egui::Id, shown: &str) -> Response {
    let size = vec2(ui.spacing().combo_width, ui.spacing().interact_size.y);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let response = ui.interact(rect, id, egui::Sense::click());
    let visuals = ui.style().interact(&response);
    ui.painter().rect(
        rect,
        visuals.corner_radius,
        visuals.weak_bg_fill,
        visuals.bg_stroke,
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.left_center() + vec2(ui.spacing().button_padding.x, 0.0),
        egui::Align2::LEFT_CENTER,
        shown,
        egui::TextStyle::Button.resolve(ui.style()),
        visuals.text_color(),
    );
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), shown));
    response
}

fn send_editor(
    ui: &mut egui::Ui,
    project: &mut Project,
    state: &mut MixerState,
    outcome: &mut MixerOutcome,
) {
    theme::section(ui, "PROJECT SENDS", theme::GREEN, |ui| {
        ui.label(
            RichText::new("Post-channel audio feeds each effect bus; bus gain sets its return.")
                .color(theme::MUTED),
        );
        for (bus, send) in project.send_buses.iter_mut().enumerate().take(SEND_COUNT) {
            controls::owner(ui, ("project-send", bus), |ui| {
                ui.push_id(("project-send", bus), |ui| {
                    ui.separator();
                    let effect = send.effect.as_ref().map(EffectType::of);
                    let shown = !state.hidden_sends[bus];
                    let fold = ui
                        .add(egui::Button::new(format!(
                            "{} SEND {}",
                            if shown { "▾" } else { "▸" },
                            speech::send_letter(bus)
                        )))
                        .named(speech::send_fold(bus, effect, shown));
                    ui.ctx()
                        .accesskit_node_builder(fold.id, |node| node.set_expanded(shown));
                    if fold.clicked() {
                        state.hidden_sends[bus] = shown;
                    }
                    if !shown {
                        return;
                    }
                    if effect_ui::optional_effect_selector(
                        ui,
                        "send-effect",
                        &mut send.effect,
                        &speech::send_effect_list(bus),
                        &speech::send_effects_menu(bus),
                    ) {
                        outcome.said = Some(speech::send_effect_chosen(
                            bus,
                            send.effect.as_ref().map(EffectType::of),
                        ));
                    }
                    ui.add(
                        Knob::new(
                            &mut send.gain,
                            0.0..=1.0,
                            "return",
                            "RETURN",
                            &speech::send_return(bus),
                        )
                        .unit(Unit::Percent),
                    );
                    if let Some(effect) = &mut send.effect {
                        let place = EffectPlace::Send {
                            bus,
                            effect: EffectType::of(effect),
                        };
                        effect_ui::effect_controls(ui, effect, place);
                    }
                });
            });
        }
    });
}

/// A level in the room a strip leaves it beside its fader's number.
fn small_level(ui: &mut egui::Ui, side: &str, level: f32) {
    ui.label(
        RichText::new(format!("{side}{}", db_text(level)))
            .monospace()
            .size(theme::CAPTION),
    );
}

/// A strip's fader with its two level bars standing beside it, as high as its slot, and what
/// they come to under them.
fn beside_its_meters(
    ui: &mut egui::Ui,
    height: f32,
    levels: [f32; 2],
    peaks: [f32; 2],
    in_numbers: impl FnOnce(&mut egui::Ui),
    fader: Fader<'_, f32>,
) -> Response {
    const BAR: f32 = 14.0;
    const GAP: f32 = 4.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let fader = ui.add(fader.height(height));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 2.0 * BAR - GAP).max(0.0) / 2.0);
                for (level, peak) in levels.into_iter().zip(peaks) {
                    meter_bar(ui, vec2(BAR, height), level, peak);
                }
            });
            in_numbers(ui);
        });
        fader
    })
    .inner
}

/// "OK" or "CLIP" in words, so the meter's colour is never all that says the render clipped.
fn clip_label(ui: &mut egui::Ui, clipped: bool) {
    let word = speech::clip_word(clipped);
    let colour = if clipped {
        theme::RED_TEXT
    } else {
        theme::GREEN
    };
    ui.label(RichText::new(word).small().strong().color(colour));
}

/// What the last render's mix came to, before the saturator.
fn last_render(ui: &mut egui::Ui, analysis: Option<&MixAnalysis>) {
    let Some(analysis) = analysis else {
        ui.label(
            RichText::new("Play to measure the mix")
                .small()
                .color(theme::MUTED),
        );
        return;
    };
    theme::label(ui, "LAST RENDER");
    let [left, right] = analysis.pre_saturator_peak.map(db_text);
    ui.monospace(format!("{left}\n{right}"));
    if analysis.is_clipped() {
        ui.label(
            RichText::new(format!("CLIP · {} hot frames", analysis.clipped_frames))
                .strong()
                .color(theme::RED_TEXT),
        );
    } else {
        ui.label(RichText::new("NO CLIPPING").color(theme::GREEN));
    }
}

fn meter_bar(ui: &mut egui::Ui, size: egui::Vec2, level: f32, peak: f32) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 2.0, theme::BACKGROUND);
    let share = meter_fraction(level);
    #[cfg(feature = "gate")]
    let share = painted_bars::painting(ui.ctx(), share);
    let level_height = share * rect.height();
    if level_height > 0.0 {
        let mut fill = rect;
        fill.min.y = rect.bottom() - level_height;
        ui.painter().rect_filled(fill, 2.0, theme::GREEN);
    }
    if peak > 0.0 {
        let y = rect.bottom() - meter_fraction(peak) * rect.height();
        ui.painter().line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, theme::IVORY),
        );
    }
}

/// The bars as they were painted, for the browser gate: a row compares them with what is heard.
#[cfg(feature = "gate")]
pub mod painted_bars {
    use eframe::egui;

    /// A fault of the gate's own in what a bar paints.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum BarsBroken {
        PaintedEmpty,
        KeptAfterStop,
    }

    #[derive(Clone, Default)]
    struct Bars {
        broken: Option<BarsBroken>,
        /// The pass the shares are of: a frame laid out twice shows only its last.
        pass: u64,
        /// How full each bar was in that pass, in the order they are painted.
        shares: Vec<f32>,
        /// The last share of each that was not nothing, and for how many frames it has been.
        kept: Vec<(f32, u32)>,
    }

    fn with<R>(context: &egui::Context, change: impl FnOnce(&mut Bars) -> R) -> R {
        context.data_mut(|data| {
            change(data.get_temp_mut_or_default(egui::Id::unique("gate-painted-bars")))
        })
    }

    pub fn break_them(context: &egui::Context, broken: BarsBroken) {
        with(context, |bars| bars.broken = Some(broken));
    }

    /// How full the bars were painted since this was last asked.
    pub fn take(context: &egui::Context) -> Vec<f32> {
        with(context, |bars| std::mem::take(&mut bars.shares))
    }

    /// The share of the bar to fill in place of `share`, noted.
    pub(super) fn painting(context: &egui::Context, share: f32) -> f32 {
        let pass = context.cumulative_pass_nr();
        with(context, |bars| {
            if bars.pass != pass {
                bars.pass = pass;
                bars.shares.clear();
            }
            let place = bars.shares.len();
            bars.kept.resize(bars.kept.len().max(place + 1), (0.0, 0));
            bars.kept[place] = match bars.kept[place] {
                _ if share > 0.0 => (share, 0),
                (kept, frames) => (kept, frames + 1),
            };
            let share = match bars.broken {
                None => share,
                Some(BarsBroken::PaintedEmpty) => 0.0,
                // Gone again soon, so only a row that reads the first frames after Stop sees it.
                Some(BarsBroken::KeptAfterStop) => match bars.kept[place] {
                    (kept, 0..=3) => kept,
                    _ => 0.0,
                },
            };
            bars.shares.push(share);
            share
        })
    }
}

fn meter_fraction(level: f32) -> f32 {
    if !level.is_finite() || level <= 0.000_001 {
        0.0
    } else {
        ((60.0 + 20.0 * level.log10()) / 60.0).clamp(0.0, 1.0)
    }
}

fn db_text(level: f32) -> String {
    if level <= 0.000_001 {
        "-∞ dB".to_owned()
    } else {
        format!("{:+.1} dB", 20.0 * level.log10())
    }
}

fn instrument_source(source: &InstrumentSource) -> &str {
    match source {
        InstrumentSource::Synth { patch } => patch,
        InstrumentSource::DrumKit { kit, .. } => kit,
    }
}

/// One strip's frame; `body` returns the strip's focusable controls.
fn strip<R>(
    ui: &mut egui::Ui,
    accent: Color32,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(4)
        .inner_margin(if crate::layout::of(ui.ctx()).sideways {
            egui::Margin::symmetric(10, 4)
        } else {
            egui::Margin::same(10)
        })
        .show(ui, |ui| {
            ui.vertical(|ui| {
                // Three knobs stand side by side in it.
                let touch = crate::layout::of(ui.ctx()).touch;
                let width = if touch { 140.0 } else { 120.0 };
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 4.0;
                let (rect, _) = ui.allocate_exact_size(vec2(width, 3.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 0.0, accent);
                ui.vertical_centered(body).inner
            })
            .inner
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_scale_handles_silence_headroom_and_clipping() {
        assert_eq!(meter_fraction(0.0), 0.0);
        assert_eq!(meter_fraction(0.001), 0.0);
        assert!((meter_fraction(1.0) - 1.0).abs() < f32::EPSILON);
        assert_eq!(meter_fraction(2.0), 1.0);
        assert_eq!(meter_fraction(f32::NAN), 0.0);
        assert_eq!(db_text(0.0), "-∞ dB");
        assert_eq!(db_text(1.0), "+0.0 dB");
        assert_eq!(db_text(2.0), "+6.0 dB");
    }
}
