//! A MIDI file, a WAV, or a zip of the track stems or the arrangement parts made in the render
//! worker, where files are kept elsewhere: its place asked for in the command's frame, its request
//! gathered from the project as it was then, the file made in a worker of its own, then compared
//! with what its place held when it was chosen, and written there or downloaded. The made file never enters the application: it is a held file from the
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
use crate::platform::{EstimateBroken, ZipEstimate, ZipJudgement};
use crate::render_elsewhere::{
    FileHandle, FileMade, FileNotMade, Made, RenderRequest, ZipBatch, ZipOrder, ZipRefusal,
};
use crate::speech::files::{MadeFigures, Making};
use evil_beats::StrikeWav;

use super::banks::MadeHere;
use crate::files_elsewhere::InspectHandle;

/// Half the slower browser's measured rate of writing and closing the largest WAV the estimate
/// allows: a held body's write is given a second more for each of these.
const WRITE_MEBIBYTES_A_SECOND: u64 = 300;

/// A removable drive's rate of writing: a zip's write, of a file the browser keeps on its disk to
/// a place a person chose after a batch that may have taken many minutes, is given a second more
/// for each of these, so a write that is only slow is not abandoned.
const ZIP_WRITE_MEBIBYTES_A_SECOND: u64 = 5;

/// What a file command makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum FileToMake {
    Midi,
    Wav,
    SectionWav,
    StemsZip,
    PartsZip,
    /// The Pads view's bank, one strike of a pad, and the Synth view's patch: made on the page, not
    /// by the worker.
    Bank,
    PadWav,
    Patch,
}

impl FileToMake {
    fn making(self) -> Making {
        match self {
            Self::Midi => Making::Midi,
            Self::Wav | Self::SectionWav => Making::Wav,
            Self::StemsZip => Making::Zip(ZipBatch::Stems),
            Self::PartsZip => Making::Zip(ZipBatch::Parts),
            Self::Bank | Self::PadWav | Self::Patch => Making::MadeHere,
        }
    }

    /// The batch a zip holds; none for a file that is no zip.
    fn zip_batch(self) -> Option<ZipBatch> {
        match self {
            Self::StemsZip => Some(ZipBatch::Stems),
            Self::PartsZip => Some(ZipBatch::Parts),
            Self::Midi | Self::Wav | Self::SectionWav | Self::Bank | Self::PadWav | Self::Patch => {
                None
            }
        }
    }

    /// The name offered, as the desktop offers it; the Pads and Synth views offer names of their
    /// own.
    fn offered(self) -> &'static str {
        match self {
            Self::Midi => "Untitled.mid",
            Self::Wav => "Untitled.wav",
            Self::SectionWav => "Section.wav",
            Self::StemsZip => "Stems.zip",
            Self::PartsZip => "Parts.zip",
            Self::Bank => "Untitled.evilkit",
            Self::PadWav => "pad.wav",
            Self::Patch => "untitled.json",
        }
    }

    fn kind(self) -> FileKind {
        match self {
            Self::Midi => FileKind::Midi,
            Self::Wav | Self::SectionWav | Self::PadWav => FileKind::Wav,
            Self::Bank => FileKind::Kit,
            Self::Patch => FileKind::Patch,
            Self::StemsZip | Self::PartsZip => FileKind::Zip,
        }
    }

    fn nothing_made(self) -> &'static str {
        match self {
            Self::Midi => NOTHING_EXPORTED,
            Self::Wav | Self::SectionWav | Self::StemsZip | Self::PartsZip => NOTHING_RENDERED,
            Self::Bank | Self::PadWav | Self::Patch => NOT_SAVED,
        }
    }

    /// The rate its body's write is given time by.
    fn write_mebibytes_a_second(self) -> u64 {
        match self {
            Self::StemsZip | Self::PartsZip => ZIP_WRITE_MEBIBYTES_A_SECOND,
            Self::Midi | Self::Wav | Self::SectionWav | Self::Bank | Self::PadWav | Self::Patch => {
                WRITE_MEBIBYTES_A_SECOND
            }
        }
    }

    /// Why a file not made was not, in its sentence: a refusal is only ever a zip's.
    fn not_made(self, why: &FileNotMade) -> String {
        match (why, self.making()) {
            (FileNotMade::Refused(refusal), Making::Zip(batch)) => {
                crate::speech::files::zip_refused(batch, *refusal)
            }
            (FileNotMade::Refused(refusal), making) => making.failed(&format!("{refusal:?}")),
            (FileNotMade::Failed(error), making) => making.failed(&error.to_string()),
        }
    }
}

/// A file being made, from its command until it ends.
pub(in crate::app) struct MakingFile {
    to_make: FileToMake,
    /// The name offered, until the place reports the file's own.
    pub(super) name: String,
    place: Option<Box<dyn SaveHandle>>,
    /// The request, gathered in the command's frame, until the place is ready for the file, and
    /// what the worker is asked to make of it, with what a zip's command ordered.
    request: Option<(RenderRequest, FileMade)>,
    /// What is made here and not by the worker, as it was at its command.
    pub(super) made_here: Option<MadeHere>,
    /// A file the request's own bytes made too much, refused in this sentence once its place is
    /// ready, since the picker the command opened cannot be closed.
    refused_once_placed: Option<String>,
    pub(super) stage: Stage,
    /// How the page saved when the command was given: a change by the time the place is ready is
    /// a picker that refused on a framed page, said before the stage's own sentence.
    saves_by_at_the_command: SavesBy,
    /// A picker gave this place, under a name it did not refuse, that no abandoned write may land
    /// on and that nobody chose to keep as another left it: nothing written to it may leave it
    /// empty.
    may_be_left_empty: bool,
    figures: MadeFigures,
    pub(super) file: Option<HeldFile>,
}

pub(super) enum Stage {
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
    /// A bank's or a patch's chosen name is the sound of other tracks, and the question whether to
    /// replace it for them is open.
    AskingTheName,
    /// A pad's strike, rendered here a piece a frame.
    InPieces(Box<StrikeWav>),
    /// A bank or a patch was downloaded, and the question whether it was kept is open.
    AskingKept,
    /// The written bank or patch is inspected, as a loaded file is.
    Inspecting {
        handle: Box<dyn InspectHandle>,
        since: Instant,
    },
}

impl MakingFile {
    /// Whether the request waiting for this file's place sends the held file `number`.
    pub(super) fn waits_for(&self, number: u64) -> bool {
        self.request
            .as_ref()
            .is_some_and(|(request, _)| request.sends_held(number))
    }

    /// The number of the synth draft this saves, if it does one.
    pub(super) fn saves_the_draft(&self) -> Option<u64> {
        match &self.made_here {
            Some(MadeHere::Patch(saved)) => Some(saved.draft()),
            _ => None,
        }
    }

    /// What to say of this file's render at intervals, while the worker renders it.
    pub(in crate::app) fn still_rendering(&self) -> Option<String> {
        let making = self.to_make.making();
        match &self.stage {
            Stage::Making { handle } if making != Making::Midi => {
                Some(making.still_rendering(handle.progress()))
            }
            _ => None,
        }
    }

    /// The refusal of a file command while this is under way.
    pub(super) fn refusal(&self) -> String {
        match self.stage {
            Stage::Placing { .. } | Stage::AskingTheName => said::choosing_where(&self.name),
            Stage::Making { ref handle } => self
                .to_make
                .making()
                .still_making(&self.name, handle.progress()),
            Stage::InPieces(_) => said::still_saving(&self.name),
            Stage::Writing { .. }
            | Stage::AskingReplace
            | Stage::AskingKept
            | Stage::Inspecting { .. } => said::still_writing(&self.name),
        }
    }

    /// Gives the made file to its place, to compare and write.
    pub(super) fn write(&mut self, file: HeldFile) {
        self.stage = Stage::Writing {
            since: Instant::now(),
            size: file.size,
        };
        if let Some(place) = self.place.as_mut() {
            place.give(SaveBody::Held(file.clone()));
        }
        self.file = Some(file);
    }
}

/// How long a held body's write is given: the machine's deadline, and a second more for each
/// `mebibytes_a_second` mebibytes of it, rounded up.
fn write_deadline(machine: Duration, size: u64, mebibytes_a_second: u64) -> Duration {
    machine + Duration::from_secs(size.div_ceil(mebibytes_a_second * 1_048_576))
}

impl StudioApp {
    /// Export MIDI, Render WAV, Render section WAV, Track stems or Arrangement parts, where files
    /// are kept elsewhere: refused while a file operation, a render, a hand-over or a take is under
    /// way, a WAV refused when it is more than the worker holds, and a zip when it is judged too
    /// much before its place; otherwise playback stopped, the place asked for in this frame, and
    /// the request gathered from the project as it is now.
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
            FileToMake::SectionWav => self.transport.range(),
            _ => (0, None),
        };
        // Judged before the place is asked for on all but the request's bytes, which are known
        // only once it is gathered, and judged again then.
        let platform = self.platform();
        let is_a_wav = matches!(to_make, FileToMake::Wav | FileToMake::SectionWav);
        let too_much_before_its_place = if is_a_wav {
            platform.wav_renders_too_much(
                &self.project,
                self.sound_files_judged(),
                start_tick,
                end_tick,
                0,
                self.work_judged(),
            )
        } else {
            to_make == FileToMake::Midi
                && platform.exports_too_much(&self.project, 0, self.work_judged())
        };
        if too_much_before_its_place {
            self.report(crate::speech::TOO_MUCH_TO_RENDER);
            return;
        }
        let zip = match to_make.zip_batch() {
            Some(batch) => match self.judge_a_zip_before_its_place(batch) {
                Ok(zip) => Some(zip),
                Err(sentence) => {
                    self.report(sentence);
                    return;
                }
            },
            None => None,
        };
        if self.preview.is_some() {
            self.stop_preview();
        }
        self.files.pick = None;
        let saves_by_at_the_command = self.files.saves_by();
        let name = to_make.offered().to_owned();
        let place = self.ask_for_a_place(to_make, &name);
        let given = self.files.loaded();
        let gathered = match (to_make, &zip) {
            (FileToMake::Midi, _) => crate::render_elsewhere::gather_for_an_export(
                &self.project,
                given,
                self.files_broken(Broken::ExportGathersEveryInstrument),
            ),
            (_, Some((order, _))) => crate::render_elsewhere::gather_for_a_zip(
                &self.project,
                given,
                order.batch,
                self.files_broken(Broken::MutedStemsFilesLeftOut),
            ),
            _ => crate::render_elsewhere::gather(
                &self.project,
                given,
                start_tick,
                end_tick,
                self.files_broken(Broken::GatheredByMuteAlone),
            ),
        };
        let request = match gathered {
            Ok(request) => request,
            Err(error) => {
                drop(place);
                self.report(to_make.making().failed(&error.to_string()));
                return;
            }
        };
        let request_bytes = self.request_bytes(&request);
        let too_much = match &zip {
            Some((_, Some(estimate))) => {
                estimate.judge(self.files.zip_limits, request_bytes) != ZipJudgement::Fits
            }
            Some((_, None)) => false,
            None if is_a_wav => platform.wav_renders_too_much(
                &self.project,
                self.sound_files_judged(),
                start_tick,
                end_tick,
                request_bytes,
                self.work_judged(),
            ),
            None => platform.exports_too_much(&self.project, request_bytes, self.work_judged()),
        };
        let made = match zip {
            Some((order, _)) => FileMade::Zip(order),
            None if to_make == FileToMake::Midi => FileMade::Midi,
            None => FileMade::Wav,
        };
        self.files.operation = Some(Operation::MakeFile(Box::new(MakingFile {
            to_make,
            name,
            place: Some(place),
            refused_once_placed: too_much.then(|| crate::speech::TOO_MUCH_TO_RENDER.to_owned()),
            request: (!too_much).then_some((request, made)),
            made_here: None,
            stage: Stage::Placing { chosen_at: None },
            saves_by_at_the_command,
            may_be_left_empty: false,
            figures: MadeFigures::default(),
            file: None,
        })));
    }

    /// Asks for a made file's place, apart from the open project's own file: that may be chosen by a
    /// picker that offers every file, and a made file written there would replace the project while
    /// the document says saved.
    fn ask_for_a_place(&mut self, to_make: FileToMake, name: &str) -> Box<dyn SaveHandle> {
        let to = match self.files.kept_place {
            Some(place) if !self.files_broken(Broken::MadeOverTheProject) => {
                SaveTo::AskApartFrom(place)
            }
            _ => SaveTo::Ask,
        };
        self.files.seam.save(to, name, to_make.kind())
    }

    /// Asks for the place of a file the Pads or the Synth view makes on the page, in its command's frame.
    pub(super) fn place_a_file_made_here(
        &mut self,
        to_make: FileToMake,
        name: String,
        what: MadeHere,
    ) {
        self.files.pick = None;
        let saves_by_at_the_command = self.files.saves_by();
        let place = self.ask_for_a_place(to_make, &name);
        self.files.operation = Some(Operation::MakeFile(Box::new(MakingFile {
            to_make,
            name,
            place: Some(place),
            request: None,
            made_here: Some(what),
            refused_once_placed: None,
            stage: Stage::Placing { chosen_at: None },
            saves_by_at_the_command,
            may_be_left_empty: false,
            figures: MadeFigures::default(),
            file: None,
        })));
    }

    /// What a zip of `batch` orders, and its estimate to judge its request by once it is
    /// gathered; or the sentence it is refused in before its place: where the page keeps no store,
    /// beside an earlier write of a body held in memory, with nothing to export, or judged too
    /// much. The time is read here, in the command's frame, unless the gate's control reads it
    /// when the place is ready.
    fn judge_a_zip_before_its_place(
        &self,
        batch: ZipBatch,
    ) -> Result<(ZipOrder, Option<ZipEstimate>), String> {
        if self.render_elsewhere.keeps_zips() == Some(false) {
            return Err(crate::speech::files::zip_refused(
                batch,
                ZipRefusal::NoStore,
            ));
        }
        if !self.files_broken(Broken::ZipBesideAnUnsettledWrite)
            && let Some(earlier) = self
                .files
                .abandoned
                .iter()
                .find(|abandoned| !abandoned.body_on_disk)
        {
            return Err(said::still_writing_from_before(&earlier.name));
        }
        let broken = EstimateBroken {
            muted_tracks_left_out: self.files_broken(Broken::MutedTrackLeftOutOfTheEstimate),
            a_pattern_read_for_every_part: self.files_broken(Broken::PatternReadForEveryPart),
            events_unbounded: self.files_broken(Broken::EventsBoundSkipped),
            repeats_uncounted: self.files_broken(Broken::RepeatsUncounted),
            tempo_work_unbounded: self.files_broken(Broken::TempoBoundSkipped),
            events_left_out_of_the_tempo_work: self
                .files_broken(Broken::EventsLeftOutOfTheTempoWork),
            names_slugged_for_every_entry: self.files_broken(Broken::NamesSluggedForEveryEntry),
            archive_without_tails: self.files_broken(Broken::ArchiveCountedWithoutTails),
        };
        let Some(estimate) =
            ZipEstimate::of(&self.project, self.sound_files_judged(), batch, broken)
        else {
            return Err(said::NOTHING_TO_EXPORT.to_owned());
        };
        let limits = self.files.zip_limits;
        let estimate = (!self.files_broken(Broken::ZipEstimateSkipped)).then_some(estimate);
        let refusal = match estimate.map(|estimate| estimate.judge(limits, 0)) {
            None | Some(ZipJudgement::Fits) => None,
            Some(ZipJudgement::TooMuchToRender) => {
                return Err(crate::speech::TOO_MUCH_TO_RENDER.to_owned());
            }
            Some(ZipJudgement::TooLarge) => Some(ZipRefusal::TooLarge {
                limit_bytes: limits.bytes,
            }),
            Some(ZipJudgement::TooManyEntries) => Some(ZipRefusal::TooManyEntries {
                limit: limits.entries,
            }),
        };
        if let Some(refusal) = refusal {
            return Err(crate::speech::files::zip_refused(batch, refusal));
        }
        let order = ZipOrder {
            batch,
            modified: self.files.seam.local_time(),
            limit_bytes: self.files.worker_zip_limits.bytes,
            limit_entries: self.files.worker_zip_limits.entries,
        };
        Ok((order, estimate))
    }

    pub(super) fn making_mut(&mut self) -> Option<&mut MakingFile> {
        match &mut self.files.operation {
            Some(Operation::MakeFile(making)) => Some(making),
            _ => None,
        }
    }

    /// Whether the worker is making a file: Play's button reads CANCEL, and it and Space stop it.
    pub(in crate::app) fn making_a_file_in_the_worker(&self) -> bool {
        matches!(
            &self.files.operation,
            Some(Operation::MakeFile(making)) if matches!(making.stage, Stage::Making { .. })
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
            // What is made on the page starts no worker and take nothing of the transport's.
            Some(Operation::MakeFile(making)) if making.made_here.is_some() => None,
            Some(Operation::MakeFile(making)) => match making.stage {
                Stage::Placing { .. } => Some(said::choosing_where(&making.name)),
                Stage::Making { .. } if recording => Some(making.refusal()),
                _ => None,
            },
            Some(operation @ (Operation::Draft(_) | Operation::Load(_))) if recording => {
                Some(operation.refusal())
            }
            _ => None,
        }
    }

    /// Whether the worker is making a file or a draft, or inspecting sound files, which Play's
    /// button and Space cancel.
    pub(in crate::app) fn play_cancels_the_workers_work(&self) -> bool {
        self.making_a_file_in_the_worker() || self.drafting() || self.loading()
    }

    /// Play's button or Space while the worker makes a file or a draft, or inspects sound files:
    /// that work ended.
    pub(in crate::app) fn cancel_the_workers_work(&mut self) {
        if self.drafting() {
            self.cancel_the_draft();
        } else if self.loading() {
            self.cancel_the_loading();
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
                    // A bank or a patch under another name could never be loaded again.
                    let misnamed = match making.to_make {
                        FileToMake::Bank if !FileKind::Kit.names(&name) => {
                            Some(crate::speech::pads::not_named_as_a_bank(&name))
                        }
                        FileToMake::Patch if !FileKind::Patch.names(&name) => {
                            Some(crate::speech::synth::not_named_as_a_patch(&name))
                        }
                        _ => None,
                    };
                    if let Some(sentence) = misnamed {
                        self.end_the_made_file(sentence, false);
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
                Some(Err(mut why)) => {
                    if let crate::render_elsewhere::FileNotMade::Failed(error) = &mut why {
                        error.message = crate::speech::sounds::with_the_remedy(&error.message);
                    }
                    let sentence = making.to_make.not_made(&why);
                    self.end_the_made_file(sentence, true);
                }
            },
            Stage::Writing { since, size } => {
                let late = since.elapsed()
                    >= write_deadline(deadline, *size, making.to_make.write_mebibytes_a_second());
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
            Stage::InPieces(_) => self.render_a_piece_of_the_pad(),
            Stage::Inspecting { handle, since } => {
                let answer = match handle.answer() {
                    None if since.elapsed() < deadline => return,
                    answer => answer,
                };
                self.what_was_made_here_is_inspected(
                    answer.unwrap_or_else(|| Err("the browser did not check it in time".into())),
                );
            }
            Stage::AskingReplace | Stage::AskingTheName | Stage::AskingKept => {}
        }
    }

    fn made_file_wants(&mut self, wants: SaveWants) {
        let saves_by_now = self.files.saves_by();
        let time_now = self
            .files_broken(Broken::TimeReadWhenThePlaceIsReady)
            .then(|| self.files.seam.local_time());
        let Some(making) = self.making_mut() else {
            return;
        };
        match wants {
            SaveWants::Body { name } => {
                making.name = name;
                let picker_refused = saves_by_now != making.saves_by_at_the_command;
                let request = making.request.take();
                let to_make = making.to_make;
                let refused = making.refused_once_placed.take();
                let made_here = making.made_here.is_some();
                if picker_refused {
                    self.report(said::PICKER_REFUSED);
                }
                if let Some(sentence) = refused {
                    self.end_the_made_file(sentence, true);
                    return;
                }
                if made_here {
                    self.a_place_for_what_is_made_here();
                    return;
                }
                let Some((request, mut made)) = request else {
                    return;
                };
                if let (FileMade::Zip(order), Some(time_now)) = (&mut made, time_now) {
                    order.modified = time_now;
                }
                let handle = self.render_elsewhere.begin_file(request, made);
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
            entries_made: made.entries_made,
            entries_skipped: made.entries_skipped,
        };
        if broken && let Some(place) = making.place.as_mut() {
            place.replace();
        }
        making.write(made.file);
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
                if making.made_here.is_some() {
                    self.a_file_made_here_is_written(name, false);
                    return;
                }
                (making_kind.written(&name, &making.figures), false)
            }
            SaveAnswer::Downloaded { name, .. } if making.made_here.is_some() => {
                self.a_file_made_here_is_written(name, true);
                return;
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
        let body_on_disk = making.to_make.zip_batch().is_some();
        if let Some(place) = making.place.take() {
            self.files.abandoned.push(Abandoned {
                write: place.abandon(),
                name,
                of_a_made_file: true,
                body_on_disk,
            });
        }
        self.end_the_made_file(sentence, false);
    }

    /// Says how the file ended — with that its place may have been left empty, where `say_empty`
    /// and the place is one a picker gave that nothing else accounts for — then ends it wherever
    /// it has got to: its place dropped, its worker ended, its file let go.
    pub(super) fn end_the_made_file(&mut self, sentence: String, say_empty: bool) {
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
        let deadline = |size| write_deadline(machine, size, WRITE_MEBIBYTES_A_SECOND);
        assert_eq!(deadline(0), machine);
        assert_eq!(deadline(1), machine + Duration::from_secs(1));
        assert_eq!(deadline(share), machine + Duration::from_secs(1));
        assert_eq!(deadline(share + 1), machine + Duration::from_secs(2));
    }

    #[test]
    fn a_zips_write_is_given_a_removable_drives_time_for_its_size() {
        let machine = Duration::from_secs(30);
        let three_gibibytes = 3 * 1_024 * 1_048_576;
        assert_eq!(
            write_deadline(
                machine,
                three_gibibytes,
                FileToMake::StemsZip.write_mebibytes_a_second()
            ),
            machine + Duration::from_secs(615)
        );
        assert_eq!(
            write_deadline(
                machine,
                three_gibibytes,
                FileToMake::Wav.write_mebibytes_a_second()
            ),
            machine + Duration::from_secs(11)
        );
    }
}
