//! Where a render runs when it does not run on a thread of the application's own: a seam the
//! application is handed where it is made, as it is handed its sound, its MIDI and its dialogs.
//! In the browser the page runs each render in a worker of its own and holds the sound it gets
//! back; the library names no browser API. Here too is the one request gathered at Play for it —
//! the project's text and the files its sounding tracks need, each read once — so that what is
//! estimated is exactly what is sent, and a queued render sends the project as it was when Play
//! was pressed. A file made elsewhere — a WAV of the mix, or the project's Standard MIDI File —
//! is begun through the same seam and answers with a file the front end holds, never its bytes;
//! and a rhythm drafted from a recording the front end holds is begun through it too, the recording
//! read where the draft is made.

use std::collections::BTreeSet;

use evil_project::Project;
use evil_render::{InstrumentSources, SourceError, SourceKind};

use crate::files_elsewhere::HeldFile;
use crate::preview_output::HeldSound;
use crate::render_job::{RenderError, RenderStage, RenderSuccess};

/// Renders requests elsewhere.
pub trait RenderElsewhere {
    /// Begins rendering `request` and gives back what to ask of the render. A front end that
    /// still holds a sound lets it go now: at most one is ever held.
    fn begin(&mut self, request: RenderRequest) -> Box<dyn RenderHandle>;

    /// Lets go of a held sound that will not be played.
    fn let_go(&mut self, sound: HeldSound);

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

    /// Stops the making wherever it has got to and lets go of anything it holds, an answer not
    /// yet read among them.
    fn cancel(&mut self);
}

/// One render begun elsewhere.
pub trait RenderHandle {
    /// Whether it has answered: nothing yet, then once its sound and what it reported, or why it
    /// failed. Asked once a frame, and never again once it has answered.
    fn answer(&mut self) -> Option<Result<RenderSuccess, RenderError>>;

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

/// A file the project names, as it is sent: read once, through the sources, as its loader
/// would read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentFile {
    pub kind: SourceKind,
    pub reference: String,
    pub bytes: Vec<u8>,
}

impl RenderRequest {
    /// Its bytes besides its sound: the project's text and the files', together.
    pub fn bytes(&self) -> usize {
        self.project_text.len()
            + self
                .files
                .iter()
                .map(|file| file.bytes.len())
                .sum::<usize>()
    }
}

/// Renders nothing: what a build is handed that renders only on threads of its own. A request
/// that ever reached it fails at once, as a worker that could not be made does.
impl RenderElsewhere for () {
    fn begin(&mut self, _request: RenderRequest) -> Box<dyn RenderHandle> {
        Box::new(Answered(Some(Err(could_not_load()))))
    }

    fn let_go(&mut self, _sound: HeldSound) {}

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

/// The most each loader reads of a file, as `evil_render`'s `load_patch` and `load_drum_kit`
/// read them. Kept beside them only in this sense: a file over its limit is sent cut where the
/// sources cut it, at the limit and one byte, and the worker's loader refuses it in its own words.
fn read_limit(kind: SourceKind) -> u64 {
    match kind {
        SourceKind::Patch => u64::MAX,
        SourceKind::Kit => evil_beats::MAX_BANK_BYTES,
    }
}

/// The request a render of `project` from `start_tick` to `end_tick` sends: its text, and of the
/// files it names those an unmuted track's instrument uses, each read once from `sources`. A
/// file the sources do not hold is left out and nothing is said of it: the worker's render says
/// so, in today's words, only if a track that sounds in the range needs it. Any other failure to
/// read one is the render's, at the resolution stage, in that failure's words.
pub(crate) fn gather(
    project: &Project,
    sources: &dyn InstrumentSources,
    start_tick: u64,
    end_tick: Option<u64>,
) -> Result<RenderRequest, RenderError> {
    let sounding: BTreeSet<(SourceKind, &str)> = project
        .tracks
        .iter()
        .filter(|track| !track.muted)
        .filter_map(|track| project.instruments.get(track.instrument))
        .map(|instrument| evil_render::instrument_reference(&instrument.source))
        .collect();
    gather_files(project, sources, start_tick, end_tick, |kind, reference| {
        sounding.contains(&(kind, reference))
    })
}

/// The request an export of `project` sends: its text, and the files of every instrument it names,
/// a muted track's among them, since the export loads each track's patch whether or not it sounds.
/// A file the sources do not hold, or fail to read, is as `gather` leaves it.
pub(crate) fn gather_every_instrument(
    project: &Project,
    sources: &dyn InstrumentSources,
) -> Result<RenderRequest, RenderError> {
    gather_files(project, sources, 0, None, |_, _| true)
}

/// The request a zip of `batch` sends: its text, and the files of every track the batch may
/// render, muted or not, since a stem sounds its track whatever its mute: for stems a track with
/// a direct note or a part, for parts a track with a part. No pattern is read: a track whose
/// parts all lack notes is gathered though the worker's plan will skip it. With
/// `muted_left_out`, a negative control of the gate's, a muted track's files are left out as
/// `gather` leaves them. A file the sources do not hold, or fail to read, is as `gather` leaves
/// it.
pub(crate) fn gather_for_a_zip(
    project: &Project,
    sources: &dyn InstrumentSources,
    batch: ZipBatch,
    muted_left_out: bool,
) -> Result<RenderRequest, RenderError> {
    let rendered: BTreeSet<(SourceKind, &str)> = project
        .tracks
        .iter()
        .filter(|track| !(muted_left_out && track.muted))
        .filter(|track| match batch {
            ZipBatch::Stems => !track.notes.is_empty() || !track.parts.is_empty(),
            ZipBatch::Parts => !track.parts.is_empty(),
        })
        .filter_map(|track| project.instruments.get(track.instrument))
        .map(|instrument| evil_render::instrument_reference(&instrument.source))
        .collect();
    gather_files(project, sources, 0, None, |kind, reference| {
        rendered.contains(&(kind, reference))
    })
}

fn gather_files(
    project: &Project,
    sources: &dyn InstrumentSources,
    start_tick: u64,
    end_tick: Option<u64>,
    wanted: impl Fn(SourceKind, &str) -> bool,
) -> Result<RenderRequest, RenderError> {
    let project_text = serde_json::to_string(project).map_err(|error| {
        RenderError::new(
            RenderStage::Resolution,
            format!("could not write the project for its render: {error}"),
        )
    })?;
    let mut files = Vec::new();
    for (kind, reference) in evil_render::required_sources(project) {
        if !wanted(kind, reference.as_str()) {
            continue;
        }
        match sources.read(kind, &reference, read_limit(kind)) {
            Ok(read) => files.push(SentFile {
                kind,
                reference,
                bytes: read.bytes,
            }),
            Err(SourceError::NotGiven { .. }) => {}
            Err(error) => {
                return Err(RenderError::from_render(
                    RenderStage::Resolution,
                    evil_render::Error::InstrumentResolution {
                        source: reference,
                        error: Box::new(evil_render::Error::Source(error)),
                    },
                ));
            }
        }
    }
    Ok(RenderRequest {
        project_text,
        start_tick,
        end_tick,
        files,
    })
}
