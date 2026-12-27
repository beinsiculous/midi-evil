//! Which pitches the keyboard's four sources hold, and the notes their union makes. The letter
//! keys, the pointer, the fingers and a MIDI device each keep the pitches they hold; a note is
//! sent when a pitch joins the union and let go when it leaves, so letting one source go never
//! cuts a note another still holds, and a second source pressing a sounding pitch does not strike
//! it again. The device pressing again what it holds itself does: that is a new attack.

use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteEvent {
    On(u8, u8),
    Off(u8),
    /// Everything stops at once, tails included.
    Panic,
    /// This pitch is let go if nothing but the sustain holds it; the sustain stays as it is set.
    ReleaseSustained(u8),
}

/// What one source holds.
#[derive(Debug, Default)]
struct Held {
    sounding: BTreeSet<u8>,
    /// Silenced while held: not heard again until this source has let go.
    masked: BTreeSet<u8>,
}

impl Held {
    /// The source now holds exactly `desired`.
    fn hold(&mut self, desired: &BTreeSet<u8>) {
        self.masked.retain(|pitch| desired.contains(pitch));
        self.sounding = desired.difference(&self.masked).copied().collect();
    }

    fn mask(&mut self) {
        self.masked.append(&mut self.sounding);
    }

    fn mask_one(&mut self, pitch: u8) {
        if self.sounding.remove(&pitch) {
            self.masked.insert(pitch);
        }
    }
}

#[derive(Debug, Default)]
pub struct NoteSources {
    letters: Held,
    pointer: Held,
    /// Never masked: whoever tells of the fingers leaves out one that was silenced, so that a
    /// fresh finger on its key is heard.
    fingers: BTreeSet<u8>,
    /// One source, since one device is connected at a time and its messages carry no channel
    /// here: two channels holding one pitch are one hold.
    midi: Held,
    /// What the device struck and no letter, pointer or finger has held since: whatever still sounds of
    /// it once its keys are let go is the device's own, left under the sustain.
    struck_by_midi: BTreeSet<u8>,
}

impl NoteSources {
    /// Every pitch some source holds and that has not been silenced, lowest first.
    pub fn sounding(&self) -> BTreeSet<u8> {
        [&self.letters, &self.pointer, &self.midi]
            .into_iter()
            .flat_map(|source| &source.sounding)
            .chain(&self.fingers)
            .copied()
            .collect()
    }

    /// The letters, the pointer and the fingers now hold exactly these pitches. A pitch one of
    /// them takes over from another goes on.
    pub fn hold(
        &mut self,
        letters: &BTreeSet<u8>,
        pointer: &BTreeSet<u8>,
        fingers: &BTreeSet<u8>,
        velocity: u8,
    ) -> Vec<NoteEvent> {
        let notes = self.changed_by(velocity, |sources| {
            sources.letters.hold(letters);
            sources.pointer.hold(pointer);
            sources.fingers.clone_from(fingers);
        });
        let Self {
            letters,
            pointer,
            fingers,
            struck_by_midi,
            ..
        } = self;
        struck_by_midi.retain(|pitch| {
            !letters.sounding.contains(pitch)
                && !pointer.sounding.contains(pitch)
                && !fingers.contains(pitch)
        });
        notes
    }

    /// Whether the device struck this pitch, and no letter, pointer or finger has held it since.
    pub fn is_the_devices(&self, pitch: u8) -> bool {
        self.struck_by_midi.contains(&pitch)
    }

    /// The device presses a key. One it already holds is struck again, at its new velocity, and
    /// one release still ends it; silenced, it stays silent.
    pub fn midi_pressed(&mut self, pitch: u8, velocity: u8) -> Vec<NoteEvent> {
        if self.midi.masked.contains(&pitch) {
            return Vec::new();
        }
        let held_here = self.letters.sounding.contains(&pitch)
            || self.pointer.sounding.contains(&pitch)
            || self.fingers.contains(&pitch);
        if !held_here {
            self.struck_by_midi.insert(pitch);
        }
        let held_by_the_device = !self.midi.sounding.insert(pitch);
        if held_here && !held_by_the_device {
            return Vec::new();
        }
        vec![NoteEvent::On(pitch, velocity)]
    }

    pub fn midi_released(&mut self, pitch: u8) -> Vec<NoteEvent> {
        self.changed_by(0, |sources| {
            sources.midi.sounding.remove(&pitch);
            sources.midi.masked.remove(&pitch);
        })
    }

    /// The device holds nothing any more: it said so, or it is gone. What it left sounding under
    /// a sustain ends with it, and nothing that was played here does.
    pub fn midi_emptied(&mut self) -> Vec<NoteEvent> {
        let mut notes = self.changed_by(0, |sources| sources.midi = Held::default());
        let left_sounding = std::mem::take(&mut self.struck_by_midi);
        notes.extend(left_sounding.into_iter().map(NoteEvent::ReleaseSustained));
        notes
    }

    /// Silences every held pitch until its own source has let it go.
    pub fn silence(&mut self) {
        for source in [&mut self.letters, &mut self.pointer, &mut self.midi] {
            source.mask();
        }
        self.fingers.clear();
        self.struck_by_midi.clear();
    }

    /// This pitch was struck and never heard: each source that holds it is silent until it has let
    /// go, and any other strikes it at once.
    pub fn was_not_heard(&mut self, pitch: u8) {
        for source in [&mut self.letters, &mut self.pointer, &mut self.midi] {
            source.mask_one(pitch);
        }
        self.fingers.remove(&pitch);
        self.struck_by_midi.remove(&pitch);
    }

    /// The notes a change of what the sources hold makes, releases first.
    fn changed_by(&mut self, velocity: u8, change: impl FnOnce(&mut Self)) -> Vec<NoteEvent> {
        let before = self.sounding();
        change(self);
        let after = self.sounding();
        let released = before.difference(&after).copied().map(NoteEvent::Off);
        let struck = after
            .difference(&before)
            .map(|&pitch| NoteEvent::On(pitch, velocity));
        released.chain(struck).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::NoteEvent::{Off, On, ReleaseSustained};
    use super::*;

    fn pitches<const COUNT: usize>(pitches: [u8; COUNT]) -> BTreeSet<u8> {
        BTreeSet::from(pitches)
    }

    /// The letters hold these pitches and the pointer none.
    fn letters<const COUNT: usize>(sources: &mut NoteSources, held: [u8; COUNT]) -> Vec<NoteEvent> {
        sources.hold(&pitches(held), &pitches([]), &pitches([]), 100)
    }

    #[test]
    fn a_held_key_strikes_once_and_a_glissando_releases_first() {
        let mut sources = NoteSources::default();
        assert_eq!(letters(&mut sources, [60, 64]), [On(60, 100), On(64, 100)]);
        assert!(letters(&mut sources, [60, 64]).is_empty());
        assert_eq!(letters(&mut sources, [62, 64]), [Off(60), On(62, 100)]);
        assert_eq!(letters(&mut sources, []), [Off(62), Off(64)]);
    }

    #[test]
    fn a_pitch_letters_and_midi_hold_is_one_note_from_the_first_press_to_the_last_release() {
        for letters_press_first in [true, false] {
            for letters_let_go_first in [true, false] {
                let mut sources = NoteSources::default();
                let mut events = Vec::new();
                if letters_press_first {
                    events.extend(letters(&mut sources, [60]));
                    events.extend(sources.midi_pressed(60, 40));
                } else {
                    events.extend(sources.midi_pressed(60, 40));
                    events.extend(letters(&mut sources, [60]));
                }
                let velocity = if letters_press_first { 100 } else { 40 };
                assert_eq!(events, [On(60, velocity)], "struck once");
                let (first, last) = if letters_let_go_first {
                    (letters(&mut sources, []), sources.midi_released(60))
                } else {
                    (sources.midi_released(60), letters(&mut sources, []))
                };
                assert!(first.is_empty(), "the other source still holds it");
                assert_eq!(last, [Off(60)]);
            }
        }
    }

    #[test]
    fn the_device_pressing_again_what_it_holds_strikes_again_and_one_release_ends_it() {
        let mut sources = NoteSources::default();
        assert_eq!(sources.midi_pressed(60, 40), [On(60, 40)]);
        assert_eq!(sources.midi_pressed(60, 120), [On(60, 120)]);
        assert_eq!(sources.midi_released(60), [Off(60)]);
        // Its first press over a letter joins the note; its second is an attack all the same.
        letters(&mut sources, [62]);
        assert!(sources.midi_pressed(62, 50).is_empty());
        assert_eq!(sources.midi_pressed(62, 110), [On(62, 110)]);
        assert!(sources.midi_released(62).is_empty(), "the letter holds it");
        assert_eq!(letters(&mut sources, []), [Off(62)]);
        sources.midi_pressed(64, 80);
        sources.silence();
        assert!(sources.midi_pressed(64, 90).is_empty(), "silenced");
    }

    #[test]
    fn a_device_emptied_ends_only_what_it_left_under_the_sustain_itself() {
        let mut sources = NoteSources::default();
        letters(&mut sources, [48]);
        letters(&mut sources, []);
        assert!(sources.midi_emptied().is_empty(), "played here, all of it");
        sources.midi_pressed(60, 80);
        sources.midi_released(60);
        // Struck by the device, then held here: it is the letters' to ring on.
        sources.midi_pressed(62, 80);
        letters(&mut sources, [62]);
        sources.midi_released(62);
        letters(&mut sources, []);
        sources.midi_pressed(64, 80);
        sources.hold(&pitches([]), &pitches([64]), &pitches([]), 100);
        sources.hold(&pitches([]), &pitches([]), &pitches([]), 100);
        // Struck here, joined by the device.
        letters(&mut sources, [65]);
        sources.midi_pressed(65, 80);
        letters(&mut sources, []);
        assert_eq!(
            sources.midi_emptied(),
            [Off(64), Off(65), ReleaseSustained(60)]
        );
        assert!(sources.midi_emptied().is_empty(), "ended once");
        sources.midi_pressed(67, 80);
        sources.silence();
        assert!(sources.midi_emptied().is_empty(), "silenced already");
    }

    #[test]
    fn a_strike_nobody_heard_leaves_the_pitch_to_any_other_source() {
        let mut sources = NoteSources::default();
        letters(&mut sources, [60, 64]);
        sources.was_not_heard(60);
        assert_eq!(sources.sounding(), pitches([64]));
        assert!(letters(&mut sources, [60, 64]).is_empty(), "still held");
        assert_eq!(sources.midi_pressed(60, 80), [On(60, 80)]);
        assert_eq!(sources.midi_released(60), [Off(60)]);
        letters(&mut sources, [64]);
        assert_eq!(letters(&mut sources, [60, 64]), [On(60, 100)]);
        sources.midi_pressed(67, 80);
        sources.was_not_heard(67);
        assert!(sources.midi_emptied().is_empty(), "nothing of it sounds");
    }

    #[test]
    fn a_pitch_the_pointer_takes_over_from_a_letter_goes_on() {
        let mut sources = NoteSources::default();
        letters(&mut sources, [60]);
        assert!(
            sources
                .hold(&pitches([]), &pitches([60]), &pitches([]), 100)
                .is_empty()
        );
        assert_eq!(sources.sounding(), pitches([60]));
    }

    #[test]
    fn a_silenced_pitch_waits_for_each_source_that_held_it_to_let_go() {
        let mut sources = NoteSources::default();
        sources.hold(&pitches([60]), &pitches([62]), &pitches([]), 100);
        sources.midi_pressed(64, 80);
        sources.silence();
        assert!(sources.sounding().is_empty());
        assert!(
            sources
                .hold(&pitches([60]), &pitches([62]), &pitches([]), 100)
                .is_empty(),
            "still held, so not struck again"
        );
        assert!(sources.midi_pressed(64, 80).is_empty());
        assert_eq!(
            sources.hold(&pitches([60, 62]), &pitches([]), &pitches([]), 100),
            [On(62, 100)],
            "a pitch silenced under the pointer is the letters' to strike"
        );
        letters(&mut sources, []);
        assert_eq!(letters(&mut sources, [60]), [On(60, 100)]);
        assert!(sources.midi_released(64).is_empty());
        assert_eq!(sources.midi_pressed(64, 80), [On(64, 80)]);
    }

    #[test]
    fn a_device_emptied_lets_go_only_what_no_other_source_holds() {
        let mut sources = NoteSources::default();
        letters(&mut sources, [60]);
        sources.midi_pressed(60, 80);
        sources.midi_pressed(64, 80);
        assert_eq!(sources.midi_emptied(), [Off(64), ReleaseSustained(64)]);
        assert_eq!(sources.sounding(), pitches([60]));
        sources.midi_pressed(67, 80);
        sources.silence();
        sources.midi_emptied();
        assert_eq!(
            sources.midi_pressed(67, 80),
            [On(67, 80)],
            "what was silenced is forgotten with the rest"
        );
    }
}
