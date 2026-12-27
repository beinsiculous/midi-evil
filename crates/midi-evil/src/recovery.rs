//! The Recover rhythm from WAV window. On the desktop it chooses a recording by its path, writes
//! the draft to a file a dialog asks for, and opens that file. Where files are kept elsewhere it is
//! drawn from a view of the application's recovery each frame and hands back what was pressed, for
//! the application to carry out: it owns only whether it is open, the tempo and the grid.

use std::{path::PathBuf, sync::mpsc};

use eframe::egui;

use crate::accessibility::Accessible;
use crate::controls::{ListItems, ShowList};
use crate::dialogs::{Dialogs, FileDialog};
use crate::speech::recovery as said;

const WINDOW_TITLE: &str = "Recover rhythm from WAV";
const WINDOW_SIZE: egui::Vec2 = egui::vec2(440.0, 300.0);

fn window_id() -> egui::Id {
    egui::Id::unique("recover-rhythm")
}

/// What the window shows where files are kept elsewhere: the recording's name, whether its draft
/// is being made, and the report of the draft made.
#[derive(Debug, Clone, PartialEq)]
pub struct RecoveryView {
    pub recording: Option<String>,
    pub drafting: bool,
    pub report: Option<String>,
}

/// What a press in the window asks of the application, where files are kept elsewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RecoveryCommand {
    /// Choose WAV…
    Choose,
    /// Create draft, at the tempo given or detected and the grid chosen.
    Create {
        beats_per_minute: Option<f64>,
        grid: u8,
    },
    /// Cancel, while the draft is made.
    Cancel,
    /// Open recovered draft.
    OpenDraft,
    /// The window was closed.
    Closed,
}

/// The recovery worker writes a separate draft; opening it is an explicit document action.
pub struct RecoveryWindow {
    pub open: bool,
    source: Option<PathBuf>,
    detect_tempo: bool,
    tempo_bpm: f64,
    grid: u8,
    worker: Option<mpsc::Receiver<Result<evil_imports::DraftReport, String>>>,
    report: Option<evil_imports::DraftReport>,
    error: Option<String>,
    /// What the window's last action came to, for the application to report once.
    outcome: Option<String>,
}

impl Default for RecoveryWindow {
    fn default() -> Self {
        Self {
            open: false,
            source: None,
            detect_tempo: true,
            tempo_bpm: 120.0,
            grid: 16,
            worker: None,
            report: None,
            error: None,
            outcome: None,
        }
    }
}

impl RecoveryWindow {
    pub fn show(&mut self, context: &egui::Context, dialogs: &mut dyn Dialogs) -> Option<PathBuf> {
        if let Some(worker) = &self.worker {
            let result = match worker.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Recovery worker disconnected".into()))
                }
            };
            if let Some(result) = result {
                self.worker = None;
                match result {
                    Ok(report) => {
                        self.outcome = Some(said::draft_created(report.note_count, report.bpm));
                        self.report = Some(report);
                    }
                    Err(error) => {
                        self.outcome = Some(said::could_not_create_the_draft(&error));
                        self.error = Some(error);
                    }
                }
            }
        }
        let mut open = self.open;
        let mut open_draft = None;
        if open {
            let window = egui::Window::new(WINDOW_TITLE)
                .id(window_id())
                .open(&mut open)
                .collapsible(false);
            crate::layout::held_to_the_screen(context, window, WINDOW_SIZE).show(context, |ui| {
                crate::layout::window_body(ui, WINDOW_TITLE, |ui| {
                    introduction(ui);
                    ui.add_enabled_ui(self.worker.is_none(), |ui| {
                        if ui.button("Choose WAV…").clicked()
                            && let Some(path) = FileDialog::new(dialogs)
                                .add_filter("WAV audio", &["wav"])
                                .pick_file()
                        {
                            self.outcome = Some(said::chose(&path.display().to_string()));
                            self.source = Some(path);
                            self.report = None;
                            self.error = None;
                        }
                        if let Some(source) = &self.source {
                            ui.label(source.display().to_string());
                        }
                        self.settings(ui);
                        if ui
                            .add_enabled(
                                self.source.is_some(),
                                egui::Button::new("Create .evil draft…"),
                            )
                            .clicked()
                            && let Some(output) = FileDialog::new(dialogs)
                                .add_filter("MIDI Evil project", &["evil"])
                                .set_file_name("recovered-rhythm.evil")
                                .save_file()
                        {
                            self.start_draft(output);
                        }
                    });
                    if self.worker.is_some() {
                        analyzing(ui);
                    }
                    if let Some(error) = &self.error {
                        ui.colored_label(crate::theme::RED_TEXT, error);
                    }
                    if let Some(report) = &self.report {
                        ui.separator();
                        ui.label(said::report_line(
                            report.note_count,
                            report.bpm,
                            report.grid,
                        ));
                        ui.label(&report.output);
                        if ui.button("Open recovered draft").clicked() {
                            open_draft = Some(PathBuf::from(&report.output));
                        }
                    }
                })
            });
        }
        crate::accessibility::name_window_title_bar(context, window_id(), WINDOW_TITLE);
        self.open = open;
        open_draft
    }

    /// The window where files are kept elsewhere, drawn from `view`: disabled where `enabled` is
    /// not, moved by its title bar only where `movable`. While the draft is made, what it is being
    /// made of cannot be changed and Create draft reads Cancel. Returns what was pressed, closing
    /// the window among it.
    pub fn show_elsewhere(
        &mut self,
        context: &egui::Context,
        view: &RecoveryView,
        enabled: bool,
        movable: bool,
    ) -> Option<RecoveryCommand> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut command = None;
        let window = egui::Window::new(WINDOW_TITLE)
            .id(window_id())
            .enabled(enabled)
            .movable(movable)
            .open(&mut open)
            .collapsible(false);
        crate::layout::held_to_the_screen(context, window, WINDOW_SIZE).show(context, |ui| {
            crate::layout::window_body(ui, WINDOW_TITLE, |ui| {
                introduction(ui);
                ui.add_enabled_ui(!view.drafting, |ui| {
                    if ui.button("Choose WAV…").clicked() {
                        command = Some(RecoveryCommand::Choose);
                    }
                    if let Some(recording) = &view.recording {
                        ui.label(recording);
                    }
                    self.settings(ui);
                });
                if view.drafting {
                    if ui.button("Cancel").clicked() {
                        command = Some(RecoveryCommand::Cancel);
                    }
                    analyzing(ui);
                } else if ui
                    .add_enabled(view.recording.is_some(), egui::Button::new("Create draft"))
                    .clicked()
                {
                    command = Some(RecoveryCommand::Create {
                        beats_per_minute: (!self.detect_tempo).then_some(self.tempo_bpm),
                        grid: self.grid,
                    });
                }
                if let Some(report) = &view.report {
                    ui.separator();
                    ui.label(report);
                    if ui.button("Open recovered draft").clicked() {
                        command = Some(RecoveryCommand::OpenDraft);
                    }
                }
            })
        });
        crate::accessibility::name_window_title_bar(context, window_id(), WINDOW_TITLE);
        if !open {
            self.open = false;
            return Some(RecoveryCommand::Closed);
        }
        command
    }

    /// The tempo, detected or given, and the grid: what a draft is made at.
    fn settings(&mut self, ui: &mut egui::Ui) {
        crate::controls::switch(
            ui,
            "detect-tempo",
            &mut self.detect_tempo,
            "Detect tempo automatically",
            "Detect tempo automatically",
        );
        ui.add_enabled(
            !self.detect_tempo,
            egui::DragValue::new(&mut self.tempo_bpm)
                .range(1.0..=999.0)
                .suffix(" BPM"),
        )
        .named("Draft tempo in beats per minute");
        // The label beside it is text of its own: the box is named for itself, as every
        // other control is.
        egui::ComboBox::from_label("Quantize grid")
            .selected_text(format!("1/{}", self.grid))
            .show_list(ui, "Quantize grid", "Grids", |ui| {
                for grid in [1, 2, 4, 8, 16, 32] {
                    ui.list_value(&mut self.grid, grid, format!("1/{grid}"));
                }
            });
    }

    /// What the window's last action came to, once.
    pub fn take_outcome(&mut self) -> Option<String> {
        self.outcome.take()
    }

    /// Drafts the chosen recording into `output` on a worker of its own.
    #[cfg(not(target_arch = "wasm32"))]
    fn start_draft(&mut self, output: PathBuf) {
        let Some(source) = self.source.clone() else {
            return;
        };
        let tempo = (!self.detect_tempo).then_some(self.tempo_bpm);
        let grid = self.grid;
        let (sender, receiver) = mpsc::channel();
        self.worker = Some(receiver);
        self.report = None;
        self.error = None;
        self.outcome = Some(said::ANALYZING.to_owned());
        std::thread::spawn(move || {
            let result = recover(&source, &output, tempo, grid);
            let _ = sender.send(result);
        });
    }

    /// The browser has no file system, and its dialogs choose nothing, so no draft is written there.
    #[cfg(target_arch = "wasm32")]
    fn start_draft(&mut self, _output: PathBuf) {}
}

/// What the window says it does, above its controls.
fn introduction(ui: &mut egui::Ui) {
    ui.label("Detect onsets and tempo from a recording, then create an editable rhythm draft.");
    ui.small(
        "This creates click notes for the rhythm; it does not transcribe pitches or separate \
         instruments.",
    );
    ui.separator();
}

/// What the window shows while the draft is made.
fn analyzing(ui: &mut egui::Ui) {
    ui.spinner();
    ui.label(said::ANALYZING_LABEL);
}

#[cfg(not(target_arch = "wasm32"))]
fn recover(
    source: &std::path::Path,
    output: &std::path::Path,
    tempo: Option<f64>,
    grid: u8,
) -> Result<evil_imports::DraftReport, String> {
    let output = output.with_extension("evil");
    if source
        .canonicalize()
        .ok()
        .zip(output.canonicalize().ok())
        .is_some_and(|(source, output)| source == output)
    {
        return Err(
            "Choose a different output file; the source recording must be preserved".into(),
        );
    }
    evil_imports::create_draft(source, output, tempo, grid).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_cannot_overwrite_its_source_recording() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("recording.evil");
        std::fs::write(&source, b"original recording").unwrap();
        assert!(
            recover(&source, &source, Some(120.0), 16)
                .unwrap_err()
                .contains("preserved")
        );
        assert_eq!(std::fs::read(source).unwrap(), b"original recording");
    }
}
