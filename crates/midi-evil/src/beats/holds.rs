//! Which pads the view's five sources hold — the letters, Enter on the pads, the pointer, the
//! fingers and a MIDI device — and the strikes their presses make. As on the keyboard, a source pressing what
//! another holds joins it and strikes nothing, and one letting go lets go of nothing another
//! holds. A source pressing again what it holds itself strikes: its key came up and went down.
//! Letting go never ends a pad's sound, which runs its own length; it ends the auto beat's repeats.

use std::collections::BTreeMap;

use crate::fingers::FingerId;

/// One press that sounds, in the order they came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strike {
    pub slot: usize,
    pub velocity: u8,
    /// A MIDI device made it, whose notes a take is given as the device sent them.
    pub by_the_device: bool,
}

#[derive(Debug, Default)]
pub struct PadHolds {
    letters: u16,
    /// The pad Enter went down on, whatever pad the cursor has moved to since.
    enter: Option<usize>,
    pointer: Option<usize>,
    /// Silenced under the pointer, which strikes it again only once it has left it or let go.
    pointer_silenced: Option<usize>,
    /// The pad each finger that came down on them is on. The fingers are one source, so a second
    /// one on a pad strikes it again: two fingers play a roll.
    fingers: BTreeMap<FingerId, Option<usize>>,
    device: u16,
    /// Of the device's latest press, which its repeats are played at.
    device_velocity: u8,
    strikes: Vec<Strike>,
}

fn bit(slot: usize) -> u16 {
    1 << slot
}

fn bit_of(slot: Option<usize>) -> u16 {
    slot.map_or(0, bit)
}

impl PadHolds {
    /// Every pad some source holds, a bit each.
    pub fn held(&self) -> u16 {
        self.letters
            | bit_of(self.enter)
            | bit_of(self.pointer)
            | self.under_fingers()
            | self.device
    }

    /// The velocity held pads repeat at: the device's while it holds one, or else the view's own.
    pub fn repeat_velocity(&self, own: u8) -> u8 {
        if self.device == 0 {
            own
        } else {
            self.device_velocity
        }
    }

    /// What was struck since this was last asked.
    pub fn take_strikes(&mut self) -> Vec<Strike> {
        std::mem::take(&mut self.strikes)
    }

    pub fn strikes(&self) -> &[Strike] {
        &self.strikes
    }

    fn strike_unless_held(&mut self, others: u16, slot: usize, velocity: u8, by_the_device: bool) {
        if others & bit(slot) == 0 {
            self.strikes.push(Strike {
                slot,
                velocity,
                by_the_device,
            });
        }
    }

    /// A letter went down; its repeats while it is held are not presses.
    pub fn letter_pressed(&mut self, slot: usize, velocity: u8) {
        let others = bit_of(self.enter) | bit_of(self.pointer) | self.device | self.under_fingers();
        self.strike_unless_held(others, slot, velocity, false);
        self.letters |= bit(slot);
    }

    pub fn letter_released(&mut self, slot: usize) {
        self.letters &= !bit(slot);
    }

    /// Lets go of every letter but these, whose release was not heard of.
    pub fn keep_letters(&mut self, down: u16) {
        self.letters &= down;
    }

    pub fn enter_pressed(&mut self, slot: usize, velocity: u8) {
        let others = self.letters | bit_of(self.pointer) | self.device | self.under_fingers();
        self.strike_unless_held(others, slot, velocity, false);
        self.enter = Some(slot);
    }

    pub fn enter_released(&mut self) {
        self.enter = None;
    }

    /// The pointer is down on this pad, or on none. Sliding onto a pad strikes it.
    pub fn pointer_on(&mut self, slot: Option<usize>, velocity: u8) {
        if self.pointer_silenced != slot {
            self.pointer_silenced = None;
        }
        let slot = slot.filter(|_| self.pointer_silenced.is_none());
        if let Some(slot) = slot
            && self.pointer != Some(slot)
        {
            let others = self.letters | bit_of(self.enter) | self.device | self.under_fingers();
            self.strike_unless_held(others, slot, velocity, false);
        }
        self.pointer = slot;
    }

    fn under_fingers(&self) -> u16 {
        self.fingers
            .values()
            .fold(0, |held, &slot| held | bit_of(slot))
    }

    /// A finger came down on this pad, or between two.
    pub fn finger_pressed(&mut self, finger: FingerId, slot: Option<usize>, velocity: u8) {
        self.fingers.insert(finger, None);
        self.finger_moved(finger, slot, velocity);
    }

    /// A finger that came down on the pads is on this one now; sliding onto a pad strikes it. One
    /// that came down elsewhere, or was silenced, plays nothing. Says the pad it came onto.
    pub fn finger_moved(
        &mut self,
        finger: FingerId,
        slot: Option<usize>,
        velocity: u8,
    ) -> Option<usize> {
        let before = self.fingers.get_mut(&finger)?;
        let left = std::mem::replace(before, slot);
        let onto = slot.filter(|_| left != slot)?;
        let others = self.letters | bit_of(self.enter) | bit_of(self.pointer) | self.device;
        self.strike_unless_held(others, onto, velocity, false);
        Some(onto)
    }

    pub fn finger_lifted(&mut self, finger: FingerId) {
        self.fingers.remove(&finger);
    }

    /// Lets every finger go. One still down plays nothing until it has lifted.
    pub fn fingers_let_go(&mut self) {
        self.fingers.clear();
    }

    pub fn device_pressed(&mut self, slot: usize, velocity: u8) {
        let others =
            self.letters | bit_of(self.enter) | bit_of(self.pointer) | self.under_fingers();
        self.strike_unless_held(others, slot, velocity, true);
        self.device |= bit(slot);
        self.device_velocity = velocity;
    }

    pub fn device_released(&mut self, slot: usize) {
        self.device &= !bit(slot);
    }

    /// Lets everything go, what was pressed and not yet struck with it. A key or a pad still down
    /// sounds again only when it is pressed again, since only a press strikes.
    pub fn silence(&mut self) {
        *self = Self {
            pointer_silenced: self.pointer.or(self.pointer_silenced),
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(holds: &mut PadHolds) -> Vec<usize> {
        holds
            .take_strikes()
            .iter()
            .map(|strike| strike.slot)
            .collect()
    }

    #[test]
    fn a_source_joining_a_held_pad_strikes_nothing_and_one_letting_go_leaves_it_held() {
        type Press = fn(&mut PadHolds);
        let sources: [(Press, Press); 4] = [
            (
                |holds| holds.letter_pressed(4, 100),
                |holds| holds.letter_released(4),
            ),
            (
                |holds| holds.enter_pressed(4, 100),
                |holds| holds.enter_released(),
            ),
            (
                |holds| holds.pointer_on(Some(4), 100),
                |holds| holds.pointer_on(None, 100),
            ),
            (
                |holds| holds.device_pressed(4, 40),
                |holds| holds.device_released(4),
            ),
        ];
        for (first, (press_first, release_first)) in sources.iter().enumerate() {
            for (second, (press_second, release_second)) in sources.iter().enumerate() {
                if first == second {
                    continue;
                }
                let mut holds = PadHolds::default();
                press_first(&mut holds);
                assert_eq!(slots(&mut holds), [4]);
                press_second(&mut holds);
                assert!(slots(&mut holds).is_empty(), "{second} joins {first}");
                release_first(&mut holds);
                assert_eq!(holds.held(), 1 << 4, "{second} holds what {first} let go");
                release_second(&mut holds);
                assert_eq!(holds.held(), 0);
            }
        }
    }

    #[test]
    fn a_tap_within_one_frame_is_a_strike_and_so_is_a_second_press() {
        let mut holds = PadHolds::default();
        holds.letter_pressed(0, 90);
        holds.letter_released(0);
        holds.letter_pressed(0, 90);
        holds.device_pressed(3, 50);
        holds.device_released(3);
        assert_eq!(slots(&mut holds), [0, 0, 3]);
        assert_eq!(holds.held(), 1);
    }

    #[test]
    fn a_pointer_sliding_over_the_pads_strikes_each_once() {
        let mut holds = PadHolds::default();
        for slot in [Some(0), Some(0), Some(1), Some(1), None] {
            holds.pointer_on(slot, 100);
        }
        assert_eq!(slots(&mut holds), [0, 1]);
    }

    #[test]
    fn what_is_silenced_waits_for_a_new_press_from_its_own_source() {
        let mut holds = PadHolds::default();
        holds.letter_pressed(0, 100);
        holds.enter_pressed(1, 100);
        holds.pointer_on(Some(2), 100);
        holds.device_pressed(3, 100);
        holds.silence();
        assert_eq!((holds.held(), holds.strikes()), (0, &[][..]));
        holds.pointer_on(Some(2), 100);
        holds.keep_letters(1);
        assert_eq!((holds.held(), holds.strikes()), (0, &[][..]), "still down");
        holds.pointer_on(None, 100);
        holds.pointer_on(Some(2), 100);
        holds.letter_pressed(0, 100);
        assert_eq!(slots(&mut holds), [2, 0]);
    }

    #[test]
    fn repeats_take_the_devices_velocity_only_while_it_holds_a_pad() {
        let mut holds = PadHolds::default();
        holds.letter_pressed(0, 100);
        assert_eq!(holds.repeat_velocity(100), 100);
        holds.device_pressed(1, 30);
        assert_eq!(holds.repeat_velocity(100), 30);
        holds.device_released(1);
        assert_eq!(holds.repeat_velocity(100), 100);
    }
}
