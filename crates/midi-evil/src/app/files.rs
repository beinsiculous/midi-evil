//! The file commands — New, Open, Save, Save As, Import MIDI, Relink MIDI, Export MIDI and the
//! WAV renders. Each says what happened through the one report: what was opened or saved, what
//! was discarded, and what a cancelled dialog left as it was. The dialogs are the application's
//! one `Dialogs`, the desktop's own when it runs.
//!
//! What a command does with the file it was given is the desktop's alone. The browser has no file
//! system and its dialogs choose nothing: New, Open, Save and Save As take the road through
//! `files_elsewhere.rs` there, chosen by asking the platform, and share each command's second
//! half with the desktop; every other command ends there as one whose dialog chose nothing ends.

use super::*;
use crate::dialogs::FileDialog;

pub(super) const NOTHING_OPENED: &str = "Nothing opened.";
pub(super) const NOT_SAVED: &str = "Not saved.";
pub(super) const KEPT_NO_NEW_PROJECT: &str = "Kept the unsaved changes; no new project.";
pub(super) const KEPT_NOTHING_OPENED: &str = "Kept the unsaved changes; nothing opened.";
pub(super) const KEPT_NOTHING_IMPORTED: &str = "Kept the unsaved changes; nothing imported.";
pub(super) const NOTHING_EXPORTED: &str = "Nothing exported.";
pub(super) const NOTHING_IMPORTED: &str = "Nothing imported.";
pub(super) const NOTHING_RENDERED: &str = "Nothing rendered.";

/// "song.evil": a file as it is spoken, without the folder it is in.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn track_count(project: &Project) -> String {
    crate::speech::counted(project.tracks.len(), "track")
}

/// Whether a command may replace the project, and whether doing so discards anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Discard {
    NothingUnsaved,
    Discarded,
    Kept,
}

impl Discard {
    fn prefix(self) -> &'static str {
        match self {
            Self::Discarded => "Discarded the unsaved changes. ",
            Self::NothingUnsaved | Self::Kept => "",
        }
    }
}

impl StudioApp {
    /// Whether anything would be lost, an edit still in progress included: a held key must not
    /// let New or Open replace the project without asking.
    pub(super) fn unsaved_changes(&mut self) -> bool {
        self.record_pending_edit();
        self.dirty || self.recorder.is_some() || self.has_sound_drafts()
    }

    /// Asks, when anything is unsaved, whether to discard it.
    pub(super) fn discard_changes(&mut self) -> Discard {
        if !self.unsaved_changes() {
            return Discard::NothingUnsaved;
        }
        self.stop_keyboard();
        self.beats.stop();
        if self
            .dialogs
            .confirm("Unsaved changes", "Discard unsaved changes?")
        {
            Discard::Discarded
        } else {
            Discard::Kept
        }
    }

    pub(super) fn new_project(&mut self) {
        if self.question_holds_the_application() {
            return;
        }
        self.recording_commit_status = None;
        self.completed_cancelled_status = None;
        if self.platform().keeps_files_elsewhere() {
            self.new_project_elsewhere();
            return;
        }
        let discard = self.discard_changes();
        if discard == Discard::Kept {
            self.report(KEPT_NO_NEW_PROJECT);
            return;
        }
        self.make_new_project(discard);
    }

    /// New's second half, once replacing the document is allowed: the same on every platform.
    pub(super) fn make_new_project(&mut self, discard: Discard) {
        // A take ended by the answer that allowed this says nothing of a project no longer open.
        self.recording_commit_status = None;
        self.completed_cancelled_status = None;
        self.withdraw_queued_render();
        self.stop_preview();
        self.clear_all_sound_drafts();
        self.project = Project::new("Untitled");
        self.imported_track_indices = None;
        self.show_about = false;
        self.project_path = None;
        self.source_midi = None;
        self.roll = RollState::default();
        self.transport = Transport::new(piano_roll::bar_ticks(&self.project));
        self.automation = AutomationState::default();
        self.invalidate_beats_link();
        let added = self.add_track_quietly();
        self.reset_history();
        self.document_replaced(None);
        self.dirty = false;
        self.report(match added {
            Ok(_) => format!(
                "{}New project, {}.",
                discard.prefix(),
                track_count(&self.project)
            ),
            Err(error) => format!(
                "{}New project; could not add a track: {error}.",
                discard.prefix()
            ),
        });
    }

    pub(super) fn open_project(&mut self) {
        if self.question_holds_the_application() {
            return;
        }
        if self.platform().keeps_files_elsewhere() {
            self.open_project_elsewhere();
            return;
        }
        let Some(path) = self
            .file_dialog()
            .add_filter("MIDI Evil Projects", &["evil", "rmp"])
            .pick_file()
        else {
            self.report(NOTHING_OPENED);
            return;
        };
        self.open_project_path(&path);
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn open_project_path(&mut self, _path: &Path) {
        self.report(NOTHING_OPENED);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn open_project_path(&mut self, path: &Path) {
        let discard = self.discard_changes();
        if discard == Discard::Kept {
            self.report(KEPT_NOTHING_OPENED);
            return;
        }
        match Project::load(path) {
            Ok(project) => self.adopt_project(project, Some(path), &file_name(path), discard),
            Err(error) => self.report(format!("Could not open {}: {error}.", file_name(path))),
        }
    }

    /// Open's second half, once replacing the document is allowed: makes an opened project the
    /// document, saved to the file at `path` when it came from one, and says so by `name`.
    pub(super) fn adopt_project(
        &mut self,
        project: Project,
        path: Option<&Path>,
        name: &str,
        discard: Discard,
    ) {
        self.recording_commit_status = None;
        self.completed_cancelled_status = None;
        self.withdraw_queued_render();
        self.stop_preview();
        self.clear_all_sound_drafts();
        self.project = project;
        self.imported_track_indices = None;
        self.show_about = false;
        self.source_midi = self.project.source_midi.as_ref().map(PathBuf::from);
        self.roll = RollState::default();
        self.transport = Transport::new(piano_roll::bar_ticks(&self.project));
        self.automation = AutomationState::default();
        self.invalidate_beats_link();
        self.project_path = path.map(Path::to_path_buf);
        self.reset_history();
        self.document_replaced(Some(name));
        self.dirty = false;
        self.report(format!(
            "{}Opened {name}, {}{}.",
            discard.prefix(),
            track_count(&self.project),
            self.sounds_loaded_earlier()
        ));
    }

    pub(super) fn save_project(&mut self) {
        if self.question_holds_the_application() {
            return;
        }
        if self.platform().keeps_files_elsewhere() {
            self.save_project_elsewhere(false);
            return;
        }
        // What is saved is everything played so far: a take still recording is not in the
        // project until it ends, and a file that said Saved without it would lose it.
        self.finish_recording();
        let Some(path) = self.project_path.clone() else {
            self.save_project_as();
            return;
        };
        self.save_to(path);
    }

    pub(super) fn save_project_as(&mut self) {
        if self.question_holds_the_application() {
            return;
        }
        if self.platform().keeps_files_elsewhere() {
            self.save_project_elsewhere(true);
            return;
        }
        self.finish_recording();
        let Some(path) = self
            .file_dialog()
            .add_filter("MIDI Evil Projects", &["evil", "rmp"])
            .set_file_name("Untitled.evil")
            .save_file()
        else {
            self.report(NOT_SAVED);
            return;
        };
        self.source_midi = None;
        self.project.source_midi = None;
        self.save_to(path);
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn save_to(&mut self, _path: PathBuf) {
        self.report(NOT_SAVED);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn save_to(&mut self, path: PathBuf) {
        let midi_output = match &self.source_midi {
            Some(midi_path) => {
                match evil_exports::export_native_project(&self.project, self.patch_base()) {
                    Ok(report) => Some((midi_path.clone(), report)),
                    Err(error) => {
                        self.report(format!("Not saved: could not export MIDI: {error}."));
                        return;
                    }
                }
            }
            None => None,
        };
        self.project.source_midi = self
            .source_midi
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned());
        let old_base = self.patch_base().to_path_buf();
        let new_base = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut saved_project = self.project.clone();
        rebase_project_sources(&mut saved_project, &old_base, new_base);
        if let Err(error) = saved_project.save(&path) {
            self.report(format!("Could not save {}: {error}.", file_name(&path)));
            return;
        }
        if let Some((midi_path, report)) = midi_output {
            if let Err(error) = evil_project::atomic_write(&midi_path, &report.data) {
                self.report(format!(
                    "Saved {}, but could not save the MIDI file {}: {error}.",
                    file_name(&path),
                    file_name(&midi_path)
                ));
                return;
            }
            self.report(automation::midi_export_status(
                format!(
                    "Saved {} and exported {} to {}.",
                    file_name(&path),
                    crate::speech::notes_counted(report.note_count),
                    file_name(&midi_path)
                ),
                report.native_only_mixer_automation_events,
            ));
        } else {
            self.report(format!("Saved {}.", file_name(&path)));
        }
        self.history.rebase_instruments(&old_base, new_base);
        self.project = saved_project;
        self.saved_this_frame = Some(self.project.clone());
        self.stop_keyboard();
        self.beats_binding = None;
        self.project_path = Some(path);
        self.dirty = false;
    }

    pub(super) fn relink_midi(&mut self) {
        if self.source_midi.is_none() {
            self.report("This project has no linked MIDI file.");
            return;
        }
        let Some(path) = self
            .file_dialog()
            .add_filter("Standard MIDI File", &["mid", "midi"])
            .pick_file()
        else {
            self.report("The MIDI link is unchanged.");
            return;
        };
        self.source_midi = Some(path.clone());
        self.project.source_midi = Some(path.to_string_lossy().into_owned());
        self.dirty = true;
        self.report(format!("Relinked MIDI to {}.", file_name(&path)));
    }

    pub(super) fn export_midi(&mut self) {
        if self.platform().keeps_files_elsewhere() {
            self.make_a_file_elsewhere(super::files_elsewhere::FileToMake::Midi);
            return;
        }
        let Some(output) = self
            .file_dialog()
            .add_filter("Standard MIDI File", &["mid"])
            .set_file_name("Untitled.mid")
            .save_file()
        else {
            self.report(NOTHING_EXPORTED);
            return;
        };
        self.export_midi_to(&output);
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn export_midi_to(&mut self, _output: &Path) {
        self.report(NOTHING_EXPORTED);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn export_midi_to(&mut self, output: &Path) {
        match evil_exports::export_native_project_to_path(&self.project, self.patch_base(), output)
        {
            Ok(report) => self.report(automation::midi_export_status(
                format!(
                    "Exported {} from {} to {}.",
                    crate::speech::notes_counted(report.note_count),
                    crate::speech::counted(report.track_count, "track"),
                    file_name(output)
                ),
                report.native_only_mixer_automation_events,
            )),
            Err(error) => self.report(format!("Could not export MIDI: {error}.")),
        }
    }

    pub(super) fn import_midi(&mut self) {
        if self.platform().keeps_files_elsewhere() {
            self.import_midi_elsewhere();
            return;
        }
        let Some(path) = self
            .file_dialog()
            .add_filter("Standard MIDI File", &["mid", "midi"])
            .pick_file()
        else {
            self.report(NOTHING_IMPORTED);
            return;
        };
        self.import_midi_path(&path);
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn import_midi_path(&mut self, _path: &Path) {
        self.report(NOTHING_IMPORTED);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn import_midi_path(&mut self, path: &Path) {
        self.recording_commit_status = None;
        let discard = self.discard_changes();
        if discard == Discard::Kept {
            self.report(KEPT_NOTHING_IMPORTED);
            return;
        }
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Imported MIDI")
            .to_owned();
        match Imported::make(name, evil_imports::import_midi_file(path)) {
            Ok(imported) => self.adopt_imported(
                imported,
                file_name(path),
                path.to_path_buf(),
                Some(path.with_extension("evil")),
                discard,
            ),
            Err(error) => self.report(format!("Could not import {}: {error}.", file_name(path))),
        }
    }

    /// An import's second half, once replacing the document is allowed: the same on every
    /// platform. `file_name` is said; `source` is the file the import links, kept whole because a
    /// path need not be text: the path the desktop read, or the name the browser picked. `path` is
    /// where a Save writes, none where a place is asked for.
    pub(super) fn adopt_imported(
        &mut self,
        imported: Imported,
        file_name: String,
        source: PathBuf,
        path: Option<PathBuf>,
        discard: Discard,
    ) {
        let Imported {
            project,
            file_indices,
            skipped,
            bends,
            pressure,
            controllers,
        } = imported;
        self.completed_cancelled_status = None;
        self.withdraw_queued_render();
        self.stop_preview();
        self.clear_all_sound_drafts();
        self.project = project;
        self.imported_track_indices = Some(file_indices);
        self.show_about = false;
        self.project.source_midi = Some(source.to_string_lossy().into_owned());
        self.source_midi = Some(source);
        self.project_path = path;
        self.roll = RollState::default();
        self.transport = Transport::new(piano_roll::bar_ticks(&self.project));
        self.automation = AutomationState::default();
        self.invalidate_beats_link();
        self.reset_history();
        let stem = self.project.name.clone();
        self.document_replaced(Some(&stem));
        self.dirty = true;
        let preserved = |count: usize, one: &str, then: &str| {
            if count > 0 {
                format!("; {} {then}", crate::speech::counted(count, one))
            } else {
                String::new()
            }
        };
        self.report(format!(
            "{}Imported {}, {}, {}{}{}{}{}.",
            discard.prefix(),
            file_name,
            track_count(&self.project),
            crate::speech::notes_counted(
                (self.project.tracks.iter())
                    .map(|track| track.notes.len())
                    .sum()
            ),
            preserved(bends, "pitch-bend event", "preserved"),
            preserved(pressure, "aftertouch event", "preserved"),
            preserved(controllers, "controller event", "preserved"),
            preserved(skipped, "controller or automation event", "not rendered"),
        ));
    }

    pub(super) fn file_dialog(&mut self) -> FileDialog<'_> {
        // Native dialogs block UI note-off processing until they close.
        self.stop_keyboard();
        self.beats.stop();
        let dialog = FileDialog::new(self.dialogs.as_mut());
        match &self.project_base {
            Some(project) => dialog.set_directory(project),
            None => dialog,
        }
    }

    fn wav_output(&mut self, default_name: &str) -> Option<PathBuf> {
        let output = self
            .file_dialog()
            .add_filter("WAV audio", &["wav"])
            .set_file_name(default_name)
            .save_file();
        if output.is_none() {
            self.report(NOTHING_RENDERED);
        }
        output
    }

    pub(super) fn render_audio(&mut self) {
        if self.platform().keeps_files_elsewhere() {
            self.make_a_file_elsewhere(super::files_elsewhere::FileToMake::Wav);
            return;
        }
        if self.batch_export_refused() {
            return;
        }
        if let Some(output) = self.wav_output("Untitled.wav") {
            self.render_mix_to(output);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn render_mix_to(&mut self, _output: PathBuf) {
        self.report(NOTHING_RENDERED);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn render_mix_to(&mut self, output: PathBuf) {
        self.start_render(PendingRender::Wav(output));
    }

    pub(super) fn render_section_audio(&mut self) {
        if self.platform().keeps_files_elsewhere() {
            self.make_a_file_elsewhere(super::files_elsewhere::FileToMake::SectionWav);
            return;
        }
        if self.batch_export_refused() {
            return;
        }
        let Some(output) = self.wav_output("Section.wav") else {
            return;
        };
        self.render_section_to(output);
    }

    #[cfg(target_arch = "wasm32")]
    fn render_section_to(&mut self, _output: PathBuf) {
        self.report(NOTHING_RENDERED);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn render_section_to(&mut self, output: PathBuf) {
        let (start_tick, end_tick) = self.transport.range();
        self.start_render(PendingRender::RangeWav {
            output,
            start_tick,
            end_tick,
        });
    }

    fn batch_export_refused(&mut self) -> bool {
        if self.file_export_in_progress() {
            self.report("WAV export in progress; cancel it before requesting another render");
            return true;
        }
        false
    }

    fn batch_export_eligible(
        &self,
        plan: &evil_render::ExportPlan,
        arrangement_parts: bool,
    ) -> bool {
        !plan.exports.is_empty()
            || self.recorder.as_ref().is_some_and(|recorder| {
                recorder.has_pending_notes()
                    && (!arrangement_parts
                        || matches!(
                            recorder.target(),
                            crate::recording::RecordingTarget::Part { .. }
                        ))
            })
    }

    pub(super) fn render_track_stems(&mut self) {
        if self.platform().keeps_files_elsewhere() {
            self.make_a_file_elsewhere(super::files_elsewhere::FileToMake::StemsZip);
            return;
        }
        if self.batch_export_refused() {
            return;
        }
        match evil_render::stem_export_plan(&self.project, None) {
            Ok(plan) if self.batch_export_eligible(&plan, false) => {}
            Ok(_) => {
                self.report(crate::speech::files::NOTHING_TO_EXPORT);
                return;
            }
            Err(error) => {
                self.report(format!("Could not plan the track stems: {error}."));
                return;
            }
        }
        let Some(output_directory) = self.file_dialog().pick_folder() else {
            self.report(NOTHING_RENDERED);
            return;
        };
        self.finish_recording();
        match evil_render::stem_export_plan(&self.project, None) {
            Ok(plan) => self.start_wav_export_plan(output_directory, plan),
            Err(error) => self.report(format!("Could not plan the track stems: {error}.")),
        }
    }

    pub(super) fn render_arrangement_parts(&mut self) {
        if self.platform().keeps_files_elsewhere() {
            self.make_a_file_elsewhere(super::files_elsewhere::FileToMake::PartsZip);
            return;
        }
        if self.batch_export_refused() {
            return;
        }
        match evil_render::part_export_plan(&self.project, None, None) {
            Ok(plan) if self.batch_export_eligible(&plan, true) => {}
            Ok(_) => {
                self.report(crate::speech::files::NOTHING_TO_EXPORT);
                return;
            }
            Err(error) => {
                self.report(format!("Could not plan the arrangement parts: {error}."));
                return;
            }
        }
        let Some(output_directory) = self.file_dialog().pick_folder() else {
            self.report(NOTHING_RENDERED);
            return;
        };
        self.finish_recording();
        match evil_render::part_export_plan(&self.project, None, None) {
            Ok(plan) => self.start_wav_export_plan(output_directory, plan),
            Err(error) => self.report(format!("Could not plan the arrangement parts: {error}.")),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn start_wav_export_plan(
        &mut self,
        _output_directory: PathBuf,
        _plan: evil_render::ExportPlan,
    ) {
        self.report(NOTHING_RENDERED);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn start_wav_export_plan(
        &mut self,
        output_directory: PathBuf,
        plan: evil_render::ExportPlan,
    ) {
        self.finish_recording();
        let snapshot = std::sync::Arc::new(evil_render::RenderSnapshot::with_scopes(
            self.project.clone(),
            self.instrument_sources(),
            plan.exports.iter().map(|spec| spec.scope).collect(),
        ));
        let mut queue = WavExportQueue::new(output_directory, plan, snapshot);
        if queue.is_empty() {
            self.report(crate::speech::files::NOTHING_TO_EXPORT);
            return;
        }
        let Some(current) = queue.next_spec() else {
            return;
        };
        self.start_render(PendingRender::WavExport { current, queue });
    }
}

/// What an import makes of a Standard MIDI File, before anything of the open document is touched:
/// the project, named from the file's stem, and what the import's sentence reports.
pub(super) struct Imported {
    project: Project,
    /// Each imported track's index in the file, as the desktop marks them.
    file_indices: Vec<usize>,
    skipped: usize,
    bends: usize,
    pressure: usize,
    controllers: usize,
}

impl Imported {
    /// The project `performance` makes, named `name`, or why it could not be made, in the words
    /// the desktop's sentence gives.
    pub(super) fn make(
        name: String,
        performance: Result<evil_imports::Performance, evil_imports::Error>,
    ) -> Result<Self, String> {
        let performance = performance.map_err(|error| error.to_string())?;
        let file_indices = performance
            .tracks
            .iter()
            .map(|track| track.track_index)
            .collect();
        let project =
            Project::from_performance(name, &performance).map_err(|error| error.to_string())?;
        Ok(Self {
            project,
            file_indices,
            skipped: performance.skipped_controller_events(),
            bends: performance.pitch_bend_count(),
            pressure: performance.aftertouch_count(),
            controllers: performance.controller_count(),
        })
    }
}
