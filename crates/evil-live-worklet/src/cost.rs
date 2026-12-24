//! How many notes of a sound the browser's audio thread can play at once.

use evil_synth::{Patch, VoiceMode};

use crate::BLOCK_FRAMES;

/// What a voice costs a block of audio, whatever the context's rate, as measured in both browsers:
/// one part for the voice and one for each oscillator of each of its unison.
const VOICE_MILLISECONDS: f64 = 0.006;
const OSCILLATOR_MILLISECONDS: f64 = 0.0012;

/// What a patch that names no limit of its own plays live, which none may pass.
pub const NOTES_WITH_NO_LIMIT: u8 = 32;

/// The notes of `patch` that fit in half a block of audio at `sample_rate`, where that is fewer
/// than its own limit: a chord at the least, for the heaviest patch at the fastest rate one may
/// have. A sound of one voice has none to bound.
pub fn notes_at_once(patch: &Patch, sample_rate: u32) -> Option<u8> {
    if patch.voice_mode != VoiceMode::Poly {
        return None;
    }
    let half_a_block = BLOCK_FRAMES as f64 * 1000.0 / f64::from(sample_rate) / 2.0;
    let unison = patch.unison.as_ref().map_or(1, |unison| unison.voices);
    let oscillators = patch.oscillators.len() as f64 * f64::from(unison);
    let voice = VOICE_MILLISECONDS + OSCILLATOR_MILLISECONDS * oscillators;
    // A number too large for the type is the type's largest, which no limit exceeds.
    let fit = (half_a_block / voice) as u8;
    let own = patch.polyphony.unwrap_or(NOTES_WITH_NO_LIMIT);
    (fit < own).then_some(fit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use evil_synth::{Oscillator, Unison};

    fn sound(oscillators: usize, unison: Option<u8>, polyphony: Option<u8>) -> Patch {
        Patch {
            oscillators: vec![Oscillator::default(); oscillators],
            unison: unison.map(|voices| Unison {
                voices,
                ..Unison::default()
            }),
            polyphony,
            ..Patch::default()
        }
    }

    #[test]
    fn the_heaviest_sound_plays_sixteen_notes_and_a_light_one_its_own_limit() {
        assert_eq!(notes_at_once(&sound(8, Some(8), None), 48_000), Some(16));
        assert_eq!(
            notes_at_once(&sound(8, Some(8), Some(32)), 48_000),
            Some(16)
        );
        assert_eq!(notes_at_once(&sound(8, Some(8), Some(16)), 48_000), None);
        assert_eq!(notes_at_once(&sound(8, Some(8), Some(6)), 48_000), None);
        assert_eq!(notes_at_once(&sound(2, None, None), 48_000), None);
        assert_eq!(notes_at_once(&sound(8, None, Some(32)), 48_000), None);
    }

    #[test]
    fn a_faster_context_leaves_room_for_fewer_and_never_for_less_than_a_chord() {
        assert_eq!(notes_at_once(&sound(8, Some(8), None), 96_000), Some(8));
        assert_eq!(notes_at_once(&sound(8, Some(8), None), 192_000), Some(4));
        assert_eq!(notes_at_once(&sound(8, Some(8), Some(3)), 192_000), None);
    }

    #[test]
    fn a_sound_of_one_voice_is_not_bounded() {
        for voice_mode in [VoiceMode::Mono, VoiceMode::Legato] {
            let patch = Patch {
                voice_mode,
                ..sound(8, Some(8), None)
            };
            assert_eq!(notes_at_once(&patch, 192_000), None);
        }
    }
}
