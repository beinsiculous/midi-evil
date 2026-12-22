//! How a render's buffers grow. A song's buffers are most of what its render holds, and the
//! browser renders in a worker whose memory is bounded, so each is made exactly as long as it is
//! to be: `Vec`'s own growth doubles, which leaves up to half of a long buffer unused and holds
//! the shorter one beside it while it is copied.

/// Lengthens `samples` with silence to `frames`, allocating no more than that; as it was when it
/// is that long already.
pub fn lengthen(samples: &mut Vec<f32>, frames: usize) {
    if let Some(added) = frames.checked_sub(samples.len()) {
        samples.reserve_exact(added);
        samples.resize(frames, 0.0);
    }
}

/// Keeps the frames of `samples` from `start` to `end` and gives back the rest. An allocator may
/// copy what it shrinks; the browser worker's shrinks it in place, so a section holds no second
/// copy of itself there, measured with a minute cut from the front of forty-one.
pub fn crop(samples: &mut Vec<f32>, start: usize, end: usize) {
    samples.truncate(end);
    samples.drain(..start);
    samples.shrink_to_fit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lengthened_buffer_holds_no_more_than_its_frames() {
        let mut samples = vec![0.5; 1_000];
        lengthen(&mut samples, 1_001);
        assert_eq!((samples.len(), samples.capacity()), (1_001, 1_001));
        assert_eq!(samples[999..], [0.5, 0.0]);
        lengthen(&mut samples, 10);
        assert_eq!(samples.len(), 1_001);
    }

    #[test]
    fn a_cropped_buffer_keeps_its_range_alone() {
        let mut samples = vec![0.0, 1.0, 2.0, 3.0, 4.0];
        crop(&mut samples, 1, 4);
        assert_eq!(samples, [1.0, 2.0, 3.0]);
        assert_eq!(samples.capacity(), 3);
        crop(&mut samples, 3, 3);
        assert!(samples.is_empty());
    }
}
