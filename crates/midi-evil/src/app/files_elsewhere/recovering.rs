//! Recover rhythm from WAV, where files are kept elsewhere: a recording picked and held, never
//! read by the application; a draft of it made in a render worker of its own, which reads the
//! recording there; and the draft, once parsed, adopted on a press as a document never saved.
//!
//! The recording and the draft made of it belong to no document: a recording picked asks no
//! question and replaces nothing, and New and Open leave both as they are. While the draft is made
//! it is the one operation under way: Record, the file commands and the renders start nothing,
//! Play's button and Space cancel it, and Open and Import may pick a file that waits for it to
//! end. Adopting the draft is not an operation: it asks over unsaved work as an Open does, and is
//! refused while one is under way. The window draws a view of all this and hands back what was
//! pressed; it never touches a seam.

use super::super::files::KEPT_NOTHING_OPENED;
use super::*;
use crate::files_elsewhere::RECOVER_LIMIT_BYTES;
use crate::recovery::{RecoveryCommand, RecoveryView};
use crate::render_elsewhere::{DraftFigures, DraftHandle, Drafted};
use crate::render_job::RenderError;
use crate::speech::recovery as recovered;

/// The recording chosen in the window, and the draft made of it.
#[derive(Default)]
pub(in crate::app) struct Recovery {
    recording: Option<HeldFile>,
    draft: Option<Draft>,
}

/// A draft made and parsed, waiting for Open recovered draft.
struct Draft {
    project: Project,
    figures: DraftFigures,
}

/// A draft being made, from Create draft until it answers or is cancelled.
pub(in crate::app) struct Drafting {
    handle: Box<dyn DraftHandle>,
}

impl Drafting {
    /// The refusal of a file command while the draft is made.
    pub(super) fn refusal(&self) -> String {
        recovered::STILL_DRAFTING.to_owned()
    }
}

impl StudioApp {
    /// What the window shows of the recording, the draft being made and the draft made.
    pub(in crate::app) fn recovery_view(&self) -> RecoveryView {
        let recovery = &self.files.recovery;
        RecoveryView {
            recording: recovery.recording.as_ref().map(|file| file.name.clone()),
            drafting: self.drafting(),
            report: recovery.draft.as_ref().map(|draft| {
                recovered::report_line(
                    draft.figures.note_count,
                    draft.figures.beats_per_minute,
                    draft.figures.grid,
                )
            }),
        }
    }

    /// Carries out what the window's controls asked for.
    pub(in crate::app) fn carry_out_recovery(&mut self, command: RecoveryCommand) {
        match command {
            RecoveryCommand::Choose => self.choose_a_recording(),
            RecoveryCommand::Create {
                beats_per_minute,
                grid,
            } => self.begin_the_draft(beats_per_minute, grid),
            RecoveryCommand::Cancel => self.cancel_the_draft(),
            RecoveryCommand::OpenDraft => self.adopt_the_draft(),
            RecoveryCommand::Closed => self.close_the_recovery(),
        }
    }

    /// Whether the draft is being made: Play's button reads CANCEL, and it and Space cancel it.
    pub(in crate::app) fn drafting(&self) -> bool {
        matches!(self.files.operation, Some(Operation::Draft(_)))
    }

    /// Choose WAV…: the files' one pick, replacing any waiting, of a recording. Nothing ends: an
    /// Open under way goes on, and the recording chosen before stays until another is accepted.
    /// Nothing is begun while the draft is made: a recording accepted then would replace, and let
    /// go, the one its worker is reading.
    fn choose_a_recording(&mut self) {
        if self.question_holds_the_application() || self.drafting() {
            return;
        }
        // The chooser waiting is dropped before another is begun: the files have one pick.
        self.files.pick = None;
        let pick = self.files.seam.pick(FileKind::Wav);
        self.files.pick = Some((Picking::One(Reading::Recording), pick));
    }

    /// A recording's pick answered: refused unread by its name or its size, and let go, leaving
    /// what was chosen before as it was; otherwise it replaces the recording, the report and the
    /// draft before it. A chooser that answers once the window has closed is let go unread.
    pub(super) fn recording_picked(&mut self, file: HeldFile) {
        if !self.recovery.open {
            self.files.seam.let_go(file);
            return;
        }
        if !FileKind::Wav.names(&file.name) {
            self.report(recovered::not_a_wav_name(&file.name));
            self.files.seam.let_go(file);
            return;
        }
        if file.size > RECOVER_LIMIT_BYTES {
            self.report(Reading::Recording.too_large(&file.name, RECOVER_LIMIT_BYTES));
            self.files.seam.let_go(file);
            return;
        }
        let sentence = recovered::chose(&file.name);
        self.let_go_of_the_recovery();
        self.files.recovery.recording = Some(file);
        self.report(sentence);
    }

    /// Create draft: refused while another operation, a render or a take is under way, each in
    /// its own sentence; otherwise a sound playing is stopped, a chooser waiting is dropped, the
    /// draft before is cleared, and the recording is handed to a worker to draft.
    fn begin_the_draft(&mut self, beats_per_minute: Option<f64>, grid: u8) {
        if self.question_holds_the_application() {
            return;
        }
        if let Some(operation) = &self.files.operation {
            let sentence = operation.refusal();
            self.report(sentence);
            return;
        }
        if self.recorder.is_some() {
            self.report(said::RECORDING_FIRST);
            return;
        }
        if self.render_job.is_some()
            || self.queued_render.is_some()
            || self.transport_phase() == crate::speech::PlayingState::HandingOver
        {
            self.report(said::RENDERING_FIRST);
            return;
        }
        let Some(recording) = self.files.recovery.recording.clone() else {
            return;
        };
        if self.preview.is_some() {
            self.stop_preview();
        }
        self.files.pick = None;
        self.files.recovery.draft = None;
        let handle = self
            .render_elsewhere
            .begin_draft(&recording, beats_per_minute, grid);
        self.files.operation = Some(Operation::Draft(Drafting { handle }));
        self.report(recovered::ANALYZING);
    }

    /// The draft's answer, once a frame while it is made: parsed in the frame it is read, and its
    /// text dropped; a draft that fails, or whose project cannot be read, leaves none.
    pub(super) fn poll_drafting(&mut self) {
        let Some(Operation::Draft(drafting)) = &mut self.files.operation else {
            return;
        };
        let Some(answer) = drafting.handle.answer() else {
            return;
        };
        self.files.operation = None;
        let sentence = match answer.and_then(parse_the_draft) {
            Ok(draft) => {
                let sentence = recovered::draft_created(
                    draft.figures.note_count,
                    draft.figures.beats_per_minute,
                );
                self.files.recovery.draft = Some(draft);
                sentence
            }
            Err(error) => recovered::could_not_create_the_draft(&error.message),
        };
        self.report(sentence);
        self.after_an_operation();
    }

    /// The window's Cancel, Play's button or Space while the draft is made: its worker ended, and
    /// no draft made.
    pub(in crate::app) fn cancel_the_draft(&mut self) {
        if self.end_the_draft() {
            self.report(recovered::DRAFT_CANCELLED);
            self.after_an_operation();
        }
    }

    /// Ends the draft being made, if one is: says whether one was.
    fn end_the_draft(&mut self) -> bool {
        if !self.drafting() {
            return false;
        }
        if let Some(Operation::Draft(mut drafting)) = self.files.operation.take() {
            drafting.handle.cancel();
        }
        true
    }

    /// The window closed: a draft being made is cancelled, a chooser waiting for a recording is
    /// dropped, and the recording, its report and its draft are let go.
    fn close_the_recovery(&mut self) {
        if matches!(self.files.pick, Some((Picking::One(Reading::Recording), _))) {
            self.files.pick = None;
        }
        self.cancel_the_draft();
        self.let_go_of_the_recovery();
    }

    /// Lets go of the recording and drops the draft made of it.
    fn let_go_of_the_recovery(&mut self) {
        self.files.recovery.draft = None;
        if let Some(recording) = self.files.recovery.recording.take() {
            self.files.seam.let_go(recording);
        }
    }

    /// Open recovered draft: refused during a take and while an operation is under way, each in
    /// its own sentence; otherwise the discard question when anything is unsaved, then the draft
    /// adopted. The draft stays, for a second press to adopt again.
    fn adopt_the_draft(&mut self) {
        if self.question_holds_the_application() || self.files.recovery.draft.is_none() {
            return;
        }
        if self.recorder.is_some() {
            self.report(said::RECORDING_FIRST);
            return;
        }
        if let Some(operation) = &self.files.operation {
            let sentence = operation.refusal();
            self.report(sentence);
            return;
        }
        if self.unsaved_changes() && !self.files_broken(Broken::DraftAdoptsWithoutAsking) {
            self.stop_keyboard();
            self.beats.stop();
            self.ask(
                Asking::DiscardForDraft,
                said::DISCARD_TITLE,
                said::DISCARD_QUESTION.to_owned(),
            );
            return;
        }
        self.adopt_draft(Discard::NothingUnsaved);
    }

    pub(in crate::app) fn draft_answered(&mut self, reply: Reply) {
        match reply {
            Reply::Yes => {
                self.finish_recording();
                self.adopt_draft(Discard::Discarded);
            }
            Reply::No => self.report(KEPT_NOTHING_OPENED),
        }
        self.after_an_operation();
    }

    /// The draft made the document, under its own name, with no kept place and unsaved: nothing
    /// holds it but the page, so leaving asks.
    fn adopt_draft(&mut self, discard: Discard) {
        let Some(draft) = &self.files.recovery.draft else {
            return;
        };
        let project = draft.project.clone();
        let name = project.name.clone();
        self.adopt_project(project, None, &name, discard);
        self.dirty = !self.files_broken(Broken::DraftAdoptsSaved);
    }
}

/// The worker's draft, its project parsed and its text dropped.
fn parse_the_draft(drafted: Drafted) -> Result<Draft, RenderError> {
    let Drafted {
        project_text,
        figures,
    } = drafted;
    let project = Project::from_json(&project_text).map_err(|error| {
        RenderError::new(crate::render_job::RenderStage::Render, error.to_string())
    })?;
    Ok(Draft { project, figures })
}
