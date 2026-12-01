//! What plays a preview. The application is handed one where it is made, as it is handed its
//! dialogs: the desktop's plays through the default audio device, a browser's through the page's
//! own audio, and the library names no device of either.

use std::time::Duration;

use evil_synth::{ChannelMeter, StereoSound};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeterSnapshot {
    pub level: [f32; 2],
    pub peak: [f32; 2],
}

/// A rendered sound, as the application is given it: its samples, in the application's own
/// memory, or a sound a front end holds outside it.
pub enum PreviewSound {
    Samples(StereoSound),
    Held(HeldSound),
}

/// A sound a front end holds where the application cannot see it, named by the number the front
/// end gave it. Plain data, so everything a render sends between threads stays `Send`. The front
/// end holds one at most, and lets it go when it is played, when the application says it will not
/// be, when the next render begins, when a render is cancelled and when the page leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldSound {
    pub frames: u64,
    pub sample_rate: u32,
    pub number: u64,
}

impl PreviewSound {
    /// The sound a front end holds, if it is one.
    pub fn held(&self) -> Option<HeldSound> {
        match self {
            Self::Samples(_) => None,
            Self::Held(held) => Some(*held),
        }
    }

    /// The samples of a sound made in the application's memory.
    #[cfg(test)]
    pub(crate) fn samples(&self) -> &StereoSound {
        match self {
            Self::Samples(samples) => samples,
            Self::Held(held) => panic!("the sound is held by the front end: {held:?}"),
        }
    }
}

/// Plays what a render returned.
pub trait PreviewOutput {
    /// Starts playing `sound` — the range that was asked for, from its first frame — again and
    /// again when `repeats`, with the render's meters for each channel beside it; or says why it
    /// could not start, in words that follow "Could not start audio preview: ". A held sound is
    /// let go of whether or not it starts.
    fn play(
        &mut self,
        sound: PreviewSound,
        channel_meters: Vec<(usize, ChannelMeter)>,
        repeats: bool,
    ) -> Result<Box<dyn PlayingPreview>, String>;
}

/// How far a preview has come towards being heard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewStart {
    /// The sound is still being handed to the device; nothing is heard yet.
    Starting,
    Started,
    /// The sound could not be handed over, for this reason, in words that follow "the sound
    /// could not be handed to the browser's audio: ".
    Failed(String),
}

/// A preview that has been begun. Dropping it stops it.
pub trait PlayingPreview {
    fn stop(&self);

    /// Whether the sound has reached the device. A preview that starts as it is made has started.
    fn start(&self) -> PreviewStart {
        PreviewStart::Started
    }

    /// Whether a preview that does not repeat has played to its end.
    fn is_finished(&self) -> bool;

    /// How far into the sound it is; a repeat starts again from zero.
    fn position(&self) -> Duration;

    /// Whether the device is taking the sound now. A preview whose device is not running stays
    /// where it is, so a transport that read only its position would say it plays.
    fn device_running(&self) -> bool;

    /// The meters of the whole mix, as they read now; an output that reads none reads silence.
    fn meter(&self) -> MeterSnapshot {
        MeterSnapshot::default()
    }

    /// The meters of each channel, by track; an output that reads none has none.
    fn channel_meters(&self) -> Vec<(usize, MeterSnapshot)> {
        Vec::new()
    }
}
