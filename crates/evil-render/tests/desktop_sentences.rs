//! What a person on the desktop is told when a project's patch or bank cannot be read, word for
//! word, from the loaders and from a render. These were written against the directory-joining
//! loaders before the resolver existed, and they hold the desktop to the sentences it gave then.

use std::io::Write;

use evil_project::{Instrument, Note, Project, Track};

const NOT_FOUND: &str = "No such file or directory (os error 2)";
const NOT_TEXT: &str = "stream did not contain valid UTF-8";
const BANK_LIMIT_BYTES: u64 = 128 * 1024 * 1024;

fn project_sounding(instrument: Instrument) -> Project {
    let mut project = Project::new("Sentences");
    let instrument = project.add_instrument(instrument).unwrap();
    project
        .add_track(Track {
            name: "Sounding".to_owned(),
            instrument,
            notes: vec![Note {
                pitch: 36,
                ..Note::default()
            }],
            ..Track::default()
        })
        .unwrap();
    project
}

#[test]
fn a_missing_patch_names_the_joined_path() {
    let directory = tempfile::tempdir().unwrap();
    let joined = directory.path().join("missing.json");
    let expected = format!(
        "could not read synth patch {}: {NOT_FOUND}",
        joined.display()
    );
    assert_eq!(
        evil_render::load_patch("missing.json", directory.path())
            .unwrap_err()
            .to_string(),
        expected
    );
    let project = project_sounding(Instrument::synth("Lead", "missing.json"));
    assert_eq!(
        evil_render::render_project(&project, directory.path())
            .err()
            .unwrap()
            .to_string(),
        format!("could not resolve instrument source missing.json: {expected}")
    );
}

#[test]
fn a_missing_bank_is_reported_by_the_operating_system() {
    let directory = tempfile::tempdir().unwrap();
    let expected = format!("invalid drum bank: {NOT_FOUND}");
    assert_eq!(
        evil_render::load_drum_kit("missing.evilkit", directory.path())
            .unwrap_err()
            .to_string(),
        expected
    );
    let project = project_sounding(Instrument::drum_kit("Drums", "missing.evilkit"));
    assert_eq!(
        evil_render::render_project(&project, directory.path())
            .err()
            .unwrap()
            .to_string(),
        format!("could not resolve instrument source missing.evilkit: {expected}")
    );
}

#[test]
fn a_patch_and_a_bank_that_are_not_text_say_so() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("binary.json"), [0xff, 0xfe]).unwrap();
    std::fs::write(directory.path().join("binary.evilkit"), [0xff, 0xfe]).unwrap();
    assert_eq!(
        evil_render::load_patch("binary.json", directory.path())
            .unwrap_err()
            .to_string(),
        format!(
            "could not read synth patch {}: {NOT_TEXT}",
            directory.path().join("binary.json").display()
        )
    );
    assert_eq!(
        evil_render::load_drum_kit("binary.evilkit", directory.path())
            .unwrap_err()
            .to_string(),
        format!("invalid drum bank: {NOT_TEXT}")
    );
}

#[test]
fn a_bank_over_the_limit_is_refused_and_one_that_is_also_not_text_says_it_is_not_text() {
    let directory = tempfile::tempdir().unwrap();
    // Zero bytes are text, so a sparse file of them is an over-long bank that is otherwise valid.
    std::fs::File::create(directory.path().join("long.evilkit"))
        .unwrap()
        .set_len(BANK_LIMIT_BYTES + 1)
        .unwrap();
    assert_eq!(
        evil_render::load_drum_kit("long.evilkit", directory.path())
            .unwrap_err()
            .to_string(),
        "invalid drum bank: bank exceeds 128 MiB"
    );
    {
        let mut file = std::fs::File::create(directory.path().join("long-binary.evilkit")).unwrap();
        file.write_all(&[0xff]).unwrap();
        file.set_len(BANK_LIMIT_BYTES + 1).unwrap();
    }
    assert_eq!(
        evil_render::load_drum_kit("long-binary.evilkit", directory.path())
            .unwrap_err()
            .to_string(),
        format!("invalid drum bank: {NOT_TEXT}")
    );
}
