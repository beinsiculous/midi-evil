//! Where a render runs when it does not run on a thread of the application's own: a seam the
//! application is handed where it is made, as it is handed its sound, its MIDI and its dialogs.
//! In the browser the page runs each render in a worker of its own and holds the sound it gets
//! back; the library names no browser API. Here too is the one request gathered at Play for it —
//! the project's text and the files its sounding tracks need, each a file the front end holds and
//! never its bytes — so that what is estimated is exactly what is sent, and a queued render sends
//! the project as it was when Play was pressed. A file made elsewhere — a WAV of the mix, or the project's Standard MIDI File —
//! is begun through the same seam and answers with a file the front end holds, never its bytes;
//! and a rhythm drafted from a recording the front end holds is begun through it too, the recording
//! read where the draft is made.

use std::collections::BTreeSet;

use evil_project::Project;
use evil_render::{RenderProgress, SourceKind};

use crate::files_elsewhere::HeldFile;
use crate::preview_output::HeldSound;
use crate::render_job::{RenderError, RenderStage, RenderSuccess};

/// Renders requests elsewhere.
pub trait RenderElsewhere {
    /// Begins rendering `request` and gives back what to ask of the render. A front end that
    /// still holds a sound lets it go now: at most one is ever held. The held files the request
    /// sends are taken in hand before this returns, by `begin_file` too: the application may let
    /// one go as soon as its request is begun.
    fn begin(&mut self, request: RenderRequest) -> Box<dyn RenderHandle>;

    /// Lets go of a held sound that will not be played.
    fn let_go(&mut self, sound: HeldSound);

    /// The samples of a held sound, in the application's own memory from now on: it is held no
    /// longer. `None` where it was let go already.
    fn take(&mut self, sound: HeldSound) -> Option<evil_synth::StereoSound>;

    /// Begins making a file of `made` from `request`, elsewhere, and gives back what to ask of it.
    /// The file it answers with is held among the front end's files, and let go through
    /// `FilesElsewhere::let_go`.
    fn begin_file(&mut self, request: RenderRequest, made: FileMade) -> Box<dyn FileHandle>;

    /// Begins drafting a rhythm from `recording`, a file the front end holds, elsewhere, at
    /// `beats_per_minute` or at the tempo detected when there is none, quantized to `grid`; and
    /// gives back what to ask of it. The recording is read where the draft is made and never
    /// handed to the application; it stays held until it is let go through
    /// `FilesElsewhere::let_go`.
    fn begin_draft(
        &mut self,
        recording: &HeldFile,
        beats_per_minute: Option<f64>,
        grid: u8,
    ) -> Box<dyn DraftHandle>;

    /// Whether the front end has storage to make a zip in: `None` until it has found out, which
    /// it asks once at its start. A front end that keeps every file it makes has.
    fn keeps_zips(&self) -> Option<bool> {
        Some(true)
    }
}

/// A rhythm drafted from a recording: the project's text, which the application parses and
/// drops, and what the draft's report says of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Drafted {
    pub project_text: String,
    pub figures: DraftFigures,
}

/// What a draft's report says, apart from the project.
#[derive(Debug, Clone, PartialEq)]
pub struct DraftFigures {
    pub beats_per_minute: f64,
    pub grid: u8,
    pub note_count: usize,
    pub quantization_origin_seconds: f64,
    pub tempo_candidates: Vec<TempoCandidate>,
}

/// A tempo the analysis considered, and its score.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoCandidate {
    pub beats_per_minute: f64,
    pub score: f64,
}

/// One draft begun elsewhere.
pub trait DraftHandle {
    /// Whether it has answered: nothing yet, then once the draft or why it failed, the failure's
    /// message the cause a sentence gives after "Could not create the draft: ". Asked once a
    /// frame, and never again once it has answered.
    fn answer(&mut self) -> Option<Result<Drafted, RenderError>>;

    /// Stops the draft wherever it has got to and takes its listeners off; the recording stays
    /// held.
    fn cancel(&mut self);
}

/// The kind of file made elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileMade {
    /// The project's Standard MIDI File, as the desktop exports it.
    Midi,
    /// The mix of the request's range, as the desktop renders it to a WAV.
    Wav,
    /// One zip of the track stems or the arrangement parts the desktop renders to a folder.
    Zip(ZipOrder),
}

/// Which of the desktop's two batches a zip holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZipBatch {
    /// A WAV of each track with notes, muted or not.
    Stems,
    /// A WAV of each arrangement part with notes.
    Parts,
}

/// What a zip's command orders, kept from the command's frame: the batch, the one time every
/// entry carries, and the limits the worker holds it to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZipOrder {
    pub batch: ZipBatch,
    pub modified: LocalTime,
    pub limit_bytes: u64,
    pub limit_entries: u64,
}

/// A local time to the second, as the front end's clock gives it; what a zip's entries are
/// dated with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LocalTime {
    pub year: u16,
    /// From 1.
    pub month: u8,
    /// From 1.
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// Why a file made elsewhere was not made: it failed, in a cause the making's own sentence gives
/// after its prefix, or it was refused, in a sentence of its own.
#[derive(Debug)]
pub enum FileNotMade {
    Failed(RenderError),
    Refused(ZipRefusal),
}

/// Why a zip's worker refused its batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZipRefusal {
    /// The archive would be larger than this many bytes.
    TooLarge { limit_bytes: u64 },
    /// The batch has more entries than this.
    TooManyEntries { limit: u64 },
    /// No track or part of the batch has a note.
    NothingToExport,
    /// The browser's storage is full.
    NoRoom,
    /// The browser keeps no storage to make the zip in.
    NoStore,
}

impl From<RenderError> for FileNotMade {
    fn from(error: RenderError) -> Self {
        Self::Failed(error)
    }
}

/// A file made elsewhere: the file, held, and the figures its sentence gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub file: HeldFile,
    pub note_count: usize,
    pub track_count: usize,
    /// For a MIDI file: the mixer automation the file cannot carry.
    pub native_only_automation_events: usize,
    /// For a WAV, and summed over a zip's entries: what the render reported it could not render.
    pub unsupported_controller_events: usize,
    pub unsupported_mixer_automation_events: usize,
    pub skipped_drum_notes: usize,
    /// For a zip: the entries made, and the tracks or parts skipped for having no notes.
    pub entries_made: usize,
    pub entries_skipped: usize,
}

/// One file begun elsewhere.
pub trait FileHandle {
    /// Whether it has answered: nothing yet, then once the file made, or why it failed or was
    /// refused. Asked once a frame, and never again once it has answered.
    fn answer(&mut self) -> Option<Result<Made, FileNotMade>>;

    /// How far its render has got, once it has said: tracks for a WAV, entries for a zip.
    fn progress(&self) -> Option<RenderProgress> {
        None
    }

    /// Stops the making wherever it has got to and lets go of anything it holds, an answer not
    /// yet read among them.
    fn cancel(&mut self);
}

/// One render begun elsewhere.
pub trait RenderHandle {
    /// Whether it has answered: nothing yet, then once its sound and what it reported, or why it
    /// failed. Asked once a frame, and never again once it has answered.
    fn answer(&mut self) -> Option<Result<RenderSuccess, RenderError>>;

    /// How far it has got, once it has said.
    fn progress(&self) -> Option<RenderProgress> {
        None
    }

    /// Stops the render wherever it has got to and lets go of anything it holds. Nothing is
    /// asked of it afterwards: the job answers its cancellation itself, as a cancelled thread's
    /// render does.
    fn cancel(&mut self);
}

/// A render as it is sent elsewhere: everything the render needs, owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderRequest {
    pub project_text: String,
    pub start_tick: u64,
    pub end_tick: Option<u64>,
    pub files: Vec<SentFile>,
}

/// A reference the project names, as it is sent: the held file that satisfies it, the CRC-32 its
/// inspection found, which the worker checks the bytes it reads against, and how many of the
/// instruments the worker resolves name it, each of which parses the file again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentFile {
    pub kind: SourceKind,
    pub reference: String,
    pub held: HeldFile,
    pub crc: u32,
    pub resolved_by: u64,
}

/// One held file as it is posted, once however many references it serves: its kind, the file,
/// its CRC-32 and the references it serves, in the request's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostedFile<'request> {
    pub kind: SourceKind,
    pub held: &'request HeldFile,
    pub crc: u32,
    pub references: Vec<&'request str>,
}

/// What the browser's estimate counts of a request's files, and the ways a negative control of
/// the gate's counts them wrong.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FilesCounted {
    /// Each posted file's size once, and once more for each instrument resolving it.
    #[default]
    Rightly,
    /// No file's size at all.
    Not,
    /// Each posted file's size once, however many instruments resolve it.
    Once,
    /// Each file's size once for each instrument resolving it, and not for its being posted.
    OnlyAsResolved,
}

impl RenderRequest {
    /// Whether the held file `number` is one the request sends.
    pub fn sends_held(&self, number: u64) -> bool {
        self.files.iter().any(|file| file.held.number == number)
    }

    /// Its bytes besides its sound, as the worker's estimate charges them: the project's text,
    /// and each posted file's size once, resident, and once more for each instrument the worker
    /// resolves that names it, since each such instrument parses it. Saturates rather than wrap
    /// where a size is the platform's.
    pub fn bytes(&self) -> usize {
        self.bytes_counting(FilesCounted::Rightly)
    }

    /// Its bytes, its files counted as `counted` has them.
    pub fn bytes_counting(&self, counted: FilesCounted) -> usize {
        let posted: u64 = self
            .posted()
            .iter()
            .map(|file| file.held.size)
            .fold(0, u64::saturating_add);
        let resolved: u64 = self
            .files
            .iter()
            .map(|file| file.held.size.saturating_mul(file.resolved_by))
            .fold(0, u64::saturating_add);
        let files = match counted {
            FilesCounted::Rightly => posted.saturating_add(resolved),
            FilesCounted::Not => 0,
            FilesCounted::Once => posted,
            FilesCounted::OnlyAsResolved => resolved,
        };
        usize::try_from(files)
            .unwrap_or(usize::MAX)
            .saturating_add(self.project_text.len())
    }

    /// Each held file the request gives, once, in the order its first reference is named.
    pub fn posted(&self) -> Vec<PostedFile<'_>> {
        let mut posted: Vec<PostedFile<'_>> = Vec::new();
        for file in &self.files {
            match posted
                .iter_mut()
                .find(|known| known.held.number == file.held.number)
            {
                Some(known) => known.references.push(&file.reference),
                None => posted.push(PostedFile {
                    kind: file.kind,
                    held: &file.held,
                    crc: file.crc,
                    references: vec![&file.reference],
                }),
            }
        }
        posted
    }
}

/// The files a render may be given: for a reference, the held file that satisfies it and the
/// CRC-32 its inspection found.
pub trait GivenFiles {
    fn satisfying(&self, kind: SourceKind, reference: &str) -> Option<(HeldFile, u32)>;
}

/// Gives nothing: where every file a project names is read from a directory, or none is loaded.
impl GivenFiles for () {
    fn satisfying(&self, _kind: SourceKind, _reference: &str) -> Option<(HeldFile, u32)> {
        None
    }
}

/// Renders nothing: what a build is handed that renders only on threads of its own. A request
/// that ever reached it fails at once, as a worker that could not be made does.
impl RenderElsewhere for () {
    fn begin(&mut self, _request: RenderRequest) -> Box<dyn RenderHandle> {
        Box::new(Answered(Some(Err(could_not_load()))))
    }

    fn let_go(&mut self, _sound: HeldSound) {}

    fn take(&mut self, _: HeldSound) -> Option<evil_synth::StereoSound> {
        None
    }

    fn begin_file(&mut self, _request: RenderRequest, _made: FileMade) -> Box<dyn FileHandle> {
        FailedFile::boxed(could_not_load())
    }

    fn begin_draft(
        &mut self,
        _recording: &HeldFile,
        _beats_per_minute: Option<f64>,
        _grid: u8,
    ) -> Box<dyn DraftHandle> {
        FailedDraft::boxed(could_not_load())
    }
}

/// A worker that could not be made, as `()` answers every request.
fn could_not_load() -> RenderError {
    RenderError::new(
        RenderStage::Render,
        crate::speech::render_worker_failure(&crate::speech::RenderWorkerFailure::CouldNotLoad(
            None,
        )),
    )
}

/// A draft that failed before it was begun: its worker could not be made, or its recording is no
/// longer held.
pub struct FailedDraft(Option<RenderError>);

impl FailedDraft {
    pub fn boxed(error: RenderError) -> Box<dyn DraftHandle> {
        Box::new(Self(Some(error)))
    }
}

impl DraftHandle for FailedDraft {
    fn answer(&mut self) -> Option<Result<Drafted, RenderError>> {
        self.0.take().map(Err)
    }

    fn cancel(&mut self) {
        self.0 = None;
    }
}

/// A render that answered before it was begun.
pub(crate) struct Answered(pub(crate) Option<Result<RenderSuccess, RenderError>>);

impl RenderHandle for Answered {
    fn answer(&mut self) -> Option<Result<RenderSuccess, RenderError>> {
        self.0.take()
    }

    fn cancel(&mut self) {
        self.0 = None;
    }
}

/// A file that failed before it was begun.
pub(crate) struct FailedFile(pub(crate) Option<RenderError>);

impl FailedFile {
    pub(crate) fn boxed(error: RenderError) -> Box<dyn FileHandle> {
        Box::new(Self(Some(error)))
    }
}

impl FileHandle for FailedFile {
    fn answer(&mut self) -> Option<Result<Made, FileNotMade>> {
        self.0.take().map(|error| Err(FileNotMade::Failed(error)))
    }

    fn cancel(&mut self) {
        self.0 = None;
    }
}

/// The request a render of `project` from `start_tick` to `end_tick` sends: its text, and of the
/// files it names those the worker's render resolves, by the renderer's own rule, each given by
/// the file that satisfies it. A muted track's file is left out, and so is the file of a track
/// with nothing to play before the end: the worker would never read either, so a change to one
/// must not fail the render, nor its bytes count against it. A file none satisfies is left out and
/// nothing is said of it: the worker's render says so, in today's words, only if a track it
/// resolves needs it. With `by_mute_alone`, a negative control of the gate's, every unmuted
/// track's file is sent, whatever the range.
pub(crate) fn gather(
    project: &Project,
    given: &dyn GivenFiles,
    start_tick: u64,
    end_tick: Option<u64>,
    by_mute_alone: bool,
) -> Result<RenderRequest, RenderError> {
    let unmuted: BTreeSet<usize> = project
        .tracks
        .iter()
        .filter(|track| !track.muted)
        .map(|track| track.instrument)
        .collect();
    let resolved = if by_mute_alone {
        unmuted
    } else {
        resolved_of_those_given(project, given, end_tick, &unmuted)?
    };
    gather_files(project, given, start_tick, end_tick, |instrument| {
        resolved.contains(&instrument)
    })
}

#[cfg(test)]
thread_local! {
    /// How many times this thread's gathers have asked the renderer's rule, for the tests that
    /// hold a refusal to coming before it.
    pub(crate) static RULE_ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Of the `unmuted` instruments, those a given file satisfies that the worker's render, cut at
/// `end_tick`, resolves, by the renderer's own rule. The rule lays the tracks' parts out, which a
/// command's frame pays for, so it is asked only of the tracks whose files are given: with none,
/// not at all.
fn resolved_of_those_given(
    project: &Project,
    given: &dyn GivenFiles,
    end_tick: Option<u64>,
    unmuted: &BTreeSet<usize>,
) -> Result<BTreeSet<usize>, RenderError> {
    let given_instruments: BTreeSet<usize> = unmuted
        .iter()
        .copied()
        .filter(|&index| {
            let (kind, reference) =
                evil_render::instrument_reference(&project.instruments[index].source);
            !evil_render::is_built_in(kind, reference)
                && given.satisfying(kind, reference).is_some()
        })
        .collect();
    if given_instruments.is_empty() {
        return Ok(given_instruments);
    }
    #[cfg(test)]
    RULE_ASKED.with(|asked| asked.set(asked.get() + 1));
    // Every other track muted, so only the tracks the question is about are laid out.
    let mut asked = project.clone();
    for track in &mut asked.tracks {
        track.muted |= !given_instruments.contains(&track.instrument);
    }
    let resolves = evil_render::tracks_a_render_resolves(
        &asked,
        &[evil_render::RenderScope::FullMix],
        end_tick,
        &evil_render::RenderCancellation::default(),
    )
    .map_err(|error| RenderError::new(RenderStage::Resolution, error.to_string()))?;
    Ok(resolves
        .into_iter()
        .zip(&project.tracks)
        .filter(|(resolves, _)| *resolves)
        .map(|(_, track)| track.instrument)
        .collect())
}

/// The request a MIDI export of `project` sends: its text, and the patch of every track's
/// instrument, a muted track's among them, since the export reads each track's patch for its
/// channel and program whether or not it sounds. A kit, and an instrument no track uses, the
/// export never reads, so neither is sent, charged or wanted. With `every_instrument`, a negative
/// control of the gate's, every instrument's file is sent. A file none satisfies is as `gather`
/// leaves it.
pub(crate) fn gather_for_an_export(
    project: &Project,
    given: &dyn GivenFiles,
    every_instrument: bool,
) -> Result<RenderRequest, RenderError> {
    if every_instrument {
        return gather_files(project, given, 0, None, |_| true);
    }
    let read: BTreeSet<usize> = project
        .tracks
        .iter()
        .map(|track| track.instrument)
        .filter(|&instrument| {
            project
                .instruments
                .get(instrument)
                .is_some_and(|instrument| {
                    matches!(
                        instrument.source,
                        evil_project::InstrumentSource::Synth { .. }
                    )
                })
        })
        .collect();
    gather_files(project, given, 0, None, |instrument| {
        read.contains(&instrument)
    })
}

/// The request a zip of `batch` sends: its text, and the files of every track the batch may
/// render, muted or not, since a stem sounds its track whatever its mute: for stems a track with
/// a direct note or a part, for parts a track with a part. No pattern is read: a track whose
/// parts all lack notes is gathered though the worker's plan will skip it. With
/// `muted_left_out`, a negative control of the gate's, a muted track's files are left out as
/// `gather` leaves them. A file none satisfies is as `gather` leaves it.
pub(crate) fn gather_for_a_zip(
    project: &Project,
    given: &dyn GivenFiles,
    batch: ZipBatch,
    muted_left_out: bool,
) -> Result<RenderRequest, RenderError> {
    let rendered: BTreeSet<usize> = project
        .tracks
        .iter()
        .filter(|track| !(muted_left_out && track.muted))
        .filter(|track| match batch {
            ZipBatch::Stems => !track.notes.is_empty() || !track.parts.is_empty(),
            ZipBatch::Parts => !track.parts.is_empty(),
        })
        .map(|track| track.instrument)
        .collect();
    gather_files(project, given, 0, None, |instrument| {
        rendered.contains(&instrument)
    })
}

/// The request's text, and a sent file for each reference a `wanted` instrument names that a
/// given file satisfies, counting the wanted instruments that name it: the worker resolves each
/// of those, and caches what it parses by instrument, not by file.
fn gather_files(
    project: &Project,
    given: &dyn GivenFiles,
    start_tick: u64,
    end_tick: Option<u64>,
    wanted: impl Fn(usize) -> bool,
) -> Result<RenderRequest, RenderError> {
    let project_text = serde_json::to_string(project).map_err(|error| {
        RenderError::new(
            RenderStage::Resolution,
            format!("could not write the project for its render: {error}"),
        )
    })?;
    let mut files: Vec<SentFile> = Vec::new();
    for (index, instrument) in project.instruments.iter().enumerate() {
        let (kind, reference) = evil_render::instrument_reference(&instrument.source);
        if !wanted(index) || evil_render::is_built_in(kind, reference) {
            continue;
        }
        if let Some(sent) = files
            .iter_mut()
            .find(|sent| sent.kind == kind && sent.reference == reference)
        {
            sent.resolved_by += 1;
            continue;
        }
        if let Some((held, crc)) = given.satisfying(kind, reference) {
            files.push(SentFile {
                kind,
                reference: reference.to_owned(),
                held,
                crc,
                resolved_by: 1,
            });
        }
    }
    Ok(RenderRequest {
        project_text,
        start_tick,
        end_tick,
        files,
    })
}
