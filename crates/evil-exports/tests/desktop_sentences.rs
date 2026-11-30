//! What a person on the desktop is told when a project's MIDI export cannot read a patch the
//! project names, word for word. Written against the directory-joining export before the resolver
//! existed, it holds the desktop to the sentence it gave then.

use evil_project::{Instrument, Note, Project, Track};

const NOT_FOUND: &str = "No such file or directory (os error 2)";

#[test]
fn the_midi_export_reports_a_missing_patch_by_its_joined_path() {
    let directory = tempfile::tempdir().unwrap();
    let mut project = Project::new("Sentences");
    let instrument = project
        .add_instrument(Instrument::synth("Lead", "missing.json"))
        .unwrap();
    project
        .add_track(Track {
            name: "Lead".to_owned(),
            instrument,
            notes: vec![Note::default()],
            ..Track::default()
        })
        .unwrap();
    assert_eq!(
        evil_exports::export_native_project(&project, directory.path())
            .unwrap_err()
            .to_string(),
        format!(
            "could not read synth patch {}: {NOT_FOUND}",
            directory.path().join("missing.json").display()
        )
    );
}
