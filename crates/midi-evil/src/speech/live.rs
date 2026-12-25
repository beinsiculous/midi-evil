//! What is said of an instrument that comes up by itself, may be refused a sound and may end: the
//! same for the keyboard and for the pads but for what each calls itself.

use crate::live_output::LiveRefusal;

/// A note from a MIDI device is no gesture a browser turns a page's sound on for.
pub const PRESS_ANY_KEY: &str = "Press any key to turn the sound on.";

/// One instrument's own words.
#[derive(Debug)]
pub struct Words {
    /// Where it takes a while to come up, for a person who struck something meanwhile.
    pub loading: &'static str,
    pub ready: &'static str,
    pub samples_too_large: &'static str,
    /// A sound it did not take up, for the reason it gave.
    pub refused: fn(&str) -> String,
}

impl Words {
    pub fn refusal(&self, refusal: &LiveRefusal) -> String {
        match refusal {
            LiveRefusal::SamplesTooLarge => self.samples_too_large.to_owned(),
            LiveRefusal::Because(reason) => (self.refused)(reason),
        }
    }
}
