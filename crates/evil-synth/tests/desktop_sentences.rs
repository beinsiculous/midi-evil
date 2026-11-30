//! What a person on the desktop is told when an audio file cannot be read or written, word for
//! word. These were written against the path forms before the byte forms existed beside them,
//! and they hold the path forms to the sentences they gave then.

use evil_synth::{RenderCancellation, RenderedSound, SampleOscillator, StereoSound};

const NOT_FOUND: &str = "No such file or directory (os error 2)";

#[test]
fn a_missing_wav_is_reported_by_the_operating_system() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing.wav");
    assert_eq!(
        evil_synth::read_wav(&path).unwrap_err().to_string(),
        format!("WAV I/O error: {NOT_FOUND}")
    );
    assert_eq!(
        evil_synth::read_audio(&path).unwrap_err().to_string(),
        format!("WAV I/O error: {NOT_FOUND}")
    );
    assert_eq!(
        SampleOscillator::read(&path).unwrap_err().to_string(),
        format!("WAV I/O error: {NOT_FOUND}")
    );
}

#[test]
fn a_missing_aiff_is_reported_by_the_operating_system() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing.aiff");
    assert_eq!(
        evil_synth::read_aiff(&path).unwrap_err().to_string(),
        format!("invalid AIFF audio: {NOT_FOUND}")
    );
    assert_eq!(
        SampleOscillator::read(&path).unwrap_err().to_string(),
        format!("invalid AIFF audio: {NOT_FOUND}")
    );
}

#[test]
fn a_render_written_into_a_directory_that_is_not_there_is_reported_by_the_operating_system() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("not-there/render.wav");
    let expected = format!("WAV I/O error: {NOT_FOUND}");
    let stereo = StereoSound {
        left: vec![0.5],
        right: vec![-0.5],
        sample_rate: 48_000,
    };
    assert_eq!(stereo.write_wav(&path).unwrap_err().to_string(), expected);
    assert_eq!(
        stereo
            .write_wav_with_cancellation(&path, &RenderCancellation::default())
            .unwrap_err()
            .to_string(),
        expected
    );
    let mono = RenderedSound {
        samples: vec![0.5],
        sample_rate: 48_000,
    };
    assert_eq!(mono.write_wav(&path).unwrap_err().to_string(), expected);
    assert_eq!(
        mono.write_wav_with_cancellation(&path, &RenderCancellation::default())
            .unwrap_err()
            .to_string(),
        expected
    );
}
