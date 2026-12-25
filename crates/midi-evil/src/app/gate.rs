//! What the browser gate's own bundle asks of the workstation, and a visitor's bundle never can:
//! to start from a project given as text, since a page cannot be handed a file; to be handed the
//! files that project names, which nothing else fills before the browser has pickers; to show
//! what the desktop shows, which is how the gate proves its walk would find a control the browser
//! leaves out; and the two settings its negative controls are made with.

use super::*;
use crate::platform::{self, Platform};

/// The gate's settings, each of which makes the application do what it must not, so a row can
/// be shown to see it.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Settings {
    /// A take's clock starts at the press, as before takes waited for their song.
    begins_takes_at_the_press: bool,
    /// The device watch looks while a sound is still being handed over.
    watches_the_device_while_handing_over: bool,
    /// One way the browser's file commands are broken on purpose.
    files_broken: Option<super::files_elsewhere::Broken>,
}

impl StudioApp {
    /// The workstation started on the project `text` holds, as if opened from a file called
    /// `name`, with no file to save it back to.
    pub fn with_project_text(
        creation: &eframe::CreationContext<'_>,
        dialogs: Box<dyn Dialogs>,
        preview_output: Box<dyn PreviewOutput>,
        midi_ports: Box<dyn MidiPorts>,
        render_elsewhere: Box<dyn RenderElsewhere>,
        name: &str,
        text: &str,
    ) -> Result<Self, String> {
        let project = Project::from_json(text).map_err(|error| format!("{name}: {error}"))?;
        let mut app = Self::new(
            creation,
            LaunchOptions::default(),
            None,
            dialogs,
            preview_output,
            midi_ports,
            render_elsewhere,
        );
        app.adopt_project(project, None, name, files::Discard::NothingUnsaved);
        Ok(app)
    }

    /// Draws everything the desktop draws, in a build that goes on behaving as a browser's.
    pub fn show_what_the_desktop_shows(context: &egui::Context) {
        platform::install_shown(context, Platform::Desktop);
    }

    /// Loads a file the page holds for the visit, with what the page's own inspection of its
    /// bytes found, as Load files… loads one: the road every render's files take.
    pub fn give_loaded_file_for_the_gate(
        &mut self,
        kind: evil_render::SourceKind,
        held: crate::files_elsewhere::HeldFile,
        inspected: crate::files_elsewhere::Inspected,
    ) {
        self.hold_loaded(kind, held, inspected);
    }

    /// Edits the patch in the keyboard's hands as the Synth view would, adding a silent sample of
    /// `frames` frames to it, for a row about an edit too large to play.
    pub fn edit_the_live_patch_for_the_gate(&mut self, frames: usize) {
        let Some(lab) = &self.patch_lab else {
            return;
        };
        let mut patch = lab.patch.clone();
        let sample = evil_synth::SampleOscillator::new(vec![0.0; frames], patch.sample_rate);
        patch.oscillators.push(evil_synth::Oscillator {
            waveform: evil_synth::Waveform::Sample,
            sample: Some(sample),
            ..Default::default()
        });
        self.play_the_compact_keyboard(&patch);
    }

    /// How many sound files are loaded, for a row to read.
    pub fn loaded_files_for_the_gate(&self) -> usize {
        self.files.loaded().len()
    }

    /// Has every take begin at the press, wherever its song renders.
    pub fn begin_takes_at_the_press_for_the_gate(&mut self) {
        self.gate.begins_takes_at_the_press = true;
    }

    /// Has the device watch look while a sound is still being handed over.
    pub fn watch_the_device_while_handing_over_for_the_gate(&mut self) {
        self.gate.watches_the_device_while_handing_over = true;
    }

    /// Has the browser's file commands go wrong in one way, for a negative control.
    pub fn break_files_for_the_gate(&mut self, broken: super::files_elsewhere::Broken) {
        self.gate.files_broken = Some(broken);
    }

    /// Gives every wait of the browser's file commands on the machine `deadline` in place of
    /// thirty seconds, so a row reaches it.
    pub fn shorten_file_deadlines_for_the_gate(&mut self, deadline: std::time::Duration) {
        self.files.deadline = deadline;
    }

    /// Judges a zip by these limits, where given, and has its worker hold it to them: so a row
    /// reaches a limit with a small project.
    pub fn limit_zips_for_the_gate(&mut self, bytes: Option<u64>, entries: Option<u64>) {
        for limits in [
            &mut self.files.zip_limits,
            &mut self.files.worker_zip_limits,
        ] {
            limits.bytes = bytes.unwrap_or(limits.bytes);
            limits.entries = entries.unwrap_or(limits.entries);
        }
    }

    /// Has a zip's worker hold it to these limits, where given, while the application judges it
    /// by its own: so a row shows the worker refusing what the application passed.
    pub fn limit_the_zip_worker_for_the_gate(&mut self, bytes: Option<u64>, entries: Option<u64>) {
        let limits = &mut self.files.worker_zip_limits;
        limits.bytes = bytes.unwrap_or(limits.bytes);
        limits.entries = entries.unwrap_or(limits.entries);
    }

    pub(super) fn files_broken(&self, broken: super::files_elsewhere::Broken) -> bool {
        self.gate.files_broken == Some(broken)
    }

    pub(super) fn begins_takes_at_the_press(&self) -> bool {
        self.gate.begins_takes_at_the_press
    }

    pub(super) fn watches_the_device_while_handing_over(&self) -> bool {
        self.gate.watches_the_device_while_handing_over
    }
}
