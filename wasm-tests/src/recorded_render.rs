//! The one rule both targets hold their render of the fixture to: the desktop's render, recorded
//! as `fixtures/expected/song-render.wav`. This file is compiled into the wasm tests here and into
//! the desktop's own test, `crates/evil-exports/tests/fixture_parity.rs`, by path, since the two
//! crates share no code.

/// The bytes of a 16-bit PCM WAV before its first sample, as hound writes it.
const WAV_HEADER_BYTES: usize = 44;

/// Holds `rendered` to `recorded`: the same length and header, and every 16-bit sample within one
/// least significant bit. A target takes its floating-point functions from its own mathematics
/// library, and wasm's rounds a few samples of the fixture one step apart from the desktop's.
pub fn assert_matches_the_recorded_render(rendered: &[u8], recorded: &[u8]) {
    assert_eq!(rendered.len(), recorded.len(), "the WAV's length");
    assert_eq!(
        rendered[..WAV_HEADER_BYTES],
        recorded[..WAV_HEADER_BYTES],
        "the WAV's header"
    );
    let samples = |bytes: &[u8]| -> Vec<i16> {
        bytes[WAV_HEADER_BYTES..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect()
    };
    for (index, (sample, recorded_sample)) in samples(rendered)
        .into_iter()
        .zip(samples(recorded))
        .enumerate()
    {
        assert!(
            (i32::from(sample) - i32::from(recorded_sample)).abs() <= 1,
            "interleaved sample {index} is {sample}, more than one step from the recorded \
             {recorded_sample}"
        );
    }
}
