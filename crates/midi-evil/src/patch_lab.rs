use crate::controls::{self, Knob, ListItems, ShowList, Unit};
use crate::speech::mixer::EffectPlace;
use std::path::Path;

use crate::dialogs::Dialogs;
#[cfg(not(target_arch = "wasm32"))]
use crate::dialogs::FileDialog;
use crate::{effect_ui, sample_recorder::SampleRecorder, theme};
use eframe::egui::{self, ComboBox, DragValue, Ui};

use evil_synth::{
    AuxEnvelope, CENTERED_PERFORMANCE_VALUES, Delay, Envelope, FilterMode, Lfo, LfoDestination,
    LfoPhaseSync, LfoWaveform, Oscillator, OscillatorMode, PERFORMANCE_ROUTE_LIMIT, Patch,
    PerformanceDestination, PerformanceRoute, PerformanceSource, SampleDirection, SampleOscillator,
    SampleZone, VoiceMode, Waveform, Waveshaper,
};

pub struct PatchLab {
    pub patch: Patch,
    pub file_name: String,
    pub track_index: usize,
    original_patch: Patch,
    comparison: Option<Patch>,
    unassigned: bool,
    pub page: PatchPage,
    slicing: SliceControls,
    recording: Option<SampleRecorder>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PatchPage {
    Voice,
    Samples,
    Modulation,
    Effects,
    Performance,
}

#[derive(Clone, Copy)]
struct SliceControls {
    count: usize,
    low_key: u8,
    high_key: u8,
}

impl Default for SliceControls {
    fn default() -> Self {
        Self {
            count: 4,
            low_key: 0,
            high_key: 127,
        }
    }
}

impl PatchLab {
    pub fn new(patch: Patch, file_name: String, track_index: usize) -> Self {
        Self {
            original_patch: patch.clone(),
            comparison: None,
            unassigned: false,
            patch,
            file_name,
            track_index,
            page: PatchPage::Voice,
            slicing: SliceControls::default(),
            recording: None,
        }
    }

    pub fn draft(patch: Patch, file_name: String, track_index: usize) -> Self {
        let mut lab = Self::new(patch, file_name, track_index);
        lab.unassigned = true;
        lab
    }

    pub fn new_preset(track_index: usize) -> Self {
        Self::draft(Patch::default(), "untitled.json".to_owned(), track_index)
    }

    pub fn is_comparing(&self) -> bool {
        self.comparison.is_some()
    }

    pub fn toggle_compare(&mut self) {
        if let Some(edited) = self.comparison.take() {
            self.patch = edited;
        } else {
            self.comparison = Some(std::mem::replace(
                &mut self.patch,
                self.original_patch.clone(),
            ));
        }
    }

    fn restore_edited_patch(&mut self) {
        if self.is_comparing() {
            self.toggle_compare();
        }
    }

    pub fn duplicate(&mut self) {
        self.restore_edited_patch();
        self.unassigned = true;
        self.file_name = duplicate_file_name(&self.file_name);
        self.original_patch = self.patch.clone();
    }

    pub fn reset(&mut self) {
        self.comparison = None;
        self.patch = self.original_patch.clone();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn mark_saved(&mut self, file_name: String) {
        self.restore_edited_patch();
        self.unassigned = false;
        self.file_name = file_name;
        self.original_patch = self.patch.clone();
    }

    pub fn save_file_name(&self) -> &str {
        Path::new(&self.file_name)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("untitled.json")
    }

    pub fn recording_active(&self) -> bool {
        self.recording.is_some()
    }

    pub fn has_unsaved_changes(&self) -> bool {
        let edited = self.comparison.as_ref().unwrap_or(&self.patch);
        self.unassigned || edited != &self.original_patch || self.recording_active()
    }

    pub fn start_recording(&mut self) -> Result<String, String> {
        if self.recording.is_some() {
            return Err("microphone recording is already active".to_owned());
        }
        self.recording = Some(SampleRecorder::start()?);
        Ok("Recording microphone into Osc A; stop to embed the sample".to_owned())
    }

    pub fn stop_recording(&mut self) -> Result<String, String> {
        let recorder = self
            .recording
            .take()
            .ok_or_else(|| "microphone recording is not active".to_owned())?;
        let sample = recorder.finish()?;
        let oscillator = &mut self.patch.oscillators[0];
        oscillator.sample = Some(sample);
        oscillator.sample_zones.clear();
        oscillator.waveform = Waveform::Sample;
        Ok("Embedded microphone recording in Osc A; use Save & assign to keep it".to_owned())
    }
}

fn duplicate_file_name(file_name: &str) -> String {
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("untitled");
    let duplicate = format!("{stem}-copy.json");
    path.with_file_name(duplicate)
        .to_string_lossy()
        .into_owned()
}

pub fn tabs(ui: &mut Ui, lab: &mut PatchLab) {
    ui.horizontal_wrapped(|ui| {
        for (page, title) in [
            (PatchPage::Voice, "VOICE & FILTER"),
            (PatchPage::Samples, "SAMPLES"),
            (PatchPage::Modulation, "MODULATION"),
            (PatchPage::Effects, "INSERT FX"),
            (PatchPage::Performance, "PERFORMANCE"),
        ] {
            #[expect(clippy::disallowed_methods, reason = "a page tab, not a list's item")]
            ui.selectable_value(&mut lab.page, page, title);
        }
    });
}

pub fn show(ui: &mut Ui, lab: &mut PatchLab, dialogs: &mut dyn Dialogs) -> Option<String> {
    let mut message = None;
    let patch = &mut lab.patch;
    egui::CollapsingHeader::new("PRESET / OUTPUT")
        .default_open(false)
        .show(ui, |ui| show_output(ui, patch));
    ui.add_space(8.0);
    match lab.page {
        PatchPage::Voice => {
            if ui.available_width() >= 1_000.0 {
                ui.columns(2, |columns| {
                    theme::section(&mut columns[0], "01 / OSCILLATOR BANK", theme::RED, |ui| {
                        show_voice(ui, patch)
                    });
                    theme::section(
                        &mut columns[1],
                        "02 / ENVELOPE & FILTER",
                        theme::IVORY,
                        |ui| show_shape(ui, patch),
                    );
                });
            } else {
                theme::section(ui, "01 / OSCILLATOR BANK", theme::RED, |ui| {
                    show_voice(ui, patch)
                });
                ui.add_space(10.0);
                theme::section(ui, "02 / ENVELOPE & FILTER", theme::IVORY, |ui| {
                    show_shape(ui, patch)
                });
            }
        }
        PatchPage::Samples => {
            theme::section(ui, "SAMPLE OSCILLATOR / KEY MAPPING", theme::RED, |ui| {
                message = show_samples(ui, patch, &mut lab.slicing, dialogs);
            })
        }
        PatchPage::Modulation => {
            theme::section(ui, "ENVELOPES / MODULATION MATRIX", theme::PURPLE, |ui| {
                show_motion(ui, patch)
            })
        }
        PatchPage::Effects => theme::section(ui, "INSTRUMENT INSERTS", theme::GREEN, |ui| {
            show_effects(ui, patch)
        }),
        PatchPage::Performance => theme::section(ui, "PERFORMANCE PATCHBAY", theme::PURPLE, |ui| {
            show_performance_patchbay(ui, patch)
        }),
    }
    message
}

fn show_output(ui: &mut Ui, patch: &mut Patch) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Patch name");
        ui.add(egui::TextEdit::singleline(&mut patch.name).desired_width(200.0));
        ui.label("Sample rate");
        ui.add(DragValue::new(&mut patch.sample_rate).range(8_000..=192_000));
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::Slider::new(&mut patch.gain, 0.0..=1.0).text("Gain"));
        controls::switch(
            ui,
            "pitch-tracking",
            &mut patch.pitch_tracking,
            "KEY TRACK",
            "Pitch tracking",
        );
        ui.label("Duration");
        ui.add(DragValue::new(&mut patch.duration_seconds).range(0.001..=60.0));
    });
    ui.horizontal_wrapped(|ui| {
        for (index, gain) in patch.send_gains.iter_mut().enumerate() {
            ui.add(
                egui::Slider::new(gain, 0.0..=1.0).text(format!("Send {} preset level", index + 1)),
            );
        }
    })
    .response
    .on_hover_text("Saved with the patch and applied when it is assigned; later mixer edits stay with the project");
    ui.horizontal_wrapped(|ui| {
        let mut has_program = patch.midi_program.is_some();
        if controls::switch(ui, "general-midi-program", &mut has_program, "GM", "General MIDI program")
            .changed()
        {
            patch.midi_program = has_program.then_some(80);
        }
        if let Some(program) = &mut patch.midi_program {
            ui.add(DragValue::new(program).range(0..=127));
        }
        ui.label("Bend range");
        ui.add(DragValue::new(&mut patch.pitch_bend_range_semitones).range(0.01..=24.0))
            .on_hover_text("Standalone patch default. The track's Performance bend range controls the live keyboard.");
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::Slider::new(&mut patch.pitch_gain_per_octave, -2.0..=2.0).text("Gain / octave"),
        )
        .on_hover_text("Positive values favor low notes; zero keeps gain even across the keyboard");
        ui.label("Noise seed");
        ui.add(DragValue::new(&mut patch.seed));
    });
    ui.label(
        egui::RichText::new(
            "Voice edits sound on the next note · Save & assign updates this draft to the track",
        )
        .small()
        .color(theme::MUTED),
    );
}

fn show_performance(ui: &mut Ui, patch: &mut Patch) {
    ui.heading("Glide & accent");
    ui.add(egui::Slider::new(&mut patch.velocity_exponent, 0.0..=4.0).text("Velocity response"))
        .on_hover_text("1 is linear; higher values make soft notes quieter");
    ui.add(
        egui::Slider::new(&mut patch.velocity_filter_octaves, -4.0..=4.0).text("Velocity → cutoff"),
    )
    .on_hover_text("Filter response to note velocity, in octaves");
    ui.add(
        DragValue::new(&mut patch.glide_seconds)
            .range(0.0..=60.0)
            .speed(0.01)
            .prefix("Glide ")
            .suffix(" s"),
    );
    ui.add(
        DragValue::new(&mut patch.accent_velocity_threshold)
            .range(0..=127)
            .prefix("Accent velocity ≥ "),
    )
    .on_hover_text(
        "Zero disables accent. Play harder than this threshold to brighten and boost the note.",
    );
    ui.add(
        egui::Slider::new(&mut patch.accent_filter_octaves, -12.0..=12.0)
            .text("Accent cutoff (octaves)"),
    );
    ui.add(egui::Slider::new(&mut patch.accent_gain, 0.0..=1.0).text("Accent gain"));
}

fn show_modal_partials(ui: &mut Ui, patch: &mut Patch) {
    egui::CollapsingHeader::new(format!("Modal partials ({})", patch.modal_partials.len()))
        .id_salt("modal-partials")
        .show(ui, |ui| {
            controls::switch(
                ui,
                "modal-one-shot",
                &mut patch.modal_one_shot,
                "RING OUT",
                "Let partials ring after note release",
            );
            ui.label(
                "Inharmonic, decaying tones for bells and mallets. Ratios follow the note pitch.",
            );
            let mut remove = None;
            for (index, partial) in patch.modal_partials.iter_mut().enumerate() {
                ui.push_id(index, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{}", index + 1));
                        ui.add(
                            DragValue::new(&mut partial.ratio)
                                .range(0.01..=64.0)
                                .speed(0.01)
                                .prefix("Ratio "),
                        );
                        ui.add(
                            DragValue::new(&mut partial.amplitude)
                                .range(0.0..=1.0)
                                .speed(0.01)
                                .prefix("Level "),
                        );
                        ui.add(
                            DragValue::new(&mut partial.decay_seconds)
                                .range(0.001..=60.0)
                                .speed(0.01)
                                .prefix("Decay ")
                                .suffix(" s"),
                        );
                        ui.add(
                            DragValue::new(&mut partial.pitch_gain_per_octave)
                                .range(-2.0..=2.0)
                                .speed(0.01)
                                .prefix("Gain / octave "),
                        );
                        if ui.button("Remove").clicked() {
                            remove = Some(index);
                        }
                    });
                });
            }
            if let Some(index) = remove {
                patch.modal_partials.remove(index);
            }
            if ui
                .add_enabled(
                    patch.modal_partials.len() < 16,
                    egui::Button::new("Add partial"),
                )
                .clicked()
            {
                patch.modal_partials.push(Default::default());
            }
        });
}

fn show_voice(ui: &mut Ui, patch: &mut Patch) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Voice mode");
        ComboBox::from_id_salt("voice_mode")
            .selected_text(format!("{:?}", patch.voice_mode))
            .show_list(ui, "Voice mode", "Voice modes", |ui| {
                for (label, mode) in [
                    ("Poly", VoiceMode::Poly),
                    ("Mono", VoiceMode::Mono),
                    ("Legato", VoiceMode::Legato),
                ] {
                    ui.list_value(&mut patch.voice_mode, mode, label);
                }
            });
        if patch.voice_mode == VoiceMode::Poly {
            let mut limited = patch.polyphony.is_some();
            if controls::switch(ui, "limit-polyphony", &mut limited, "POLY LIMIT", "Limit polyphony").on_hover_text("When limited, repeated pitches replace earlier voices. Otherwise pitches render independently, with 32 live voices.").changed() {
                patch.polyphony = limited.then_some(32);
            }
            if limited {
                let mut voices = patch.polyphony.unwrap_or(32);
                if ui
                    .add(egui::DragValue::new(&mut voices).range(1..=32))
                    .changed()
                {
                    patch.polyphony = Some(voices);
                }
                ui.label("voices").on_hover_text("Repeated pitches replace earlier voices");
            }
        }
        ui.label("Osc A/B mode");
        let mut mode = patch.effective_oscillator_mode();
        let previous_mode = mode;
        ComboBox::from_id_salt("oscillator_mode")
            .selected_text(format!("{mode:?}"))
            .show_list(ui, "Osc A/B mode", "Osc A/B modes", |ui| {
                for (label, value) in [
                    ("Mix", OscillatorMode::Mix),
                    ("Sync", OscillatorMode::Sync),
                    ("Ring 1", OscillatorMode::Ring),
                    ("Ring 2 · fixed Osc B key pitch", OscillatorMode::Ring2),
                ] {
                    ui.list_value(&mut mode, value, label);
                }
            });
        if mode != previous_mode {
            patch.oscillator_mode = mode;
            patch.sync =
                (mode == OscillatorMode::Sync).then(|| patch.sync.clone().unwrap_or_default());
            if mode != OscillatorMode::Mix && patch.oscillators.len() < 2 {
                patch.oscillators.push(Default::default());
            }
        }
    });
    ui.heading("Oscillators");
    let sample_oscillator = patch
        .oscillators
        .iter()
        .position(|oscillator| oscillator.waveform == Waveform::Sample);
    for (index, oscillator) in patch.oscillators.iter_mut().enumerate() {
        let label = match index {
            0 => "Osc A".to_owned(),
            1 => "Osc B".to_owned(),
            _ => format!("Auxiliary oscillator {}", index - 1),
        };
        egui::CollapsingHeader::new(label)
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Waveform");
                    ComboBox::from_id_salt(("waveform", index))
                        .selected_text(oscillator.waveform.label())
                        .show_list(
                            ui,
                            &format!("Oscillator {} waveform", index + 1),
                            "Waveforms",
                            |ui| {
                                for waveform in Waveform::BASIC {
                                    ui.list_value(
                                        &mut oscillator.waveform,
                                        waveform,
                                        waveform.label(),
                                    );
                                }
                                ui.list_value(
                                    &mut oscillator.waveform,
                                    Waveform::SquareNaive,
                                    Waveform::SquareNaive.label(),
                                );
                                if (oscillator.sample.is_some()
                                    || !oscillator.sample_zones.is_empty())
                                    && sample_oscillator
                                        .is_none_or(|sample_index| sample_index == index)
                                {
                                    ui.list_value(
                                        &mut oscillator.waveform,
                                        Waveform::Sample,
                                        "Sample",
                                    );
                                }
                            },
                        );
                });
                controls::owner(ui, ("oscillator", index), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(Knob::new(
                            &mut oscillator.amplitude,
                            0.0..=1.0,
                            "amplitude",
                            "LEVEL",
                            &format!("Oscillator {} amplitude", index + 1),
                        ));
                        ui.add(
                            Knob::new(
                                &mut oscillator.start_frequency_hz,
                                0.01..=patch.sample_rate as f32 * 0.49,
                                "start-frequency",
                                "START",
                                &format!("Oscillator {} start frequency", index + 1),
                            )
                            .unit(Unit::Hertz)
                            .step(1.0)
                            .logarithmic(),
                        );
                        ui.add(
                            Knob::new(
                                &mut oscillator.end_frequency_hz,
                                0.01..=patch.sample_rate as f32 * 0.49,
                                "end-frequency",
                                "END",
                                &format!("Oscillator {} end frequency", index + 1),
                            )
                            .unit(Unit::Hertz)
                            .step(1.0)
                            .logarithmic(),
                        );
                        ui.add(
                            Knob::new(
                                &mut oscillator.detune_cents,
                                -2_400.0..=2_400.0,
                                "detune",
                                "DETUNE",
                                &format!("Oscillator {} detune", index + 1),
                            )
                            .unit(Unit::Cents)
                            .step(1.0),
                        );
                        if matches!(
                            oscillator.waveform,
                            Waveform::Square | Waveform::SquareNaive
                        ) {
                            ui.add(Knob::new(
                                &mut oscillator.pulse_width,
                                0.01..=0.99,
                                "pulse-width",
                                "WIDTH",
                                &format!("Oscillator {} pulse width", index + 1),
                            ));
                        }
                    });
                });
                if oscillator.waveform == Waveform::Sample {
                    ui.label("Edit audio, playback bounds and key zones in Samples.");
                }
            });
    }
    ui.horizontal_wrapped(|ui| {
        if patch.oscillators.len() < 8 && ui.button("Add oscillator").clicked() {
            patch.oscillators.push(Default::default());
        }
        if patch.oscillators.len() > 1
            && (!matches!(
                patch.effective_oscillator_mode(),
                OscillatorMode::Ring | OscillatorMode::Ring2
            ) || patch.oscillators.len() > 2)
            && ui.button("Remove last oscillator").clicked()
        {
            patch.oscillators.pop();
        }
    });

    if patch.uses_sync() {
        ui.heading("Oscillator sync");
        let sync = patch.sync.get_or_insert_with(Default::default);
        ui.add(egui::Slider::new(&mut sync.ratio, 0.01..=16.0).text("Base ratio"));
        ui.horizontal_wrapped(|ui| {
            controls::switch(ui, "octave-sync-modulation", &mut sync.modulation_octaves, "OCT SYNC", "Octave sync modulation");
            ui.add(
                DragValue::new(&mut sync.dc_block_hz)
                    .range(0.0..=200.0)
                    .speed(0.5)
                    .prefix("Sync DC block ")
                    .suffix(" Hz"),
            )
            .on_hover_text(
                "High-pass filter per voice before the envelope to clean up collapsed sync waveforms; zero disables it",
            );
        });
    }

    ui.heading("Unison");
    let mut unison_enabled = patch.unison.is_some();
    if controls::switch(
        ui,
        "enable-unison",
        &mut unison_enabled,
        "UNISON",
        "Enable unison",
    )
    .changed()
    {
        patch.unison = unison_enabled.then(Default::default);
    }
    if let Some(unison) = &mut patch.unison {
        ui.horizontal_wrapped(|ui| {
            ui.label("Voices");
            ui.add(DragValue::new(&mut unison.voices).range(1..=8));
            ui.add(
                Knob::new(
                    &mut unison.detune_cents,
                    0.0..=100.0,
                    "unison-detune",
                    "DETUNE",
                    "Unison detune",
                )
                .unit(Unit::Cents)
                .step(1.0),
            );
        });
    }
    show_performance(ui, patch);
    show_modal_partials(ui, patch);
}

fn show_samples(
    ui: &mut Ui,
    patch: &mut Patch,
    slicing: &mut SliceControls,
    dialogs: &mut dyn Dialogs,
) -> Option<String> {
    let mut message = None;
    ui.label("Load WAV / AIFF, record the microphone, or resample the song section into Osc A.");
    ui.label(
        "One sample oscillator per patch · Save & assign keeps embedded audio with the patch.",
    );
    let sample_oscillator = patch
        .oscillators
        .iter()
        .position(|osc| osc.waveform == Waveform::Sample);
    for (index, oscillator) in patch.oscillators.iter_mut().enumerate() {
        ui.push_id(("sample", index), |ui| {
            ui.heading(format!("Oscillator {}", index + 1));
            if oscillator.sample_zones.is_empty()
                && sample_oscillator.is_none_or(|sample_index| sample_index == index)
            {
                let button = if oscillator.sample.is_some() {
                    "Replace sample audio"
                } else {
                    "Load sample audio"
                };
                if ui.button(button).clicked()
                    && let Some(update) = choose_sample(dialogs, oscillator, index)
                {
                    message = Some(update);
                }
            }
            if oscillator.waveform == Waveform::Sample
                && let Some(update) = show_sample_mapping(ui, oscillator, index, slicing, dialogs)
            {
                message = Some(update);
            }
            if sample_oscillator.is_some_and(|active| active != index) {
                ui.label(
                    "Another oscillator is using samples. Change its waveform before loading here.",
                );
            }
        });
    }
    message
}

/// Asks for an audio file and loads it into the oscillator, saying what that came to; `None`
/// when nothing was chosen.
#[cfg(not(target_arch = "wasm32"))]
fn choose_sample(
    dialogs: &mut dyn Dialogs,
    oscillator: &mut Oscillator,
    index: usize,
) -> Option<String> {
    let path = FileDialog::new(dialogs)
        .add_filter("WAV / AIFF audio", &["wav", "aif", "aiff", "aifc"])
        .pick_file()?;
    Some(match import_sample(oscillator, index, &path) {
        Ok(message) => message,
        Err(error) => error.to_string(),
    })
}

/// The browser has no file system, and its dialogs choose nothing.
#[cfg(target_arch = "wasm32")]
fn choose_sample(
    _dialogs: &mut dyn Dialogs,
    _oscillator: &mut Oscillator,
    _index: usize,
) -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn import_sample(
    oscillator: &mut Oscillator,
    index: usize,
    path: &Path,
) -> Result<String, evil_synth::Error> {
    let sample = SampleOscillator::read(path)?;
    let name = sample.name.clone();
    oscillator.sample = Some(sample);
    oscillator.waveform = Waveform::Sample;
    Ok(format!(
        "Loaded sample '{name}' into oscillator {}",
        index + 1
    ))
}

fn show_sample_mapping(
    ui: &mut Ui,
    oscillator: &mut Oscillator,
    oscillator_index: usize,
    slicing: &mut SliceControls,
    dialogs: &mut dyn Dialogs,
) -> Option<String> {
    let mut message = None;
    if oscillator.sample_zones.is_empty() {
        if let Some(sample) = &mut oscillator.sample {
            controls::owner(ui, ("sample", oscillator_index), |ui| {
                show_sample_controls(ui, sample)
            });
        }
        if ui.button("Add key zone").clicked() && add_sample_zone(oscillator) {
            message = Some("Split the full keyboard into two identical sample zones".to_owned());
        }
        if oscillator.sample.is_some() {
            ui.horizontal_wrapped(|ui| {
                slicing_count_control(ui, &mut slicing.count);
                ui.add(
                    DragValue::new(&mut slicing.low_key)
                        .range(0..=slicing.high_key.min(127))
                        .prefix("Slice low key "),
                );
                ui.add(
                    DragValue::new(&mut slicing.high_key)
                        .range(slicing.low_key..=127)
                        .prefix("high key "),
                );
                if ui.button("Slice sample across keys").clicked() {
                    message = Some(
                        match slice_legacy_sample(
                            oscillator,
                            slicing.low_key,
                            slicing.high_key,
                            slicing.count,
                        ) {
                            Ok(count) => format!("Sliced audio into {count} contiguous key zones"),
                            Err(error) => error.to_string(),
                        },
                    );
                }
            });
        }
        return message;
    }

    oscillator
        .sample_zones
        .sort_unstable_by_key(|zone| (zone.low_key, zone.high_key));
    ui.label(
        egui::RichText::new("Inclusive MIDI key ranges · selected at note-on · gaps are silent")
            .small()
            .color(theme::MUTED),
    );
    let zone_count = oscillator.sample_zones.len();
    let mut remove_zone = None;
    let mut slice_zone = None;
    for zone_index in 0..zone_count {
        let title = {
            let zone = &oscillator.sample_zones[zone_index];
            format!(
                "Zone {} · {} · keys {}–{}",
                zone_index + 1,
                zone.sample.name,
                zone.low_key,
                zone.high_key
            )
        };
        let minimum_low = zone_index
            .checked_sub(1)
            .map_or(0, |previous| oscillator.sample_zones[previous].high_key + 1);
        let maximum_high = oscillator
            .sample_zones
            .get(zone_index + 1)
            .map_or(127, |next| next.low_key - 1);
        egui::CollapsingHeader::new(title)
            .default_open(true)
            .show(ui, |ui| {
                let zone = &mut oscillator.sample_zones[zone_index];
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        DragValue::new(&mut zone.low_key)
                            .range(minimum_low..=zone.high_key)
                            .prefix("Low key "),
                    );
                    ui.add(
                        DragValue::new(&mut zone.high_key)
                            .range(zone.low_key..=maximum_high)
                            .prefix("High key "),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Load / replace zone WAV").clicked()
                        && let Some(update) =
                            choose_zone_sample(dialogs, zone, oscillator_index, zone_index)
                    {
                        message = Some(update);
                    }
                    if zone_count > 1 && ui.button("Remove zone").clicked() {
                        remove_zone = Some(zone_index);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    slicing_count_control(ui, &mut slicing.count);
                    if ui
                        .button(format!(
                            "Slice zone over keys {}–{}",
                            zone.low_key, zone.high_key
                        ))
                        .clicked()
                    {
                        slice_zone = Some(zone_index);
                    }
                });
                controls::owner(ui, ("sample-zone", oscillator_index, zone_index), |ui| {
                    show_sample_controls(ui, &mut zone.sample)
                });
            });
    }
    if let Some(index) = remove_zone {
        oscillator.sample_zones.remove(index);
        message = Some(format!("Removed sample zone {}", index + 1));
    } else if let Some(index) = slice_zone {
        message = Some(
            match slice_existing_zone(oscillator, index, slicing.count) {
                Ok(count) => format!(
                    "Sliced zone {} into {count} contiguous key zones",
                    index + 1
                ),
                Err(error) => error.to_string(),
            },
        );
    }
    if zone_count < 128
        && ui.button("Add key zone (duplicate & split)").clicked()
        && add_sample_zone(oscillator)
    {
        message = Some("Duplicated and split a sample zone".to_owned());
    }
    message
}

fn slicing_count_control(ui: &mut Ui, count: &mut usize) {
    ui.add(DragValue::new(count).range(1..=128).prefix("Slices "));
}

fn slice_legacy_sample(
    oscillator: &mut Oscillator,
    low_key: u8,
    high_key: u8,
    count: usize,
) -> Result<usize, evil_synth::Error> {
    let sample = oscillator.sample.as_ref().ok_or_else(|| {
        evil_synth::Error::InvalidPatch("keyboard slicing needs an embedded WAV".to_owned())
    })?;
    let zones = sample.keyboard_slices(low_key, high_key, count)?;
    let count = zones.len();
    oscillator.sample = None;
    oscillator.sample_zones = zones;
    Ok(count)
}

fn slice_existing_zone(
    oscillator: &mut Oscillator,
    zone_index: usize,
    count: usize,
) -> Result<usize, evil_synth::Error> {
    let zone = oscillator.sample_zones.get(zone_index).ok_or_else(|| {
        evil_synth::Error::InvalidPatch("keyboard slicing needs an existing zone".to_owned())
    })?;
    let zones = zone
        .sample
        .keyboard_slices(zone.low_key, zone.high_key, count)?;
    let count = zones.len();
    oscillator
        .sample_zones
        .splice(zone_index..zone_index + 1, zones);
    Ok(count)
}

fn add_sample_zone(oscillator: &mut Oscillator) -> bool {
    if oscillator.sample_zones.is_empty() {
        let Some(sample) = oscillator.sample.take() else {
            return false;
        };
        oscillator.sample_zones = vec![
            SampleZone::new(0, 59, sample.clone()),
            SampleZone::new(60, 127, sample),
        ];
        return true;
    }

    let zone_width = |zone: &SampleZone| u16::from(zone.high_key - zone.low_key) + 1;
    let mut widest = 0;
    for index in 1..oscillator.sample_zones.len() {
        if zone_width(&oscillator.sample_zones[index])
            > zone_width(&oscillator.sample_zones[widest])
        {
            widest = index;
        }
    }
    if zone_width(&oscillator.sample_zones[widest]) == 1 {
        return false;
    }
    let zone = &oscillator.sample_zones[widest];
    let high_key = zone.high_key;
    let midpoint = zone.low_key + (zone.high_key - zone.low_key) / 2;
    let sample = zone.sample.clone();
    oscillator.sample_zones[widest].high_key = midpoint;
    oscillator
        .sample_zones
        .insert(widest + 1, SampleZone::new(midpoint + 1, high_key, sample));
    true
}

/// Asks for an audio file and loads it into the zone, saying what that came to; `None` when
/// nothing was chosen.
#[cfg(not(target_arch = "wasm32"))]
fn choose_zone_sample(
    dialogs: &mut dyn Dialogs,
    zone: &mut SampleZone,
    oscillator_index: usize,
    zone_index: usize,
) -> Option<String> {
    let path = FileDialog::new(dialogs)
        .add_filter("WAV / AIFF audio", &["wav", "aif", "aiff", "aifc"])
        .pick_file()?;
    Some(
        match import_zone_sample(zone, oscillator_index, zone_index, &path) {
            Ok(message) => message,
            Err(error) => error.to_string(),
        },
    )
}

/// The browser has no file system, and its dialogs choose nothing.
#[cfg(target_arch = "wasm32")]
fn choose_zone_sample(
    _dialogs: &mut dyn Dialogs,
    _zone: &mut SampleZone,
    _oscillator_index: usize,
    _zone_index: usize,
) -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn import_zone_sample(
    zone: &mut SampleZone,
    oscillator_index: usize,
    zone_index: usize,
    path: &Path,
) -> Result<String, evil_synth::Error> {
    let sample = SampleOscillator::read(path)?;
    let name = sample.name.clone();
    zone.sample = sample;
    Ok(format!(
        "Loaded sample '{name}' into oscillator {} zone {}",
        oscillator_index + 1,
        zone_index + 1
    ))
}

fn show_sample_controls(ui: &mut Ui, sample: &mut SampleOscillator) {
    let frame_count = sample.samples.len();
    let playback = sample.playback_range();
    ui.horizontal_wrapped(|ui| {
        let channels = if sample.is_stereo() { "stereo" } else { "mono" };
        ui.label(format!(
            "{} · {} source frames · {} Hz · {} · playback {}..{}",
            sample.name, frame_count, sample.sample_rate, channels, playback.start, playback.end
        ));
        if controls::switch(ui, "loop", &mut sample.loop_enabled, "LOOP", "Loop").changed()
            && !sample.loop_enabled
        {
            sample.direction = SampleDirection::Forward;
        }
        ComboBox::from_id_salt("sample-direction")
            .selected_text(match sample.direction {
                SampleDirection::Forward => "Forward",
                SampleDirection::ForwardReverse => "Forward + reverse",
                SampleDirection::ReverseForward => "Reverse + forward",
            })
            .show_list(ui, "Sample direction", "Sample directions", |ui| {
                for (label, direction) in [
                    ("Forward", SampleDirection::Forward),
                    ("Forward + reverse", SampleDirection::ForwardReverse),
                    ("Reverse + forward", SampleDirection::ReverseForward),
                ] {
                    if ui
                        .list_value(&mut sample.direction, direction, label)
                        .changed()
                        && direction.is_bidirectional()
                    {
                        sample.loop_enabled = true;
                    }
                }
            });
    });

    let mut playback_start = playback.start;
    let mut playback_end = playback.end;
    let playback_start_changed = ui
        .add(
            DragValue::new(&mut playback_start)
                .range(0..=frame_count - 1)
                .prefix("Playback start frame "),
        )
        .changed();
    let playback_end_changed = ui
        .add(
            DragValue::new(&mut playback_end)
                .range(1..=frame_count)
                .prefix("Playback end frame (exclusive) "),
        )
        .changed();
    if playback_start_changed {
        playback_end = playback_end.max(playback_start + 1).min(frame_count);
    }
    if playback_end_changed {
        playback_start = playback_start.min(playback_end - 1);
    }
    if playback_start_changed || playback_end_changed {
        sample.playback_start_frame = playback_start;
        sample.playback_end_frame = Some(playback_end);
        sample.loop_start_frame = sample
            .loop_start_frame
            .clamp(playback_start, playback_end - 1);
        let loop_end = sample
            .loop_end_frame
            .unwrap_or(playback.end)
            .clamp(playback_start + 1, playback_end);
        sample.loop_end_frame = Some(loop_end);
    }
    sample_waveform(ui, sample);

    let playback = sample.playback_range();
    let mut start = sample.loop_start_frame;
    let mut end = sample.loop_end_frame.unwrap_or(playback.end);
    let start_changed = ui
        .add(
            DragValue::new(&mut start)
                .range(playback.start..=playback.end - 1)
                .prefix("Loop start frame "),
        )
        .changed();
    let end_changed = ui
        .add(
            DragValue::new(&mut end)
                .range(playback.start + 1..=playback.end)
                .prefix("Loop end frame (exclusive) "),
        )
        .changed();
    if start_changed {
        end = end.max(start + 1).min(playback.end);
    }
    if end_changed {
        start = start.min(end - 1);
    }
    if start_changed || end_changed {
        sample.loop_start_frame = start;
        sample.loop_end_frame = Some(end);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Full-source playback").clicked() {
            sample.playback_start_frame = 0;
            sample.playback_end_frame = None;
        }
        let loop_label = if playback.start == 0 && playback.end == frame_count {
            "Full-source loop"
        } else {
            "Full-slice loop"
        };
        if ui.button(loop_label).clicked() {
            sample.loop_start_frame = playback.start;
            sample.loop_end_frame = None;
        }
        ui.label(
            egui::RichText::new("One-shots play the selected range and retain loop points")
                .small()
                .color(theme::MUTED),
        );
    });
    let maximum_root = sample.sample_rate as f32 / 2.0;
    ui.add(
        DragValue::new(&mut sample.root_frequency_hz)
            .range(0.01..=maximum_root)
            .prefix("Root Hz "),
    );
}

fn sample_waveform(ui: &mut Ui, sample: &SampleOscillator) {
    let (response, painter) =
        ui.allocate_painter(egui::vec2(ui.available_width(), 88.0), egui::Sense::hover());
    painter.rect_filled(response.rect, 3.0, theme::BACKGROUND);
    let plot = response.rect.shrink(8.0);
    let frame_count = sample.samples.len();
    if frame_count == 0 || plot.width() <= 0.0 {
        return;
    }
    let frame_x = |frame: usize| plot.left() + frame as f32 / frame_count as f32 * plot.width();
    let playback_range = sample.playback_range();
    if playback_range.start < playback_range.end && playback_range.end <= frame_count {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(frame_x(playback_range.start), plot.top()),
                egui::pos2(frame_x(playback_range.end), plot.bottom()),
            ),
            0.0,
            theme::GREEN.gamma_multiply(0.05),
        );
    }
    let loop_range = sample.loop_range();
    if sample.loop_enabled && loop_range.start < loop_range.end && loop_range.end <= frame_count {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(frame_x(loop_range.start), plot.top()),
                egui::pos2(frame_x(loop_range.end), plot.bottom()),
            ),
            0.0,
            theme::PURPLE.gamma_multiply(0.12),
        );
    }
    painter.line_segment(
        [
            egui::pos2(plot.left(), plot.center().y),
            egui::pos2(plot.right(), plot.center().y),
        ],
        egui::Stroke::new(1.0, theme::BORDER.gamma_multiply(0.5)),
    );
    let bars = plot.width().min(180.0) as usize;
    for bar in 0..bars {
        let start = bar * frame_count / bars;
        let end = ((bar + 1) * frame_count / bars)
            .max(start + 1)
            .min(frame_count);
        let peak = sample.mono_display_peak(start, end).min(1.0);
        let x = plot.left() + bar as f32 / bars as f32 * plot.width();
        let height = (peak * plot.height() * 0.45).max(0.5);
        painter.line_segment(
            [
                egui::pos2(x, plot.center().y - height),
                egui::pos2(x, plot.center().y + height),
            ],
            egui::Stroke::new(1.0, theme::IVORY.gamma_multiply(0.75)),
        );
    }
    for (frame, label, color, alignment) in [
        (loop_range.start, "S", theme::GREEN, egui::Align2::LEFT_TOP),
        (loop_range.end, "E", theme::RED, egui::Align2::RIGHT_TOP),
        (
            playback_range.start,
            "P",
            theme::IVORY,
            egui::Align2::LEFT_BOTTOM,
        ),
        (
            playback_range.end,
            "X",
            theme::IVORY,
            egui::Align2::RIGHT_BOTTOM,
        ),
    ] {
        if frame > frame_count {
            continue;
        }
        let color = if sample.loop_enabled || matches!(label, "P" | "X") {
            color
        } else {
            theme::MUTED
        };
        let x = frame_x(frame);
        painter.line_segment(
            [egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())],
            egui::Stroke::new(1.5, color),
        );
        painter.text(
            egui::pos2(x, plot.top() + 2.0),
            alignment,
            label,
            egui::FontId::monospace(11.0),
            color,
        );
    }
    response.on_hover_text(format!(
        "Embedded waveform · playback {}..{} frames (P/X) · loop {}..{} (S/E, end exclusive){}",
        playback_range.start,
        playback_range.end,
        loop_range.start,
        loop_range.end,
        if sample.loop_enabled {
            ""
        } else {
            " · loop disabled"
        }
    ));
}

fn show_shape(ui: &mut Ui, patch: &mut Patch) {
    envelope_plot(
        ui,
        &patch.envelope,
        "Amplitude envelope",
        patch.invert_amp_envelope,
    );
    theme::label(ui, "AMPLITUDE ENVELOPE");
    show_envelope_controls(ui, &mut patch.envelope, "amplitude");
    controls::switch(
        ui,
        "invert-amplitude-envelope",
        &mut patch.invert_amp_envelope,
        "INVERT",
        "Invert amplitude envelope",
    );

    ui.heading("Filter");
    let mut filter_enabled = patch.filter.is_some();
    if controls::switch(
        ui,
        "enable-filter",
        &mut filter_enabled,
        "FILTER",
        "Enable filter",
    )
    .changed()
    {
        patch.filter = filter_enabled.then(Default::default);
    }
    if let Some(filter) = &mut patch.filter {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                Knob::new(
                    &mut filter.cutoff_hz,
                    1.0..=patch.sample_rate as f32 * 0.49,
                    "filter-cutoff",
                    "CUTOFF",
                    "Filter cutoff",
                )
                .unit(Unit::Hertz)
                .step(1.0)
                .logarithmic(),
            );
            ui.add(
                Knob::new(
                    &mut filter.envelope_amount,
                    -12.0..=12.0,
                    "filter-envelope",
                    "ENV",
                    "Filter envelope amount",
                )
                .unit(Unit::Octaves)
                .step(1.0 / 12.0),
            );
            ui.add(Knob::new(
                &mut filter.resonance,
                0.0..=1.0,
                "filter-resonance",
                "RES",
                "Filter resonance",
            ));
            if filter.key_tracking {
                ui.add(Knob::new(
                    &mut filter.key_tracking_ratio,
                    0.0..=2.0,
                    "filter-tracking",
                    "TRACK",
                    "Filter key tracking ratio",
                ));
            }
        });
        ComboBox::from_label("Mode")
            .selected_text(format!("{:?}", filter.mode))
            .show_list(ui, "Filter mode", "Filter modes", |ui| {
                ui.list_value(&mut filter.mode, FilterMode::LowPass, "Low-pass");
                ui.list_value(&mut filter.mode, FilterMode::BandPass, "Band-pass");
                ui.list_value(&mut filter.mode, FilterMode::HighPass, "High-pass");
            });
        ui.horizontal_wrapped(|ui| {
            ui.label("Slope (6 dB stages)");
            ui.add(DragValue::new(&mut filter.stages).range(1..=4))
                .on_hover_text(
                    "2 = 12 dB; 4 = 24 dB. Band-pass skirts are half the nominal slope.",
                );
            controls::switch(
                ui,
                "track-keys",
                &mut filter.key_tracking,
                "KEY TRACK",
                "Track keys",
            );
        });
    }

    ui.heading("Filter envelope");
    let mut independent = patch.filter_envelope.is_some();
    if controls::switch(
        ui,
        "independent-filter-adsr",
        &mut independent,
        "OWN ADSR",
        "Independent filter ADSR",
    )
    .changed()
    {
        patch.filter_envelope = independent.then(|| patch.envelope.clone());
    }
    if let Some(envelope) = &mut patch.filter_envelope {
        envelope_plot(ui, envelope, "Filter envelope", false);
        show_envelope_controls(ui, envelope, "filter");
    } else {
        ui.label("Routed from the amplitude envelope");
    }
}

fn show_envelope_controls(ui: &mut Ui, envelope: &mut Envelope, owner: &str) {
    controls::owner(ui, ("envelope", owner), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                Knob::new(
                    &mut envelope.attack_seconds,
                    0.0..=60.0,
                    "attack",
                    "ATTACK",
                    &format!("{owner} envelope attack"),
                )
                .unit(Unit::Seconds)
                .step(0.001),
            );
            ui.add(
                Knob::new(
                    &mut envelope.decay_seconds,
                    0.0..=60.0,
                    "decay",
                    "DECAY",
                    &format!("{owner} envelope decay"),
                )
                .unit(Unit::Seconds)
                .step(0.001),
            );
            ui.add(Knob::new(
                &mut envelope.sustain_level,
                0.0..=1.0,
                "sustain",
                "SUSTAIN",
                &format!("{owner} envelope sustain"),
            ));
            ui.add(
                Knob::new(
                    &mut envelope.release_seconds,
                    0.0..=60.0,
                    "release",
                    "RELEASE",
                    &format!("{owner} envelope release"),
                )
                .unit(Unit::Seconds)
                .step(0.001),
            );
        });
    });
}

fn show_motion(ui: &mut Ui, patch: &mut Patch) {
    ui.heading("Auxiliary envelopes / matrix");
    let lfo_count = patch.lfo_count();
    show_auxiliary_envelope(ui, 1, lfo_count, &mut patch.aux_envelope);
    ui.add_space(6.0);
    show_auxiliary_envelope(ui, 2, lfo_count, &mut patch.aux_envelope_2);

    ui.heading("LFO modulation");
    let mut remove_lfo = None;
    for index in 0..patch.lfo_count() {
        ui.collapsing(format!("LFO {}", index + 1), |ui| {
            if let Some(lfo) = patch.lfo_mut(index) {
                show_lfo(ui, lfo, index, lfo_count);
            }
            if ui.button("Remove lane").clicked() {
                remove_lfo = Some(index);
            }
        });
    }
    if patch.lfo_count() < 8 && ui.button("Add LFO lane").clicked() {
        patch.add_lfo();
    }
    if let Some(index) = remove_lfo {
        patch.remove_lfo(index);
    }
}

fn show_auxiliary_envelope(
    ui: &mut Ui,
    index: usize,
    lfo_count: usize,
    slot: &mut Option<AuxEnvelope>,
) {
    ui.heading(format!("Auxiliary envelope {index}"));
    let mut enabled = slot.is_some();
    if controls::switch(
        ui,
        ("aux-envelope-enable", index),
        &mut enabled,
        "AUX ADSR",
        &format!("Enable auxiliary ADSR {index}"),
    )
    .changed()
    {
        *slot = enabled.then_some(AuxEnvelope::default());
    }
    if let Some(aux) = slot {
        envelope_plot(
            ui,
            &aux.envelope,
            &format!("Auxiliary envelope {index}"),
            false,
        );
        show_envelope_controls(ui, &mut aux.envelope, &format!("auxiliary {index}"));
        ui.label("Signed depths add to existing envelopes and LFO modulation");
        ui.add(egui::Slider::new(&mut aux.amplitude_depth, -1.0..=1.0).text("Amplitude depth"));
        ui.add(
            egui::Slider::new(&mut aux.pitch_depth_cents, -2_400.0..=2_400.0)
                .text("Pitch depth (cents)"),
        );
        ui.add(
            egui::Slider::new(&mut aux.pulse_width_depth, -0.99..=0.99).text("Pulse width depth"),
        );
        ui.add(egui::Slider::new(&mut aux.sync_ratio_depth, -16.0..=16.0).text("Sync ratio depth"));
        ui.add(
            egui::Slider::new(&mut aux.filter_cutoff_depth_octaves, -12.0..=12.0)
                .text("Cutoff depth (octaves)"),
        );
        ui.add(
            egui::Slider::new(&mut aux.filter_resonance_depth, -1.0..=1.0).text("Resonance depth"),
        );
        ui.add(egui::Slider::new(&mut aux.oscillator_mix_depth, -1.0..=1.0).text("A/B mix depth"));
        ui.add_enabled(
            lfo_count > 0,
            egui::Slider::new(&mut aux.lfo_rate_depth, -4.0..=4.0)
                .text("LFO rate depth (relative)"),
        );
        if lfo_count == 0 {
            ui.label("Add an LFO lane to use envelope rate routing");
        } else {
            let target = aux.target_lfo.unwrap_or(0).min(lfo_count - 1);
            let mut displayed_target = target + 1;
            if ui
                .add(
                    DragValue::new(&mut displayed_target)
                        .range(1..=lfo_count)
                        .prefix("Target LFO "),
                )
                .changed()
            {
                aux.target_lfo = Some(displayed_target - 1);
            } else if aux.target_lfo != Some(target) {
                aux.target_lfo = Some(target);
            }
        }
    }
}

fn show_effects(ui: &mut Ui, patch: &mut Patch) {
    ui.heading("Insert 1 · Waveshaper");
    let mut waveshaper_enabled = patch.waveshaper.is_some();
    if controls::switch(
        ui,
        "enable-waveshaper",
        &mut waveshaper_enabled,
        "DRIVE",
        "Enable waveshaper",
    )
    .changed()
    {
        patch.waveshaper = waveshaper_enabled.then_some(Waveshaper::default());
    }
    if let Some(waveshaper) = &mut patch.waveshaper {
        controls::owner(ui, "waveshaper", |ui| {
            effect_ui::waveshaper_controls(ui, waveshaper, EffectPlace::Patch)
        });
    }

    ui.label(
        egui::RichText::new("Timeline CC: 20 drive · 21 contour · 22 level")
            .small()
            .color(theme::MUTED),
    );
    ui.heading("Insert 2 · Delay");
    let mut delay_enabled = patch.delay.is_some();
    if controls::switch(
        ui,
        "enable-delay",
        &mut delay_enabled,
        "DELAY",
        "Enable delay",
    )
    .changed()
    {
        patch.delay = delay_enabled.then_some(Delay::default());
    }
    if let Some(delay) = &mut patch.delay {
        controls::owner(ui, "delay", |ui| {
            effect_ui::delay_controls(ui, delay, EffectPlace::Patch)
        });
        ui.label(
            egui::RichText::new(
                "Timeline CC: 23 time (overrides beat sync) · 24 feedback · 25 wet mix",
            )
            .small()
            .color(theme::MUTED),
        );
    }
}

enum PerformanceRouteEdit {
    Add,
    Remove(usize),
    SetSource(usize, PerformanceSource),
    SetDestination(usize, PerformanceDestination),
    SetDepth(usize, f32),
}

fn show_performance_patchbay(ui: &mut Ui, patch: &mut Patch) {
    ui.heading("Controller positions (0.5 = neutral center)");
    ui.label(
        egui::RichText::new(
            "Controller offsets apply non-destructively at runtime without overwriting base parameters.",
        )
        .small()
        .color(theme::MUTED),
    );
    let base_values = patch.effective_performance_values();
    let mut edited_values = base_values;
    let mut center_requested = false;
    ui.horizontal_wrapped(|ui| {
        for source in PerformanceSource::ALL {
            let slot = source.index();
            ui.add(
                Knob::new(
                    &mut edited_values[slot],
                    0.0..=1.0,
                    ("perf-axis", slot),
                    source.label(),
                    source.label(),
                )
                .step(0.02),
            );
        }
        if ui.button("Center all").clicked() {
            center_requested = true;
        }
    });
    if center_requested {
        patch.performance_mut_or_insert_legacy().values = CENTERED_PERFORMANCE_VALUES;
    } else if edited_values != base_values {
        patch.performance_mut_or_insert_legacy().values = edited_values;
    }

    ui.separator();
    let routes_snapshot = patch.effective_performance_routes().into_owned();
    let available_destinations = PerformanceDestination::all_for_patch(patch);
    let active_values = patch.effective_performance_values();
    let mut pending_edit = None;
    ui.horizontal_wrapped(|ui| {
        ui.heading(format!(
            "Routes ({} / {})",
            routes_snapshot.len(),
            PERFORMANCE_ROUTE_LIMIT
        ));
        if ui
            .add_enabled(
                routes_snapshot.len() < PERFORMANCE_ROUTE_LIMIT,
                egui::Button::new("Add route"),
            )
            .clicked()
        {
            pending_edit = Some(PerformanceRouteEdit::Add);
        }
    });
    ui.label(
        egui::RichText::new("Topology edits affect subsequent notes.")
            .small()
            .color(theme::MUTED),
    );

    for (index, route) in routes_snapshot.iter().enumerate() {
        let mut next_source = route.source;
        let mut next_destination = route.destination;
        let mut next_depth = route.depth;
        let (min_depth, max_depth) = route.destination.depth_bounds();
        let current_offset = (active_values[route.source.index()] * 2.0 - 1.0) * route.depth;
        let inactive_reason = route.destination.inactive_reason(patch);

        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt(("performance-source", index))
                .selected_text(route.source.label())
                .show_list(
                    ui,
                    &format!("Route {} source", index + 1),
                    "Sources",
                    |ui| {
                        for source in PerformanceSource::ALL {
                            ui.list_value(&mut next_source, source, source.label());
                        }
                    },
                );
            ComboBox::from_id_salt(("performance-destination", index))
                .selected_text(route.destination.label())
                .show_list(
                    ui,
                    &format!("Route {} destination", index + 1),
                    "Destinations",
                    |ui| {
                        for &destination in &available_destinations {
                            let label = match destination.inactive_reason(patch) {
                                Some(reason) => format!("{} ({reason})", destination.label()),
                                None => destination.label(),
                            };
                            ui.list_value(&mut next_destination, destination, label);
                        }
                    },
                );
            let unit = route.destination.unit();
            let suffix = if unit.is_empty() {
                String::new()
            } else {
                format!(" {unit}")
            };
            ui.add(
                DragValue::new(&mut next_depth)
                    .range(min_depth..=max_depth)
                    .speed(((max_depth - min_depth) * 0.005).max(0.01))
                    .prefix("Depth ")
                    .suffix(suffix),
            );
            if let Some(reason) = inactive_reason {
                ui.label(
                    egui::RichText::new(format!("Inactive: {reason}"))
                        .small()
                        .color(theme::MUTED),
                );
            } else {
                ui.monospace(route.destination.format_offset(current_offset));
            }
            if ui.button("Remove").clicked() {
                pending_edit = Some(PerformanceRouteEdit::Remove(index));
            }
        });

        if pending_edit.is_none() {
            if next_source != route.source {
                pending_edit = Some(PerformanceRouteEdit::SetSource(index, next_source));
            } else if next_destination != route.destination {
                pending_edit = Some(PerformanceRouteEdit::SetDestination(
                    index,
                    next_destination,
                ));
            } else if (next_depth - route.depth).abs() > 1e-6 {
                pending_edit = Some(PerformanceRouteEdit::SetDepth(index, next_depth));
            }
        }
    }

    if let Some(edit) = pending_edit {
        let patchbay = patch.performance_mut_or_insert_legacy();
        match edit {
            PerformanceRouteEdit::Add => {
                if patchbay.routes.len() < PERFORMANCE_ROUTE_LIMIT {
                    let destination = PerformanceDestination::FilterCutoff;
                    patchbay.routes.push(PerformanceRoute {
                        source: PerformanceSource::Knob,
                        destination,
                        depth: destination.default_depth(),
                    });
                }
            }
            PerformanceRouteEdit::Remove(index) => {
                if index < patchbay.routes.len() {
                    patchbay.routes.remove(index);
                }
            }
            PerformanceRouteEdit::SetSource(index, source) => {
                if let Some(route) = patchbay.routes.get_mut(index) {
                    route.source = source;
                }
            }
            PerformanceRouteEdit::SetDestination(index, destination) => {
                if let Some(route) = patchbay.routes.get_mut(index) {
                    route.destination = destination;
                    let (min_depth, max_depth) = destination.depth_bounds();
                    if !(min_depth..=max_depth).contains(&route.depth) {
                        route.depth = destination.default_depth();
                    }
                }
            }
            PerformanceRouteEdit::SetDepth(index, depth) => {
                if let Some(route) = patchbay.routes.get_mut(index) {
                    let (min_depth, max_depth) = route.destination.depth_bounds();
                    route.depth = depth.clamp(min_depth, max_depth);
                }
            }
        }
    }
}

fn envelope_plot(ui: &mut Ui, envelope: &Envelope, label: &str, inverted: bool) {
    let (response, painter) =
        ui.allocate_painter(egui::vec2(ui.available_width(), 88.0), egui::Sense::hover());
    let rect = response.rect;
    painter.rect_filled(rect, 3.0, theme::BACKGROUND);
    let plot = rect.shrink(12.0);
    let hold = 0.25;
    let total =
        (envelope.attack_seconds + envelope.decay_seconds + hold + envelope.release_seconds)
            .max(0.01);
    let point = |t: f32, level: f32| {
        egui::pos2(
            plot.left() + t / total * plot.width(),
            plot.bottom() - level * plot.height(),
        )
    };
    let sustain_at = envelope.attack_seconds + envelope.decay_seconds;
    let shape = |level| if inverted { 1.0 - level } else { level };
    let points = vec![
        point(0.0, shape(0.0)),
        point(envelope.attack_seconds, shape(1.0)),
        point(sustain_at, shape(envelope.sustain_level)),
        point(sustain_at + hold, shape(envelope.sustain_level)),
        point(total, shape(0.0)),
    ];
    painter.add(egui::Shape::line(
        points,
        egui::Stroke::new(2.0, theme::IVORY),
    ));
    response.on_hover_text(format!(
        "{label} · A / D / S / R (sustain shown for 250 ms)"
    ));
}

fn show_lfo(ui: &mut Ui, lfo: &mut Lfo, index: usize, lfo_count: usize) {
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt(("lfo-destination", index))
            .selected_text(format!("{:?}", lfo.destination))
            .show_list(
                ui,
                &format!("LFO {} destination", index + 1),
                "LFO destinations",
                |ui| {
                    ui.list_value(&mut lfo.destination, LfoDestination::Pitch, "Pitch");
                    ui.list_value(
                        &mut lfo.destination,
                        LfoDestination::PulseWidth,
                        "Pulse width",
                    );
                    ui.list_value(
                        &mut lfo.destination,
                        LfoDestination::SyncRatio,
                        "Sync ratio",
                    );
                    ui.list_value(
                        &mut lfo.destination,
                        LfoDestination::FilterCutoff,
                        "Filter cutoff",
                    );
                    ui.list_value(
                        &mut lfo.destination,
                        LfoDestination::FilterResonance,
                        "Filter resonance",
                    );
                    ui.list_value(
                        &mut lfo.destination,
                        LfoDestination::OscillatorMix,
                        "Oscillator A/B mix",
                    );
                    ui.list_value(&mut lfo.destination, LfoDestination::Amplitude, "Amplitude");
                    ui.add_enabled_ui(lfo_count > 1, |ui| {
                        if ui
                            .list_value(&mut lfo.destination, LfoDestination::LfoRate, "LFO rate")
                            .changed()
                        {
                            lfo.target_lfo = (0..lfo_count).find(|target| *target != index);
                        }
                    });
                },
            );
        ComboBox::from_id_salt(("lfo-waveform", index))
            .selected_text(format!("{:?}", lfo.waveform))
            .show_list(
                ui,
                &format!("LFO {} waveform", index + 1),
                "LFO waveforms",
                |ui| {
                    ui.list_value(&mut lfo.waveform, LfoWaveform::Sine, "Sine");
                    ui.list_value(&mut lfo.waveform, LfoWaveform::SawDown, "Saw down");
                    ui.list_value(&mut lfo.waveform, LfoWaveform::SawUp, "Saw up");
                    ui.list_value(&mut lfo.waveform, LfoWaveform::Triangle, "Triangle");
                    ui.list_value(&mut lfo.waveform, LfoWaveform::Square, "Square");
                    ui.list_value(&mut lfo.waveform, LfoWaveform::RandomStep, "Random step");
                    ui.list_value(&mut lfo.waveform, LfoWaveform::RandomRamp, "Random ramp");
                },
            );
    });
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt(("lfo-phase-sync", index))
            .selected_text(match lfo.phase_sync {
                LfoPhaseSync::Off => "Off (free-running)",
                LfoPhaseSync::Key => "Key (note-on reset)",
                LfoPhaseSync::Beat => "Beat (song phase)",
            })
            .show_list(
                ui,
                &format!("LFO {} phase sync", index + 1),
                "LFO phase syncs",
                |ui| {
                    if ui
                        .list_value(&mut lfo.phase_sync, LfoPhaseSync::Off, "Off")
                        .changed()
                    {
                        lfo.beats_per_cycle = None;
                    }
                    ui.list_value(&mut lfo.phase_sync, LfoPhaseSync::Key, "Key");
                    if ui
                        .list_value(&mut lfo.phase_sync, LfoPhaseSync::Beat, "Beat")
                        .changed()
                    {
                        lfo.beats_per_cycle.get_or_insert(1.0);
                    }
                },
            );
        if lfo.phase_sync != LfoPhaseSync::Beat {
            let mut synced = lfo.beats_per_cycle.is_some();
            if controls::switch(
                ui,
                ("tempo-sync-rate", index),
                &mut synced,
                "SYNC",
                "Tempo-sync rate",
            )
            .changed()
            {
                lfo.beats_per_cycle = synced.then_some(1.0);
            }
        }
        if let Some(beats) = &mut lfo.beats_per_cycle {
            ui.add(
                DragValue::new(beats)
                    .range(0.001..=64.0)
                    .speed(0.125)
                    .prefix("Beats / cycle "),
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Rate Hz");
        ui.add_enabled(
            lfo.beats_per_cycle.is_none(),
            DragValue::new(&mut lfo.rate_hz).range(0.0..=100.0),
        );
        ui.add(
            DragValue::new(&mut lfo.fade_in_seconds)
                .range(0.0..=60.0)
                .speed(0.05)
                .prefix("Fade-in ")
                .suffix(" s"),
        )
        .on_hover_text("Fade this LFO in after each note starts; zero is immediate");
        match lfo.destination {
            LfoDestination::Pitch => {
                ui.label("Depth cents");
                ui.add(DragValue::new(&mut lfo.depth_cents).range(-2_400..=2_400));
            }
            LfoDestination::PulseWidth => {
                ui.add(
                    egui::Slider::new(&mut lfo.pulse_width_depth, -0.99..=0.99).text("Pulse depth"),
                );
            }
            LfoDestination::SyncRatio => {
                ui.add(
                    egui::Slider::new(&mut lfo.sync_ratio_depth, -16.0..=16.0).text("Sync depth"),
                );
            }
            LfoDestination::FilterCutoff => {
                ui.add(
                    egui::Slider::new(&mut lfo.filter_cutoff_depth, -12.0..=12.0)
                        .text("Cutoff octaves"),
                );
            }
            LfoDestination::FilterResonance => {
                ui.add(
                    egui::Slider::new(&mut lfo.filter_resonance_depth, -1.0..=1.0)
                        .text("Resonance depth"),
                );
            }
            LfoDestination::OscillatorMix => {
                ui.add(
                    egui::Slider::new(&mut lfo.oscillator_mix_depth, -1.0..=1.0)
                        .text("A/B mix depth"),
                );
            }
            LfoDestination::Amplitude => {
                ui.add(
                    egui::Slider::new(&mut lfo.amplitude_depth, -1.0..=1.0).text("Amplitude depth"),
                );
                ui.add(
                    DragValue::new(&mut lfo.amplitude_transition_seconds)
                        .range(0.0..=0.1)
                        .speed(0.001)
                        .prefix("Smoothing ")
                        .suffix(" s"),
                )
                .on_hover_text("Smooth amplitude transitions; zero keeps the original LFO shape");
            }
            LfoDestination::LfoRate => {
                ui.add(
                    egui::Slider::new(&mut lfo.lfo_rate_depth, -4.0..=4.0)
                        .text("Rate depth (relative)"),
                );
                ComboBox::from_id_salt(("lfo-target", index))
                    .selected_text(lfo.target_lfo.map_or_else(
                        || "Choose target".to_owned(),
                        |target| format!("LFO {}", target + 1),
                    ))
                    .show_list(
                        ui,
                        &format!("LFO {} target LFO", index + 1),
                        "Target LFOs",
                        |ui| {
                            for target in (0..lfo_count).filter(|target| *target != index) {
                                ui.list_value(
                                    &mut lfo.target_lfo,
                                    Some(target),
                                    format!("LFO {}", target + 1),
                                );
                            }
                        },
                    );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn resetting_an_unassigned_draft_does_not_claim_it_is_saved() {
        let mut lab = super::PatchLab::new_preset(0);
        lab.patch.gain = 0.123;
        lab.reset();
        assert!(lab.has_unsaved_changes());
        lab.mark_saved("saved.json".into());
        assert!(!lab.has_unsaved_changes());
        lab.duplicate();
        lab.reset();
        assert!(lab.has_unsaved_changes());
    }

    use super::*;

    #[test]
    fn duplicate_and_reset_preserve_identity_and_track_assignment() {
        let patch = Patch {
            name: "Preserved name".to_owned(),
            midi_program: Some(42),
            ..Patch::default()
        };
        let mut lab = PatchLab::new(patch.clone(), "patches/lead.json".to_owned(), 2);
        lab.patch.gain = 0.4;
        lab.duplicate();
        let duplicated = lab.patch.clone();

        assert_eq!(lab.file_name, "patches/lead-copy.json");
        assert_eq!(lab.save_file_name(), "lead-copy.json");
        assert_eq!(lab.patch.name, "Preserved name");
        assert_eq!(lab.patch.midi_program, Some(42));
        assert_eq!(lab.track_index, 2);

        lab.patch.name = "Temporary edit".to_owned();
        lab.patch.midi_program = None;
        lab.reset();
        assert_eq!(lab.patch, duplicated);
        assert_eq!(lab.file_name, "patches/lead-copy.json");
        assert_eq!(lab.track_index, 2);
        assert_ne!(lab.patch, patch);
    }

    #[test]
    fn compare_parks_and_restores_edits_without_losing_dirty_state() {
        let original = Patch {
            name: "Original".to_owned(),
            gain: 0.8,
            ..Patch::default()
        };
        let mut lab = PatchLab::new(original.clone(), "lead.json".to_owned(), 0);
        lab.patch.gain = 0.25;
        lab.patch.send_gains = [0.5, 0.75];

        lab.toggle_compare();
        assert!(lab.is_comparing());
        assert_eq!(lab.patch, original);
        assert!(lab.has_unsaved_changes());

        lab.toggle_compare();
        assert!(!lab.is_comparing());
        assert_eq!(lab.patch.gain, 0.25);
        assert_eq!(lab.patch.send_gains, [0.5, 0.75]);
        assert!(lab.has_unsaved_changes());

        lab.toggle_compare();
        lab.reset();
        assert!(!lab.is_comparing());
        assert_eq!(lab.patch, original);
        assert!(!lab.has_unsaved_changes());
    }

    #[test]
    #[ignore = "requires a virtual ALSA null input and MIDI_EVIL_VIRTUAL_AUDIO_SMOKE=1"]
    fn virtual_microphone_records_and_embeds_in_osc_a() {
        assert!(
            std::env::var_os("MIDI_EVIL_VIRTUAL_AUDIO_SMOKE").is_some(),
            "set MIDI_EVIL_VIRTUAL_AUDIO_SMOKE=1 only with a virtual ALSA null input"
        );
        let mut lab = PatchLab::new_preset(0);
        lab.start_recording().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        lab.stop_recording().unwrap();
        let oscillator = &lab.patch.oscillators[0];
        assert_eq!(oscillator.waveform, Waveform::Sample);
        let sample = oscillator.sample.as_ref().unwrap();
        assert_eq!(sample.name, "Microphone");
        assert!(!sample.samples.is_empty());
        assert!(sample.samples.iter().all(|sample| sample.is_finite()));
        assert!((8_000..=192_000).contains(&sample.sample_rate));
        assert!(sample.samples.len() <= sample.sample_rate as usize * 30);
        sample.validate().unwrap();
    }

    #[test]
    fn sample_import_selects_the_waveform_and_embeds_wav_audio() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("oscillator.wav");
        evil_synth::RenderedSound {
            samples: vec![0.125],
            sample_rate: 48_000,
        }
        .write_wav(&path)
        .unwrap();

        let mut oscillator = Oscillator::default();
        let message = import_sample(&mut oscillator, 0, &path).unwrap();
        assert!(message.contains("Loaded sample 'oscillator'"));
        assert_eq!(oscillator.waveform, Waveform::Sample);
        let sample = oscillator.sample.unwrap();
        assert_eq!(sample.name, "oscillator");
        assert_eq!(sample.samples, vec![0.125].into());
        assert_eq!(sample.loop_range(), 0..1);

        let mut unchanged = Oscillator::default();
        assert!(import_sample(&mut unchanged, 0, &directory.path().join("missing.wav")).is_err());
        assert_eq!(unchanged, Oscillator::default());
    }

    #[test]
    fn aiff_sample_import_uses_the_shared_embedded_oscillator() {
        fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
            let mut bytes = id.to_vec();
            bytes.extend((data.len() as u32).to_be_bytes());
            bytes.extend(data);
            bytes
        }

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("oscillator.aiff");
        let mut common = Vec::new();
        common.extend(1_u16.to_be_bytes());
        common.extend(2_u32.to_be_bytes());
        common.extend(16_u16.to_be_bytes());
        common.extend([0x40, 0x0e, 0xbb, 0x80, 0, 0, 0, 0, 0, 0]);
        let mut sound = vec![0; 8];
        sound.extend(16_384_i16.to_be_bytes());
        sound.extend((-16_384_i16).to_be_bytes());
        let mut chunks = chunk(b"COMM", &common);
        chunks.extend(chunk(b"SSND", &sound));
        let mut bytes = b"FORM".to_vec();
        bytes.extend((chunks.len() as u32 + 4).to_be_bytes());
        bytes.extend(b"AIFF");
        bytes.extend(chunks);
        std::fs::write(&path, bytes).unwrap();

        let mut oscillator = Oscillator::default();
        let message = import_sample(&mut oscillator, 0, &path).unwrap();
        assert!(message.contains("Loaded sample 'oscillator'"));
        assert_eq!(oscillator.waveform, Waveform::Sample);
        assert_eq!(oscillator.sample.unwrap().samples, vec![0.5, -0.5].into());
    }

    #[test]
    fn sample_zone_editing_splits_safely_and_replaces_only_the_selected_zone() {
        let directory = tempfile::tempdir().unwrap();
        let first_path = directory.path().join("first.wav");
        evil_synth::RenderedSound {
            samples: vec![0.125, -0.125],
            sample_rate: 8_000,
        }
        .write_wav(&first_path)
        .unwrap();
        let second_path = directory.path().join("second.wav");
        evil_synth::RenderedSound {
            samples: vec![0.5],
            sample_rate: 48_000,
        }
        .write_wav(&second_path)
        .unwrap();

        let mut oscillator = Oscillator::default();
        import_sample(&mut oscillator, 0, &first_path).unwrap();
        let original = oscillator.sample.clone().unwrap();
        assert!(add_sample_zone(&mut oscillator));
        assert!(oscillator.sample.is_none());
        assert_eq!(oscillator.sample_zones.len(), 2);
        assert_eq!(oscillator.sample_zones[0].low_key, 0);
        assert_eq!(oscillator.sample_zones[0].high_key, 59);
        assert_eq!(oscillator.sample_zones[1].low_key, 60);
        assert_eq!(oscillator.sample_zones[1].high_key, 127);
        for key in 0..=127 {
            assert_eq!(oscillator.sample_for_key(key), Some(&original));
        }

        oscillator.sample_zones.remove(0);
        assert!(oscillator.sample_for_key(59).is_none());
        let message =
            import_zone_sample(&mut oscillator.sample_zones[0], 0, 0, &second_path).unwrap();
        assert!(message.contains("oscillator 1 zone 1"));
        assert_eq!(oscillator.sample_zones[0].low_key, 60);
        assert_eq!(oscillator.sample_zones[0].high_key, 127);
        assert_eq!(oscillator.sample_zones[0].sample.name, "second");
        assert_eq!(
            oscillator.sample_for_key(60).unwrap().samples,
            vec![0.5].into()
        );

        let unchanged = oscillator.clone();
        assert!(
            import_zone_sample(
                &mut oscillator.sample_zones[0],
                0,
                0,
                &directory.path().join("missing.wav")
            )
            .is_err()
        );
        assert_eq!(oscillator, unchanged);
    }

    #[test]
    fn keyboard_slicing_is_transactional_and_retains_manual_zone_editing() {
        let source = SampleOscillator {
            name: "source".to_owned(),
            root_frequency_hz: 220.0,
            ..SampleOscillator::new((0..10).map(|value| value as f32 / 10.0).collect(), 8_000)
        };
        let mut oscillator = Oscillator {
            waveform: Waveform::Sample,
            sample: Some(source.clone()),
            ..Oscillator::default()
        };
        assert_eq!(slice_legacy_sample(&mut oscillator, 10, 14, 3).unwrap(), 3);
        assert!(oscillator.sample.is_none());
        assert_eq!(
            oscillator
                .sample_zones
                .iter()
                .map(|zone| (zone.low_key, zone.high_key))
                .collect::<Vec<_>>(),
            vec![(10, 11), (12, 13), (14, 14)]
        );
        assert!(
            oscillator
                .sample_zones
                .iter()
                .all(|zone| zone.sample.samples == source.samples)
        );

        let unchanged = oscillator.clone();
        assert!(slice_legacy_sample(&mut oscillator, 0, 127, 4).is_err());
        assert!(slice_existing_zone(&mut oscillator, 1, 4).is_err());
        assert_eq!(oscillator, unchanged);

        let first = oscillator.sample_zones[0].clone();
        let last = oscillator.sample_zones[2].clone();
        assert_eq!(slice_existing_zone(&mut oscillator, 1, 2).unwrap(), 2);
        assert_eq!(oscillator.sample_zones.len(), 4);
        assert_eq!(oscillator.sample_zones[0], first);
        assert_eq!(oscillator.sample_zones[3], last);
        assert_eq!(
            (
                oscillator.sample_zones[1].low_key,
                oscillator.sample_zones[1].high_key
            ),
            (12, 12)
        );
        assert_eq!(
            (
                oscillator.sample_zones[2].low_key,
                oscillator.sample_zones[2].high_key
            ),
            (13, 13)
        );
        assert_eq!(oscillator.sample_zones[1].sample.playback_range(), 4..6);
        assert_eq!(oscillator.sample_zones[2].sample.playback_range(), 6..7);

        assert!(add_sample_zone(&mut oscillator));
        assert_eq!(oscillator.sample_zones.len(), 5);
        oscillator.sample_zones.remove(0);
        assert_eq!(oscillator.sample_zones.len(), 4);
    }

    #[test]
    fn saving_establishes_a_new_reset_point_without_changing_the_track() {
        let mut lab = PatchLab::new_preset(1);
        lab.patch.name = "Saved patch".to_owned();
        lab.mark_saved("patches/saved.json".to_owned());
        lab.patch.name = "Unsaved edit".to_owned();
        lab.reset();

        assert_eq!(lab.patch.name, "Saved patch");
        assert_eq!(lab.file_name, "patches/saved.json");
        assert_eq!(lab.track_index, 1);
    }

    #[test]
    fn performance_tab_manages_twelve_routes_and_compare_reset_save() {
        struct NoDialogs;
        impl Dialogs for NoDialogs {
            fn pick_file(
                &mut self,
                _: Option<&str>,
                _: &[(String, Vec<String>)],
                _: Option<&Path>,
                _: Option<&str>,
            ) -> Option<std::path::PathBuf> {
                None
            }
            fn pick_files(
                &mut self,
                _: Option<&str>,
                _: &[(String, Vec<String>)],
                _: Option<&Path>,
                _: Option<&str>,
            ) -> Option<Vec<std::path::PathBuf>> {
                None
            }
            fn pick_folder(
                &mut self,
                _: Option<&str>,
                _: &[(String, Vec<String>)],
                _: Option<&Path>,
                _: Option<&str>,
            ) -> Option<std::path::PathBuf> {
                None
            }
            fn save_file(
                &mut self,
                _: Option<&str>,
                _: &[(String, Vec<String>)],
                _: Option<&Path>,
                _: Option<&str>,
            ) -> Option<std::path::PathBuf> {
                None
            }
            fn confirm(&mut self, _: &str, _: &str) -> bool {
                false
            }
        }

        let context = egui::Context::default();
        context.enable_accesskit();
        theme::install(&context);
        let mut dialogs = NoDialogs;
        let mut lab = PatchLab::new(
            evil_synth::preset("lead").unwrap(),
            "lead.json".to_owned(),
            0,
        );
        lab.page = PatchPage::Performance;

        let click_button =
            |ui_events: &mut Vec<egui::Event>, output: &egui::FullOutput, label: &str| {
                let update = output.platform_output.accesskit_update.as_ref().unwrap();
                let node_id = update
                    .nodes
                    .iter()
                    .find_map(|(id, node)| (node.label() == Some(label)).then_some(*id))
                    .unwrap_or_else(|| panic!("missing button {label}"));
                ui_events.push(egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target_tree: egui::accesskit::TreeId::ROOT,
                        target_node: node_id,
                        data: None,
                    },
                ));
            };

        // Opening the Performance tab keeps legacy `performance: None`.
        let mut output = crate::headless_frame::run(
            &context,
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1_000.0, 700.0),
                )),
                ..Default::default()
            },
            |ui| {
                show(ui, &mut lab, &mut dialogs);
            },
        );
        assert!(lab.patch.performance.is_none());

        // Add routes up to the 12-route limit via UI actions.
        while lab.patch.effective_performance_routes().len() < PERFORMANCE_ROUTE_LIMIT {
            let mut events = Vec::new();
            click_button(&mut events, &output, "Add route");
            output = crate::headless_frame::run(
                &context,
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1_000.0, 700.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    show(ui, &mut lab, &mut dialogs);
                },
            );
        }
        assert_eq!(
            lab.patch.performance.as_ref().unwrap().routes.len(),
            PERFORMANCE_ROUTE_LIMIT
        );
        lab.patch.performance_mut_or_insert_legacy().values[4] = 0.85;
        let base_filter = lab.patch.filter.clone();

        // Compare swaps back to original without losing edited performance routes, and Save keeps both.
        lab.toggle_compare();
        assert!(lab.patch.performance.is_none());
        lab.toggle_compare();
        assert_eq!(
            lab.patch.performance.as_ref().unwrap().routes.len(),
            PERFORMANCE_ROUTE_LIMIT
        );
        assert_eq!(lab.patch.filter, base_filter);

        lab.mark_saved("saved.json".to_owned());
        assert!(!lab.has_unsaved_changes());
        lab.patch.performance_mut_or_insert_legacy().values[0] = 0.1;
        assert!(lab.has_unsaved_changes());
        lab.reset();
        assert!(!lab.has_unsaved_changes());
        assert!((lab.patch.effective_performance_values()[4] - 0.85).abs() < 1e-6);
    }
}

#[cfg(test)]
#[path = "controls/patch_tests.rs"]
mod hardware_tests;
