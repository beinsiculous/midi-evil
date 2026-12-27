//! The one place a patch and its live controls are turned to the rate a browser's audio runs at,
//! which is the browser's to choose. A live synth keeps the rate it was made at, and a sound made
//! at a higher one may hold frequencies this one cannot carry. Key-tracking oscillators keep their
//! base frequency so `LiveSynth::note_on` transposes each note into range before clamping.

use evil_synth::{Filter, LiveControls, Patch};

/// The share of the rate that every frequency is held under, as `LiveSynth` holds a note's.
const HIGHEST_SHARE_OF_THE_RATE: f32 = 0.49;

fn highest(sample_rate: u32) -> f32 {
    sample_rate as f32 * HIGHEST_SHARE_OF_THE_RATE
}

fn turn_filter(filter: &mut Option<Filter>, sample_rate: u32) {
    if let Some(filter) = filter {
        filter.cutoff_hz = filter.cutoff_hz.min(highest(sample_rate));
    }
}

pub fn turned_patch(patch: &Patch, sample_rate: u32) -> Patch {
    let mut patch = patch.clone();
    patch.sample_rate = sample_rate;
    turn_filter(&mut patch.filter, sample_rate);
    // Hold only oscillators that do not track the played key; key-tracking oscillators are
    // transposed first by `LiveSynth::note_on` and clamped afterwards.
    for index in 0..patch.oscillators.len() {
        if !patch.oscillator_tracks_key(index) {
            let oscillator = &mut patch.oscillators[index];
            for frequency in [
                &mut oscillator.start_frequency_hz,
                &mut oscillator.end_frequency_hz,
            ] {
                *frequency = frequency.min(highest(sample_rate));
            }
        }
    }
    patch
}

/// The controls carry a filter of their own, which the synth plays in the patch's place.
pub fn turned_controls(mut controls: LiveControls, sample_rate: u32) -> LiveControls {
    turn_filter(&mut controls.filter, sample_rate);
    controls
}

/// Whether a sound can be made for a context that runs at `sample_rate` at all.
pub fn is_playable(sample_rate: u32) -> bool {
    turned_patch(&Patch::default(), sample_rate)
        .validate_for_live()
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_context_is_played_at_the_rates_a_patch_may_have() {
        for (sample_rate, playable) in [
            (0, false),
            (7_999, false),
            (8_000, true),
            (44_100, true),
            (192_000, true),
            (384_000, false),
        ] {
            assert_eq!(is_playable(sample_rate), playable, "{sample_rate}");
        }
    }
}
