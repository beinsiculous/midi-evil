//! Sound that has died away, taken for none. What a filter, an echo or a reverb keeps from one
//! frame to the next only ever shrinks once its input is silent, and in the end it is a number too
//! small for a processor's ordinary arithmetic. Each step then takes about ten times as long, for
//! as long as the silence lasts, and the browser has no setting that turns such numbers to zero.

/// Four hundred decibels under full scale. No sample that is heard is changed by losing what is
/// under it, a filter of the lowest cutoff still gathers its input from nothing, and what is kept
/// is far enough above the smallest ordinary number to stay ordinary once it has been multiplied
/// by the least of any coefficient here.
const FAR_BELOW_HEARING: f32 = 1e-20;

/// What is kept for the next frame of this value: nothing, once it is far below hearing.
pub(crate) fn settled(value: f32) -> f32 {
    if value.abs() < FAR_BELOW_HEARING {
        0.0
    } else {
        value
    }
}

/// The same for the two halves of one oscillation, which pass zero in turn: one stopped there
/// while the other still rings would leave that one nothing to decay by.
pub(crate) fn settled_pair(pair: [f32; 2]) -> [f32; 2] {
    if pair.iter().all(|value| value.abs() < FAR_BELOW_HEARING) {
        [0.0; 2]
    } else {
        pair
    }
}
