//! Every function that took a directory now takes any set of instrument sources. A caller outside
//! the workspace that passes a directory as a `&Path`, a `&PathBuf` or `Path::new(".")` compiles
//! unchanged, a set held in memory passes the same way, and so does the shared trait object a
//! snapshot keeps. This test is the hold on that shape: if it stops compiling, a caller broke.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use evil_project::{Instrument, Note, Project, Track};
use evil_render::{
    InstrumentSources, MemorySources, RenderCancellation, RenderScope, RenderSnapshot,
};

fn project() -> Project {
    let mut project = Project::new("Shapes");
    let lead = project
        .add_instrument(Instrument::synth("Lead", "lead"))
        .unwrap();
    let drums = project
        .add_instrument(Instrument::drum_kit("Drums", "maxwell"))
        .unwrap();
    for (name, instrument, pitch) in [("Lead", lead, 60), ("Drums", drums, 36)] {
        project
            .add_track(Track {
                name: name.to_owned(),
                instrument,
                notes: vec![Note {
                    pitch,
                    duration_ticks: 60,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
    }
    project
}

macro_rules! call_each_widened_function {
    ($sources:expr) => {{
        let project = project();
        evil_render::load_patch("lead", $sources).unwrap();
        evil_render::load_drum_kit("maxwell", $sources).unwrap();
        evil_render::render_project(&project, $sources).unwrap();
        evil_render::render_project_scoped(&project, $sources, RenderScope::FullMix).unwrap();
        evil_render::render_project_range(&project, $sources, 0, None).unwrap();
        evil_render::render_project_scoped_range(&project, $sources, RenderScope::FullMix, 0, None)
            .unwrap();
    }};
}

macro_rules! call_each_constructor {
    ($sources:expr) => {{
        let snapshots = [
            RenderSnapshot::new(project(), $sources),
            RenderSnapshot::with_scopes(project(), $sources, vec![RenderScope::FullMix]),
            RenderSnapshot::with_range(project(), $sources, 0, None),
            RenderSnapshot::with_scopes_and_range(
                project(),
                $sources,
                vec![RenderScope::FullMix],
                None,
            ),
        ];
        for snapshot in snapshots {
            snapshot.resolve(&RenderCancellation::default()).unwrap();
            evil_render::render_snapshot_range(&snapshot, 0, None, &RenderCancellation::default())
                .unwrap();
        }
    }};
}

#[test]
fn a_directory_passes_as_a_path_a_path_buffer_and_the_current_directory() {
    let directory = PathBuf::from(".");
    call_each_widened_function!(directory.as_path());
    call_each_widened_function!(&directory);
    call_each_widened_function!(Path::new("."));
    call_each_constructor!(directory.clone());
    call_each_constructor!(PathBuf::from("."));
}

#[test]
fn a_memory_set_and_a_shared_trait_object_pass_the_same_way() {
    let memory = MemorySources::default();
    call_each_widened_function!(&memory);
    call_each_constructor!(memory.clone());

    let shared: Arc<dyn InstrumentSources + Send + Sync> = memory.shared();
    call_each_widened_function!(shared.as_ref());
    call_each_widened_function!(&shared);
    call_each_constructor!(shared.clone());
    call_each_constructor!(PathBuf::from(".").shared());
}
