//! What a worker does with a request it has read: a render resolved and rendered exactly as the
//! application's own render job does it on the desktop, a WAV of that render's mix as the desktop
//! writes one, a Standard MIDI File as the desktop exports one, or a recovery draft made exactly as
//! the desktop makes one from a file, within the limits the page names; and a zip of the track
//! stems or the arrangement parts, written to a sink as it is made. It holds nothing between
//! requests.

use evil_project::Project;
use evil_render::{MemorySources, RenderCancellation, RenderSnapshot};

use crate::wire::{
    Answer, DraftFigures, DraftLimits, DraftRefusal, Failure, FailureStage, GivenFile, MadeFigures,
    MadeKind, Request, TempoCandidate,
};

mod zip_batch;

pub use zip_batch::{Concatenating, Sink, SinkError, ZipBreakage, ZipOrder, make_zip};

/// The answer to `request`, a zip's written to `sink`: a zip is made only where it has somewhere
/// to go, and every other request ignores the sink.
pub fn answer_into(request: Request, sink: &mut dyn Sink, breakage: ZipBreakage) -> Answer {
    match request {
        Request::RenderZip {
            project_text,
            files,
            batch,
            modified,
            limit_bytes,
            limit_entries,
            file_name: _,
        } => make_zip(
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
        ),
        other => answer(other),
    }
}

/// The answer to `request`; a zip's, which needs a sink, fails.
pub fn answer(request: Request) -> Answer {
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
        } => render(&project_text, start_tick, end_tick, files)
            .map_or_else(Answer::Failed, Answer::Rendered),
        Request::RenderWav {
            project_text,
            start_tick,
            end_tick,
            files,
        } => render_wav(&project_text, start_tick, end_tick, files).unwrap_or_else(Answer::Failed),
        Request::ExportMidi {
            project_text,
            files,
            ..
        } => export_midi(&project_text, files).unwrap_or_else(Answer::Failed),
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
) -> Result<evil_render::RenderOutput, Failure> {
    let project = Project::from_json(project_text)
        .map_err(|error| failure(FailureStage::Resolution, error))?;
    let snapshot = RenderSnapshot::with_range(project, sources_of(files), start_tick, end_tick);
    // Nothing cancels a render here: the page cancels one by ending the worker.
    let cancellation = RenderCancellation::default();
    snapshot
        .resolve(&cancellation)
        .map_err(|error| failure(FailureStage::Resolution, error))?;
    evil_render::render_snapshot_range(&snapshot, start_tick, end_tick, &cancellation)
        .map_err(|error| failure(FailureStage::Render, error))
}

/// The files given, as the sources a render or an export reads.
fn sources_of(files: Vec<GivenFile>) -> MemorySources {
    let mut sources = MemorySources::default();
    for file in files {
        sources.insert(file.kind, file.reference, file.bytes);
    }
    sources
}

/// The range rendered, and its mix encoded as the desktop's WAV is, the channels let go before
/// the bytes are handed on.
fn render_wav(
    project_text: &str,
    start_tick: u64,
    end_tick: Option<u64>,
    files: Vec<GivenFile>,
) -> Result<Answer, Failure> {
    let output = render(project_text, start_tick, end_tick, files)?;
    let bytes = output
        .sound
        .to_wav_bytes_with_cancellation(&RenderCancellation::default())
        .map_err(|error| failure(FailureStage::Render, error))?;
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
fn export_midi(project_text: &str, files: Vec<GivenFile>) -> Result<Answer, Failure> {
    let project = Project::from_json(project_text)
        .map_err(|error| failure(FailureStage::Resolution, error))?;
    let report = evil_exports::export_native_project(&project, &sources_of(files))
        .map_err(|error| failure(FailureStage::Render, error))?;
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

fn failure(stage: FailureStage, error: impl std::fmt::Display) -> Failure {
    Failure {
        stage,
        message: error.to_string(),
        cancelled: false,
    }
}
