//! What a person on the desktop is told when a pad's audio or a bank cannot be read, word for
//! word. These were written against the path forms before the byte forms existed beside them,
//! and they hold the path forms to the sentences they gave then.

use std::io::Write;

use evil_beats::{DrumKit, DrumPad};

const NOT_FOUND: &str = "No such file or directory (os error 2)";
const BANK_LIMIT_BYTES: u64 = 128 * 1024 * 1024;

#[test]
fn a_missing_pad_sample_is_reported_by_the_operating_system() {
    let directory = tempfile::tempdir().unwrap();
    let wav = directory.path().join("missing.wav");
    assert_eq!(
        DrumPad::read(&wav).unwrap_err().to_string(),
        format!("invalid drum pad: WAV I/O error: {NOT_FOUND}")
    );
    let aiff = directory.path().join("missing.aif");
    assert_eq!(
        DrumPad::read(&aiff).unwrap_err().to_string(),
        format!("invalid drum pad: invalid AIFF audio: {NOT_FOUND}")
    );
}

#[test]
fn a_missing_bank_is_reported_by_the_operating_system() {
    let directory = tempfile::tempdir().unwrap();
    assert_eq!(
        DrumKit::read(directory.path().join("missing.evilkit"))
            .unwrap_err()
            .to_string(),
        format!("invalid drum bank: {NOT_FOUND}")
    );
}

#[test]
fn a_bank_that_is_not_text_says_so() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("binary.evilkit");
    std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(
        DrumKit::read(&path).unwrap_err().to_string(),
        "invalid drum bank: stream did not contain valid UTF-8"
    );
}

#[test]
fn a_bank_one_byte_over_the_limit_is_refused_and_one_that_is_also_not_text_says_it_is_not_text() {
    let directory = tempfile::tempdir().unwrap();
    // Zero bytes are text, so a sparse file of them is an over-long bank that is otherwise valid.
    let long_text = directory.path().join("long.evilkit");
    std::fs::File::create(&long_text)
        .unwrap()
        .set_len(BANK_LIMIT_BYTES + 1)
        .unwrap();
    assert_eq!(
        DrumKit::read(&long_text).unwrap_err().to_string(),
        "invalid drum bank: bank exceeds 128 MiB"
    );

    let long_binary = directory.path().join("long-binary.evilkit");
    {
        let mut file = std::fs::File::create(&long_binary).unwrap();
        file.write_all(&[0xff]).unwrap();
        file.set_len(BANK_LIMIT_BYTES + 1).unwrap();
    }
    assert_eq!(
        DrumKit::read(&long_binary).unwrap_err().to_string(),
        "invalid drum bank: stream did not contain valid UTF-8"
    );
}
