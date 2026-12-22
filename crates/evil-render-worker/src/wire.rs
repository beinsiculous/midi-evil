//! What the page and its worker say to each other, both ways. Everything that is not a large
//! buffer is one small versioned form, written by an encoder and read by a decoder side by side
//! here; the large buffers — the files and the recording on the way in, the sound and the
//! meters' blocks on the way out — travel beside the form, each a buffer of its own, so that a
//! browser can transfer them rather than copy them. The form is little-endian and holds every
//! length it speaks of, and a decoder checks each against the bytes and the buffers it was
//! actually handed before it allocates anything on its word. A file made in the worker — a WAV,
//! a Standard MIDI File — goes out as its bytes beside the form; the worker's entry hands them to
//! its script as one `Blob`, and the form names their length so the page can check what arrived.
//! A file the page holds — a draft's recording, a loaded patch or kit given to a render, a file
//! picked to be inspected — is a buffer the page never sends: it posts the picked file, and the
//! worker's script reads it and hands its bytes to the entry beside the form, after the form's own
//! buffers and in the order the form names the files, the form naming the size each was picked
//! at. A zip's bytes never travel at all: the worker writes them to a file of the origin's private
//! file system the request names, and its answer names their count.

use evil_render::{RenderOutput, SoundCosts, SourceKind};

use crate::work::INSPECTED_NAME_LIMIT_BYTES;
pub use crate::zip::DosTime;
use evil_synth::{ChannelMeter, MixAnalysis, StereoSound};

/// The form's version. A form of another version is refused whole.
const VERSION: u32 = 6;

// Every kind of request and of answer has a number of its own. The gate's are from a range the
// others never use, so a visitor's build and the gate's never read one number two ways.
const RENDER_REQUEST: u32 = 1;
const DRAFT_REQUEST: u32 = 2;
const RENDER_WAV_REQUEST: u32 = 3;
const EXPORT_MIDI_REQUEST: u32 = 4;
const RENDER_ZIP_REQUEST: u32 = 5;
const INSPECT_REQUEST: u32 = 6;
#[cfg(feature = "gate")]
const PANIC_REQUEST: u32 = 1001;
#[cfg(feature = "gate")]
const EXHAUST_MEMORY_REQUEST: u32 = 1002;
#[cfg(feature = "gate")]
const NEVER_START_REQUEST: u32 = 1003;
#[cfg(feature = "gate")]
const FILL_MEMORY_REQUEST: u32 = 1004;

const RENDERED_ANSWER: u32 = 1;
const DRAFTED_ANSWER: u32 = 2;
const FAILED_ANSWER: u32 = 3;
const MADE_ANSWER: u32 = 4;
const DRAFT_REFUSED_ANSWER: u32 = 5;
const ZIP_REFUSED_ANSWER: u32 = 6;
const INSPECTED_ANSWER: u32 = 7;
const FILE_CHANGED_ANSWER: u32 = 8;
/// The gate's answers are the eight above, each followed by the size of the worker's memory.
#[cfg(feature = "gate")]
const RENDERED_WITH_MEMORY_ANSWER: u32 = 1001;
#[cfg(feature = "gate")]
const DRAFTED_WITH_MEMORY_ANSWER: u32 = 1002;
#[cfg(feature = "gate")]
const FAILED_WITH_MEMORY_ANSWER: u32 = 1003;
#[cfg(feature = "gate")]
const MADE_WITH_MEMORY_ANSWER: u32 = 1004;
#[cfg(feature = "gate")]
const DRAFT_REFUSED_WITH_MEMORY_ANSWER: u32 = 1005;
#[cfg(feature = "gate")]
const ZIP_REFUSED_WITH_MEMORY_ANSWER: u32 = 1006;
#[cfg(feature = "gate")]
const INSPECTED_WITH_MEMORY_ANSWER: u32 = 1007;
#[cfg(feature = "gate")]
const FILE_CHANGED_WITH_MEMORY_ANSWER: u32 = 1008;

const TOO_LONG: u8 = 1;
const TEXT_TOO_LARGE: u8 = 2;

const WAV_FILE: u8 = 1;
const MIDI_FILE: u8 = 2;
const ZIP_FILE: u8 = 3;

const STEMS_BATCH: u8 = 1;
const PARTS_BATCH: u8 = 2;

const ZIP_TOO_LARGE: u8 = 1;
const ZIP_TOO_MANY_ENTRIES: u8 = 2;
const ZIP_NOTHING_TO_EXPORT: u8 = 3;
const ZIP_NO_ROOM: u8 = 4;
const ZIP_NO_STORE: u8 = 5;

const PATCH_FILE: u8 = 1;
const KIT_FILE: u8 = 2;
const RESOLUTION_STAGE: u8 = 1;
const RENDER_STAGE: u8 = 2;

/// What the page asks of a worker.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// A ranged render of the project, with the files it names that the page holds.
    Render {
        project_text: String,
        start_tick: u64,
        end_tick: Option<u64>,
        files: Vec<GivenFile>,
    },
    /// The same render's mix, as the bytes of a WAV.
    RenderWav {
        project_text: String,
        start_tick: u64,
        end_tick: Option<u64>,
        files: Vec<GivenFile>,
    },
    /// The project's Standard MIDI File, made over the files of every instrument it names. The
    /// range is a render's field and the export reads none of it: a file is always the whole
    /// project.
    ExportMidi {
        project_text: String,
        start_tick: u64,
        end_tick: Option<u64>,
        files: Vec<GivenFile>,
    },
    /// One zip of the track stems or the arrangement parts the desktop renders to a folder,
    /// written to the file `file_name` of the origin's private file system kept for made zips,
    /// every entry dated `modified`, refused when it would be more than `limit_bytes` or hold
    /// more than `limit_entries` entries.
    RenderZip {
        project_text: String,
        files: Vec<GivenFile>,
        batch: ZipBatch,
        modified: DosTime,
        limit_bytes: u64,
        limit_entries: u64,
        file_name: String,
    },
    /// A picked patch or kit read and parsed as a render's loader would, to learn its name and
    /// what assigning it copies, and the CRC-32 of its bytes: `file_name` is the file's own name,
    /// which the loader's refusal quotes, no longer than `INSPECTED_NAME_LIMIT_BYTES`.
    Inspect {
        kind: SourceKind,
        file_name: String,
        bytes: Vec<u8>,
    },
    /// A recovery draft of a recording's bytes, within the limits the page names.
    Draft {
        file_name: String,
        recording: Vec<u8>,
        beats_per_minute: Option<f64>,
        grid: u8,
        limits: DraftLimits,
    },
    #[cfg(feature = "gate")]
    Gate(GateRequest),
}

/// The most a draft's worker decodes and answers: the recording's frames, read from its header
/// before a sample is decoded, and the bytes of the project's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftLimits {
    pub frames: u64,
    pub text_bytes: u64,
}

/// Which of the desktop's two batches a zip holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZipBatch {
    Stems,
    Parts,
}

/// A file the page holds, given to a render once however many of the project's references it
/// serves: its kind, each reference it serves, the size it was picked at and the CRC-32 its
/// inspection counted, and its bytes. On the page the bytes are never held — they are empty, and
/// the form is written from the size — since the worker's script reads the file itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenFile {
    pub kind: SourceKind,
    pub references: Vec<String>,
    pub size: u64,
    pub crc: u32,
    pub bytes: Vec<u8>,
}

impl GivenFile {
    /// A file of `bytes` serving `reference` alone, its size and its CRC-32 counted from them.
    pub fn new(kind: SourceKind, reference: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            kind,
            references: vec![reference.into()],
            size: bytes.len() as u64,
            crc: crate::crc::crc32(&bytes),
            bytes,
        }
    }
}

/// What only the browser gate asks a worker for.
#[cfg(feature = "gate")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateRequest {
    /// A Rust panic with this message.
    Panic { message: String },
    /// Memory allocated until it is refused, which ends the worker as running out of it would.
    ExhaustMemory,
    /// A worker that never says it has started, so the page's deadline is what ends it.
    NeverStart,
    /// Memory taken a mebibyte at a time, every page of it written, until an allocation is
    /// refused: answered with how far it got, and the worker's memory then.
    FillMemory,
}

/// What a worker answers.
pub enum Answer {
    Rendered(RenderOutput),
    /// The recovery draft: its project's text, and its report's figures apart from it.
    Drafted {
        project_text: String,
        figures: DraftFigures,
    },
    /// A draft refused at one of its limits.
    DraftRefused(DraftRefusal),
    /// A file made: what its sentence needs, and its bytes.
    Made {
        figures: MadeFigures,
        bytes: Vec<u8>,
    },
    /// A zip made in the file its request named: what its sentence needs, and the archive's
    /// count of bytes, which the page checks the file against. No body travels.
    MadeInStore {
        figures: MadeFigures,
        size: u64,
    },
    /// A zip refused, before or while it was made.
    ZipRefused(ZipRefusal),
    /// A picked file read and parsed.
    Inspected(Inspection),
    /// The given file at this place among the request's files is not what its inspection read:
    /// its bytes' CRC-32 is not the one the request names.
    FileChanged {
        place: usize,
    },
    Failed(Failure),
}

/// What an inspection learned of a picked patch or kit: the name inside it, what assigning a
/// patch copies to its instrument — none of it for a kit — the CRC-32 of the bytes read, and the
/// sound's costs, which every estimate of a render that plays it charges.
#[derive(Debug, Clone, PartialEq)]
pub struct Inspection {
    pub name: String,
    pub midi_program: Option<u8>,
    pub send_gains: [f32; evil_synth::SEND_COUNT],
    pub crc: u32,
    pub costs: SoundCosts,
}

/// Why a zip's worker refused its batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZipRefusal {
    /// The archive would be more than `limit_bytes`.
    TooLarge { limit_bytes: u64 },
    /// The plan has more entries than `limit`.
    TooManyEntries { limit: u64 },
    /// No track or part of the batch has a note.
    NothingToExport,
    /// The store would not take the bytes: it is full.
    NoRoom,
    /// The browser keeps no private file system for this window.
    NoStore,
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

/// Which of its limits a draft was refused at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftRefusal {
    /// The recording's header names more frames than `frame_limit`, at `sample_rate`.
    TooLong { frame_limit: u64, sample_rate: u32 },
    /// The project's text is more than `limit_bytes`.
    TextTooLarge { limit_bytes: u64 },
}

/// The kind of file a worker made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeKind {
    Wav,
    Midi,
    /// A zip, and its entries made and the tracks or parts its plan skipped for having no notes.
    Zip {
        entries_made: usize,
        entries_skipped: usize,
    },
}

/// What a made file's sentence needs: for a WAV a render's figures, for a MIDI file the export's,
/// and for a zip its renders' summed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MadeFigures {
    pub kind: MadeKind,
    pub note_count: usize,
    pub track_count: usize,
    pub native_only_automation_events: usize,
    pub unsupported_controller_events: usize,
    pub unsupported_mixer_automation_events: usize,
    pub skipped_drum_notes: usize,
}

/// A failure the work itself returned, in the words its error gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub stage: FailureStage,
    pub message: String,
    pub cancelled: bool,
}

/// Where the work failed, as a render job names its stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureStage {
    Resolution,
    Render,
}

/// Why a form could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireError(String);

impl std::fmt::Display for WireError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for WireError {}

fn refused(reason: impl Into<String>) -> WireError {
    WireError(reason.into())
}

/// A request's form and the buffers that travel beside it, in the order the form names them.
pub struct EncodedRequest<'request> {
    pub form: Vec<u8>,
    pub buffers: Vec<&'request [u8]>,
}

/// An answer's form and the buffers that travel beside it. A render's channels and its meters'
/// blocks are planar `f32`; every other answer's are empty. A made file's bytes travel apart from
/// the buffers, as the one file they are.
pub struct EncodedAnswer {
    pub form: Vec<u8>,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    /// Every channel meter's blocks one after another, each block its left and right peak.
    pub meter_blocks: Vec<f32>,
    pub file: Vec<u8>,
}

/// The lengths, in elements, of the buffers that came beside an answer's form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerBuffers {
    pub left: usize,
    pub right: usize,
    pub meter_blocks: usize,
}

/// An answer's form, read: everything but the large buffers, which stay where they arrived.
#[derive(Debug, Clone, PartialEq)]
pub enum AnswerForm {
    Rendered(RenderedForm),
    Drafted {
        project_text: String,
        figures: DraftFigures,
    },
    DraftRefused(DraftRefusal),
    /// A made file's figures and the length of the file that came beside the form, or for a zip
    /// of the file the worker wrote.
    Made {
        figures: MadeFigures,
        size: usize,
    },
    ZipRefused(ZipRefusal),
    Inspected(Inspection),
    FileChanged {
        place: usize,
    },
    Failed(Failure),
}

/// A render's answer without its sound and its meters' blocks.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedForm {
    pub sample_rate: u32,
    pub frames: usize,
    pub mix_analysis: MixAnalysis,
    pub channel_meters: Vec<MeterForm>,
    pub note_count: usize,
    pub track_count: usize,
    pub unsupported_controller_events: usize,
    pub unsupported_mixer_automation_events: usize,
    pub skipped_drum_notes: usize,
}

/// A channel meter without its blocks: how many it has, which the meter buffer holds in order.
#[derive(Debug, Clone, PartialEq)]
pub struct MeterForm {
    pub channel: usize,
    pub pre_sum_peak: [f32; 2],
    pub clipped_frames: usize,
    pub block_count: usize,
}

/// An answer's form read, and, from the gate's worker, how large its memory was when it answered.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedAnswer {
    pub form: AnswerForm,
    pub worker_memory_bytes: Option<u64>,
}

impl RenderedForm {
    /// The whole render again, from the form and the buffers that came beside it.
    pub fn into_output(
        self,
        left: Vec<f32>,
        right: Vec<f32>,
        meter_blocks: &[f32],
    ) -> Result<RenderOutput, WireError> {
        check_rendered_buffers(
            &self,
            AnswerBuffers {
                left: left.len(),
                right: right.len(),
                meter_blocks: meter_blocks.len(),
            },
        )?;
        let mut remaining = meter_blocks;
        let channel_meters = self
            .channel_meters
            .into_iter()
            .map(|meter| {
                let (blocks, rest) = remaining.split_at(meter.block_count * 2);
                remaining = rest;
                (
                    meter.channel,
                    ChannelMeter {
                        pre_sum_peak: meter.pre_sum_peak,
                        clipped_frames: meter.clipped_frames,
                        meter_blocks: blocks.as_chunks::<2>().0.to_vec(),
                    },
                )
            })
            .collect();
        Ok(RenderOutput {
            sound: StereoSound {
                left,
                right,
                sample_rate: self.sample_rate,
            },
            mix_analysis: self.mix_analysis,
            channel_meters,
            note_count: self.note_count,
            track_count: self.track_count,
            unsupported_controller_events: self.unsupported_controller_events,
            unsupported_mixer_automation_events: self.unsupported_mixer_automation_events,
            skipped_drum_notes: self.skipped_drum_notes,
        })
    }
}

/// The form of `request`, and its files or its recording beside it, in the order the form names
/// them.
pub fn encode_request(request: &Request) -> EncodedRequest<'_> {
    let mut form = Writer::new();
    let mut buffers = Vec::new();
    match request {
        Request::Render {
            project_text,
            start_tick,
            end_tick,
            files,
        } => write_render_fields(
            &mut form,
            &mut buffers,
            RENDER_REQUEST,
            project_text,
            (*start_tick, *end_tick),
            files,
        ),
        Request::RenderWav {
            project_text,
            start_tick,
            end_tick,
            files,
        } => write_render_fields(
            &mut form,
            &mut buffers,
            RENDER_WAV_REQUEST,
            project_text,
            (*start_tick, *end_tick),
            files,
        ),
        Request::ExportMidi {
            project_text,
            start_tick,
            end_tick,
            files,
        } => write_render_fields(
            &mut form,
            &mut buffers,
            EXPORT_MIDI_REQUEST,
            project_text,
            (*start_tick, *end_tick),
            files,
        ),
        Request::RenderZip {
            project_text,
            files,
            batch,
            modified,
            limit_bytes,
            limit_entries,
            file_name,
        } => {
            form.u32(RENDER_ZIP_REQUEST);
            form.text(project_text);
            write_files(&mut form, &mut buffers, files);
            form.u8(match batch {
                ZipBatch::Stems => STEMS_BATCH,
                ZipBatch::Parts => PARTS_BATCH,
            });
            form.u32(u32::from(modified.date));
            form.u32(u32::from(modified.time));
            form.u64(*limit_bytes);
            form.u64(*limit_entries);
            form.text(file_name);
        }
        Request::Inspect {
            kind,
            file_name,
            bytes,
        } => {
            write_inspection_fields(&mut form, *kind, file_name, bytes.len() as u64);
            buffers.push(bytes.as_slice());
        }
        Request::Draft {
            file_name,
            recording,
            beats_per_minute,
            grid,
            limits,
        } => {
            write_draft_fields(
                &mut form,
                file_name,
                recording.len() as u64,
                *beats_per_minute,
                *grid,
                *limits,
            );
            buffers.push(recording.as_slice());
        }
        #[cfg(feature = "gate")]
        Request::Gate(GateRequest::Panic { message }) => {
            form.u32(PANIC_REQUEST);
            form.text(message);
        }
        #[cfg(feature = "gate")]
        Request::Gate(GateRequest::ExhaustMemory) => form.u32(EXHAUST_MEMORY_REQUEST),
        #[cfg(feature = "gate")]
        Request::Gate(GateRequest::NeverStart) => form.u32(NEVER_START_REQUEST),
        #[cfg(feature = "gate")]
        Request::Gate(GateRequest::FillMemory) => form.u32(FILL_MEMORY_REQUEST),
    }
    EncodedRequest {
        form: form.finish(),
        buffers,
    }
}

/// The form of a draft's request whose recording, of `recording_size` bytes, the page does not
/// hold: the worker's script reads it from the file the page posts and hands it in beside the
/// form, which the entry then checks against this size.
pub fn encode_draft_form(
    file_name: &str,
    recording_size: u64,
    beats_per_minute: Option<f64>,
    grid: u8,
    limits: DraftLimits,
) -> Vec<u8> {
    let mut form = Writer::new();
    write_draft_fields(
        &mut form,
        file_name,
        recording_size,
        beats_per_minute,
        grid,
        limits,
    );
    form.finish()
}

/// The form of an inspection's request whose file, of `size` bytes, the page does not hold: the
/// worker's script reads it from the file the page posts, as a draft's recording is read.
pub fn encode_inspection_form(kind: SourceKind, file_name: &str, size: u64) -> Vec<u8> {
    let mut form = Writer::new();
    write_inspection_fields(&mut form, kind, file_name, size);
    form.finish()
}

/// The inspection's fields, its file's name cut on a character to the most a request carries.
fn write_inspection_fields(form: &mut Writer, kind: SourceKind, file_name: &str, size: u64) {
    let mut end = file_name.len().min(INSPECTED_NAME_LIMIT_BYTES);
    while !file_name.is_char_boundary(end) {
        end -= 1;
    }
    form.u32(INSPECT_REQUEST);
    form.u8(source_kind_number(kind));
    form.text(&file_name[..end]);
    form.u64(size);
}

fn source_kind_number(kind: SourceKind) -> u8 {
    match kind {
        SourceKind::Patch => PATCH_FILE,
        SourceKind::Kit => KIT_FILE,
    }
}

fn read_source_kind(reader: &mut Reader<'_>) -> Result<SourceKind, WireError> {
    match reader.u8()? {
        PATCH_FILE => Ok(SourceKind::Patch),
        KIT_FILE => Ok(SourceKind::Kit),
        other => Err(refused(format!("no file is of kind {other}"))),
    }
}

fn write_draft_fields(
    form: &mut Writer,
    file_name: &str,
    recording_size: u64,
    beats_per_minute: Option<f64>,
    grid: u8,
    limits: DraftLimits,
) {
    form.u32(DRAFT_REQUEST);
    form.text(file_name);
    form.optional_f64(beats_per_minute);
    form.u8(grid);
    form.u64(limits.frames);
    form.u64(limits.text_bytes);
    form.u64(recording_size);
}

/// A render's fields, which a WAV's and an export's requests share: its kind, the project, the
/// range, and the files given.
fn write_render_fields<'request>(
    form: &mut Writer,
    buffers: &mut Vec<&'request [u8]>,
    kind: u32,
    project_text: &str,
    (start_tick, end_tick): (u64, Option<u64>),
    files: &'request [GivenFile],
) {
    form.u32(kind);
    form.text(project_text);
    form.u64(start_tick);
    form.optional_u64(end_tick);
    write_files(form, buffers, files);
}

/// Each file's kind, the references it serves, its size and its CRC-32; its bytes a buffer beside
/// the form.
fn write_files<'request>(
    form: &mut Writer,
    buffers: &mut Vec<&'request [u8]>,
    files: &'request [GivenFile],
) {
    form.count(files.len());
    for file in files {
        form.u8(source_kind_number(file.kind));
        form.count(file.references.len());
        for reference in &file.references {
            form.text(reference);
        }
        form.u64(file.size);
        form.u32(file.crc);
        buffers.push(file.bytes.as_slice());
    }
}

/// The request a form and the buffers beside it make. Each buffer's length is the one the form
/// names for it, and there are exactly as many buffers as the form names.
pub fn decode_request(form: &[u8], buffers: Vec<Vec<u8>>) -> Result<Request, WireError> {
    let mut reader = Reader::open(form)?;
    let mut buffers = buffers.into_iter();
    let mut next_buffer = |length: usize| -> Result<Vec<u8>, WireError> {
        let buffer = buffers
            .next()
            .ok_or_else(|| refused("the request names a buffer it was not sent"))?;
        if buffer.len() != length {
            return Err(refused(format!(
                "the request names a buffer of {length} bytes and was sent one of {}",
                buffer.len()
            )));
        }
        Ok(buffer)
    };
    let request = match reader.u32()? {
        kind @ (RENDER_REQUEST | RENDER_WAV_REQUEST | EXPORT_MIDI_REQUEST) => {
            let project_text = reader.text()?;
            let start_tick = reader.u64()?;
            let end_tick = reader.optional_u64()?;
            let files = read_files(&mut reader, &mut next_buffer)?;
            match kind {
                RENDER_REQUEST => Request::Render {
                    project_text,
                    start_tick,
                    end_tick,
                    files,
                },
                RENDER_WAV_REQUEST => Request::RenderWav {
                    project_text,
                    start_tick,
                    end_tick,
                    files,
                },
                _ => Request::ExportMidi {
                    project_text,
                    start_tick,
                    end_tick,
                    files,
                },
            }
        }
        RENDER_ZIP_REQUEST => {
            let project_text = reader.text()?;
            let files = read_files(&mut reader, &mut next_buffer)?;
            let batch = match reader.u8()? {
                STEMS_BATCH => ZipBatch::Stems,
                PARTS_BATCH => ZipBatch::Parts,
                other => return Err(refused(format!("no batch is numbered {other}"))),
            };
            let modified = DosTime {
                date: reader.u16()?,
                time: reader.u16()?,
            };
            Request::RenderZip {
                project_text,
                files,
                batch,
                modified,
                limit_bytes: reader.u64()?,
                limit_entries: reader.u64()?,
                file_name: reader.text()?,
            }
        }
        INSPECT_REQUEST => {
            let kind = read_source_kind(&mut reader)?;
            let file_name = reader.text()?;
            if file_name.len() > INSPECTED_NAME_LIMIT_BYTES {
                return Err(refused(
                    "the inspection names its file at more bytes than it may",
                ));
            }
            let bytes = next_buffer(reader.count()?)?;
            Request::Inspect {
                kind,
                file_name,
                bytes,
            }
        }
        DRAFT_REQUEST => {
            let file_name = reader.text()?;
            let beats_per_minute = reader.optional_f64()?;
            let grid = reader.u8()?;
            let limits = DraftLimits {
                frames: reader.u64()?,
                text_bytes: reader.u64()?,
            };
            let recording = next_buffer(reader.count()?)?;
            Request::Draft {
                file_name,
                recording,
                beats_per_minute,
                grid,
                limits,
            }
        }
        #[cfg(feature = "gate")]
        PANIC_REQUEST => Request::Gate(GateRequest::Panic {
            message: reader.text()?,
        }),
        #[cfg(feature = "gate")]
        EXHAUST_MEMORY_REQUEST => Request::Gate(GateRequest::ExhaustMemory),
        #[cfg(feature = "gate")]
        NEVER_START_REQUEST => Request::Gate(GateRequest::NeverStart),
        #[cfg(feature = "gate")]
        FILL_MEMORY_REQUEST => Request::Gate(GateRequest::FillMemory),
        other => return Err(refused(format!("no request is of kind {other}"))),
    };
    reader.finish()?;
    if buffers.next().is_some() {
        return Err(refused("the request was sent a buffer it does not name"));
    }
    Ok(request)
}

/// The files a form names, each its kind, its references, its size and its CRC-32, its bytes the
/// next buffer.
fn read_files(
    reader: &mut Reader<'_>,
    next_buffer: &mut impl FnMut(usize) -> Result<Vec<u8>, WireError>,
) -> Result<Vec<GivenFile>, WireError> {
    let file_count = reader.count()?;
    let mut files = Vec::new();
    for _ in 0..file_count {
        let kind = read_source_kind(reader)?;
        let reference_count = reader.count()?;
        let mut references = Vec::new();
        for _ in 0..reference_count {
            references.push(reader.text()?);
        }
        let size = reader.u64()?;
        let crc = reader.u32()?;
        let length = usize::try_from(size)
            .map_err(|_| refused(format!("the request names a file of {size} bytes")))?;
        let bytes = next_buffer(length)?;
        files.push(GivenFile {
            kind,
            references,
            size,
            crc,
            bytes,
        });
    }
    Ok(files)
}

/// Whether a request's form asks the worker never to say it has started: what the gate's
/// deadline is shown on. A form that cannot be read asks nothing of the kind.
#[cfg(feature = "gate")]
pub fn never_starts(form: &[u8]) -> bool {
    Reader::open(form)
        .and_then(|mut reader| reader.u32())
        .is_ok_and(|kind| kind == NEVER_START_REQUEST)
}

/// The form of `answer`, and a render's sound and meters' blocks beside it.
pub fn encode_answer(answer: Answer) -> EncodedAnswer {
    encode(answer, None)
}

/// The same, followed by how large the worker's memory is, as only the gate's worker answers.
#[cfg(feature = "gate")]
pub fn encode_answer_with_memory(answer: Answer, worker_memory_bytes: u64) -> EncodedAnswer {
    encode(answer, Some(worker_memory_bytes))
}

fn encode(answer: Answer, worker_memory_bytes: Option<u64>) -> EncodedAnswer {
    let mut form = Writer::new();
    let mut encoded = EncodedAnswer {
        form: Vec::new(),
        left: Vec::new(),
        right: Vec::new(),
        meter_blocks: Vec::new(),
        file: Vec::new(),
    };
    let kind = match &answer {
        Answer::Rendered(_) => RENDERED_ANSWER,
        Answer::Drafted { .. } => DRAFTED_ANSWER,
        Answer::Made { .. } | Answer::MadeInStore { .. } => MADE_ANSWER,
        Answer::Failed(_) => FAILED_ANSWER,
        Answer::DraftRefused(_) => DRAFT_REFUSED_ANSWER,
        Answer::ZipRefused(_) => ZIP_REFUSED_ANSWER,
        Answer::Inspected(_) => INSPECTED_ANSWER,
        Answer::FileChanged { .. } => FILE_CHANGED_ANSWER,
    };
    form.u32(with_memory(kind, worker_memory_bytes.is_some()));
    match answer {
        Answer::Rendered(output) => {
            // Exhaustive, so a field added to a render's output fails to compile here rather
            // than being dropped on the way to the page.
            let RenderOutput {
                sound:
                    StereoSound {
                        left,
                        right,
                        sample_rate,
                    },
                mix_analysis:
                    MixAnalysis {
                        pre_saturator_peak,
                        clipped_frames,
                    },
                channel_meters,
                note_count,
                track_count,
                unsupported_controller_events,
                unsupported_mixer_automation_events,
                skipped_drum_notes,
            } = output;
            form.u32(sample_rate);
            form.count(left.len());
            form.f32(pre_saturator_peak[0]);
            form.f32(pre_saturator_peak[1]);
            form.count(clipped_frames);
            form.count(channel_meters.len());
            let blocks: usize = channel_meters
                .iter()
                .map(|(_, meter)| meter.meter_blocks.len())
                .sum();
            encoded.meter_blocks.reserve_exact(2 * blocks);
            for (channel, meter) in channel_meters {
                let ChannelMeter {
                    pre_sum_peak,
                    clipped_frames,
                    meter_blocks,
                } = meter;
                form.count(channel);
                form.f32(pre_sum_peak[0]);
                form.f32(pre_sum_peak[1]);
                form.count(clipped_frames);
                form.count(meter_blocks.len());
                encoded
                    .meter_blocks
                    .extend(meter_blocks.into_iter().flatten());
            }
            for count in [
                note_count,
                track_count,
                unsupported_controller_events,
                unsupported_mixer_automation_events,
                skipped_drum_notes,
            ] {
                form.count(count);
            }
            encoded.left = left;
            encoded.right = right;
        }
        Answer::Drafted {
            project_text,
            figures,
        } => {
            // Exhaustive, as a render's output is above.
            let DraftFigures {
                beats_per_minute,
                grid,
                note_count,
                quantization_origin_seconds,
                tempo_candidates,
            } = figures;
            form.text(&project_text);
            form.f64(beats_per_minute);
            form.u8(grid);
            form.count(note_count);
            form.f64(quantization_origin_seconds);
            form.count(tempo_candidates.len());
            for TempoCandidate {
                beats_per_minute,
                score,
            } in tempo_candidates
            {
                form.f64(beats_per_minute);
                form.f64(score);
            }
        }
        Answer::DraftRefused(DraftRefusal::TooLong {
            frame_limit,
            sample_rate,
        }) => {
            form.u8(TOO_LONG);
            form.u64(frame_limit);
            form.u32(sample_rate);
        }
        Answer::DraftRefused(DraftRefusal::TextTooLarge { limit_bytes }) => {
            form.u8(TEXT_TOO_LARGE);
            form.u64(limit_bytes);
        }
        Answer::Made { figures, bytes } => {
            write_made_figures(&mut form, figures, bytes.len() as u64);
            encoded.file = bytes;
        }
        Answer::MadeInStore { figures, size } => write_made_figures(&mut form, figures, size),
        Answer::ZipRefused(refusal) => match refusal {
            ZipRefusal::TooLarge { limit_bytes } => {
                form.u8(ZIP_TOO_LARGE);
                form.u64(limit_bytes);
            }
            ZipRefusal::TooManyEntries { limit } => {
                form.u8(ZIP_TOO_MANY_ENTRIES);
                form.u64(limit);
            }
            ZipRefusal::NothingToExport => form.u8(ZIP_NOTHING_TO_EXPORT),
            ZipRefusal::NoRoom => form.u8(ZIP_NO_ROOM),
            ZipRefusal::NoStore => form.u8(ZIP_NO_STORE),
        },
        Answer::Inspected(Inspection {
            name,
            midi_program,
            send_gains,
            crc,
            costs,
        }) => {
            form.text(&name);
            form.u8(u8::from(midi_program.is_some()));
            form.u8(midi_program.unwrap_or_default());
            for send in send_gains {
                form.f32(send);
            }
            form.u32(crc);
            form.u8(costs.channels);
            form.f64(costs.held_tail_seconds);
            form.f64(costs.ring_seconds);
            for fed in costs.feeds_sends {
                form.u8(u8::from(fed));
            }
        }
        Answer::FileChanged { place } => form.count(place),
        Answer::Failed(Failure {
            stage,
            message,
            cancelled,
        }) => {
            form.u8(match stage {
                FailureStage::Resolution => RESOLUTION_STAGE,
                FailureStage::Render => RENDER_STAGE,
            });
            form.text(&message);
            form.u8(u8::from(cancelled));
        }
    }
    if let Some(bytes) = worker_memory_bytes {
        form.u64(bytes);
    }
    encoded.form = form.finish();
    encoded
}

/// A made file's kind, its size, and its figures.
fn write_made_figures(form: &mut Writer, figures: MadeFigures, size: u64) {
    // Exhaustive, as a render's output is above.
    let MadeFigures {
        kind,
        note_count,
        track_count,
        native_only_automation_events,
        unsupported_controller_events,
        unsupported_mixer_automation_events,
        skipped_drum_notes,
    } = figures;
    match kind {
        MadeKind::Wav => form.u8(WAV_FILE),
        MadeKind::Midi => form.u8(MIDI_FILE),
        MadeKind::Zip {
            entries_made,
            entries_skipped,
        } => {
            form.u8(ZIP_FILE);
            form.count(entries_made);
            form.count(entries_skipped);
        }
    }
    form.u64(size);
    for count in [
        note_count,
        track_count,
        native_only_automation_events,
        unsupported_controller_events,
        unsupported_mixer_automation_events,
        skipped_drum_notes,
    ] {
        form.count(count);
    }
}

#[cfg(feature = "gate")]
fn with_memory(kind: u32, carries_memory: bool) -> u32 {
    match (kind, carries_memory) {
        (_, false) => kind,
        (RENDERED_ANSWER, true) => RENDERED_WITH_MEMORY_ANSWER,
        (DRAFTED_ANSWER, true) => DRAFTED_WITH_MEMORY_ANSWER,
        (MADE_ANSWER, true) => MADE_WITH_MEMORY_ANSWER,
        (DRAFT_REFUSED_ANSWER, true) => DRAFT_REFUSED_WITH_MEMORY_ANSWER,
        (ZIP_REFUSED_ANSWER, true) => ZIP_REFUSED_WITH_MEMORY_ANSWER,
        (INSPECTED_ANSWER, true) => INSPECTED_WITH_MEMORY_ANSWER,
        (FILE_CHANGED_ANSWER, true) => FILE_CHANGED_WITH_MEMORY_ANSWER,
        (_, true) => FAILED_WITH_MEMORY_ANSWER,
    }
}

#[cfg(not(feature = "gate"))]
fn with_memory(kind: u32, _carries_memory: bool) -> u32 {
    kind
}

/// The answer a form makes, checked against the lengths of the buffers that came beside it.
pub fn decode_answer(form: &[u8], buffers: AnswerBuffers) -> Result<DecodedAnswer, WireError> {
    let mut reader = Reader::open(form)?;
    let (kind, carries_memory) = match reader.u32()? {
        kind @ (RENDERED_ANSWER | DRAFTED_ANSWER | MADE_ANSWER | FAILED_ANSWER
        | DRAFT_REFUSED_ANSWER | ZIP_REFUSED_ANSWER | INSPECTED_ANSWER
        | FILE_CHANGED_ANSWER) => (kind, false),
        #[cfg(feature = "gate")]
        RENDERED_WITH_MEMORY_ANSWER => (RENDERED_ANSWER, true),
        #[cfg(feature = "gate")]
        DRAFTED_WITH_MEMORY_ANSWER => (DRAFTED_ANSWER, true),
        #[cfg(feature = "gate")]
        FAILED_WITH_MEMORY_ANSWER => (FAILED_ANSWER, true),
        #[cfg(feature = "gate")]
        MADE_WITH_MEMORY_ANSWER => (MADE_ANSWER, true),
        #[cfg(feature = "gate")]
        DRAFT_REFUSED_WITH_MEMORY_ANSWER => (DRAFT_REFUSED_ANSWER, true),
        #[cfg(feature = "gate")]
        ZIP_REFUSED_WITH_MEMORY_ANSWER => (ZIP_REFUSED_ANSWER, true),
        #[cfg(feature = "gate")]
        INSPECTED_WITH_MEMORY_ANSWER => (INSPECTED_ANSWER, true),
        #[cfg(feature = "gate")]
        FILE_CHANGED_WITH_MEMORY_ANSWER => (FILE_CHANGED_ANSWER, true),
        other => return Err(refused(format!("no answer is of kind {other}"))),
    };
    let answer = match kind {
        RENDERED_ANSWER => {
            let sample_rate = reader.u32()?;
            let frames = reader.count()?;
            let pre_saturator_peak = [reader.f32()?, reader.f32()?];
            let clipped_frames = reader.count()?;
            let meter_count = reader.count()?;
            let mut channel_meters = Vec::new();
            for _ in 0..meter_count {
                channel_meters.push(MeterForm {
                    channel: reader.count()?,
                    pre_sum_peak: [reader.f32()?, reader.f32()?],
                    clipped_frames: reader.count()?,
                    block_count: reader.count()?,
                });
            }
            let rendered = RenderedForm {
                sample_rate,
                frames,
                mix_analysis: MixAnalysis {
                    pre_saturator_peak,
                    clipped_frames,
                },
                channel_meters,
                note_count: reader.count()?,
                track_count: reader.count()?,
                unsupported_controller_events: reader.count()?,
                unsupported_mixer_automation_events: reader.count()?,
                skipped_drum_notes: reader.count()?,
            };
            check_rendered_buffers(&rendered, buffers)?;
            AnswerForm::Rendered(rendered)
        }
        DRAFTED_ANSWER => {
            let project_text = reader.text()?;
            let beats_per_minute = reader.f64()?;
            let grid = reader.u8()?;
            let note_count = reader.count()?;
            let quantization_origin_seconds = reader.f64()?;
            let candidate_count = reader.count()?;
            // Each candidate is sixteen bytes of the form: a count the form cannot hold is
            // refused before anything is allocated on its word.
            if candidate_count > reader.remaining() / 16 {
                return Err(refused(format!(
                    "the form names {candidate_count} tempo candidates and holds {} bytes",
                    reader.remaining()
                )));
            }
            let mut tempo_candidates = Vec::with_capacity(candidate_count);
            for _ in 0..candidate_count {
                tempo_candidates.push(TempoCandidate {
                    beats_per_minute: reader.f64()?,
                    score: reader.f64()?,
                });
            }
            AnswerForm::Drafted {
                project_text,
                figures: DraftFigures {
                    beats_per_minute,
                    grid,
                    note_count,
                    quantization_origin_seconds,
                    tempo_candidates,
                },
            }
        }
        DRAFT_REFUSED_ANSWER => AnswerForm::DraftRefused(match reader.u8()? {
            TOO_LONG => DraftRefusal::TooLong {
                frame_limit: reader.u64()?,
                sample_rate: reader.u32()?,
            },
            TEXT_TOO_LARGE => DraftRefusal::TextTooLarge {
                limit_bytes: reader.u64()?,
            },
            other => return Err(refused(format!("no draft is refused for reason {other}"))),
        }),
        ZIP_REFUSED_ANSWER => AnswerForm::ZipRefused(match reader.u8()? {
            ZIP_TOO_LARGE => ZipRefusal::TooLarge {
                limit_bytes: reader.u64()?,
            },
            ZIP_TOO_MANY_ENTRIES => ZipRefusal::TooManyEntries {
                limit: reader.u64()?,
            },
            ZIP_NOTHING_TO_EXPORT => ZipRefusal::NothingToExport,
            ZIP_NO_ROOM => ZipRefusal::NoRoom,
            ZIP_NO_STORE => ZipRefusal::NoStore,
            other => return Err(refused(format!("no zip is refused for reason {other}"))),
        }),
        INSPECTED_ANSWER => {
            let name = reader.text()?;
            let has_program = reader.flag()?;
            let program = reader.u8()?;
            let mut send_gains = [0.0; evil_synth::SEND_COUNT];
            for send in &mut send_gains {
                *send = reader.f32()?;
            }
            AnswerForm::Inspected(Inspection {
                name,
                midi_program: has_program.then_some(program),
                send_gains,
                crc: reader.u32()?,
                costs: SoundCosts {
                    channels: reader.u8()?,
                    held_tail_seconds: reader.f64()?,
                    ring_seconds: reader.f64()?,
                    feeds_sends: {
                        let mut feeds_sends = [false; evil_synth::SEND_COUNT];
                        for fed in &mut feeds_sends {
                            *fed = reader.flag()?;
                        }
                        feeds_sends
                    },
                },
            })
        }
        FILE_CHANGED_ANSWER => AnswerForm::FileChanged {
            place: reader.count()?,
        },
        MADE_ANSWER => {
            let kind = match reader.u8()? {
                WAV_FILE => MadeKind::Wav,
                MIDI_FILE => MadeKind::Midi,
                ZIP_FILE => MadeKind::Zip {
                    entries_made: reader.count()?,
                    entries_skipped: reader.count()?,
                },
                other => return Err(refused(format!("no file made is of kind {other}"))),
            };
            let size = reader.count()?;
            AnswerForm::Made {
                figures: MadeFigures {
                    kind,
                    note_count: reader.count()?,
                    track_count: reader.count()?,
                    native_only_automation_events: reader.count()?,
                    unsupported_controller_events: reader.count()?,
                    unsupported_mixer_automation_events: reader.count()?,
                    skipped_drum_notes: reader.count()?,
                },
                size,
            }
        }
        _ => {
            let stage = match reader.u8()? {
                RESOLUTION_STAGE => FailureStage::Resolution,
                RENDER_STAGE => FailureStage::Render,
                other => return Err(refused(format!("no stage is numbered {other}"))),
            };
            let message = reader.text()?;
            let cancelled = reader.flag()?;
            AnswerForm::Failed(Failure {
                stage,
                message,
                cancelled,
            })
        }
    };
    if kind != RENDERED_ANSWER && buffers != NO_BUFFERS {
        return Err(refused("an answer with no sound was sent buffers"));
    }
    let worker_memory_bytes = if carries_memory {
        Some(reader.u64()?)
    } else {
        None
    };
    reader.finish()?;
    Ok(DecodedAnswer {
        form: answer,
        worker_memory_bytes,
    })
}

const NO_BUFFERS: AnswerBuffers = AnswerBuffers {
    left: 0,
    right: 0,
    meter_blocks: 0,
};

/// Both channels hold the frames the form says, and the meter buffer holds every block the
/// meters say they have, two values a block, and nothing more.
fn check_rendered_buffers(
    rendered: &RenderedForm,
    buffers: AnswerBuffers,
) -> Result<(), WireError> {
    if buffers.left != rendered.frames || buffers.right != rendered.frames {
        return Err(refused(format!(
            "the answer says {} frames and was sent channels of {} and {}",
            rendered.frames, buffers.left, buffers.right
        )));
    }
    let values = rendered
        .channel_meters
        .iter()
        .try_fold(0usize, |total, meter| {
            meter
                .block_count
                .checked_mul(2)
                .and_then(|values| total.checked_add(values))
        })
        .ok_or_else(|| refused("the meters' block counts overflow"))?;
    if values != buffers.meter_blocks {
        return Err(refused(format!(
            "the meters name {values} values and were sent {}",
            buffers.meter_blocks
        )));
    }
    Ok(())
}

/// Builds a form.
struct Writer(Vec<u8>);

impl Writer {
    fn new() -> Self {
        let mut writer = Self(Vec::new());
        writer.u32(VERSION);
        writer
    }

    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn f32(&mut self, value: f32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn f64(&mut self, value: f64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    /// A length or a count, which is a `usize` on either side and travels as 64 bits.
    fn count(&mut self, value: usize) {
        self.u64(value as u64);
    }

    fn optional_u64(&mut self, value: Option<u64>) {
        self.u8(u8::from(value.is_some()));
        self.u64(value.unwrap_or_default());
    }

    fn optional_f64(&mut self, value: Option<f64>) {
        self.u8(u8::from(value.is_some()));
        self.f64(value.unwrap_or_default());
    }

    fn text(&mut self, text: &str) {
        self.count(text.len());
        self.0.extend_from_slice(text.as_bytes());
    }

    fn finish(self) -> Vec<u8> {
        self.0
    }
}

/// Reads a form, refusing at the first thing that is not there.
struct Reader<'form> {
    bytes: &'form [u8],
}

impl<'form> Reader<'form> {
    fn open(bytes: &'form [u8]) -> Result<Self, WireError> {
        let mut reader = Self { bytes };
        let version = reader.u32()?;
        if version != VERSION {
            return Err(refused(format!(
                "the form is of version {version}, not {VERSION}"
            )));
        }
        Ok(reader)
    }

    fn take<const COUNT: usize>(&mut self) -> Result<[u8; COUNT], WireError> {
        let (taken, rest) = self
            .bytes
            .split_first_chunk::<COUNT>()
            .ok_or_else(|| refused("the form ends early"))?;
        self.bytes = rest;
        Ok(*taken)
    }

    fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.take::<1>()?[0])
    }

    /// Sixteen bits, which travel as thirty-two.
    fn u16(&mut self) -> Result<u16, WireError> {
        let value = self.u32()?;
        u16::try_from(value).map_err(|_| refused(format!("{value} is more than sixteen bits")))
    }

    fn u32(&mut self) -> Result<u32, WireError> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    fn u64(&mut self) -> Result<u64, WireError> {
        Ok(u64::from_le_bytes(self.take()?))
    }

    fn f32(&mut self) -> Result<f32, WireError> {
        Ok(f32::from_le_bytes(self.take()?))
    }

    fn f64(&mut self) -> Result<f64, WireError> {
        Ok(f64::from_le_bytes(self.take()?))
    }

    /// How much of the form is left to read.
    fn remaining(&self) -> usize {
        self.bytes.len()
    }

    fn count(&mut self) -> Result<usize, WireError> {
        let value = self.u64()?;
        usize::try_from(value)
            .map_err(|_| refused(format!("{value} is more than this side counts")))
    }

    fn flag(&mut self) -> Result<bool, WireError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(refused(format!("{other} is neither yes nor no"))),
        }
    }

    fn optional_u64(&mut self) -> Result<Option<u64>, WireError> {
        let present = self.flag()?;
        let value = self.u64()?;
        Ok(present.then_some(value))
    }

    fn optional_f64(&mut self) -> Result<Option<f64>, WireError> {
        let present = self.flag()?;
        let value = self.f64()?;
        Ok(present.then_some(value))
    }

    /// Text whose length is checked against what is left of the form before it is copied out.
    fn text(&mut self) -> Result<String, WireError> {
        let length = self.count()?;
        if length > self.bytes.len() {
            return Err(refused(format!(
                "the form names {length} bytes of text and holds {}",
                self.bytes.len()
            )));
        }
        let (text, rest) = self.bytes.split_at(length);
        self.bytes = rest;
        std::str::from_utf8(text)
            .map(str::to_owned)
            .map_err(|_| refused("the form's text is not text"))
    }

    fn finish(self) -> Result<(), WireError> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(refused(format!(
                "the form holds {} bytes past its end",
                self.bytes.len()
            )))
        }
    }
}
