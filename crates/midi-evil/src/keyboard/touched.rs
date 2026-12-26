//! The piano's keys under the fingers. A finger holds the key it is on and plays each it slides to.
//! A key let go in the frame it was struck sounds a moment longer, since a sound let go before it
//! began is not heard, and one struck again meanwhile is let go first and then struck.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::Rect;

use crate::fingers::{Change, FingerId, FingerPhase};

/// The least time between a key's strike and its release.
const LEAST_SECONDS: f64 = 0.03;

#[derive(Clone, Copy, Debug)]
enum Phase {
    /// Struck in the next frame that asks what is held.
    Waits,
    Sounds {
        at_least_until: f64,
    },
}

#[derive(Debug)]
struct Touched {
    fingers: BTreeSet<FingerId>,
    phase: Phase,
    /// How many strikes came since this one, each to be let go and struck in its turn.
    strikes_to_come: u8,
}

/// What a finger is on: the key's place on the piano, and what it played when it was struck.
type On = Option<(usize, u8)>;

#[derive(Debug, Default)]
pub(super) struct TouchedKeys {
    fingers: BTreeMap<FingerId, On>,
    keys: BTreeMap<u8, Touched>,
    piano: Option<Rect>,
}

impl TouchedKeys {
    /// Lets every finger go at once. One still down plays nothing until it has lifted.
    pub fn let_go(&mut self) {
        self.fingers.clear();
        self.keys.clear();
    }

    /// This pitch was struck and never heard, so no strike of it that waits is made: it would be
    /// heard long after its tap. A finger still on the key plays nothing until it leaves it.
    pub fn was_not_heard(&mut self, pitch: u8) {
        self.keys.remove(&pitch);
    }

    /// The piano is drawn here. One of another size or in another place lets go: a key would be
    /// struck by the piano moving under a finger that did not.
    pub fn drawn_at(&mut self, piano: Rect) {
        if self
            .piano
            .replace(piano)
            .is_some_and(|before| before != piano)
        {
            self.let_go();
        }
    }

    #[cfg(test)]
    pub fn drawn_on(&self) -> Option<Rect> {
        self.piano
    }

    /// Takes in what a finger did. `on` is the key under it, for one that came down on the piano.
    pub fn change(&mut self, change: &Change, came_down_here: bool, on: On) {
        match change.phase {
            FingerPhase::Pressed if came_down_here => {
                self.fingers.insert(change.finger, None);
                self.finger_on(change.finger, on);
            }
            FingerPhase::Pressed => {}
            FingerPhase::Moved => {
                // The octave may have moved under a finger that stayed on its key.
                let place = |on: &On| on.map(|(place, _)| place);
                if self
                    .fingers
                    .get(&change.finger)
                    .is_some_and(|before| place(before) != place(&on))
                {
                    self.finger_on(change.finger, on);
                }
            }
            FingerPhase::Lifted | FingerPhase::Cancelled => {
                self.finger_on(change.finger, None);
                self.fingers.remove(&change.finger);
            }
        }
    }

    fn finger_on(&mut self, finger: FingerId, on: On) {
        let Some(before) = self.fingers.get_mut(&finger) else {
            return;
        };
        if let Some((_, pitch)) = std::mem::replace(before, on)
            && let Some(key) = self.keys.get_mut(&pitch)
        {
            key.fingers.remove(&finger);
        }
        if let Some((_, pitch)) = on {
            let was_struck = self.keys.contains_key(&pitch);
            let key = self.keys.entry(pitch).or_insert_with(|| Touched {
                fingers: BTreeSet::new(),
                phase: Phase::Waits,
                strikes_to_come: 0,
            });
            // Struck, and let go by every finger since: this is a new strike.
            if was_struck && key.fingers.is_empty() {
                key.strikes_to_come = key.strikes_to_come.saturating_add(1);
            }
            key.fingers.insert(finger);
        }
    }

    /// The pitches the fingers hold in this frame.
    pub fn held(&mut self, now: f64) -> BTreeSet<u8> {
        let mut held = BTreeSet::new();
        self.keys.retain(|&pitch, key| {
            match key.phase {
                Phase::Waits => {
                    key.phase = Phase::Sounds {
                        at_least_until: now + LEAST_SECONDS,
                    };
                    held.insert(pitch);
                }
                Phase::Sounds { at_least_until } if now < at_least_until => {
                    held.insert(pitch);
                }
                // Let go in this frame, and struck in the next.
                Phase::Sounds { .. } if key.strikes_to_come > 0 => {
                    key.strikes_to_come -= 1;
                    key.phase = Phase::Waits;
                }
                Phase::Sounds { .. } if key.fingers.is_empty() => return false,
                Phase::Sounds { .. } => {
                    held.insert(pitch);
                }
            }
            true
        });
        held
    }
}
