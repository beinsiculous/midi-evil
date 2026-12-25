//! What plays the keyboard and the pads live. The application is handed one, as it is handed what plays its
//! previews: the desktop's plays through the default audio device, and the library names no
//! device here.

use evil_beats::{DrumKit, PadInput};
use evil_synth::{LiveControls, PERFORMANCE_SOURCE_COUNT, Patch};

use web_time::Instant;

use crate::note_sources::NoteEvent;

/// One press of a pad that sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadStrike {
    pub slot: usize,
    pub velocity: u8,
}

/// A repeat of a held pad, which the instrument struck by itself.
#[derive(Clone, Copy, Debug)]
pub struct RepeatHit {
    pub slot: u8,
    pub velocity: u8,
    pub at: Instant,
}

/// How far a live instrument has come towards being heard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveState {
    /// Still being made ready: no note is sent to it, and none is put in a take.
    Loading,
    Ready,
    /// Ready, and kept from sounding by a front end that lets a page sound only once a person has
    /// touched it.
    Suspended,
    /// It plays nothing: the sound it was given is refused, and the one before has ended. It goes
    /// on, and another sound may be accepted.
    Refused(LiveRefusal),
    /// It ended, for this reason, in words that follow "Could not start keyboard audio: " and the
    /// same of the pads.
    Failed(String),
}

/// Why an instrument did not take up a sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveRefusal {
    /// Its samples come to more than there is room for.
    SamplesTooLarge,
    Because(String),
}

/// Starts live instruments.
pub trait LiveOutput {
    /// Whether an instrument is started as soon as a surface that plays is shown, because coming
    /// up takes a while, and one that failed is started again only when Retry is pressed. The
    /// others start with the first note, and again with the next one after a failure.
    fn starts_with_the_view(&self) -> bool {
        false
    }

    /// When what is heard was silenced because the page was left, answered once, at the next
    /// frame: a front end that cannot wait for a frame to silence it does so itself, and the focus
    /// may be back by then.
    fn take_leaving(&mut self) -> Option<Instant> {
        None
    }

    /// Starts an instrument playing `patch` under `controls`, or says why it could not, in words
    /// that follow "Could not start keyboard audio: ".
    fn start(
        &mut self,
        patch: &Patch,
        controls: &LiveControls,
    ) -> Result<Box<dyn LiveInstrument>, String>;

    /// Starts the pads of `kit` playing, or says why it could not, as `start` does.
    fn start_pads(&mut self, kit: &DrumKit) -> Result<Box<dyn LivePads>, String>;
}

/// The pads of a bank that have been started. Dropping them ends what they sound.
pub trait LivePads {
    fn state(&self) -> LiveState;

    /// Why it did not take up the last change, answered once: the pads go on as they were.
    fn take_refused_change(&mut self) -> Option<LiveRefusal> {
        None
    }

    /// The bank as it is at this frame. What was struck keeps the sound it was struck with, and
    /// takes up only the gain, the balance and the sends.
    fn update(&mut self, kit: &DrumKit) -> Result<(), String>;

    /// Sounds each strike in its order, and then holds what is held.
    fn play(&mut self, strikes: &[PadStrike], then: PadInput);

    /// The repeats of what is held since this was last asked.
    fn repeated_hits(&mut self) -> Vec<RepeatHit>;

    /// The same for a take that ends now: every repeat due until this moment, and none of those
    /// again later.
    fn finish_the_take(&mut self) -> Vec<RepeatHit> {
        self.repeated_hits()
    }

    /// Ends every pad and lets go of what is held.
    fn silence(&mut self);

    /// The next `frames` frames of the sound, the louder channel of each.
    #[cfg(test)]
    fn pull(&mut self, _frames: usize) -> Vec<f32> {
        unreachable!("only the desktop's player is pulled by a test")
    }
}

/// An instrument that has been started. Dropping it ends it.
pub trait LiveInstrument {
    fn state(&self) -> LiveState;

    /// The sample rate of the patch it was given. A patch of another rate needs another
    /// instrument.
    fn sample_rate(&self) -> u32;

    /// How many notes the sound is held to at once, where that is fewer than its own limit.
    fn notes_at_once(&self) -> Option<u8> {
        None
    }

    /// Why it did not take up the last change, answered once: the sound goes on as it was.
    fn take_refused_change(&mut self) -> Option<LiveRefusal> {
        None
    }

    /// Takes up what has changed of the controls and the pads' and the knob's values, then plays
    /// the events in order.
    fn update_performance_only(
        &mut self,
        values: [f32; PERFORMANCE_SOURCE_COUNT],
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) -> Result<(), String>;

    /// The same, with an edited patch for the notes to come.
    fn update(
        &mut self,
        patch: &Patch,
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) -> Result<(), String>;
}
