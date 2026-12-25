//! The machine heard at a rate that is not its own: a browser chooses what its audio runs at.

use crate::{DrumMachine, voice::between};

/// Reads a machine's two channels between its frames, as a pad's samples are read. At the
/// machine's own rate it gives its frames themselves.
pub struct ResampledMachine {
    machine: DrumMachine,
    sample_rate: u32,
    current: [f32; 2],
    /// Asked of the machine only once something between it and `current` is heard.
    next: Option<[f32; 2]>,
    /// How far past `current` the last frame lay, in parts of which `sample_rate` make a whole
    /// frame of the machine's: whole numbers, so that a long roll does not drift.
    past: i64,
}

impl ResampledMachine {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            machine: DrumMachine::default(),
            sample_rate,
            current: [0.0; 2],
            next: None,
            past: i64::from(sample_rate) - i64::from(DrumMachine::SAMPLE_RATE),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn machine(&mut self) -> &mut DrumMachine {
        &mut self.machine
    }

    /// The next frame at this rate, and the pads whose repeat is first heard in it, a bit each.
    pub fn next_frame_with_repeats(&mut self) -> ([f32; 2], u16) {
        let whole = i64::from(self.sample_rate);
        let mut repeated = 0;
        let mut pull = |machine: &mut DrumMachine| {
            let (frame, struck) = machine.next_frame_with_repeats();
            repeated |= struck;
            frame
        };
        self.past += i64::from(DrumMachine::SAMPLE_RATE);
        while self.past >= whole {
            self.past -= whole;
            self.current = match self.next.take() {
                Some(next) => next,
                None => pull(&mut self.machine),
            };
        }
        if self.past == 0 {
            return (self.current, repeated);
        }
        let next = *self.next.get_or_insert_with(|| pull(&mut self.machine));
        let fraction = (self.past as f64 / whole as f64) as f32;
        let frame = std::array::from_fn(|side| between(self.current[side], next[side], fraction));
        (frame, repeated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DrumKit, PreparedPad, maxwell_kit};

    fn filled(kit: &DrumKit, machine: &mut DrumMachine) {
        for (slot, pad) in kit.pads.iter().enumerate() {
            let pad = pad.as_ref().map(|pad| PreparedPad::new(pad).unwrap());
            machine.set_pad(slot, pad);
        }
        machine.set_input(0b1011, 110, Some(16), 133.0).unwrap();
    }

    #[test]
    fn at_the_machines_own_rate_every_sample_is_the_machines() {
        let kit = maxwell_kit().unwrap();
        let mut native = DrumMachine::default();
        let mut resampled = ResampledMachine::new(DrumMachine::SAMPLE_RATE);
        filled(&kit, &mut native);
        filled(&kit, resampled.machine());
        let mut repeats = 0;
        for frame in 0..48_000 {
            let expected = native.next_frame_with_repeats();
            assert_eq!(resampled.next_frame_with_repeats(), expected, "{frame}");
            repeats += expected.1.count_ones();
        }
        assert!(repeats > 20, "{repeats}");
    }

    /// Worked out apart from the running form: frame `n` lies at `n` times the machine's rate
    /// over this one.
    #[test]
    fn at_another_rate_a_frame_lies_between_the_machines_two_nearest() {
        const SECONDS: usize = 2;
        let kit = maxwell_kit().unwrap();
        let mut native = DrumMachine::default();
        filled(&kit, &mut native);
        let frames: Vec<_> = (0..48_000 * SECONDS + 2)
            .map(|_| native.next_frame())
            .collect();
        for sample_rate in [8_000, 44_100, 96_000, 192_000] {
            let mut resampled = ResampledMachine::new(sample_rate);
            filled(&kit, resampled.machine());
            for place in 0..sample_rate as usize * SECONDS {
                let past = place * 48_000 % sample_rate as usize;
                let index = place * 48_000 / sample_rate as usize;
                let fraction = (past as f64 / f64::from(sample_rate)) as f32;
                let (heard, _) = resampled.next_frame_with_repeats();
                for (side, heard) in heard.into_iter().enumerate() {
                    let expected = between(frames[index][side], frames[index + 1][side], fraction);
                    assert_eq!(heard, expected, "{sample_rate} at {place}");
                }
            }
        }
    }

    #[test]
    fn a_repeat_is_told_of_at_the_frame_it_is_first_heard_in() {
        for (sample_rate, sixteenth) in [(48_000, 6_000), (44_100, 5_512), (96_000, 11_999)] {
            let mut resampled = ResampledMachine::new(sample_rate);
            let machine = resampled.machine();
            machine.set_input(1, 100, Some(16), 120.0).unwrap();
            let first = (0..20_000).find(|_| resampled.next_frame_with_repeats().1 != 0);
            assert_eq!(first, Some(sixteenth), "{sample_rate}");
        }
    }
}
