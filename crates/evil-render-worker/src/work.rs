//! What a worker does with a request it has read: a render resolved and rendered exactly as the
//! application's own render job does it on the desktop, a WAV of that render's mix as the desktop
//! writes one, a Standard MIDI File as the desktop exports one, or a recovery draft made exactly as
//! the desktop makes one from a file. It holds nothing between requests.

use evil_project::Project;
use evil_render::{MemorySources, RenderCancellation, RenderSnapshot};

use crate::wire::{Answer, Failure, FailureStage, GivenFile, MadeFigures, MadeKind, Request};

/// The answer to `request`.
pub fn answer(request: Request) -> Answer {
    match request {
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
        } => draft(&file_name, &recording, beats_per_minute, grid)
            .map_or_else(Answer::Failed, |json| Answer::Drafted { json }),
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

fn draft(
    file_name: &str,
    recording: &[u8],
    beats_per_minute: Option<f64>,
    grid: u8,
) -> Result<String, Failure> {
    let draft = evil_imports::draft_from_bytes(file_name, recording, beats_per_minute, grid)
        .map_err(|error| failure(FailureStage::Render, error))?;
    serde_json::to_string_pretty(&draft).map_err(|error| failure(FailureStage::Render, error))
}

fn failure(stage: FailureStage, error: impl std::fmt::Display) -> Failure {
    Failure {
        stage,
        message: error.to_string(),
        cancelled: false,
    }
}
