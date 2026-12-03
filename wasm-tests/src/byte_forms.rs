//! The shared crates in wasm, with every input brought in as bytes and every output given as
//! bytes: what a browser will hand them and take from them.
//!
//! The fixtures were made on the desktop by the same crates: `song.evil` names a patch file
//! (`lead.json`, the factory "lead" saved as a file) and a kit file (`drums.evilkit`, two short
//! pads); `pulse.wav` is a click every half second at 120 BPM, each landing well inside its
//! sixteenth-note step; `expected/` holds what the desktop gives for the render, the draft, the
//! MIDI export and the project's save, and the workspace's own tests hold the desktop to those
//! files.

use evil_project::Project;
use evil_render::{MemorySources, SourceKind};
use sha2::{Digest, Sha256};
use wasm_bindgen_test::{console_log, wasm_bindgen_test};

const SONG: &str = include_str!("../fixtures/song.evil");
const LEAD: &[u8] = include_bytes!("../fixtures/lead.json");
const DRUMS: &[u8] = include_bytes!("../fixtures/drums.evilkit");
const PULSE: &[u8] = include_bytes!("../fixtures/pulse.wav");
const PULSE_DRAFT: &str = include_str!("../fixtures/expected/pulse-draft.json");
const BACH: &[u8] =
    include_bytes!("../../examples/public-domain/bach-invention-02/bach-invention-02.mid");
const BACH_EXPORT: &[u8] = include_bytes!("../fixtures/expected/bach-export.mid");
const SONG_RENDER: &[u8] = include_bytes!("../fixtures/expected/song-render.wav");
const SONG_SAVED: &str = include_str!("../fixtures/expected/song-saved.evil");

/// The SHA-256 of the fixture's render on this target, and the compiler that recorded it.
const RECORDED_RUSTC: &str = "rustc 1.94.0 (4a4ef493e 2026-03-02)";
const RECORDED_RENDER_SHA256: &str =
    "95fb8493610d9a06d31ba822025b8cee3c9aa3602b9bbd5d068613eb9fba2e90";
const RUSTC: &str = env!("WASM_TESTS_RUSTC_VERSION");

fn sources() -> MemorySources {
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "lead.json", LEAD);
    sources.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    sources
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[wasm_bindgen_test]
fn the_fixture_renders_from_memory_within_a_step_of_the_desktop_and_to_this_targets_bytes() {
    let project = Project::from_json(SONG).unwrap();
    let rendered = evil_render::render_project(&project, &sources()).unwrap();
    let wav = rendered.sound.to_wav_bytes().unwrap();
    crate::recorded_render::assert_matches_the_recorded_render(&wav, SONG_RENDER);
    let hash = hexadecimal(&Sha256::digest(&wav));
    if RUSTC == RECORDED_RUSTC {
        assert_eq!(
            hash, RECORDED_RENDER_SHA256,
            "the render changed under {RUSTC}"
        );
    } else {
        // Another compiler's standard library may round its mathematics differently; the
        // script repeats this line at its end rather than failing on it.
        console_log!(
            "render hash not checked: {RECORDED_RUSTC} recorded {RECORDED_RENDER_SHA256}; {RUSTC} gives {hash}"
        );
    }
}

#[wasm_bindgen_test]
fn the_fixture_saves_to_the_text_the_desktop_writes() {
    let project = Project::from_json(SONG).unwrap();
    assert_eq!(project.to_json_pretty().unwrap(), SONG_SAVED);
}

#[wasm_bindgen_test]
fn a_reference_the_set_does_not_hold_is_named_as_not_given() {
    let project = Project::from_json(SONG).unwrap();
    let mut without_patch = MemorySources::default();
    without_patch.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    let error = evil_render::render_project(&project, &without_patch)
        .err()
        .unwrap();
    assert_eq!(
        error.to_string(),
        "could not resolve instrument source lead.json: lead.json is not among the files given"
    );
}

#[wasm_bindgen_test]
fn a_recording_drafts_to_the_json_the_desktop_gives() {
    let draft = evil_imports::draft_from_bytes("pulse.wav", PULSE, Some(120.0), 16).unwrap();
    assert_eq!(
        serde_json::to_string_pretty(&draft).unwrap() + "\n",
        PULSE_DRAFT
    );
}

#[wasm_bindgen_test]
fn midi_in_and_midi_out_give_the_desktops_bytes() {
    let performance = evil_imports::import_midi(BACH).unwrap();
    let project = Project::from_performance("Bach", &performance).unwrap();
    let report = evil_exports::export_native_project(&project, &MemorySources::default()).unwrap();
    assert_eq!(report.data, BACH_EXPORT);
}
