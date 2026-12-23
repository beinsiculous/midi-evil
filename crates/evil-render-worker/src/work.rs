//! What a worker does with a request it has read: a render resolved and rendered exactly as the
//! application's own render job does it on the desktop, a WAV of that render's mix as the desktop
//! writes one, a Standard MIDI File as the desktop exports one, or a recovery draft made exactly as
//! the desktop makes one from a file, within the limits the page names; a zip of the track
//! stems or the arrangement parts, written to a sink as it is made; and a picked patch or kit
//! inspected as a render's loader would read it. It holds nothing between requests. A given file
//! is checked against the CRC-32 its inspection counted before anything parses it.

use std::sync::Arc;

use evil_project::Project;
use evil_render::{
    MemorySources, RenderCancellation, RenderProgress, RenderSnapshot, SoundCosts, SourceKind,
};

use crate::wire::{
    Answer, DraftFigures, DraftLimits, DraftRefusal, Failure, FailureStage, GivenFile, Inspection,
    MadeFigures, MadeKind, Request, TempoCandidate,
};

/// The most bytes of a name an inspection answers with: more than any list shows whole. A sound
/// whose name is longer is refused, so what the page is told stays small whatever the file holds.
pub const INSPECTED_NAME_LIMIT_BYTES: usize = 256;

/// The most bytes of a loader's refusal an inspection answers with, cut on a character's boundary.
pub const INSPECTION_REFUSAL_LIMIT_BYTES: usize = 1024;

/// What an inspection says of a sound whose name is longer than `INSPECTED_NAME_LIMIT_BYTES`.
pub const NAME_TOO_LONG: &str = "its name is longer than the browser lists";

mod zip_batch;

pub use zip_batch::{
    Concatenating, Sink, SinkError, ZipBreakage, ZipOrder, make_zip, make_zip_reporting,
};

/// The answer to `request`, a zip's written to `sink`: a zip is made only where it has somewhere
/// to go, and every other request ignores the sink.
pub fn answer_into(request: Request, sink: &mut dyn Sink, breakage: ZipBreakage) -> Answer {
    answer_into_reporting(request, sink, breakage, &mut |_| {})
}

/// As `answer_into`, telling `report` how far it has got: a zip counts its entries, not tracks.
pub fn answer_into_reporting(
    request: Request,
    sink: &mut dyn Sink,
    breakage: ZipBreakage,
    report: &mut dyn FnMut(RenderProgress),
) -> Answer {
    match request {
        Request::RenderZip {
            project_text,
            files,
            batch,
            modified,
            limit_bytes,
            limit_entries,
            file_name: _,
        } => make_zip_reporting(
            ZipOrder {
                project_text,
                files,
                batch,
                modified,
                limit_bytes,
                limit_entries,
            },
            sink,
            breakage,
            report,
        ),
        other => answer_reporting(other, report),
    }
}

/// The answer to `request`; a zip's, which needs a sink, fails.
pub fn answer(request: Request) -> Answer {
    answer_reporting(request, &mut |_| {})
}

/// As `answer`, telling `report` how far a render to play or a WAV has got; no other request reports.
pub fn answer_reporting(request: Request, report: &mut dyn FnMut(RenderProgress)) -> Answer {
    match request {
        Request::RenderZip { .. } => Answer::Failed(failure(
            FailureStage::Resolution,
            "a zip is made only into a file of the browser's storage",
        )),
        Request::Render {
            project_text,
            start_tick,
            end_tick,
            files,
        } => render(&project_text, start_tick, end_tick, files, report)
            .map_or_else(Answer::from, Answer::Rendered),
        Request::RenderWav {
            project_text,
            start_tick,
            end_tick,
            files,
        } => render_wav(&project_text, start_tick, end_tick, files, report)
            .unwrap_or_else(Answer::from),
        Request::ExportMidi {
            project_text,
            files,
            ..
        } => export_midi(&project_text, files).unwrap_or_else(Answer::from),
        Request::Inspect {
            kind,
            file_name,
            bytes,
        } => inspect(kind, &file_name, bytes),
        Request::Draft {
            file_name,
            recording,
            beats_per_minute,
            grid,
            limits,
        } => draft(&file_name, recording, beats_per_minute, grid, limits)
            .unwrap_or_else(Answer::Failed),
        #[cfg(feature = "gate")]
        Request::Gate(request) => crate::gate::answer(request),
    }
}

/// Resolves the instruments the range plays from the files given, then renders the range. A file
/// the project names that was not given fails here only if a track that sounds in the range
/// needs it, in the words the desktop would use.
fn render(
    project_text: &str,
    start_tick: u64,
    end_tick: Option<u64>,
    files: Vec<GivenFile>,
    report: &mut dyn FnMut(RenderProgress),
) -> Result<evil_render::RenderOutput, Unmade> {
    let project = Project::from_json(project_text)
        .map_err(|error| failed(FailureStage::Resolution, error))?;
    let sources = sources_of(files).map_err(Unmade::FileChanged)?;
    let snapshot = RenderSnapshot::with_range(project, sources, start_tick, end_tick);
    // Nothing cancels a render here: the page cancels one by ending the worker.
    let cancellation = RenderCancellation::default();
    snapshot
        .resolve(&cancellation)
        .map_err(|error| failed(FailureStage::Resolution, error))?;
    evil_render::render_snapshot_range_reporting(
        &snapshot,
        start_tick,
        end_tick,
        &cancellation,
        report,
    )
    .map_err(|error| failed(FailureStage::Render, error))
}

/// The gate's negative control that parses a given file without comparing its CRC-32.
#[cfg(feature = "gate")]
static CRC_UNCOMPARED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Has the next requests' given files parsed without their CRC-32 compared, or compared again.
#[cfg(feature = "gate")]
pub fn leave_crc_uncompared(uncompared: bool) {
    CRC_UNCOMPARED.store(uncompared, std::sync::atomic::Ordering::Relaxed);
}

fn crc_compared() -> bool {
    #[cfg(feature = "gate")]
    return !CRC_UNCOMPARED.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(feature = "gate"))]
    true
}

/// The gate's negative control that answers a patch's tail as its stored envelope's release alone.
#[cfg(feature = "gate")]
static TAIL_FROM_THE_STORED_ENVELOPE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Has the next inspections answer a patch's tail as its stored envelope's release alone, without
/// its performance routes and its delay, or as `Patch::tail_seconds` finds it again.
#[cfg(feature = "gate")]
pub fn answer_tails_from_the_stored_envelope(stored_alone: bool) {
    TAIL_FROM_THE_STORED_ENVELOPE.store(stored_alone, std::sync::atomic::Ordering::Relaxed);
}

/// A patch's costs as an inspection answers them.
fn inspected_costs(patch: &evil_synth::Patch) -> SoundCosts {
    let costs = SoundCosts::of_patch(patch);
    #[cfg(feature = "gate")]
    if TAIL_FROM_THE_STORED_ENVELOPE.load(std::sync::atomic::Ordering::Relaxed) {
        return SoundCosts {
            held_tail_seconds: f64::from(patch.envelope.release_seconds),
            ring_seconds: 0.0,
            ..costs
        };
    }
    costs
}

/// The files given, as the sources a render or an export reads, each file's bytes held once
/// under every reference it serves; or the place of the first file whose bytes' CRC-32 is not
/// the one its inspection counted, found before anything is parsed.
fn sources_of(files: Vec<GivenFile>) -> Result<MemorySources, usize> {
    let mut sources = MemorySources::default();
    for (place, file) in files.into_iter().enumerate() {
        if crc_compared() && crate::crc::crc32(&file.bytes) != file.crc {
            return Err(place);
        }
        let bytes: Arc<[u8]> = file.bytes.into();
        for reference in file.references {
            sources.insert(file.kind, reference, Arc::clone(&bytes));
        }
    }
    Ok(sources)
}

/// What a picked file is, read as a render's loader reads it: its name and, for a patch, what
/// assigning it copies, with the CRC-32 of its bytes and what its sound costs; or the loader's
/// refusal in its own words, cut at `INSPECTION_REFUSAL_LIMIT_BYTES`. The bytes are let go before
/// the name is answered.
fn inspect(kind: SourceKind, file_name: &str, bytes: Vec<u8>) -> Answer {
    // The loaders read through the sources, so the file is given under its own name, which their
    // refusals quote; a name that would be read as a built-in sound's is given as no file's.
    let crc = crate::crc::crc32(&bytes);
    let mut sources = MemorySources::default();
    let reference = if evil_render::is_built_in(kind, file_name) {
        match kind {
            SourceKind::Patch => "picked.json",
            SourceKind::Kit => "picked.evilkit",
        }
    } else {
        file_name
    };
    sources.insert(kind, reference, bytes);
    let loaded = match kind {
        SourceKind::Patch => evil_render::load_patch(reference, &sources).map(|patch| {
            let costs = inspected_costs(&patch);
            (patch.name, patch.midi_program, patch.send_gains, costs)
        }),
        SourceKind::Kit => evil_render::load_drum_kit(reference, &sources).map(|kit| {
            let costs = SoundCosts::of_kit(&kit);
            (kit.name, None, [0.0; evil_synth::SEND_COUNT], costs)
        }),
    };
    drop(sources);
    match loaded {
        Ok((name, ..)) if name.len() > INSPECTED_NAME_LIMIT_BYTES => {
            Answer::Failed(failure(FailureStage::Resolution, NAME_TOO_LONG))
        }
        Ok((name, midi_program, send_gains, costs)) => Answer::Inspected(Inspection {
            name,
            midi_program,
            send_gains,
            crc,
            costs,
        }),
        Err(error) => {
            let mut message = error.to_string();
            let mut end = message.len().min(INSPECTION_REFUSAL_LIMIT_BYTES);
            while !message.is_char_boundary(end) {
                end -= 1;
            }
            message.truncate(end);
            Answer::Failed(failure(FailureStage::Resolution, message))
        }
    }
}

/// The range rendered, and its mix encoded as the desktop's WAV is, the channels let go before
/// the bytes are handed on.
fn render_wav(
    project_text: &str,
    start_tick: u64,
    end_tick: Option<u64>,
    files: Vec<GivenFile>,
    report: &mut dyn FnMut(RenderProgress),
) -> Result<Answer, Unmade> {
    let output = render(project_text, start_tick, end_tick, files, report)?;
    let bytes = output
        .sound
        .to_wav_bytes_with_cancellation(&RenderCancellation::default())
        .map_err(|error| failed(FailureStage::Render, error))?;
    Ok(Answer::Made {
        figures: MadeFigures {
            kind: MadeKind::Wav,
            note_count: output.note_count,
            track_count: output.track_count,
            native_only_automation_events: 0,
            unsupported_controller_events: output.unsupported_controller_events,
            unsupported_mixer_automation_events: output.unsupported_mixer_automation_events,
            skipped_drum_notes: output.skipped_drum_notes,
        },
        bytes,
    })
}

/// The project's Standard MIDI File, as the desktop's Export MIDI makes it, over the files given.
/// A failure is the export's, in its own words.
fn export_midi(project_text: &str, files: Vec<GivenFile>) -> Result<Answer, Unmade> {
    let project = Project::from_json(project_text)
        .map_err(|error| failed(FailureStage::Resolution, error))?;
    let sources = sources_of(files).map_err(Unmade::FileChanged)?;
    let report = evil_exports::export_native_project(&project, &sources)
        .map_err(|error| failed(FailureStage::Render, error))?;
    Ok(Answer::Made {
        figures: MadeFigures {
            kind: MadeKind::Midi,
            note_count: report.note_count,
            track_count: report.track_count,
            native_only_automation_events: report.native_only_mixer_automation_events,
            unsupported_controller_events: 0,
            unsupported_mixer_automation_events: 0,
            skipped_drum_notes: 0,
        },
        bytes: report.data,
    })
}

/// A draft of the recording, refused before a sample is decoded when its header names more frames
/// than the limit, since the decoding makes one `f32` a frame whatever the file's width; and
/// refused once made when its project's text is more than its limit. A header the reader cannot
/// read is left to the decoder, which refuses it in its own words. The recording is let go before
/// the text is made.
fn draft(
    file_name: &str,
    recording: Vec<u8>,
    beats_per_minute: Option<f64>,
    grid: u8,
    limits: DraftLimits,
) -> Result<Answer, Failure> {
    if let Ok(reader) = hound::WavReader::new(recording.as_slice()) {
        let frames = u64::from(reader.duration());
        if frames > limits.frames {
            return Ok(Answer::DraftRefused(DraftRefusal::TooLong {
                frame_limit: limits.frames,
                sample_rate: reader.spec().sample_rate,
            }));
        }
    }
    let draft = evil_imports::draft_from_bytes(file_name, &recording, beats_per_minute, grid)
        .map_err(|error| failure(FailureStage::Render, error))?;
    drop(recording);
    let evil_imports::RecoveryDraft {
        project,
        bpm,
        grid,
        quantization_origin_seconds,
        note_count,
        tempo_candidates,
        ..
    } = draft;
    let project_text = project
        .to_json_pretty()
        .map_err(|error| failure(FailureStage::Render, error))?;
    if project_text.len() as u64 > limits.text_bytes {
        return Ok(Answer::DraftRefused(DraftRefusal::TextTooLarge {
            limit_bytes: limits.text_bytes,
        }));
    }
    Ok(Answer::Drafted {
        project_text,
        figures: DraftFigures {
            beats_per_minute: bpm,
            grid,
            note_count,
            quantization_origin_seconds,
            tempo_candidates: tempo_candidates
                .into_iter()
                .map(|candidate| TempoCandidate {
                    beats_per_minute: candidate.bpm,
                    score: candidate.score,
                })
                .collect(),
        },
    })
}

/// The answer of a failure.
/// Why a request's work ended without what it was to make: a failure in its own words, or the
/// place of a given file whose bytes are not what was inspected.
enum Unmade {
    Failed(Failure),
    FileChanged(usize),
}

impl From<Unmade> for Answer {
    fn from(unmade: Unmade) -> Self {
        match unmade {
            Unmade::Failed(failure) => Answer::Failed(failure),
            Unmade::FileChanged(place) => Answer::FileChanged { place },
        }
    }
}

fn failed(stage: FailureStage, error: impl std::fmt::Display) -> Unmade {
    Unmade::Failed(failure(stage, error))
}

fn failure(stage: FailureStage, error: impl std::fmt::Display) -> Failure {
    Failure {
        stage,
        message: error.to_string(),
        cancelled: false,
    }
}
