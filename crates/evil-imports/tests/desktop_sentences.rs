//! What a person on the desktop is told when the recording a recovery draft reads is missing,
//! word for word. These were written against the path forms before the byte forms existed beside
//! them, and they hold the path forms to the sentences they gave then.

const NOT_FOUND: &str = "No such file or directory (os error 2)";

#[test]
fn a_missing_recording_is_reported_by_the_operating_system() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("missing.wav");
    let output = directory.path().join("draft.evil");
    assert_eq!(
        evil_imports::read_wav(&source).unwrap_err().to_string(),
        NOT_FOUND
    );
    assert_eq!(
        evil_imports::analyze_file(&source).unwrap_err().to_string(),
        NOT_FOUND
    );
    assert_eq!(
        evil_imports::create_draft(&source, &output, Some(120.0), 16)
            .unwrap_err()
            .to_string(),
        NOT_FOUND
    );
    assert!(!output.exists());
}
