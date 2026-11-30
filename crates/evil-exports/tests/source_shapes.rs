//! The MIDI export took a directory and now takes any set of instrument sources. A caller outside
//! the workspace that passes a directory as a `&Path`, a `&PathBuf` or `Path::new(".")` compiles
//! unchanged, and a set held in memory or the shared trait object passes the same way. This test
//! is the hold on that shape: if it stops compiling, a caller broke.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use evil_project::{Instrument, Note, Project, Track};
use evil_render::{InstrumentSources, MemorySources};

fn project() -> Project {
    let mut project = Project::new("Shapes");
    let lead = project
        .add_instrument(Instrument::synth("Lead", "lead"))
        .unwrap();
    project
        .add_track(Track {
            name: "Lead".to_owned(),
            instrument: lead,
            notes: vec![Note::default()],
            ..Track::default()
        })
        .unwrap();
    project
}

#[test]
fn the_export_takes_a_directory_three_ways_a_memory_set_and_a_shared_trait_object() {
    let project = project();
    let directory = PathBuf::from(".");
    let memory = MemorySources::default();
    let shared: Arc<dyn InstrumentSources + Send + Sync> = memory.shared();
    let expected = evil_exports::export_native_project(&project, directory.as_path())
        .unwrap()
        .data;
    for data in [
        evil_exports::export_native_project(&project, &directory)
            .unwrap()
            .data,
        evil_exports::export_native_project(&project, Path::new("."))
            .unwrap()
            .data,
        evil_exports::export_native_project(&project, &memory)
            .unwrap()
            .data,
        evil_exports::export_native_project(&project, shared.as_ref())
            .unwrap()
            .data,
        evil_exports::export_native_project(&project, &shared)
            .unwrap()
            .data,
    ] {
        assert_eq!(data, expected);
    }
}
