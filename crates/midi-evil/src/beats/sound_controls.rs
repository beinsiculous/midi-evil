//! The controls beside the pads: the bank, and the page shown under it — playing, editing the
//! chosen pad's sound, or the output. Every value is the application's one parameter control, and
//! every name says the pad or the bus it is of. A command keeps its button when it cannot act,
//! since a disabled button is no Tab stop, and says why when it is pressed.

use eframe::egui::{self, Response, RichText, UiBuilder, vec2};
use evil_beats::{DrumBus, DrumFilter, DrumKit, KitPad, SampleDirection};
use evil_synth::FilterMode;

use super::drawing::waveform;
use super::{Action, BankCommand, BeatsPage, FocusNext, Page};
use crate::{
    accessibility::{self, Accessible},
    controls::{self, ListItems, Rail, ShowList, Unit},
    effect_ui::{self, EffectType},
    speech::{
        mixer::EffectPlace,
        pads::{self as speech, Control, Place},
    },
    theme,
};

/// The least of a time that starts at zero, and what times are kept to.
const MILLISECOND: f64 = 0.001;

/// What this frame's controls did.
#[derive(Default)]
pub(super) struct Heard {
    pub action: Option<Action>,
    pub asked: Option<BankCommand>,
    pub pad_changed: bool,
    pub bank_changed: bool,
    pub said: Vec<String>,
}

/// Draws under ids of its own, which what is drawn above it does not shift: a button here keeps
/// the focus though the controls over it come and go with the pad.
fn in_its_own_place<R>(
    ui: &mut egui::Ui,
    place: &'static str,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope_builder(
        UiBuilder::new().scope_id(egui::Id::unique(("pads", place))),
        contents,
    )
    .inner
}

fn gain(
    ui: &mut egui::Ui,
    value: &mut f32,
    id: impl std::hash::Hash + std::fmt::Debug,
    caption: &str,
    name: &str,
) -> Response {
    let width = ui.available_width();
    ui.add(Rail::new(value, 0.0..=1.0, id, caption, name, width).unit(Unit::Percent))
}

fn pan(ui: &mut egui::Ui, value: &mut f32, at: Place) -> Response {
    let width = ui.available_width();
    ui.add(Rail::new(
        value,
        -1.0..=1.0,
        ("pan", id_of(at)),
        "PAN",
        &speech::control_name(at, Control::Pan),
        width,
    ))
}

/// What a place's controls are known by. It is the same for every pad, so a control keeps the
/// focus while another pad is chosen under it, as a strike does.
fn id_of(at: Place) -> usize {
    match at {
        Place::Pad(_) => 0,
        Place::Bus(index) => index + 1,
    }
}

/// A list beside its caption, named for its place.
fn list(
    ui: &mut egui::Ui,
    at: Place,
    control: Control,
    caption: &str,
    chosen: &str,
    items: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(caption).size(theme::CAPTION));
        egui::ComboBox::from_id_salt(("pads-list", id_of(at), caption))
            .selected_text(chosen)
            .show_list(
                ui,
                &speech::control_name(at, control),
                &speech::control_menu(at, control),
                items,
            );
    });
}

impl BeatsPage {
    /// The whole column, in a scroll area that keeps the focused control in sight.
    pub(super) fn sound_controls(
        &mut self,
        ui: &mut egui::Ui,
        body_height: f32,
        heard: &mut Heard,
    ) {
        crate::layout::scroll_bars_beside(ui);
        let scroll = egui::ScrollArea::vertical()
            .id_salt("beats-controls")
            .max_height(body_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                accessibility::following_the_focus(ui, |ui| {
                    // In a low view its room is the controls'.
                    if body_height >= 420.0 {
                        ui.vertical_centered(|ui| {
                            let width = if body_height < 560.0 { 105.0 } else { 150.0 };
                            ui.image((self.badge.id(), vec2(width, width * 0.6)));
                        });
                    }
                    self.bank_controls(ui, heard);
                    match self.page {
                        Page::Play => self.play_page(ui, heard),
                        Page::Edit => self.edit_page(ui, heard),
                        Page::Mix => self.output_page(ui, heard),
                    }
                });
            });
        accessibility::name_scroll_bars(ui.ctx(), scroll.id, speech::PAD_CONTROLS);
        if heard.pad_changed {
            self.edits.pad_edited(self.selected);
        }
        if heard.bank_changed {
            self.edits.bank_edited();
        }
    }

    fn bank_controls(&mut self, ui: &mut egui::Ui, heard: &mut Heard) {
        let bank_label = match (self.track_index, self.edits.unsaved()) {
            (Some(track), true) => format!("BANK / TRACK {:02} / UNSAVED", track + 1),
            (Some(track), false) => format!("BANK / TRACK {:02}", track + 1),
            (None, true) => "BANK / UNSAVED CHANGES".to_owned(),
            (None, false) => "BANK".to_owned(),
        };
        theme::label(ui, bank_label);
        let name = ui
            .add(egui::TextEdit::singleline(&mut self.kit.name).align(egui::Align2::LEFT_CENTER))
            .named(speech::BANK_NAME);
        theme::outline_field(ui, &name);
        heard.bank_changed |= name.changed();
        if self
            .focus_next
            .take_if(|next| *next == FocusNext::BankName)
            .is_some()
        {
            name.request_focus();
        }
        ui.horizontal(|ui| {
            if ui.button("Open bank").clicked() {
                heard.action = Some(Action::Open);
            }
            if ui.button("Save bank").clicked() {
                heard.action = Some(Action::Save);
            }
        });
    }

    fn bank_gain(&mut self, ui: &mut egui::Ui, heard: &mut Heard) {
        heard.bank_changed |= gain(
            ui,
            &mut self.kit.gain,
            "bank-gain",
            "OUTPUT",
            speech::BANK_GAIN,
        )
        .changed();
    }

    fn play_page(&mut self, ui: &mut egui::Ui, heard: &mut Heard) {
        ui.horizontal(|ui| {
            if ui.button("New bank").clicked() {
                heard.action = Some(Action::New);
            }
            if ui.button("Lab kit").clicked() {
                heard.action = Some(Action::Starter);
            }
        });
        ui.add_space(8.0);
        theme::section(ui, "AUTO BEAT", theme::RED, |ui| {
            controls::switch(
                ui,
                "pad-repeat",
                &mut self.repeat,
                "REPEAT",
                speech::REPEAT_HELD_PADS,
            );
            ui.label(
                RichText::new(format!("{:.1} BPM / song tempo", self.tempo_bpm))
                    .small()
                    .color(theme::MUTED),
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new("RATE").size(theme::CAPTION));
                egui::ComboBox::from_id_salt("pad-repeat-rate")
                    .selected_text(speech::rate_item(self.rate))
                    .show_list(ui, speech::AUTO_BEAT_RATE, speech::AUTO_BEAT_RATES, |ui| {
                        for rate in [1, 2, 4, 8, 16, 32] {
                            ui.list_value(&mut self.rate, rate, speech::rate_item(rate));
                        }
                    });
            });
        });
        ui.add_space(8.0);
        let width = ui.available_width();
        ui.add(Rail::new(
            &mut self.velocity,
            1..=127,
            "pad-velocity",
            "VELOCITY",
            speech::VELOCITY,
            width,
        ));
        self.bank_gain(ui, heard);
        ui.label(
            RichText::new("Hold a pad for rolls.\nRight-click a pad to edit its sound.")
                .small()
                .color(theme::MUTED),
        );
    }

    fn pad_heading(&self, ui: &mut egui::Ui, subject: &str) {
        ui.add_space(8.0);
        theme::label(ui, format!("PAD {:02} / {subject}", self.selected + 1));
        if self.kit.pads[self.selected].is_none() {
            ui.label("Empty pad. Load a WAV or AIFF to give it a voice.");
        }
    }

    fn edit_page(&mut self, ui: &mut egui::Ui, heard: &mut Heard) {
        self.pad_heading(ui, "SOUND");
        let slot = self.selected;
        if let Some(pad) = &mut self.kit.pads[slot] {
            // Each pad's name is a field of its own, with its own cursor and undo.
            let name = ui
                .add(
                    egui::TextEdit::singleline(&mut pad.voice.name)
                        .align(egui::Align2::LEFT_CENTER)
                        .id(egui::Id::unique(("pad-name", slot))),
                )
                .named(speech::control_name(Place::Pad(slot), Control::Name));
            theme::outline_field(ui, &name);
            heard.pad_changed |= name.changed();
            waveform(ui, &self.peaks[slot], 54.0, theme::track_color(slot / 4));
            let voice = &pad.voice;
            ui.label(
                RichText::new(format!(
                    "{:.2} s / {} Hz / {}",
                    voice.samples.len() as f32 / voice.sample_rate as f32,
                    voice.sample_rate,
                    if voice.is_stereo() { "stereo" } else { "mono" }
                ))
                .small()
                .color(theme::MUTED),
            );
            playback_controls(ui, pad, slot, heard);
            envelope_controls(ui, pad, slot, heard);
            heard.pad_changed |= filter_controls(ui, &mut pad.voice.filter, Place::Pad(slot));
            heard.pad_changed |= pad_gain(ui, pad, slot);
        }
        in_its_own_place(ui, "commands", |ui| {
            for row in [
                [
                    ("Load WAV/AIFF", Action::Import),
                    ("Save WAV", Action::Export),
                ],
                [
                    ("Crop to trim", Action::Crop),
                    ("Normalize", Action::Normalize),
                ],
            ] {
                ui.horizontal(|ui| {
                    for (text, action) in row {
                        if ui.button(text).clicked() {
                            heard.action = Some(action);
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button(speech::UNDO_SAMPLE_EDIT).clicked() {
                    heard.action = Some(Action::UndoSample);
                }
                let undoes = self.sample_undo.as_ref().map_or_else(String::new, |undo| {
                    format!("{} / pad {:02}", undo.edit().shown(), undo.slot() + 1)
                });
                ui.label(RichText::new(undoes).small().color(theme::MUTED));
            });
        });
        theme::label(ui, "SAMPLE EFFECT / DESTRUCTIVE");
        egui::ComboBox::from_id_salt("pad-sample-effect")
            .selected_text(EffectType::of(&self.sample_effect).label())
            .show_list(ui, speech::SAMPLE_EFFECT, speech::SAMPLE_EFFECTS, |ui| {
                for kind in EffectType::ALL {
                    if ui.list_label(false, kind.label()).clicked() {
                        self.sample_effect = kind.default_effect();
                    }
                }
            });
        controls::owner(ui, "pad-effect", |ui| {
            effect_ui::effect_controls(ui, &mut self.sample_effect, EffectPlace::Pad { pad: slot })
        });
        in_its_own_place(ui, "effect-commands", |ui| {
            if ui.button("Apply effect to sample").clicked() {
                heard.action = Some(Action::ApplyEffect);
            }
            ui.label(
                RichText::new(
                    "Effect tails are kept; trim and playback modes are preserved. \
                     One-step undo is available.",
                )
                .small()
                .color(theme::MUTED),
            );
            if ui.button("Clear pad").clicked() {
                heard.action = Some(Action::Clear);
            }
        });
    }

    fn output_page(&mut self, ui: &mut egui::Ui, heard: &mut Heard) {
        self.pad_heading(ui, "STEREO OUTPUT");
        let slot = self.selected;
        if let Some(pad) = &mut self.kit.pads[slot] {
            let at = Place::Pad(slot);
            ui.label(&pad.voice.name);
            heard.pad_changed |= pad_gain(ui, pad, slot);
            heard.pad_changed |= pan(ui, &mut pad.pan, at).changed();
            if mute(ui, &mut pad.muted, at).changed() {
                heard.pad_changed = true;
                heard
                    .said
                    .push(speech::mute_changed(at, &pad.voice.name, pad.muted));
            }
            for (bus, send) in pad.bus_sends.iter_mut().enumerate() {
                heard.pad_changed |= gain(
                    ui,
                    send,
                    ("pad-send", bus),
                    &format!("BUS {} SEND", bus + 1),
                    &speech::control_name(at, Control::Send(bus)),
                )
                .changed();
            }
        }
        ui.separator();
        theme::label(ui, "BANK OUTPUT");
        self.bank_gain(ui, heard);
        ui.label(
            RichText::new("Stereo / default audio device")
                .small()
                .color(theme::MUTED),
        );
        ui.separator();
        theme::label(ui, "TRG BUSES");
        bus_controls(ui, &mut self.kit, heard);
    }
}

fn bus_controls(ui: &mut egui::Ui, kit: &mut DrumKit, heard: &mut Heard) {
    for (index, bus) in kit.buses.iter_mut().enumerate() {
        let at = Place::Bus(index);
        theme::label(ui, format!("BUS {}", index + 1));
        let DrumBus {
            filter,
            gain: bus_gain,
            pan: bus_pan,
            muted,
        } = bus;
        heard.bank_changed |= gain(
            ui,
            bus_gain,
            ("bus-gain", index),
            "GAIN",
            &speech::control_name(at, Control::Gain),
        )
        .changed();
        heard.bank_changed |= pan(ui, bus_pan, at).changed();
        if mute(ui, muted, at).changed() {
            heard.bank_changed = true;
            heard.said.push(speech::mute_changed(at, "", *muted));
        }
        heard.bank_changed |= filter_controls(ui, filter, at);
    }
}

fn mute(ui: &mut egui::Ui, muted: &mut bool, at: Place) -> Response {
    controls::switch(
        ui,
        ("pads-mute", id_of(at)),
        muted,
        "MUTE",
        &speech::control_name(at, Control::Mute),
    )
}

fn pad_gain(ui: &mut egui::Ui, pad: &mut KitPad, slot: usize) -> bool {
    gain(
        ui,
        &mut pad.voice.gain,
        "pad-gain",
        "GAIN",
        &speech::control_name(Place::Pad(slot), Control::Gain),
    )
    .changed()
}

/// The trim, the direction, the loop and the choke group.
fn playback_controls(ui: &mut egui::Ui, pad: &mut KitPad, slot: usize, heard: &mut Heard) {
    let at = Place::Pad(slot);
    let voice = &mut pad.voice;
    let frames = voice.samples.len();
    let sample_rate = voice.sample_rate;
    let words = |frame: f64| speech::trim_value(frame as usize, sample_rate);
    let help = speech::trim_help(sample_rate);
    // A frame is too little to hear moved: a step is a thousandth of a second of them.
    let step = (f64::from(sample_rate) * MILLISECOND).round().max(1.0);
    let width = ui.available_width();
    let mut start = voice.playback_start_frame.min(frames - 1);
    let mut end = voice.playback_range().end;
    let mut trimmed = ui
        .add(
            Rail::new(
                &mut start,
                0..=frames - 1,
                "pad-trim-start",
                "START",
                &speech::control_name(at, Control::TrimStart),
                width,
            )
            .step(step)
            .words(&words)
            .help(&help),
        )
        .changed();
    // A start moved past the end takes the end with it.
    end = end.max(start + 1);
    trimmed |= ui
        .add(
            Rail::new(
                &mut end,
                start + 1..=frames,
                "pad-trim-end",
                "END",
                &speech::control_name(at, Control::TrimEnd),
                width,
            )
            .step(step)
            .words(&words)
            .help(&help),
        )
        .changed();
    if trimmed {
        voice.playback_start_frame = start;
        voice.playback_end_frame = (end < frames).then_some(end);
        heard.pad_changed = true;
    }
    let directions = [
        (SampleDirection::Forward, "Forward"),
        (SampleDirection::Reverse, "Reverse"),
    ];
    let chosen = match voice.direction {
        SampleDirection::Forward => "Forward",
        SampleDirection::Reverse => "Reverse",
    };
    list(ui, at, Control::Direction, "DIRECTION", chosen, |ui| {
        for (direction, label) in directions {
            heard.pad_changed |= ui
                .list_value(&mut voice.direction, direction, label)
                .changed();
        }
    });
    if controls::switch(
        ui,
        "pad-loop",
        &mut voice.loop_enabled,
        "LOOP",
        &speech::control_name(at, Control::Loop),
    )
    .changed()
    {
        if voice.loop_enabled && pad.gate_seconds.is_none() {
            pad.gate_seconds = Some(1.0);
        }
        heard.pad_changed = true;
    }
    let groups = ["Off", "Group 1", "Group 2"];
    let chosen = groups.get(usize::from(pad.choke_group)).unwrap_or(&"Off");
    list(ui, at, Control::ChokeGroup, "CHOKE", chosen, |ui| {
        for (group, label) in (0..).zip(groups) {
            heard.pad_changed |= ui.list_value(&mut pad.choke_group, group, label).changed();
        }
    });
    heard.pad_changed |= ui
        .add(
            Rail::new(
                &mut pad.voice.tuning_semitones,
                -48.0..=48.0,
                "pad-tuning",
                "TUNE",
                &speech::control_name(at, Control::Tuning),
                width,
            )
            .unit(Unit::Semitones)
            .step(1.0),
        )
        .changed();
}

/// The envelope and the gate, whose release is heard only where there is a gate to end.
fn envelope_controls(ui: &mut egui::Ui, pad: &mut KitPad, slot: usize, heard: &mut Heard) {
    let at = Place::Pad(slot);
    let name = |control| speech::control_name(at, control);
    let envelope = &mut pad.voice.envelope;
    heard.pad_changed |= time(
        ui,
        &mut envelope.attack_seconds,
        "pad-attack",
        "ATTACK",
        &name(Control::Attack),
    );
    heard.pad_changed |= time(
        ui,
        &mut envelope.decay_seconds,
        "pad-decay",
        "DECAY",
        &name(Control::Decay),
    );
    heard.pad_changed |= gain(
        ui,
        &mut envelope.sustain_level,
        "pad-sustain",
        "SUSTAIN",
        &name(Control::Sustain),
    )
    .changed();
    let looped = pad.voice.loop_enabled;
    let mut gated = pad.gate_seconds.is_some() || looped;
    let gate = controls::switch(
        ui,
        "pad-gate",
        &mut gated,
        "GATE",
        &name(Control::TimedGate),
    );
    if gate.changed() && looped {
        // It is still on, and says so: only what was pressed drew it off.
        ui.ctx().accesskit_node_builder(gate.id, |node| {
            node.set_toggled(egui::accesskit::Toggled::True);
        });
        heard
            .said
            .push(speech::loop_needs_its_gate(slot, &pad.voice.name));
    } else if gate.changed() {
        pad.gate_seconds = gated.then_some(0.1);
        heard.pad_changed = true;
    }
    if let Some(length) = &mut pad.gate_seconds {
        let width = ui.available_width();
        heard.pad_changed |= ui
            .add(
                Rail::new(
                    length,
                    MILLISECOND..=30.0,
                    "pad-gate-length",
                    "LENGTH",
                    &name(Control::GateLength),
                    width,
                )
                .unit(Unit::Seconds)
                .step(MILLISECOND)
                .logarithmic_from(MILLISECOND),
            )
            .changed();
        heard.pad_changed |= time(
            ui,
            &mut pad.voice.envelope.release_seconds,
            "pad-release",
            "RELEASE",
            &name(Control::Release),
        );
    }
}

/// One of the envelope's times.
fn time(ui: &mut egui::Ui, value: &mut f32, id: &str, caption: &str, name: &str) -> bool {
    let width = ui.available_width();
    ui.add(
        Rail::new(value, 0.0..=60.0, id, caption, name, width)
            .unit(Unit::Seconds)
            .step(MILLISECOND)
            .logarithmic_from(MILLISECOND),
    )
    .changed()
}

fn filter_controls(ui: &mut egui::Ui, filter: &mut Option<DrumFilter>, at: Place) -> bool {
    let mut changed = false;
    let mut enabled = filter.is_some();
    if controls::switch(
        ui,
        ("drum-filter", id_of(at)),
        &mut enabled,
        "FILTER",
        &speech::control_name(at, Control::Filter),
    )
    .changed()
    {
        *filter = enabled.then(DrumFilter::default);
        changed = true;
    }
    let Some(settings) = filter else {
        return changed;
    };
    let width = ui.available_width();
    changed |= ui
        .add(
            Rail::new(
                &mut settings.cutoff_hz,
                1.0..=96_000.0,
                ("filter-cutoff", id_of(at)),
                "CUTOFF",
                &speech::control_name(at, Control::FilterCutoff),
                width,
            )
            .unit(Unit::Hertz)
            .step(1.0)
            .logarithmic_from(1.0),
        )
        .changed();
    changed |= ui
        .add(Rail::new(
            &mut settings.resonance,
            0.0..=1.0,
            ("filter-resonance", id_of(at)),
            "RESONANCE",
            &speech::control_name(at, Control::FilterResonance),
            width,
        ))
        .changed();
    let modes = [
        (FilterMode::LowPass, "Low-pass"),
        (FilterMode::BandPass, "Band-pass"),
        (FilterMode::HighPass, "High-pass"),
    ];
    let chosen = match settings.mode {
        FilterMode::LowPass => "Low-pass",
        FilterMode::BandPass => "Band-pass",
        FilterMode::HighPass => "High-pass",
    };
    list(ui, at, Control::FilterMode, "MODE", chosen, |ui| {
        for (mode, label) in modes {
            changed |= ui.list_value(&mut settings.mode, mode, label).changed();
        }
    });
    let chosen = format!("{} dB/oct", settings.stages * 6);
    list(ui, at, Control::FilterSlope, "SLOPE", &chosen, |ui| {
        for (stages, label) in [(2, "12 dB/oct"), (4, "24 dB/oct")] {
            changed |= ui.list_value(&mut settings.stages, stages, label).changed();
        }
    });
    changed
}
