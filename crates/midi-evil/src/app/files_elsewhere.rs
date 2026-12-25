//! The file commands' road where the platform keeps its files elsewhere: New, Open, Import MIDI,
//! Save and Save As, Export MIDI and the two WAV renders, through the application's question and
//! the `FilesElsewhere` seam, with everything the seam
//! does answered later and asked once a frame, at the frame's start, before that frame's keys and
//! clicks. The desktop's road through `Dialogs` and paths is `files.rs`'s, and a command chooses
//! between the two by asking the platform, never the compiler, so this road runs natively under
//! the tests.
//!
//! One file operation is under way at a time — an Open or an Import from the moment its file is
//! picked until it is adopted or refused, a Save or a file to be made from its command until it
//! ends, its question included — with at most one pick besides, since a chooser left open is not
//! an operation: a browser may never say it closed. The pick keeps whether it was to open or to
//! import, and so does a file picked while another operation runs, which waits for it to end. A save is a statement about one revision of one document: it takes a snapshot, writes
//! the snapshot's text and never the live project's, and when it completes for the same document
//! the frame's end decides whether the document is saved, by comparing the live project with what
//! was written, where the desktop's save already decides it.
//!
//! Every wait on the machine has a deadline, counted here by the clock a render's deadlines use;
//! no wait on a person has one.

use std::time::Duration;

use web_time::Instant;

use super::files::{
    Discard, Imported, KEPT_NOTHING_IMPORTED, KEPT_NOTHING_OPENED, NOT_SAVED, NOTHING_IMPORTED,
    NOTHING_OPENED,
};
use super::question::{Asking, Reply};
use super::*;
use crate::beats::BankState;
use crate::files_elsewhere::{
    AbandonedWrite, FileKind, FilesElsewhere, HeldFile, IMPORT_LIMIT_BYTES, IMPORT_TRACK_LIMIT,
    OPEN_LIMIT_BYTES, PickHandle, Picked, ReadAnswer, ReadHandle, SaveAnswer, SaveBody, SaveHandle,
    SavePlace, SaveTo, SaveWants, SavesBy, midi_has_more_tracks_than, project_file_name,
};
use crate::platform::ZipLimits;
use crate::speech::files::{self as said, Reading, SaveEnding};

mod banks;
mod loaded;
mod loading;
mod making;
mod patch_reading;
mod patches;
mod recovering;

pub(super) use banks::LoadedKit;
use banks::{BegunWith, ReadFor, ReadingForPads};
use loaded::Matching;
pub(super) use loaded::{LoadedFile, LoadedFiles, last_component};
use loading::Loading;
pub(super) use making::FileToMake;
use making::MakingFile;
pub(super) use patch_reading::PatchReading;
use patches::{BegunWithDraft, ReadForSynth, ReadingForSynth};
use recovering::{Drafting, Recovery};

/// Each way a negative control of the gate breaks the file commands, to see its row fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broken {
    /// A completion marks the document saved without comparing it with what was written.
    MarksSavedWithoutComparing,
    /// A completion puts what was written in place of the live project.
    SnapshotReplacesTheLiveProject,
    /// The question leaves focus where it was.
    QuestionTakesNoFocus,
    /// The question lets the application's keys and clicks through.
    QuestionLetsCommandsThrough,
    /// The body is made from the live project, not the snapshot.
    BodyFromTheLiveProject,
    /// A read project is adopted without looking at the work again.
    AdoptsWithoutLookingAgain,
    /// A made file's completion marks the document saved.
    ExportMarksSaved,
    /// A made file is written without comparing its place with what was there when it was chosen.
    WrittenWithoutComparing,
    /// The page is not warned of a file being made when it is left.
    LeavesWithoutAsking,
    /// A made file's answer is kept after its operation ends.
    BlobKept,
    /// A made file's place is asked for as any other, not apart from the open project's own.
    MadeOverTheProject,
    /// A recovered draft is adopted as a saved document.
    DraftAdoptsSaved,
    /// A recovered draft is adopted over unsaved work without asking.
    DraftAdoptsWithoutAsking,
    /// A zip is made without its estimate judged before its place.
    ZipEstimateSkipped,
    /// A zip's request leaves out a muted track's files, as a mix's does.
    MutedStemsFilesLeftOut,
    /// A zip's estimate leaves out a muted track.
    MutedTrackLeftOutOfTheEstimate,
    /// A zip's time is read when its place is ready, not at its command.
    TimeReadWhenThePlaceIsReady,
    /// A zip's estimate reads a part's pattern for every part and lays every repeat of it out.
    PatternReadForEveryPart,
    /// A zip is let through beside an earlier write of a body held in memory.
    ZipBesideAnUnsettledWrite,
    /// A zip's entries are not bounded by their events.
    EventsBoundSkipped,
    /// A zip's estimate counts a part's pattern once, however often the part repeats it.
    RepeatsUncounted,
    /// A zip's walk of the tempo map is not bounded.
    TempoBoundSkipped,
    /// A zip's walk of the tempo map is counted without its entries' events.
    EventsLeftOutOfTheTempoWork,
    /// The estimate reads no loaded sound file's tail.
    TailsUncharged,
    /// A preview that ends a take is judged before the take is in the project, and not again.
    TakeJudgedOnce,
    /// A zip's estimate makes every entry's name, slugging a shared name once an entry.
    NamesSluggedForEveryEntry,
    /// A render's estimate leaves out the sizes of the files it is given.
    FilesSizesIgnored,
    /// A render's estimate counts a given file once, however many instruments parse it.
    FileCountedOnce,
    /// A render's estimate counts a given file only for the instruments that parse it, and not
    /// for its being posted.
    PostedFileLeftOut,
    /// A reference is satisfied only by a loaded file named as the whole reference.
    ReferenceComparedWhole,
    /// A reference's last component is what follows its last `/`, never a `\`.
    ReferenceSplitOnSlashAlone,
    /// The loaded files are let go when a document is adopted.
    LoadedEmptiedAtAdoption,
    /// Assigning a loaded file writes its bare name even where the reference already names it.
    ReferenceRewrittenWhereSatisfied,
    /// A load's first file is assigned to whatever track is selected when its inspections end.
    AssignedToTheSelected,
    /// The transport's cancel leaves a load's inspection running.
    InspectionNotEndedAtCancel,
    /// A file refused at the pick, or replaced by a later one, is kept held.
    RefusedFilesKept,
    /// Forgetting a library entry keeps its loaded file held.
    ForgettingKeepsTheFile,
    /// A load is an operation from its button, its chooser included.
    ChooserIsAnOperation,
    /// The library's user sounds are written to the browser's storage.
    StorageWritten,
    /// Every reference a loaded file satisfies is a choice of its own, and Next may reach an
    /// alias of the current sound.
    AliasesAreChoices,
    /// A file forgotten or replaced is let go though a request waiting to start sends it.
    WaitingRequestsFilesLetGo,
    /// A MIDI export sends every instrument's file, a kit's and an unused one's among them,
    /// though the export reads only the patches its tracks name.
    ExportGathersEveryInstrument,
    /// A render of a range sends every unmuted track's file, though the worker resolves only the
    /// tracks with something to play before the range's end.
    GatheredByMuteAlone,
    /// A render's, a WAV's and an export's judges count no laid-out work: neither bounded nor
    /// charged.
    WorkUncounted,
    /// A render's and a WAV's estimates leave out the laid-out work's term, its bound still held.
    WorkTermLeftOut,
    /// A zip's archive is counted without its entries' tails, though each entry is charged them.
    ArchiveCountedWithoutTails,
    /// What was read for the Pads view takes its place without looking at the place again.
    PutWithoutLookingAgain,
    /// A file read for the Pads view is put in whatever bank is shown when it ends.
    PutInWhateverBankIsShown,
    /// A bank is saved over the kit of other tracks without asking.
    KitReplacedForOthersUnasked,
    /// A saved bank is linked to whatever drum track is selected when it ends.
    BankLinkedToTheSelected,
    /// An unsaved bank is replaced without asking.
    BankReplacedWithoutAsking,
    /// A bank is opened whatever its size and however many samples it holds.
    BankLimitsSkipped,
    /// The bank shown for a track whose kit is not loaded is the one shown before.
    AnotherTracksBankShown,
    /// A pad's sound is counted only once it is decoded, and not refused.
    PadsSoundUncounted,
    /// A draft may hold any amount of samples.
    DraftsSamplesUncounted,
    /// A section's length is judged only once it is rendered.
    SectionLengthJudgedOnceRendered,
    /// A rendered section's sound is let go before it is taken.
    SectionLetGoUntaken,
}

/// How long the machine has to give a picked file, to say what a kept place's file is now, to say
/// whether a chosen file is one an abandoned write is still writing, and to close a write once its
/// body is given.
pub(super) const MACHINE_DEADLINE: Duration = Duration::from_secs(30);

/// The document's files as the platform keeps them elsewhere, and the work under way on them.
pub(super) struct FilesKeptElsewhere {
    seam: Box<dyn FilesElsewhere>,
    /// A chooser still open, and what its file, once picked, is for.
    pick: Option<(Picking, Box<dyn PickHandle>)>,
    operation: Option<Operation>,
    /// A file picked while a save or a file being made was under way, read or asked about once
    /// that has ended.
    picked_meanwhile: Option<(Reading, HeldFile)>,
    /// Writes given up on, kept until each says whether it landed after all. None is let go after
    /// a time: one that may still land must keep a save from writing its file meanwhile.
    abandoned: Vec<Abandoned>,
    /// The document's name as its file was called: none for a new one, which is Untitled.
    name: Option<String>,
    /// Where the document's last write went, for the next Save to write again.
    kept_place: Option<SavePlace>,
    /// The picker refused the last name offered; the next Save offers `Untitled.evil`.
    offer_untitled_next: bool,
    /// The save that completed for the open document this frame, and that document, said at the
    /// frame's end with what the frame's end decides.
    completed: Option<(u64, said::Saved)>,
    /// New was asked for in the frame a save completed, before the frame's end decided whether
    /// the work is saved: it runs once the save has been said.
    new_after_the_completion: bool,
    /// The recording chosen to recover a rhythm from, and the draft made of it.
    recovery: Recovery,
    pub(super) deadline: Duration,
    /// The limits a zip is judged by before its place, and those its worker is told to hold it
    /// to: the browser's own, or the gate's, shrunk.
    pub(super) zip_limits: ZipLimits,
    pub(super) worker_zip_limits: ZipLimits,
    /// The sound files loaded this visit, across documents.
    loaded: LoadedFiles,
    /// Files no longer loaded that a request gathered and waiting to start still sends: each is
    /// let go once none does.
    waiting_to_let_go: Vec<HeldFile>,
}

/// What a chooser's files are for: one to open, import or recover from, or sounds to load.
enum Picking {
    One(Reading),
    Sounds(crate::instruments::SoundKind),
    ForPads(ReadFor, BegunWith),
    ForSynth(ReadForSynth, BegunWithDraft),
}

enum Operation {
    Open(Opening),
    Import(Opening),
    Save(Saving),
    MakeFile(Box<MakingFile>),
    Draft(Drafting),
    Load(Loading),
    ForPads(ReadingForPads),
    ForSynth(ReadingForSynth),
}

impl Operation {
    /// The refusal of a file command while this is under way.
    fn refusal(&self) -> String {
        match self {
            Self::Open(opening) => Reading::Open.still_reading(opening.name()),
            Self::Import(opening) => Reading::Import.still_reading(opening.name()),
            Self::Save(saving) => said::still_saving(&saving.name),
            Self::MakeFile(making) => making.refusal(),
            Self::Draft(drafting) => drafting.refusal(),
            Self::Load(_) => crate::speech::sounds::STILL_LOADING.to_owned(),
            Self::ForPads(reading) => reading.refusal(),
            Self::ForSynth(reading) => reading.refusal(),
        }
    }
}

/// A project read for an Open, or made from a file read for an Import, waiting to be adopted.
enum Adoption {
    Opened(Project),
    Imported(Imported),
}

enum Opening {
    /// The discard question is open, before anything is read.
    AskingBeforeReading { file: HeldFile },
    Reading {
        file: HeldFile,
        handle: Box<dyn ReadHandle>,
        since: Instant,
        allowed: Allowance,
    },
    /// Read, loaded and the file let go, and the discard question asked again.
    AskingAgain {
        name: String,
        adoption: Box<Adoption>,
    },
}

impl Opening {
    /// The name of the file being opened.
    fn name(&self) -> &str {
        match self {
            Self::AskingBeforeReading { file } | Self::Reading { file, .. } => &file.name,
            Self::AskingAgain { name, .. } => name,
        }
    }

    /// The file the front end still holds for it, which is let go when the Open ends.
    fn into_held_file(self) -> Option<HeldFile> {
        match self {
            Self::AskingBeforeReading { file } | Self::Reading { file, .. } => Some(file),
            Self::AskingAgain { .. } => None,
        }
    }
}

/// What an Open was allowed to replace: the work as it was when nothing was unsaved, or when the
/// discard question was answered Yes. The file is adopted only if the work is still that.
struct Allowance {
    project: Box<Project>,
    unsaved: UnsavedWork,
    discard: Discard,
}

/// Each kind of unsaved work, so that something newly unsaved can be told from what was.
#[derive(Clone, PartialEq, Eq)]
struct UnsavedWork {
    edited: bool,
    recording: bool,
    /// Every unsaved synth draft, parked ones too, and how often it had been edited.
    synths: Vec<(u64, u64)>,
    /// Every unsaved drum bank, as often edited as it was.
    banks: Vec<BankState>,
}

impl UnsavedWork {
    fn includes(&self, other: &Self) -> bool {
        (self.edited || !other.edited)
            && (self.recording || !other.recording)
            && other.synths.iter().all(|synth| self.synths.contains(synth))
            && other.banks.iter().all(|bank| self.banks.contains(bank))
    }
}

struct Saving {
    /// The document the snapshot was taken of.
    document: u64,
    /// What is written, as written: the project when Save was pressed, its MIDI link cleared
    /// where the save makes a new file.
    snapshot: Box<Project>,
    to: SaveTo,
    /// The name offered, until the handle reports the file's own.
    name: String,
    link_not_kept: bool,
    linked_file_not_written: bool,
    handle: Option<Box<dyn SaveHandle>>,
    stage: SaveStage,
    /// The bytes written, once the body is made.
    written_bytes: usize,
}

enum SaveStage {
    /// Waiting for a place to be chosen, or for a kept place to be looked at.
    Placing {
        since: Instant,
    },
    /// A place was chosen, and the front end is making sure no abandoned write is still writing
    /// the file `name`: a wait on the machine.
    Comparing {
        since: Instant,
        name: String,
    },
    AskingReplace,
    Writing {
        since: Instant,
    },
    AskingKept,
}

struct Abandoned {
    write: Box<dyn AbandonedWrite>,
    name: String,
    /// A made file's write, which says "write" where a save's says "save".
    of_a_made_file: bool,
    /// Its body is a file the browser keeps on its disk, a zip's, and costs no memory meanwhile.
    body_on_disk: bool,
}

impl FilesKeptElsewhere {
    /// What to say at intervals of a WAV or a zip the worker is rendering, while it is.
    pub(super) fn a_render_to_a_file_goes_on(&self) -> Option<String> {
        match &self.operation {
            Some(Operation::MakeFile(making)) => making.still_rendering(),
            _ => None,
        }
    }

    pub(super) fn new(seam: Box<dyn FilesElsewhere>) -> Self {
        Self {
            seam,
            pick: None,
            operation: None,
            picked_meanwhile: None,
            abandoned: Vec::new(),
            name: None,
            kept_place: None,
            offer_untitled_next: false,
            completed: None,
            new_after_the_completion: false,
            recovery: Recovery::default(),
            deadline: MACHINE_DEADLINE,
            zip_limits: ZipLimits::default(),
            worker_zip_limits: ZipLimits::default(),
            loaded: LoadedFiles::default(),
            waiting_to_let_go: Vec::new(),
        }
    }

    /// The sound files loaded this visit.
    pub(super) fn loaded(&self) -> &LoadedFiles {
        &self.loaded
    }

    /// How this platform saves now, for the help and the sentences: asked each time, since a
    /// picker that refused to open turns the rest of the visit to downloads.
    pub(super) fn saves_by(&self) -> SavesBy {
        self.seam.saves_by()
    }

    /// Whether a save is in flight: from its command until it ends, its question included.
    pub(super) fn saving(&self) -> bool {
        matches!(self.operation, Some(Operation::Save(_)))
    }

    #[cfg(test)]
    pub(super) fn operation_ended(&self) -> bool {
        self.operation.is_none()
    }

    /// Names the document as a file of it was called, as an Open does.
    #[cfg(test)]
    pub(super) fn document_name_for_tests(&mut self, name: &str) {
        self.name = Some(name.to_owned());
    }

    /// The document's name, as a file of it is offered.
    fn offered_name(&self) -> String {
        project_file_name(self.name.as_deref().unwrap_or("Untitled"))
    }

    /// Lets go of the place the document was last written to: it belongs to the document.
    fn forget_kept_place(&mut self) {
        if let Some(place) = self.kept_place.take() {
            self.seam.forget(place);
        }
    }

    /// Whether a file is being made: from its command until it ends, its question included.
    pub(super) fn making(&self) -> bool {
        matches!(self.operation, Some(Operation::MakeFile(_)))
    }

    /// Ends an Open or an Import wherever it has got to, and drops a chooser still open for one:
    /// its pick dropped, its read ignored, its file let go. A chooser open for a recording stays,
    /// since a recording is never a document's.
    fn end_any_open(&mut self) {
        if matches!(
            self.pick,
            Some((Picking::One(Reading::Open | Reading::Import), _))
        ) {
            self.pick = None;
        }
        if let Some((_, file)) = self.picked_meanwhile.take() {
            self.seam.let_go(file);
        }
        if matches!(
            self.operation,
            Some(Operation::Open(_) | Operation::Import(_))
        ) && let Some(Operation::Open(opening) | Operation::Import(opening)) =
            self.operation.take()
            && let Some(file) = opening.into_held_file()
        {
            self.seam.let_go(file);
        }
    }
}

impl StudioApp {
    /// Whether the gate has broken the file commands this way; never, outside its bundle.
    #[cfg(not(feature = "gate"))]
    pub(super) fn files_broken(&self, _broken: Broken) -> bool {
        false
    }

    /// The application, handed where its files are kept when that is elsewhere than on a file
    /// system of its own: the browser's front end hands its page's. Every other build keeps the
    /// `()` it was made with, which is never asked.
    /// The open document keeps its name: a project the application was made with is offered
    /// under the name it was given.
    pub fn keeping_files_elsewhere(mut self, files: Box<dyn FilesElsewhere>) -> Self {
        self.keep_files_elsewhere(files);
        self
    }

    pub(super) fn keep_files_elsewhere(&mut self, files: Box<dyn FilesElsewhere>) {
        let name = self.files.name.take();
        let loaded = std::mem::take(&mut self.files.loaded);
        self.files = FilesKeptElsewhere::new(files);
        self.files.name = name;
        self.files.loaded = loaded;
    }

    /// Whether the library's user sounds are written to storage when the application is saved.
    pub(super) fn remembers_sounds(&self) -> bool {
        self.platform().remembers_sounds() || self.files_broken(Broken::StorageWritten)
    }

    /// The loaded sound files as the platform's estimate reads their tails: none read, where a
    /// negative control of the gate's asks.
    pub(super) fn sound_files_judged(&self) -> &dyn crate::platform::SoundFiles {
        if self.files_broken(Broken::TailsUncharged) {
            &crate::platform::NoSoundFiles
        } else {
            self.files.loaded()
        }
    }

    /// How the platform's judges of a render, a WAV and an export count the laid-out work: wrongly,
    /// where a negative control of the gate's asks.
    pub(super) fn work_judged(&self) -> crate::platform::WorkBroken {
        crate::platform::WorkBroken {
            uncounted: self.files_broken(Broken::WorkUncounted),
            term_left_out: self.files_broken(Broken::WorkTermLeftOut),
        }
    }

    /// A request's bytes as the platform's estimate charges them, counted wrongly where a negative
    /// control of the gate's asks.
    pub(super) fn request_bytes(&self, request: &crate::render_elsewhere::RenderRequest) -> usize {
        use crate::render_elsewhere::FilesCounted;
        let counted = [
            (Broken::FilesSizesIgnored, FilesCounted::Not),
            (Broken::FileCountedOnce, FilesCounted::Once),
            (Broken::PostedFileLeftOut, FilesCounted::OnlyAsResolved),
        ]
        .into_iter()
        .find_map(|(broken, counted)| self.files_broken(broken).then_some(counted))
        .unwrap_or_default();
        request.bytes_counting(counted)
    }

    fn unsaved_work(&mut self) -> UnsavedWork {
        self.record_pending_edit();
        UnsavedWork {
            edited: self.dirty,
            recording: self.recorder.is_some(),
            synths: self.unsaved_synths(),
            banks: self.unsaved_banks(),
        }
    }

    /// Whether the work a front end must not let be lost includes a save that has not ended: the
    /// page asks before it is left while one is in flight or its question is open.
    pub(super) fn saving_elsewhere(&self) -> bool {
        self.files.saving()
    }

    /// Whether a file is being made, from its command until it ends: the page asks before it is
    /// left meanwhile, though the document is no less saved for it.
    pub(super) fn making_a_file_elsewhere(&self) -> bool {
        self.files.making() && !self.files_broken(Broken::LeavesWithoutAsking)
    }

    /// The document's new name, and no kept place: a document opened or made anew. A save still
    /// in flight goes on, for a document no longer open.
    pub(super) fn document_replaced(&mut self, name: Option<&str>) {
        self.files.name = name.map(str::to_owned);
        self.files.offer_untitled_next = false;
        self.files.forget_kept_place();
        self.files.end_any_open();
        if self.files_broken(Broken::LoadedEmptiedAtAdoption) {
            for file in self.files.loaded.take_all() {
                self.files.seam.let_go(file);
            }
        }
    }

    /// What an opened document is told of the files loaded earlier this visit that its sounds
    /// are given: nothing when none is.
    pub(super) fn sounds_loaded_earlier(&self) -> String {
        let count = evil_render::required_sources(&self.project)
            .iter()
            .filter(|(kind, reference)| self.files.loaded.satisfying(*kind, reference).is_some())
            .count();
        if count == 0 {
            String::new()
        } else {
            crate::speech::sounds::sounds_loaded_earlier(count)
        }
    }

    /// Asks the seam how everything begun has got on: at the start of a frame, before its keys
    /// and clicks, so a question a settlement opens is already the whole application for the
    /// input that arrived with it. Nothing is asked while a question is open: each answer waits
    /// for the question's, so the question's sentence is the last thing said while it is open.
    pub(super) fn poll_files(&mut self) {
        self.files.loaded.matching = if self.files_broken(Broken::ReferenceComparedWhole) {
            Matching::Whole
        } else if self.files_broken(Broken::ReferenceSplitOnSlashAlone) {
            Matching::SlashAlone
        } else {
            Matching::LastComponent
        };
        self.let_go_what_no_request_waits_for();
        if self.question_is_open() {
            return;
        }
        self.poll_abandoned_writes();
        self.poll_save();
        if self.question_is_open() {
            return;
        }
        self.poll_making();
        self.poll_drafting();
        self.poll_loading();
        if self.question_is_open() {
            return;
        }
        self.poll_reading_for_the_pads();
        self.poll_reading_for_the_synth();
        if self.question_is_open() {
            return;
        }
        self.poll_open();
        if self.question_is_open() {
            return;
        }
        self.poll_pick();
    }

    fn poll_abandoned_writes(&mut self) {
        let mut sentences = Vec::new();
        self.files.abandoned.retain_mut(|abandoned| {
            let name = &abandoned.name;
            match (abandoned.write.settled(), abandoned.of_a_made_file) {
                (None, _) => return true,
                (Some(true), false) => sentences.push(said::abandoned_save_landed(name)),
                (Some(false), false) => sentences.push(said::abandoned_save_did_not_land(name)),
                (Some(true), true) => sentences.push(said::abandoned_write_landed(name)),
                (Some(false), true) => sentences.push(said::abandoned_write_did_not_land(name)),
            }
            false
        });
        for sentence in sentences {
            self.report(sentence);
        }
    }

    fn poll_pick(&mut self) {
        let Some(answer) = self.files.pick.as_mut().and_then(|(_, pick)| pick.answer()) else {
            return;
        };
        let Some((picking, _)) = self.files.pick.take() else {
            return;
        };
        let reading = match picking {
            Picking::Sounds(kind) => {
                self.sounds_picked(kind, answer);
                return;
            }
            Picking::ForPads(read_for, begun) => match answer {
                Picked::Picked(file) => {
                    self.picked_for_the_pads(read_for, begun, file);
                    return;
                }
                _ => read_for.reading(),
            },
            Picking::ForSynth(read_for, begun) => match answer {
                Picked::Picked(file) => {
                    self.picked_for_the_synth(read_for, begun, file);
                    return;
                }
                _ => read_for.reading(),
            },
            Picking::One(reading) => reading,
        };
        match answer {
            // A pick of one file never answers several; were it to, none is taken.
            Picked::Several(files) => {
                for file in files {
                    self.files.seam.let_go(file);
                }
            }
            Picked::Cancelled => self.report(match reading {
                Reading::Open | Reading::Bank | Reading::Patch => NOTHING_OPENED,
                Reading::Sound => crate::speech::pads::NOTHING_LOADED,
                Reading::Import => NOTHING_IMPORTED,
                Reading::Recording => crate::speech::recovery::NOTHING_CHOSEN,
            }),
            // A recording belongs to no document, asks nothing and replaces nothing of one, so it
            // never waits behind an operation: queued, a document replaced meanwhile would let it
            // go, and a window closed meanwhile would not.
            Picked::Picked(file) if reading == Reading::Recording => self.recording_picked(file),
            // A save that completed this frame has not yet been judged saved or not: the file
            // waits for the frame's end, as one picked during the save does.
            Picked::Picked(file)
                if self.files.operation.is_some() || self.files.completed.is_some() =>
            {
                if let Some((_, earlier)) = self.files.picked_meanwhile.replace((reading, file)) {
                    self.files.seam.let_go(earlier);
                }
            }
            Picked::Picked(file) => self.decide_about(reading, file),
        }
    }

    /// New, where files are kept elsewhere: the discard question when anything is unsaved, then
    /// the same new project the desktop makes. In the frame a save completed, whether anything
    /// is unsaved is known only at the frame's end, so New waits for it.
    pub(super) fn new_project_elsewhere(&mut self) {
        if self.refused_while_loading() {
            return;
        }
        if self.files.completed.is_some() {
            self.files.new_after_the_completion = true;
            return;
        }
        if self.unsaved_changes() {
            self.stop_keyboard();
            self.beats.stop();
            self.ask(
                Asking::DiscardForNew,
                said::DISCARD_TITLE,
                said::DISCARD_QUESTION.to_owned(),
            );
            return;
        }
        self.make_new_project(Discard::NothingUnsaved);
    }

    pub(super) fn new_project_answered(&mut self, reply: Reply) {
        match reply {
            Reply::Yes => {
                // What is discarded is all in the project: a take still recording ends first.
                self.finish_recording();
                self.make_new_project(Discard::Discarded);
            }
            Reply::No => self.report(super::files::KEPT_NO_NEW_PROJECT),
        }
        self.after_an_operation();
    }

    /// Open, where files are kept elsewhere: a pick, replacing any Open or Import still pending,
    /// which says nothing until a file is chosen.
    pub(super) fn open_project_elsewhere(&mut self) {
        if self.refused_while_loading() {
            return;
        }
        self.begin_a_pick(Reading::Open);
    }

    /// Import MIDI, where files are kept elsewhere: Open's pick, for a MIDI file.
    pub(super) fn import_midi_elsewhere(&mut self) {
        if self.question_holds_the_application() || self.refused_while_loading() {
            return;
        }
        self.begin_a_pick(Reading::Import);
    }

    fn begin_a_pick(&mut self, reading: Reading) {
        self.files.end_any_open();
        let pick = self.files.seam.pick(kind_of(reading));
        self.files.pick = Some((Picking::One(reading), pick));
    }

    /// A picked file for an Open or an Import, once no other operation is under way: an import's
    /// refused unread by its name; either refused by its size, asked about over unsaved work
    /// before anything is read, or read. A recording never comes here: it is judged as it answers.
    fn decide_about(&mut self, reading: Reading, file: HeldFile) {
        if reading == Reading::Import && !FileKind::Midi.names(&file.name) {
            self.report(said::not_a_midi_name(&file.name));
            self.files.seam.let_go(file);
            return;
        }
        let limit_bytes = limit_of(reading);
        if file.size > limit_bytes {
            self.report(reading.too_large(&file.name, limit_bytes));
            self.files.seam.let_go(file);
            return;
        }
        if self.unsaved_changes() {
            self.stop_keyboard();
            self.beats.stop();
            let asking = Opening::AskingBeforeReading { file };
            self.files.operation = Some(reading_operation(reading, asking));
            self.ask(
                Asking::DiscardForOpen,
                said::DISCARD_TITLE,
                said::DISCARD_QUESTION.to_owned(),
            );
            return;
        }
        self.read_picked(reading, file, Discard::NothingUnsaved);
    }

    pub(super) fn open_answered_before_reading(&mut self, reply: Reply) {
        let (reading, file) = match self.files.operation.take() {
            Some(Operation::Open(Opening::AskingBeforeReading { file })) => (Reading::Open, file),
            Some(Operation::Import(Opening::AskingBeforeReading { file })) => {
                (Reading::Import, file)
            }
            other => {
                self.files.operation = other;
                return;
            }
        };
        match reply {
            Reply::Yes => {
                self.finish_recording();
                self.read_picked(reading, file, Discard::Discarded);
            }
            Reply::No => {
                self.files.seam.let_go(file);
                self.report(kept_nothing(reading));
                self.after_an_operation();
            }
        }
    }

    /// Reads at most the limit and one byte of `file`, remembering what the Open or the Import is
    /// allowed to replace: the work as it is now.
    fn read_picked(&mut self, reading: Reading, file: HeldFile, discard: Discard) {
        let allowed = Allowance {
            unsaved: self.unsaved_work(),
            project: Box::new(self.project.clone()),
            discard,
        };
        let handle = self.files.seam.read(&file, limit_of(reading) + 1);
        self.report(reading.reading(&file.name));
        let opening = Opening::Reading {
            file,
            handle,
            since: Instant::now(),
            allowed,
        };
        self.files.operation = Some(reading_operation(reading, opening));
    }

    fn poll_open(&mut self) {
        let (reading, file, handle, since) = match &mut self.files.operation {
            Some(Operation::Open(Opening::Reading {
                file,
                handle,
                since,
                ..
            })) => (Reading::Open, file, handle, since),
            Some(Operation::Import(Opening::Reading {
                file,
                handle,
                since,
                ..
            })) => (Reading::Import, file, handle, since),
            _ => return,
        };
        let answer = handle.answer();
        let sentence = match &answer {
            Some(_) => None,
            None if since.elapsed() >= self.files.deadline => Some(reading.not_given(&file.name)),
            None => return,
        };
        let Some(
            Operation::Open(Opening::Reading { file, allowed, .. })
            | Operation::Import(Opening::Reading { file, allowed, .. }),
        ) = self.files.operation.take()
        else {
            unreachable!("matched above");
        };
        let name = file.name.clone();
        let size = file.size;
        self.files.seam.let_go(file);
        if let Some(sentence) = sentence {
            self.report(sentence);
            self.after_an_operation();
            return;
        }
        match answer.map(|answer| judge_read(reading, answer, &name, size)) {
            Some(Ok(adoption)) => self.adopt_if_allowed(adoption, name, allowed),
            Some(Err(sentence)) => {
                self.report(sentence);
                self.after_an_operation();
            }
            None => unreachable!("an answer or the deadline"),
        }
    }

    /// Adopts what was read if the work is still what the Open or the Import was allowed to
    /// replace; otherwise asks again.
    fn adopt_if_allowed(&mut self, adoption: Adoption, name: String, allowed: Allowance) {
        let now = self.unsaved_work();
        let still_allowed = self.files_broken(Broken::AdoptsWithoutLookingAgain)
            || (self.recorder.is_none()
                && allowed.unsaved.includes(&now)
                && *allowed.project == self.project);
        if still_allowed {
            self.adopt_read(adoption, &name, allowed.discard);
            return;
        }
        self.stop_keyboard();
        self.beats.stop();
        let imported = matches!(adoption, Adoption::Imported(_));
        let asking = Opening::AskingAgain {
            name,
            adoption: Box::new(adoption),
        };
        self.files.operation = Some(if imported {
            Operation::Import(asking)
        } else {
            Operation::Open(asking)
        });
        self.ask(
            Asking::DiscardForOpenAgain,
            said::DISCARD_TITLE,
            said::DISCARD_QUESTION.to_owned(),
        );
    }

    pub(super) fn open_answered_after_reading(&mut self, reply: Reply) {
        let Some(
            Operation::Open(Opening::AskingAgain { name, adoption })
            | Operation::Import(Opening::AskingAgain { name, adoption }),
        ) = self.files.operation.take()
        else {
            return;
        };
        match reply {
            Reply::Yes => {
                self.finish_recording();
                self.adopt_read(*adoption, &name, Discard::Discarded);
            }
            Reply::No => {
                self.report(match *adoption {
                    Adoption::Opened(_) => KEPT_NOTHING_OPENED,
                    Adoption::Imported(_) => KEPT_NOTHING_IMPORTED,
                });
                self.after_an_operation();
            }
        }
    }

    /// An opened project adopted as Open adopts it; an imported one as the desktop's import does,
    /// linked to the picked file by its name and with no place to write to.
    fn adopt_read(&mut self, adoption: Adoption, name: &str, discard: Discard) {
        match adoption {
            Adoption::Opened(project) => self.adopt_project(project, None, name, discard),
            Adoption::Imported(imported) => {
                self.adopt_imported(
                    imported,
                    name.to_owned(),
                    PathBuf::from(name),
                    None,
                    discard,
                );
            }
        }
        self.after_an_operation();
    }

    /// Save or Save As, where files are kept elsewhere. The snapshot is validated before any
    /// place is asked for, so no empty file is made for a project that cannot be written.
    pub(super) fn save_project_elsewhere(&mut self, save_as: bool) {
        if let Some(operation) = &self.files.operation {
            let sentence = operation.refusal();
            self.report(sentence);
            return;
        }
        // The snapshot is everything played so far: a take still recording is not in the
        // project until it ends.
        self.finish_recording();
        let offered = if self.files.offer_untitled_next {
            project_file_name("Untitled")
        } else {
            self.files.offered_name()
        };
        let mut snapshot = Box::new(self.project.clone());
        // A save that never begins drops no chooser and keeps the name it would have offered.
        if let Err(error) = snapshot.validate() {
            self.report(said::could_not_save(&offered, &error.to_string()));
            return;
        }
        self.files.pick = None;
        let to = match self.files.kept_place {
            Some(place) if !save_as => SaveTo::Kept(place),
            _ => SaveTo::Ask,
        };
        let linked = snapshot.source_midi.is_some();
        let makes_a_new_file = to == SaveTo::Ask;
        if makes_a_new_file {
            snapshot.source_midi = None;
        }
        let handle = self.files.seam.save(to, &offered, FileKind::Project);
        self.files.operation = Some(Operation::Save(Saving {
            document: self.document,
            snapshot,
            to,
            name: offered,
            link_not_kept: linked && makes_a_new_file,
            linked_file_not_written: linked && !makes_a_new_file,
            handle: Some(handle),
            stage: SaveStage::Placing {
                since: Instant::now(),
            },
            written_bytes: 0,
        }));
    }

    fn poll_save(&mut self) {
        let deadline = self.files.deadline;
        let an_earlier_write_is_out = !self.files.abandoned.is_empty();
        let Some(Operation::Save(saving)) = &mut self.files.operation else {
            return;
        };
        let Some(handle) = saving.handle.as_mut() else {
            return;
        };
        match saving.stage {
            SaveStage::Placing { since } => {
                if let Some(wants) = handle.wants() {
                    self.save_wants(wants);
                } else if let Some(answer) = handle.answer() {
                    self.save_answered(answer);
                } else if matches!(saving.to, SaveTo::Kept(_)) && since.elapsed() >= deadline {
                    if an_earlier_write_is_out {
                        // The look may be waiting to learn whether an abandoned write is still
                        // writing this file, and a Yes to replacing it would write under that
                        // one: not known to be free of it is not free of it.
                        self.end_the_save_unwritten(SaveEnding::StillWrittenByAnEarlierSave);
                    } else {
                        // A look at a kept place that never answers is a file that cannot be
                        // read.
                        let name = saving.name.clone();
                        self.save_wants(SaveWants::Changed { name });
                    }
                } else if let Some(name) = handle.chosen() {
                    saving.stage = SaveStage::Comparing {
                        since: Instant::now(),
                        name,
                    };
                }
            }
            SaveStage::Comparing { since, ref name } => {
                if let Some(wants) = handle.wants() {
                    self.save_wants(wants);
                } else if let Some(answer) = handle.answer() {
                    self.save_answered(answer);
                } else if since.elapsed() >= deadline {
                    // Not known to be free of an abandoned write is not free of it: the person
                    // chooses another name.
                    saving.name = name.clone();
                    self.end_the_save_unwritten(SaveEnding::StillWrittenByAnEarlierSave);
                }
            }
            SaveStage::Writing { since } => {
                if let Some(wants) = handle.wants() {
                    self.save_wants(wants);
                } else if let Some(answer) = handle.answer() {
                    self.save_answered(answer);
                } else if since.elapsed() >= deadline {
                    self.abandon_the_write();
                }
            }
            SaveStage::AskingReplace | SaveStage::AskingKept => {}
        }
    }

    fn saving_mut(&mut self) -> Option<&mut Saving> {
        match &mut self.files.operation {
            Some(Operation::Save(saving)) => Some(saving),
            _ => None,
        }
    }

    /// Whether the save in flight is of a document no longer open: New or an Open replaced it.
    /// Such a save asks nothing and changes nothing of the open document.
    fn saving_another_document(&self) -> bool {
        matches!(&self.files.operation, Some(Operation::Save(saving)) if saving.document != self.document)
    }

    fn save_wants(&mut self, wants: SaveWants) {
        match wants {
            SaveWants::Body { name } => {
                if let Some(saving) = self.saving_mut() {
                    saving.name = name;
                }
                self.give_the_body();
            }
            SaveWants::Changed { name } if self.saving_another_document() => {
                self.end_the_save(said::changed_and_no_longer_open(&name));
            }
            SaveWants::Changed { name } => {
                let Some(saving) = self.saving_mut() else {
                    return;
                };
                saving.name = name.clone();
                saving.stage = SaveStage::AskingReplace;
                self.ask(
                    Asking::ReplaceChangedFile,
                    said::CHANGED_TITLE,
                    said::replace_changed(&name),
                );
            }
            SaveWants::SameAsAbandoned { name } => {
                if let Some(saving) = self.saving_mut() {
                    saving.name = name;
                }
                self.end_the_save_unwritten(SaveEnding::StillWrittenByAnEarlierSave);
            }
        }
    }

    /// Makes the text from the snapshot, now that the place is known, and gives it.
    fn give_the_body(&mut self) {
        let picker_made_the_file = self.files.saves_by() == SavesBy::Writing;
        let live = self
            .files_broken(Broken::BodyFromTheLiveProject)
            .then(|| self.project.clone());
        let Some(saving) = self.saving_mut() else {
            return;
        };
        match live.as_ref().unwrap_or(&saving.snapshot).to_json_pretty() {
            Ok(text) => {
                saving.written_bytes = text.len();
                if let Some(handle) = saving.handle.as_mut() {
                    handle.give(SaveBody::Bytes(text.into_bytes()));
                }
                saving.stage = SaveStage::Writing {
                    since: Instant::now(),
                };
                let sentence = said::saving(&saving.name);
                self.report(sentence);
            }
            Err(error) => {
                let cause = error.to_string();
                let ending = if picker_made_the_file && saving.to == SaveTo::Ask {
                    SaveEnding::FailedAfterThePicker(&cause)
                } else {
                    SaveEnding::Failed(&cause)
                };
                self.end_the_save_unwritten(ending);
            }
        }
    }

    pub(super) fn replace_answered(&mut self, reply: Reply) {
        if self.files.making() {
            self.made_file_replace_answered(reply);
            return;
        }
        match reply {
            Reply::Yes => {
                if let Some(handle) = self.saving_mut().and_then(|saving| saving.handle.as_mut()) {
                    handle.replace();
                }
                self.give_the_body();
            }
            // The place is kept: the file there is someone else's to keep.
            Reply::No => self.end_the_save_unwritten(SaveEnding::NotSaved),
        }
    }

    fn save_answered(&mut self, answer: SaveAnswer) {
        match answer {
            SaveAnswer::Written { place, name } => self.complete_the_save(Some(place), name),
            SaveAnswer::Downloaded {
                name,
                picker_refused,
            } => {
                if picker_refused {
                    self.report(said::PICKER_REFUSED);
                }
                if self.saving_another_document() {
                    self.end_the_save(said::downloaded_but_no_longer_open(&name));
                    return;
                }
                let Some(saving) = self.saving_mut() else {
                    return;
                };
                saving.name = name.clone();
                saving.stage = SaveStage::AskingKept;
                self.ask(
                    Asking::WasTheDownloadKept,
                    said::KEPT_TITLE,
                    said::was_it_kept(&name),
                );
            }
            SaveAnswer::Cancelled => self.save_failed(SaveEnding::NotSaved),
            SaveAnswer::PickerRefused => {
                let name = self.saving_name();
                self.end_the_save(said::picker_would_not_ask(&name));
            }
            SaveAnswer::LookFailed(cause) => {
                let name = self.saving_name();
                self.end_the_save(said::could_not_look(&name, cause.as_deref()));
            }
            // A project's save is never asked apart from a place; were it, it would end so.
            SaveAnswer::OpenProjectsFile => {
                let name = self.saving_name();
                self.end_the_save(said::the_open_projects_file(&name));
            }
            SaveAnswer::NameRefused => {
                if !self.saving_another_document() {
                    self.files.offer_untitled_next = true;
                }
                self.end_the_save_unwritten(SaveEnding::NameRefused);
            }
            SaveAnswer::Failed(cause) => self.save_failed(SaveEnding::Failed(&cause)),
        }
    }

    /// The name of the save in flight, as the front end last reported it.
    fn saving_name(&self) -> String {
        match &self.files.operation {
            Some(Operation::Save(saving)) => saving.name.clone(),
            _ => String::new(),
        }
    }

    /// A save cancelled or failed: said, and a kept place it was sent to forgotten, so the next
    /// Save asks.
    fn save_failed(&mut self, ending: SaveEnding) {
        if let Some(Operation::Save(saving)) = &self.files.operation
            && let SaveTo::Kept(place) = saving.to
            && self.files.kept_place == Some(place)
        {
            self.files.forget_kept_place();
        }
        self.end_the_save_unwritten(ending);
    }

    /// Ends the save in flight with nothing written that can be vouched for. A save of a document
    /// no longer open says so and advises nothing, since the work it was saving is gone.
    fn end_the_save_unwritten(&mut self, ending: SaveEnding) {
        let name = self.saving_name();
        let sentence = if self.saving_another_document() {
            ending.no_longer_open(&name)
        } else {
            match ending {
                SaveEnding::NotSaved => NOT_SAVED.to_owned(),
                SaveEnding::Failed(cause) => said::could_not_save(&name, cause),
                SaveEnding::FailedAfterThePicker(cause) => {
                    said::could_not_save_after_the_picker(&name, cause)
                }
                SaveEnding::NameRefused => said::name_refused(&name),
                SaveEnding::NotConfirmed => said::could_not_confirm(&name),
                SaveEnding::StillWrittenByAnEarlierSave => {
                    said::still_written_by_an_abandoned_save(&name)
                }
            }
        };
        self.end_the_save(sentence);
    }

    pub(super) fn kept_answered(&mut self, reply: Reply) {
        if self.files.making() {
            self.what_was_made_here_was_kept(reply);
            return;
        }
        let name = self.saving_name();
        match reply {
            Reply::Yes => self.complete_the_save(None, name),
            Reply::No => self.end_the_save(said::not_marked_saved(&name)),
        }
    }

    /// The write closed, or its download was said to be kept. For the same document: its name
    /// and place become the save's whether or not it has changed since, and the frame's end
    /// decides whether it is saved, by what was written. For another, nothing but what is said.
    fn complete_the_save(&mut self, place: Option<SavePlace>, name: String) {
        let Some(Operation::Save(saving)) = self.files.operation.take() else {
            return;
        };
        if saving.document != self.document {
            if let Some(place) = place {
                self.files.seam.forget(place);
            }
            self.report(said::saved_but_no_longer_open(&name));
            self.after_an_operation();
            return;
        }
        // The offer of Untitled after a refused name lasts until a save is written: a chooser
        // cancelled in between leaves the refused name the one that would be offered.
        self.files.offer_untitled_next = false;
        self.files.name = Some(name.clone());
        match place {
            Some(place) => {
                if self.files.kept_place != Some(place) {
                    self.files.forget_kept_place();
                }
                self.files.kept_place = Some(place);
            }
            // A download said to be kept is the document's file now, and has no place: the next
            // Save asks, rather than write the file the document was before.
            None => self.files.forget_kept_place(),
        }
        if saving.link_not_kept {
            self.source_midi = None;
            self.project.source_midi = None;
        }
        self.files.completed = Some((
            self.document,
            said::Saved {
                name,
                changed_since: false,
                larger_than_limit: (saving.written_bytes as u64 > OPEN_LIMIT_BYTES)
                    .then_some(OPEN_LIMIT_BYTES),
                link_not_kept: saving.link_not_kept,
                linked_file_not_written: saving.linked_file_not_written,
            },
        ));
        if self.files_broken(Broken::SnapshotReplacesTheLiveProject) {
            self.project = (*saving.snapshot).clone();
        }
        self.saved_this_frame = Some(if self.files_broken(Broken::MarksSavedWithoutComparing) {
            self.project.clone()
        } else {
            *saving.snapshot
        });
        // A file picked during the save, and a New asked for before the frame's end, wait for it
        // to decide whether the document is saved, so they ask only if the work is still unsaved.
    }

    /// A write that did not close in time: asked to abort, its place forgotten, and kept until it
    /// says whether it landed after all, since a close already begun cannot be recalled.
    fn abandon_the_write(&mut self) {
        let Some(Operation::Save(saving)) = &mut self.files.operation else {
            return;
        };
        let to = saving.to;
        let handle = saving.handle.take();
        let name = saving.name.clone();
        if let SaveTo::Kept(place) = to
            && self.files.kept_place == Some(place)
        {
            self.files.forget_kept_place();
        }
        if let Some(handle) = handle {
            self.files.abandoned.push(Abandoned {
                write: handle.abandon(),
                name,
                of_a_made_file: false,
                body_on_disk: false,
            });
        }
        self.end_the_save_unwritten(SaveEnding::NotConfirmed);
    }

    /// Says how the save in flight ended, then ends it wherever it has got to, its handle dropped:
    /// the ending is said before anything it lets begin.
    fn end_the_save(&mut self, sentence: impl Into<String>) {
        self.report(sentence.into());
        if matches!(self.files.operation, Some(Operation::Save(_))) {
            self.files.operation = None;
        }
        self.after_an_operation();
    }

    /// Once an operation has ended, a file picked meanwhile is decided about.
    fn after_an_operation(&mut self) {
        if self.files.operation.is_none()
            && !self.question_is_open()
            && self.files.completed.is_none()
            && let Some((reading, file)) = self.files.picked_meanwhile.take()
        {
            self.decide_about(reading, file);
        }
    }

    /// The sentence of a save that completed this frame, said once the frame's end has decided
    /// whether the document is saved: after it, so it is said in the next frame. Then what waited
    /// for that decision: a New asked for in the frame, and a file picked during the save.
    pub(super) fn say_the_completed_save(&mut self) {
        let Some((document, mut saved)) = self.files.completed.take() else {
            return;
        };
        if document != self.document {
            self.report(said::saved_but_no_longer_open(&saved.name));
        } else {
            saved.changed_since = self.dirty;
            self.report(saved.sentence());
        }
        if std::mem::take(&mut self.files.new_after_the_completion) {
            self.new_project_elsewhere();
        }
        self.after_an_operation();
        self.request_frame();
    }
}

/// What a chooser offers for each reading.
fn kind_of(reading: Reading) -> FileKind {
    match reading {
        Reading::Open => FileKind::Project,
        Reading::Import => FileKind::Midi,
        Reading::Recording => FileKind::Wav,
        Reading::Bank => FileKind::Kit,
        Reading::Patch => FileKind::Patch,
        Reading::Sound => FileKind::Audio,
    }
}

/// The most an Open or an Import reads, past which a file is refused, and the most of a recording
/// the browser recovers from, of a bank or a patch it edits, and of a sound it loads into either.
fn limit_of(reading: Reading) -> u64 {
    match reading {
        Reading::Open => OPEN_LIMIT_BYTES,
        Reading::Import => IMPORT_LIMIT_BYTES,
        Reading::Recording => crate::files_elsewhere::RECOVER_LIMIT_BYTES,
        Reading::Patch => crate::files_elsewhere::LIVE_PATCH_LIMIT_BYTES,
        Reading::Bank | Reading::Sound => crate::files_elsewhere::BANK_LIMIT_BYTES,
    }
}

/// What a No to the discard question says. Only an Open and an Import ask it before they read: a
/// draft is adopted apart from its recording, and a bank and a patch ask a question of their own.
fn kept_nothing(reading: Reading) -> &'static str {
    match reading {
        Reading::Import => KEPT_NOTHING_IMPORTED,
        _ => KEPT_NOTHING_OPENED,
    }
}

/// The operation an Open or an Import is. Nothing else is read as a document's file.
fn reading_operation(reading: Reading, opening: Opening) -> Operation {
    match reading {
        Reading::Open => Operation::Open(opening),
        Reading::Import => Operation::Import(opening),
        Reading::Recording | Reading::Bank | Reading::Patch | Reading::Sound => {
            unreachable!("each is judged apart, as its pick answers")
        }
    }
}

/// What was read for an Open or an Import, judged before anything is adopted: a full slice is too
/// large and a slice of another length than was reported is a file that changed; then an Open's
/// bytes must be text and the text a project, and an Import's a Standard MIDI File the desktop
/// imports, named from the file's stem.
fn judge_read(
    reading: Reading,
    answer: ReadAnswer,
    name: &str,
    reported_size: u64,
) -> Result<Adoption, String> {
    let bytes = match answer {
        ReadAnswer::Read(bytes) => bytes,
        ReadAnswer::Failed(cause) => return Err(reading.could_not(name, &cause)),
    };
    let limit_bytes = limit_of(reading);
    if bytes.len() as u64 > limit_bytes {
        return Err(reading.too_large(name, limit_bytes));
    }
    if bytes.len() as u64 != reported_size {
        return Err(reading.changed_while_reading(name));
    }
    if reading == Reading::Import {
        if midi_has_more_tracks_than(&bytes, usize::from(IMPORT_TRACK_LIMIT)) {
            return Err(said::too_many_tracks(name, IMPORT_TRACK_LIMIT));
        }
        let stem = Path::new(name)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Imported MIDI")
            .to_owned();
        return Imported::make(stem, evil_imports::import_midi(&bytes))
            .map(Adoption::Imported)
            .map_err(|error| reading.could_not(name, &error));
    }
    let text = String::from_utf8(bytes).map_err(|_| said::not_a_project(name))?;
    Project::from_json(&text)
        .map(Adoption::Opened)
        .map_err(|error| reading.could_not(name, &error.to_string()))
}
