//! The desktop's side of the fixtures `wasm-tests/` runs in wasm: the same project, recording and
//! MIDI file, through the same byte forms, give what is recorded in `wasm-tests/fixtures/expected/`
//! — the project's saved text included, which the browser writes for a save,
//! so the two targets are compared through those files. The render is held by the same rule the
//! wasm tests use, compiled in from their crate.

use std::path::{Path, PathBuf};

use evil_project::Project;
use evil_render::{MemorySources, SourceKind};

#[path = "../../../wasm-tests/src/recorded_render.rs"]
mod recorded_render;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../wasm-tests/fixtures")
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(fixtures().join(name)).unwrap()
}

fn memory_sources() -> MemorySources {
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "lead.json", fixture("lead.json"));
    sources.insert(SourceKind::Kit, "drums.evilkit", fixture("drums.evilkit"));
    sources
}

#[test]
fn the_fixture_renders_alike_from_its_directory_and_from_memory_to_the_recorded_bytes() {
    let project = Project::from_json(&String::from_utf8(fixture("song.evil")).unwrap()).unwrap();
    let from_directory = evil_render::render_project(&project, &fixtures()).unwrap();
    let from_memory = evil_render::render_project(&project, &memory_sources()).unwrap();
    assert_eq!(from_directory.sound.left, from_memory.sound.left);
    assert_eq!(from_directory.sound.right, from_memory.sound.right);
    let wav = from_memory.sound.to_wav_bytes().unwrap();
    recorded_render::assert_matches_the_recorded_render(&wav, &fixture("expected/song-render.wav"));
}

#[test]
fn the_fixture_project_saves_to_the_recorded_bytes() {
    let project = Project::from_json(&String::from_utf8(fixture("song.evil")).unwrap()).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("song.evil");
    project.save(&path).unwrap();
    assert_eq!(
        std::fs::read(&path).unwrap(),
        fixture("expected/song-saved.evil")
    );
}

#[test]
fn the_fixture_recording_drafts_to_the_recorded_json() {
    let draft = evil_imports::draft_from_bytes("pulse.wav", &fixture("pulse.wav"), Some(120.0), 16)
        .unwrap();
    assert_eq!(
        serde_json::to_string_pretty(&draft).unwrap() + "\n",
        String::from_utf8(fixture("expected/pulse-draft.json")).unwrap()
    );
}

#[test]
fn the_public_domain_midi_exports_to_the_recorded_bytes() {
    let bach = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/public-domain/bach-invention-02/bach-invention-02.mid"),
    )
    .unwrap();
    let performance = evil_imports::import_midi(&bach).unwrap();
    let project = Project::from_performance("Bach", &performance).unwrap();
    let report = evil_exports::export_native_project(&project, &MemorySources::default()).unwrap();
    assert_eq!(report.data, fixture("expected/bach-export.mid"));
}
