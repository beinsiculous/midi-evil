//! A MIDI file or a WAV made in the render worker, where files are kept elsewhere: its place asked
//! for in the command's frame, its request gathered from the project as it was then, the file made
//! in a worker of its own, then compared with what its place held when it was chosen, and written
//! there or downloaded. The made file never enters the application: it is a held file from the
//! worker's answer until the operation ends, however it ends, and is let go then. The document's
//! name, place, link and unsaved state are never touched: a made file's place is never the
//! document's.
//!
//! Three stages, each allowing its own: while the place is chosen and looked at, Play, Record and
//! the file commands start nothing; while the worker makes the file, Play's button and Space stop
//! it, and Record and the file commands start nothing; while it is compared and written, Play and
//! Record are the document's again, and the file commands wait.

use std::time::Duration;

use web_time::Instant;

use super::super::files::{NOTHING_EXPORTED, NOTHING_RENDERED};
use super::*;
use crate::render_elsewhere::{FileHandle, FileMade, Made, RenderRequest};
use crate::speech::files::{MadeFigures, Making};

/// Half the slower browser's measured rate of writing and closing the largest WAV the estimate
/// allows: a held body's write is given a second more for each of these.
const WRITE_MEBIBYTES_A_SECOND: u64 = 300;

/// What a file command makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum FileToMake {
    Midi,
    Wav,
    SectionWav,
}

impl FileToMake {
    fn making(self) -> Making {
        match self {
            Self::Midi => Making::Midi,
            Self::Wav | Self::SectionWav => Making::Wav,
        }
    }

    /// The name offered, as the desktop offers it.
    fn offered(self) -> &'static str {
        match self {
            Self::Midi => "Untitled.mid",
            Self::Wav => "Untitled.wav",
            Self::SectionWav => "Section.wav",
        }
    }

    fn kind(self) -> FileKind {
        match self {
            Self::Midi => FileKind::Midi,
            Self::Wav | Self::SectionWav => FileKind::Wav,
        }
    }

    fn made(self) -> FileMade {
        match self {
            Self::Midi => FileMade::Midi,
            Self::Wav | Self::SectionWav => FileMade::Wav,
        }
    }

    fn nothing_made(self) -> &'static str {
        match self {
            Self::Midi => NOTHING_EXPORTED,
            Self::Wav | Self::SectionWav => NOTHING_RENDERED,
        }
    }
}

/// A file being made, from its command until it ends.
pub(in crate::app) struct MakingFile {
    to_make: FileToMake,
    /// The name offered, until the place reports the file's own.
    name: String,
    place: Option<Box<dyn SaveHandle>>,
    /// The request, gathered in the command's frame, until the place is ready for the file.
    request: Option<RenderRequest>,
    /// A WAV the request's own bytes made too much: refused once its place is ready, since the
    /// picker the command opened cannot be closed.
    too_much: bool,
    stage: Stage,
    /// How the page saved when the command was given: a change by the time the place is ready is
    /// a picker that refused on a framed page, said before the stage's own sentence.
    saves_by_at_the_command: SavesBy,
    /// A picker gave this place, under a name it did not refuse, that no abandoned write may land
    /// on and that nobody chose to keep as another left it: nothing written to it may leave it
    /// empty.
    may_be_left_empty: bool,
    figures: MadeFigures,
    file: Option<HeldFile>,
}

enum Stage {
    /// The place is being chosen; once chosen, looked at, which the machine's deadline bounds.
    Placing {
        chosen_at: Option<Instant>,
    },
    /// The worker makes the file.
    Making {
        handle: Box<dyn FileHandle>,
    },
    /// The body is given: compared with what the place held when it was chosen, then written,
    /// within a deadline that grows with the body's `size`.
    Writing {
        since: Instant,
        size: u64,
    },
    AskingReplace,
}

impl MakingFile {
    /// The refusal of a file command while this is under way.
    pub(super) fn refusal(&self) -> String {
        match self.stage {
            Stage::Placing { .. } => said::choosing_where(&self.name),
            Stage::Making { .. } => self.to_make.making().still_making(&self.name),
            Stage::Writing { .. } | Stage::AskingReplace => said::still_writing(&self.name),
        }
    }
}

/// How long a held body's write is given: the machine's deadline, and a second more for each
/// `WRITE_MEBIBYTES_A_SECOND` mebibytes of it, rounded up.
fn write_deadline(machine: Duration, size: u64) -> Duration {
    machine + Duration::from_secs(size.div_ceil(WRITE_MEBIBYTES_A_SECOND * 1_048_576))
}

impl StudioApp {
    /// Export MIDI, Render WAV or Render section WAV, where files are kept elsewhere: refused
    /// while a file operation, a render, a hand-over or a take is under way, and a WAV refused when
    /// it is more than the worker holds; otherwise playback stopped, the place asked for in this
    /// frame, and the request gathered from the project as it is now.
    pub(in crate::app) fn make_a_file_elsewhere(&mut self, to_make: FileToMake) {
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
        let (start_tick, end_tick) = match to_make {
            FileToMake::Midi | FileToMake::Wav => (0, None),
            FileToMake::SectionWav => self.transport.range(),
        };
        // Judged before the place is asked for on all but the request's bytes, which are known
        // only once it is gathered, and judged again then.
        let platform = self.platform();
        if to_make != FileToMake::Midi
            && platform.wav_renders_too_much(&self.project, start_tick, end_tick, 0)
        {
            self.report(crate::speech::TOO_MUCH_TO_RENDER);
            return;
        }
        if self.preview.is_some() {
            self.stop_preview();
        }
        self.files.pick = None;
        let saves_by_at_the_command = self.files.saves_by();
        let name = to_make.offered().to_owned();
        // The open project's own file may be chosen by a picker that offers every file, and a
        // made file written there would replace the project while the document says saved.
        let to = match self.files.kept_place {
            Some(place) if !self.files_broken(Broken::MadeOverTheProject) => {
                SaveTo::AskApartFrom(place)
            }
            _ => SaveTo::Ask,
        };
        let place = self.files.seam.save(to, &name, to_make.kind());
        let sources = self.instrument_sources();
        let gathered = match to_make {
            FileToMake::Midi => {
                crate::render_elsewhere::gather_every_instrument(&self.project, sources.as_ref())
            }
            FileToMake::Wav | FileToMake::SectionWav => crate::render_elsewhere::gather(
                &self.project,
                sources.as_ref(),
                start_tick,
                end_tick,
            ),
        };
        let request = match gathered {
            Ok(request)
                if to_make != FileToMake::Midi
                    && platform.wav_renders_too_much(
                        &self.project,
                        start_tick,
                        end_tick,
                        request.bytes(),
                    ) =>
            {
                None
            }
            Ok(request) => Some(request),
            Err(error) => {
                drop(place);
                self.report(to_make.making().failed(&error.to_string()));
                return;
            }
        };
        self.files.operation = Some(Operation::MakeFile(MakingFile {
            to_make,
            name,
            place: Some(place),
            too_much: request.is_none(),
            request,
            stage: Stage::Placing { chosen_at: None },
            saves_by_at_the_command,
            may_be_left_empty: false,
            figures: MadeFigures::default(),
            file: None,
        }));
    }

    fn making_mut(&mut self) -> Option<&mut MakingFile> {
        match &mut self.files.operation {
            Some(Operation::MakeFile(making)) => Some(making),
            _ => None,
        }
    }

    /// Whether the worker is making a file: Play's button reads CANCEL, and it and Space stop it.
    pub(in crate::app) fn making_a_file_in_the_worker(&self) -> bool {
        matches!(
            &self.files.operation,
            Some(Operation::MakeFile(MakingFile {
                stage: Stage::Making { .. },
                ..
            }))
        )
    }

    /// What Play and Record say while a made file's place is chosen, or Record while the worker
    /// makes a file or a draft: none once the file is being written, when the transport is the
    /// document's again, and none for Play while the worker works, since Play's button cancels it.
    pub(in crate::app) fn transport_refused_by_an_operation(
        &self,
        recording: bool,
    ) -> Option<String> {
        match &self.files.operation {
            Some(Operation::MakeFile(making)) => match making.stage {
                Stage::Placing { .. } => Some(said::choosing_where(&making.name)),
                Stage::Making { .. } if recording => Some(making.refusal()),
                _ => None,
            },
            Some(Operation::Draft(drafting)) if recording => Some(drafting.refusal()),
            _ => None,
        }
    }

    /// Whether the worker is making a file or a draft, which Play's button and Space cancel.
    pub(in crate::app) fn play_cancels_the_workers_work(&self) -> bool {
        self.making_a_file_in_the_worker() || self.drafting()
    }

    /// Play's button or Space while the worker makes a file or a draft: that work ended.
    pub(in crate::app) fn cancel_the_workers_work(&mut self) {
        if self.drafting() {
            self.cancel_the_draft();
        } else {
            self.stop_the_file_being_made();
        }
    }

    /// Play's button or Space while the worker makes the file: the worker ended, and the file
    /// not made.
    pub(in crate::app) fn stop_the_file_being_made(&mut self) {
        let Some(making) = self.making_mut() else {
            return;
        };
        let sentence = making.to_make.making().stopped();
        self.end_the_made_file(sentence.to_owned(), true);
    }

    pub(super) fn poll_making(&mut self) {
        let deadline = self.files.deadline;
        let an_earlier_write_is_out = !self.files.abandoned.is_empty();
        let Some(making) = self.making_mut() else {
            return;
        };
        match &mut making.stage {
            Stage::Placing { chosen_at } => {
                let Some(place) = making.place.as_mut() else {
                    return;
                };
                // The choice first: a place may be chosen and want its body in one frame, and a
                // project's name is refused before anything is made for it.
                if let Some(name) = place.chosen() {
                    if FileKind::Project.names(&name) {
                        // Chosen over a file that was there: nothing of it was emptied here.
                        self.end_the_made_file(said::a_projects_name(&name), false);
                        return;
                    }
                    making.name = name;
                    making.may_be_left_empty = true;
                    *chosen_at = Some(Instant::now());
                } else if let Some(wants) = place.wants() {
                    self.made_file_wants(wants);
                } else if let Some(answer) = place.answer() {
                    self.made_file_answered(answer);
                } else if chosen_at.is_some_and(|chosen_at| chosen_at.elapsed() >= deadline) {
                    if an_earlier_write_is_out {
                        making.may_be_left_empty = false;
                        let sentence = said::still_written_by_an_abandoned_save(&making.name);
                        self.end_the_made_file(sentence, false);
                    } else {
                        let sentence = said::could_not_look(&making.name, None);
                        self.end_the_made_file(sentence, true);
                    }
                }
            }
            Stage::Making { handle } => match handle.answer() {
                None => {}
                Some(Ok(made)) => self.give_the_made_file(made),
                Some(Err(error)) => {
                    let sentence = making.to_make.making().failed(&error.to_string());
                    self.end_the_made_file(sentence, true);
                }
            },
            Stage::Writing { since, size } => {
                let late = since.elapsed() >= write_deadline(deadline, *size);
                let Some(place) = making.place.as_mut() else {
                    return;
                };
                if let Some(wants) = place.wants() {
                    self.made_file_wants(wants);
                } else if let Some(answer) = place.answer() {
                    self.made_file_answered(answer);
                } else if late {
                    self.abandon_the_made_files_write();
                }
            }
            Stage::AskingReplace => {}
        }
    }

    fn made_file_wants(&mut self, wants: SaveWants) {
        let saves_by_now = self.files.saves_by();
        let Some(making) = self.making_mut() else {
            return;
        };
        match wants {
            SaveWants::Body { name } => {
                making.name = name;
                let picker_refused = saves_by_now != making.saves_by_at_the_command;
                let request = making.request.take();
                let to_make = making.to_make;
                let too_much = making.too_much;
                if picker_refused {
                    self.report(said::PICKER_REFUSED);
                }
                if too_much {
                    self.end_the_made_file(crate::speech::TOO_MUCH_TO_RENDER.to_owned(), true);
                    return;
                }
                let Some(request) = request else {
                    return;
                };
                let handle = self.render_elsewhere.begin_file(request, to_make.made());
                if let Some(making) = self.making_mut() {
                    making.stage = Stage::Making { handle };
                }
                self.report(to_make.making().in_the_background());
            }
            SaveWants::Changed { name } => {
                making.name = name.clone();
                making.stage = Stage::AskingReplace;
                self.ask(
                    Asking::ReplaceChangedFile,
                    said::CHANGED_TITLE,
                    said::replace_changed_since_chosen(&name),
                );
            }
            SaveWants::SameAsAbandoned { name } => {
                making.name = name;
                making.may_be_left_empty = false;
                let sentence = said::still_written_by_an_abandoned_save(&making.name);
                self.end_the_made_file(sentence, false);
            }
        }
    }

    /// The worker's file, held now, given to its place to compare and write; with the negative
    /// control, written over whatever is there without comparing.
    fn give_the_made_file(&mut self, made: Made) {
        let broken = self.files_broken(Broken::WrittenWithoutComparing);
        let Some(making) = self.making_mut() else {
            return;
        };
        making.figures = MadeFigures {
            note_count: made.note_count,
            track_count: made.track_count,
            native_only_automation_events: made.native_only_automation_events,
            unsupported_controller_events: made.unsupported_controller_events,
            unsupported_mixer_automation_events: made.unsupported_mixer_automation_events,
            skipped_drum_notes: made.skipped_drum_notes,
        };
        making.stage = Stage::Writing {
            since: Instant::now(),
            size: made.file.size,
        };
        if let Some(place) = making.place.as_mut() {
            if broken {
                place.replace();
            }
            place.give(SaveBody::Held(made.file.clone()));
        }
        making.file = Some(made.file);
    }

    /// The Replace question's answer for a made file: Yes writes over the file another changed;
    /// No leaves it as the other left it, and says nothing of its being empty.
    pub(super) fn made_file_replace_answered(&mut self, reply: Reply) {
        let Some(making) = self.making_mut() else {
            return;
        };
        match reply {
            Reply::Yes => {
                let size = making.file.as_ref().map_or(0, |file| file.size);
                making.stage = Stage::Writing {
                    since: Instant::now(),
                    size,
                };
                if let Some(place) = making.place.as_mut() {
                    place.replace();
                }
            }
            Reply::No => {
                making.may_be_left_empty = false;
                let sentence = making.to_make.nothing_made().to_owned();
                self.end_the_made_file(sentence, false);
            }
        }
    }

    fn made_file_answered(&mut self, answer: SaveAnswer) {
        let Some(making) = self.making_mut() else {
            return;
        };
        let making_kind = making.to_make.making();
        let (sentence, say_empty) = match answer {
            SaveAnswer::Written { place, name } => {
                self.files.seam.forget(place);
                let Some(making) = self.making_mut() else {
                    return;
                };
                (making_kind.written(&name, &making.figures), false)
            }
            SaveAnswer::Downloaded { name, .. } => {
                (making_kind.downloading(&name, &making.figures), false)
            }
            SaveAnswer::Cancelled => (making.to_make.nothing_made().to_owned(), false),
            SaveAnswer::NameRefused => (making_kind.name_refused(&making.name), false),
            SaveAnswer::PickerRefused => (said::picker_would_not_ask(&making.name), false),
            SaveAnswer::OpenProjectsFile => (said::the_open_projects_file(&making.name), false),
            SaveAnswer::LookFailed(cause) => {
                (said::could_not_look(&making.name, cause.as_deref()), true)
            }
            SaveAnswer::Failed(cause) => (said::could_not_write(&making.name, &cause), true),
        };
        if self.files_broken(Broken::ExportMarksSaved) {
            self.dirty = false;
        }
        self.end_the_made_file(sentence, say_empty);
    }

    /// A write that did not close in time: abandoned as a save's is, kept until it says whether
    /// it landed, and its file refused to a later one meanwhile.
    fn abandon_the_made_files_write(&mut self) {
        let Some(making) = self.making_mut() else {
            return;
        };
        making.may_be_left_empty = false;
        let name = making.name.clone();
        let sentence = making.to_make.making().could_not_confirm(&name);
        if let Some(place) = making.place.take() {
            self.files.abandoned.push(Abandoned {
                write: place.abandon(),
                name,
                of_a_made_file: true,
            });
        }
        self.end_the_made_file(sentence, false);
    }

    /// Says how the file ended — with that its place may have been left empty, where `say_empty`
    /// and the place is one a picker gave that nothing else accounts for — then ends it wherever
    /// it has got to: its place dropped, its worker ended, its file let go.
    fn end_the_made_file(&mut self, sentence: String, say_empty: bool) {
        let Some(Operation::MakeFile(mut making)) = self.files.operation.take() else {
            return;
        };
        self.report(sentence);
        if say_empty && making.may_be_left_empty {
            self.report(said::may_be_empty(&making.name));
        }
        if let Stage::Making { handle } = &mut making.stage {
            handle.cancel();
        }
        drop(making.place.take());
        if let Some(file) = making.file.take()
            && !self.files_broken(Broken::BlobKept)
        {
            self.files.seam.let_go(file);
        }
        self.after_an_operation();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_bodys_deadline_grows_a_second_for_each_measured_share_of_its_size() {
        let machine = Duration::from_secs(30);
        let share = WRITE_MEBIBYTES_A_SECOND * 1_048_576;
        assert_eq!(write_deadline(machine, 0), machine);
        assert_eq!(write_deadline(machine, 1), machine + Duration::from_secs(1));
        assert_eq!(
            write_deadline(machine, share),
            machine + Duration::from_secs(1)
        );
        assert_eq!(
            write_deadline(machine, share + 1),
            machine + Duration::from_secs(2)
        );
    }
}
