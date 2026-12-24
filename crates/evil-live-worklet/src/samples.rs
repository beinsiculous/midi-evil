//! A patch's sampled audio apart from its fields: it crosses to the worklet as arrays of its own,
//! each distinct one once however many zones play from it, and is shared again on the other side.

use evil_synth::{DistinctSamples, Patch, SampleData};

/// Every channel of sampled audio a patch holds, in one order.
fn channels(patch: &mut Patch) -> impl Iterator<Item = &mut SampleData> {
    patch.oscillators.iter_mut().flat_map(|oscillator| {
        oscillator
            .sample
            .iter_mut()
            .chain(
                oscillator
                    .sample_zones
                    .iter_mut()
                    .map(|zone| &mut zone.sample),
            )
            .flat_map(|sample| {
                std::iter::once(&mut sample.samples).chain(&mut sample.right_samples)
            })
    })
}

/// The distinct samples of a patch, and which of them each of its channels plays.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Samples {
    pub distinct: Vec<SampleData>,
    pub played: Vec<u32>,
}

/// Takes every sample out of `patch`, whose channels are left empty.
pub fn take_out(patch: &mut Patch) -> Samples {
    let mut distinct = DistinctSamples::default();
    let played = channels(patch)
        .filter_map(|channel| distinct.place_within(std::mem::take(channel), usize::MAX))
        .map(|place| place as u32)
        .collect();
    Samples {
        distinct: distinct.into_held(),
        played,
    }
}

/// Puts the samples back where `take_out` found them; false when they are not that patch's.
pub fn put_back(patch: &mut Patch, distinct: &[SampleData], played: &[u32]) -> bool {
    let mut played = played.iter();
    for channel in channels(patch) {
        let Some(samples) = played
            .next()
            .and_then(|place| distinct.get(usize::try_from(*place).ok()?))
        else {
            return false;
        };
        *channel = samples.clone();
    }
    played.next().is_none()
}

pub fn bytes(distinct: &[SampleData]) -> usize {
    distinct.iter().map(|samples| size_of_val(&**samples)).sum()
}
