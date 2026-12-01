//! What a worker does with a request it has read: a render resolved and rendered exactly as the
//! application's own render job does it on the desktop, or a recovery draft made exactly as the
//! desktop makes one from a file. It holds nothing between requests.

use evil_project::Project;
use evil_render::{MemorySources, RenderCancellation, RenderSnapshot};

use crate::wire::{Answer, Failure, FailureStage, GivenFile, Request};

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
    let mut sources = MemorySources::default();
    for file in files {
        sources.insert(file.kind, file.reference, file.bytes);
    }
    let snapshot = RenderSnapshot::with_range(project, sources, start_tick, end_tick);
    // Nothing cancels a render here: the page cancels one by ending the worker.
    let cancellation = RenderCancellation::default();
    snapshot
        .resolve(&cancellation)
        .map_err(|error| failure(FailureStage::Resolution, error))?;
    evil_render::render_snapshot_range(&snapshot, start_tick, end_tick, &cancellation)
        .map_err(|error| failure(FailureStage::Render, error))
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
