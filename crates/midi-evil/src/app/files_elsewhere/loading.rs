//! Load files…, where files are kept elsewhere: several patches or kits picked and held, never
//! read by the application; each inspected in turn by a worker, which reads it there and answers
//! its name and what assigning it copies; each inspected file then loaded for the visit and listed
//! in the library, and the first assigned to the track that was selected when the pick answered.
//!
//! A chooser open is no operation, since a browser may never say it closed: the inspections are
//! one, from the pick's answer until the last has answered or the transport's cancel ends them.
//! Meanwhile every file command is refused as during a draft, and New, Open and Import too, so the
//! document cannot be replaced under them. The first file is assigned only if the document has
//! not been edited since the answer, by any edit, undo or redo, so a sound chosen meanwhile, a
//! track deleted or an edit undone is never overwritten.

use std::collections::VecDeque;

use super::*;
use crate::files_elsewhere::{InspectHandle, Inspected, LOADED_LIMIT_BYTES, LOADED_PICK_LIMIT};
use crate::instruments::{Collection, Sound, SoundKind};
use crate::speech::sounds as loads;

/// What a pick's answer noted of the document: the track then selected, its instrument, the
/// document and its count of edits. The first file is assigned to that track only while all four
/// are as noted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Target {
    document: u64,
    edits: u64,
    track: usize,
    instrument: usize,
}

/// The inspections of one pick, in the order its files were picked, each with its place there.
pub(in crate::app) struct Loading {
    kind: SoundKind,
    target: Option<Target>,
    waiting: VecDeque<(usize, HeldFile)>,
    inspecting: Option<(usize, HeldFile, Box<dyn InspectHandle>)>,
    inspected: Vec<(usize, HeldFile, Inspected)>,
    /// What the load's sentence says of single files, by their place in the pick.
    parts: Vec<(usize, String)>,
}

impl StudioApp {
    /// Whether a pick's files are being inspected: Play's button reads CANCEL, and it and Space
    /// end the inspections.
    pub(in crate::app) fn loading(&self) -> bool {
        matches!(self.files.operation, Some(Operation::Load(_)))
    }

    /// New, Open and Import while the inspections run: refused in their sentence, and said.
    pub(super) fn refused_while_loading(&mut self) -> bool {
        if !self.loading() {
            return false;
        }
        self.report(loads::STILL_LOADING);
        true
    }

    /// Load files…, where files are kept elsewhere: refused while another operation, a render or
    /// a take is under way, each in its own sentence; otherwise a pick of several files of
    /// `kind`, replacing any chooser waiting, which is no operation until it answers.
    pub(in crate::app) fn load_files_elsewhere(&mut self, kind: SoundKind) {
        if self.question_holds_the_application() || self.refused_before_loading() {
            return;
        }
        self.files.pick = None;
        let pick = self.files.seam.pick_several(FileKind::of_sound(kind));
        self.files.pick = Some((Picking::Sounds(kind), pick));
        if self.files_broken(Broken::ChooserIsAnOperation) {
            self.files.operation = Some(Operation::Load(Loading {
                kind,
                target: None,
                waiting: VecDeque::new(),
                inspecting: None,
                inspected: Vec::new(),
                parts: Vec::new(),
            }));
        }
    }

    /// Whether a load cannot begin now, said if so: during another operation, a take or a render.
    fn refused_before_loading(&mut self) -> bool {
        if let Some(operation) = &self.files.operation {
            let sentence = operation.refusal();
            self.report(sentence);
            return true;
        }
        if self.recorder.is_some() {
            self.report(said::RECORDING_FIRST);
            return true;
        }
        if self.render_job.is_some()
            || self.queued_render.is_some()
            || self.transport_phase() == crate::speech::PlayingState::HandingOver
        {
            self.report(said::RENDERING_FIRST);
            return true;
        }
        false
    }

    /// A load's pick answered: a pick of too many refused whole; each file refused unread by its
    /// name, its size or a name picked before it, and let go; the rest inspected in turn, the
    /// track noted for the first. A pick with nothing left to inspect starts no worker.
    pub(super) fn sounds_picked(&mut self, kind: SoundKind, answer: Picked) {
        let files = match answer {
            Picked::Cancelled => {
                self.report(loads::load_outcome(loads::NOTHING_LOADED, &[]));
                return;
            }
            Picked::Picked(file) => vec![file],
            Picked::Several(files) => files,
        };
        if files.len() > LOADED_PICK_LIMIT {
            for file in files {
                self.let_go_unloaded(file);
            }
            self.report(loads::too_many_files(LOADED_PICK_LIMIT));
            return;
        }
        if self.refused_before_loading() {
            for file in files {
                self.let_go_unloaded(file);
            }
            return;
        }
        let file_kind = FileKind::of_sound(kind);
        let mut parts = Vec::new();
        let mut waiting: VecDeque<(usize, HeldFile)> = VecDeque::new();
        for (place, file) in files.into_iter().enumerate() {
            let refusal = if !file_kind.names(&file.name) {
                Some(loads::not_named_as(&file.name, kind.extension()))
            } else if file.size > LOADED_LIMIT_BYTES {
                Some(loads::larger_than_the_browser_loads(
                    &file.name,
                    LOADED_LIMIT_BYTES,
                ))
            } else if waiting.iter().any(|(_, earlier)| earlier.name == file.name) {
                Some(loads::picked_more_than_once(&file.name))
            } else {
                None
            };
            match refusal {
                Some(refusal) => {
                    parts.push((place, refusal));
                    self.let_go_unloaded(file);
                }
                None => waiting.push_back((place, file)),
            }
        }
        if waiting.is_empty() {
            self.report(loads::load_outcome(loads::NOTHING_LOADED, &in_order(parts)));
            return;
        }
        if self.preview.is_some() {
            self.stop_preview();
        }
        let target = self.note_the_target(kind);
        self.files.operation = Some(Operation::Load(Loading {
            kind,
            target,
            waiting,
            inspecting: None,
            inspected: Vec::new(),
            parts,
        }));
        self.report(loads::LOADING);
        self.inspect_the_next();
    }

    /// The selected track, if its sound is of `kind`, with its instrument, the document and its
    /// count of edits as they are now, every edit so far recorded.
    fn note_the_target(&mut self, kind: SoundKind) -> Option<Target> {
        self.record_pending_edit();
        let track = self.roll.selected_track;
        (self.selected_sound()?.kind == kind).then(|| Target {
            document: self.document,
            edits: self.history.edits(),
            track,
            instrument: self.project.tracks[track].instrument,
        })
    }

    /// Begins the next file's inspection, or ends the load when none is left.
    fn inspect_the_next(&mut self) {
        let FilesKeptElsewhere {
            seam, operation, ..
        } = &mut self.files;
        let Some(Operation::Load(loading)) = operation else {
            return;
        };
        match loading.waiting.pop_front() {
            Some((place, file)) => {
                let handle = seam.inspect(&file, loading.kind.source_kind());
                loading.inspecting = Some((place, file, handle));
            }
            None => self.end_the_loading(),
        }
    }

    /// The inspection under way, once a frame while the load runs: a file inspected is kept for
    /// the load's end, and a file refused is let go and said; then the next begins.
    pub(super) fn poll_loading(&mut self) {
        loop {
            let Some(Operation::Load(loading)) = &mut self.files.operation else {
                return;
            };
            let Some((_, _, handle)) = &mut loading.inspecting else {
                return;
            };
            let Some(answer) = handle.answer() else {
                return;
            };
            let Some((place, file, _)) = loading.inspecting.take() else {
                return;
            };
            match answer {
                Ok(inspected) => loading.inspected.push((place, file, inspected)),
                Err(cause) => {
                    loading
                        .parts
                        .push((place, loads::could_not_load(&file.name, &cause)));
                    self.files.seam.let_go(file);
                }
            }
            self.inspect_the_next();
        }
    }

    /// The transport's cancel or Space during the inspections: the one under way ended and its
    /// file let go, the files not yet inspected let go, and those inspected loaded and listed.
    pub(in crate::app) fn cancel_the_loading(&mut self) {
        let Some(Operation::Load(loading)) = self.files.operation.take() else {
            return;
        };
        let Loading {
            kind,
            waiting,
            inspecting,
            inspected,
            ..
        } = loading;
        if let Some((_, file, handle)) = inspecting {
            if self.files_broken(Broken::InspectionNotEndedAtCancel) {
                // The control's whole point: the worker is never told to stop.
                std::mem::forget(handle);
            } else {
                drop(handle);
            }
            self.files.seam.let_go(file);
        }
        for (_, file) in waiting {
            self.files.seam.let_go(file);
        }
        let count = inspected.len();
        let mut parts = Vec::new();
        for (place, file, inspected) in inspected {
            self.keep_the_loaded(kind, place, file, inspected, &mut parts);
        }
        self.report(if count == 0 {
            loads::LOADING_CANCELLED.to_owned()
        } else {
            loads::loading_cancelled_after(count)
        });
        self.after_an_operation();
    }

    /// Every inspection has answered: each file inspected is loaded and listed, and the first
    /// assigned to the noted track if nothing has changed it since; then the load's sentence.
    fn end_the_loading(&mut self) {
        let Some(Operation::Load(loading)) = self.files.operation.take() else {
            return;
        };
        let Loading {
            kind,
            target,
            inspected,
            mut parts,
            ..
        } = loading;
        let count = inspected.len();
        let mut first = None;
        for (place, file, inspected) in inspected {
            let sound = self.keep_the_loaded(kind, place, file, inspected, &mut parts);
            first.get_or_insert(sound);
        }
        let outcome = match first {
            None => loads::NOTHING_LOADED.to_owned(),
            Some(sound) => {
                self.sounds.query.clear();
                self.sounds.collection = Collection::User;
                if self.assign_to_the_noted_track(target, &sound) {
                    loads::loaded_and_assigned(count)
                } else if target.is_some_and(|target| self.has_an_unsaved_sound(target.instrument))
                {
                    loads::loaded_beside_an_unsaved_draft(count, kind)
                } else {
                    loads::loaded_into_the_library(count)
                }
            }
        };
        self.report(loads::load_outcome(&outcome, &in_order(parts)));
        self.after_an_operation();
    }

    /// Loads one inspected file for the visit and lists it, answering its sound: a file it
    /// replaces is let go, and that, and the project's references it serves when they are two or
    /// more, are parts of the sentence at its place.
    fn keep_the_loaded(
        &mut self,
        kind: SoundKind,
        place: usize,
        file: HeldFile,
        inspected: Inspected,
        parts: &mut Vec<(usize, String)>,
    ) -> Sound {
        let source_kind = kind.source_kind();
        let name = file.name.clone();
        let sound = Sound {
            name: inspected.name.clone(),
            reference: name.clone(),
            kind,
            user: true,
        };
        if let Some(replaced) = self.files.loaded.insert(source_kind, file, inspected) {
            parts.push((place, loads::replaces_the_one_loaded_before(&name)));
            self.let_go_unloaded(replaced);
        }
        let mut served: Vec<&str> = Vec::new();
        for instrument in &self.project.instruments {
            let (instrument_kind, reference) =
                evil_render::instrument_reference(&instrument.source);
            if instrument_kind == source_kind
                && !served.contains(&reference)
                && self
                    .files
                    .loaded
                    .satisfying(source_kind, reference)
                    .is_some_and(|loaded| loaded.held.name == name)
            {
                served.push(reference);
            }
        }
        if served.len() > 1 {
            parts.push((place, loads::serves(&name, &served)));
        }
        self.sounds.remember(sound.clone());
        sound
    }

    /// Whether assigning a file to `instrument` would lose an unsaved patch or bank, which nothing
    /// asked about.
    fn has_an_unsaved_sound(&self, instrument: usize) -> bool {
        self.drafts.parks(instrument)
            || (self.drafts.synth_owner() == Some(instrument) && self.has_a_synth_draft())
            || (self.drafts.kit_owner() == Some(instrument) && self.beats.has_unsaved_changes())
    }

    /// Assigns a load's first sound to the track its pick noted, if the document, its edits and
    /// that track's instrument are still as noted and no unsaved draft would be lost by it; with the gate's control, to whatever track is
    /// selected.
    fn assign_to_the_noted_track(&mut self, target: Option<Target>, sound: &Sound) -> bool {
        if self.files_broken(Broken::AssignedToTheSelected) {
            let track = self.roll.selected_track;
            return self.assign_loaded_file(track, sound);
        }
        self.record_pending_edit();
        let Some(target) = target else {
            return false;
        };
        let unchanged = self.document == target.document
            && self.history.edits() == target.edits
            && self
                .project
                .tracks
                .get(target.track)
                .is_some_and(|track| track.instrument == target.instrument);
        unchanged
            && !self.has_an_unsaved_sound(target.instrument)
            && self.assign_loaded_file(target.track, sound)
    }

    /// Lets go of a file refused, replaced or forgotten; with the gate's control, keeps it held.
    pub(in crate::app) fn let_go_unloaded(&mut self, file: HeldFile) {
        if !self.files_broken(Broken::RefusedFilesKept) {
            self.let_go_unless_waited_for(file);
        }
    }

    /// Lets go of a file no longer loaded, unless a request gathered and waiting to start sends
    /// it — a queued render, or a made file's waiting for its place — which reads it only once it
    /// starts: then once no such request does.
    fn let_go_unless_waited_for(&mut self, file: HeldFile) {
        if self.a_waiting_request_sends(file.number) {
            self.files.waiting_to_let_go.push(file);
        } else {
            self.files.seam.let_go(file);
        }
    }

    fn a_waiting_request_sends(&self, number: u64) -> bool {
        if self.files_broken(Broken::WaitingRequestsFilesLetGo) {
            return false;
        }
        let queued = self.queued_render.as_ref().is_some_and(|accepted| {
            matches!(&accepted.place, WorkerPlace::Elsewhere(Ok(request)) if request.sends_held(number))
        });
        let making = matches!(
            &self.files.operation,
            Some(Operation::MakeFile(making)) if making.waits_for(number)
        );
        queued || making
    }

    /// Lets go of each file kept for a waiting request that no waiting request sends any longer.
    pub(super) fn let_go_what_no_request_waits_for(&mut self) {
        for file in std::mem::take(&mut self.files.waiting_to_let_go) {
            self.let_go_unless_waited_for(file);
        }
    }

    /// Forgets the loaded file a library entry names, by its bare name, and lets it go; with the
    /// gate's control, keeps it held though it is no longer loaded.
    pub(in crate::app) fn forget_the_loaded(&mut self, kind: SoundKind, reference: &str) {
        let name = last_component(reference).to_owned();
        if let Some(file) = self.files.loaded.forget(kind.source_kind(), &name)
            && !self.files_broken(Broken::ForgettingKeepsTheFile)
        {
            self.let_go_unless_waited_for(file);
        }
    }

    /// Loads `held` for the visit with what its inspection found, letting go of the file it
    /// replaces: the gate's stand-in, and the tests', for a load through the chooser.
    #[cfg(any(test, feature = "gate"))]
    pub(in crate::app) fn hold_loaded(
        &mut self,
        kind: evil_render::SourceKind,
        held: HeldFile,
        inspected: Inspected,
    ) {
        if let Some(replaced) = self.files.loaded.insert(kind, held, inspected) {
            self.let_go_unless_waited_for(replaced);
        }
    }

    /// The loaded file that satisfies `reference`, with its held file's name.
    pub(in crate::app) fn loaded_file_satisfying(
        &self,
        kind: SoundKind,
        reference: &str,
    ) -> Option<&LoadedFile> {
        self.files.loaded.satisfying(kind.source_kind(), reference)
    }
}

/// The parts of a load's sentence in the order their files were picked.
fn in_order(mut parts: Vec<(usize, String)>) -> Vec<String> {
    parts.sort_by_key(|(place, _)| *place);
    parts.into_iter().map(|(_, part)| part).collect()
}
