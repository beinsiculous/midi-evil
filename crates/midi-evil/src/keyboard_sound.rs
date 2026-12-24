//! What the keyboard says of an instrument that comes up by itself, takes a while over it and may
//! fail, be refused a sound or be put to sleep: why nothing is heard, said once and shown until it
//! is over, and that something is heard again to a person who was told it was not.

use crate::live_output::{LiveRefusal, LiveState};
use crate::speech::keyboard as speech;

/// Who struck a note in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StruckBy {
    /// A letter or the pointer.
    ThisPage,
    MidiDevice,
}

#[derive(Debug, Default)]
pub struct KeyboardSound {
    /// Why the last instrument ended. It outlives the view, and only Retry takes it away.
    failure: Option<String>,
    /// Why the sound in hand is not played.
    refusal: Option<String>,
    /// A note was struck, or Retry pressed, while the instrument was loading.
    told_of_loading: bool,
    /// A device struck a note while the browser keeps the sound off.
    told_to_press_a_key: bool,
    /// The last frame's notes were heard.
    playing: bool,
}

impl KeyboardSound {
    /// Follows the instrument for one frame, none being asked for while a failure stands, and
    /// says what a person is to be told of it.
    pub fn follow(
        &mut self,
        state: Option<&LiveState>,
        struck: Option<StruckBy>,
    ) -> Option<String> {
        self.playing = state == Some(&LiveState::Ready);
        if !matches!(state, Some(LiveState::Suspended)) {
            self.told_to_press_a_key = false;
        }
        match state {
            None => struck.and(self.failure.clone()),
            Some(LiveState::Failed(_)) => None,
            Some(LiveState::Loading) => {
                self.refusal = None;
                (struck.is_some() && !std::mem::replace(&mut self.told_of_loading, true))
                    .then(|| speech::SOUND_IS_LOADING.to_owned())
            }
            Some(LiveState::Refused(refusal)) => {
                self.told_of_loading = false;
                let why = match refusal {
                    LiveRefusal::SamplesTooLarge => speech::SAMPLES_TOO_LARGE.to_owned(),
                    LiveRefusal::Because(reason) => speech::sound_refused(reason),
                };
                let is_news = self.refusal.as_ref() != Some(&why);
                self.refusal = Some(why.clone());
                (is_news || struck.is_some()).then_some(why)
            }
            Some(LiveState::Suspended) => {
                self.refusal = None;
                (struck == Some(StruckBy::MidiDevice)
                    && !std::mem::replace(&mut self.told_to_press_a_key, true))
                .then(|| speech::PRESS_ANY_KEY.to_owned())
            }
            Some(LiveState::Ready) => {
                self.refusal = None;
                std::mem::take(&mut self.told_of_loading).then(|| speech::SOUND_IS_READY.to_owned())
            }
        }
    }

    /// Whether the last frame's notes were heard.
    pub fn was_playing(&self) -> bool {
        self.playing
    }

    /// The instrument ended for the reason this sentence gives.
    pub fn failed(&mut self, sentence: String) {
        *self = Self {
            failure: Some(sentence),
            ..Self::default()
        };
    }

    pub fn has_failed(&self) -> bool {
        self.failure.is_some()
    }

    /// Retry was pressed: another instrument may be asked for, and its end is awaited.
    pub fn retry(&mut self) -> &'static str {
        *self = Self {
            told_of_loading: true,
            ..Self::default()
        };
        speech::SOUND_IS_LOADING
    }

    /// Another sound is in hand, or none. A failure is the instrument's and stays.
    pub fn another_sound(&mut self) {
        *self = Self {
            failure: self.failure.take(),
            ..Self::default()
        };
    }

    /// Why nothing is heard, to be shown for as long as it lasts.
    pub fn why_silent(&self) -> Option<&str> {
        if let Some(why) = self.failure.as_ref().or(self.refusal.as_ref()) {
            Some(why)
        } else if self.told_to_press_a_key {
            Some(speech::PRESS_ANY_KEY)
        } else if self.told_of_loading {
            Some(speech::SOUND_IS_LOADING)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Option<StruckBy> = Some(StruckBy::ThisPage);
    const DEVICE: Option<StruckBy> = Some(StruckBy::MidiDevice);

    #[test]
    fn loading_is_said_once_to_a_person_who_struck_a_note_and_then_that_it_is_over() {
        let mut sound = KeyboardSound::default();
        let loading = Some(&LiveState::Loading);
        assert_eq!(sound.follow(loading, None), None);
        assert_eq!(sound.why_silent(), None);
        let said = sound.follow(loading, HERE);
        assert_eq!(said.as_deref(), Some("Keyboard sound is loading."));
        assert_eq!(sound.follow(loading, HERE), None, "once");
        assert_eq!(sound.why_silent(), Some("Keyboard sound is loading."));
        let said = sound.follow(Some(&LiveState::Ready), None);
        assert_eq!(said.as_deref(), Some("Keyboard sound is ready."));
        assert_eq!(sound.follow(Some(&LiveState::Ready), HERE), None);
        assert_eq!(sound.why_silent(), None);
    }

    #[test]
    fn a_failure_is_said_again_at_each_press_until_a_retry() {
        let mut sound = KeyboardSound::default();
        sound.failed("no audio".to_owned());
        sound.another_sound();
        assert_eq!(sound.why_silent(), Some("no audio"), "it outlives the view");
        assert_eq!(sound.follow(None, None), None);
        for _ in 0..2 {
            assert_eq!(sound.follow(None, HERE).as_deref(), Some("no audio"));
        }
        assert_eq!(sound.retry(), "Keyboard sound is loading.");
        assert!(!sound.has_failed());
        assert_eq!(sound.follow(Some(&LiveState::Loading), HERE), None);
        assert_eq!(
            sound.follow(Some(&LiveState::Ready), None).as_deref(),
            Some("Keyboard sound is ready.")
        );
    }

    #[test]
    fn a_refused_sound_is_said_and_shown_until_another_is_accepted() {
        let mut sound = KeyboardSound::default();
        let large = LiveState::Refused(LiveRefusal::SamplesTooLarge);
        let why = "This sound's samples are too large to play from the keyboard here. It still \
                   plays in the song.";
        assert_eq!(sound.follow(Some(&large), None).as_deref(), Some(why));
        assert_eq!(sound.follow(Some(&large), None), None);
        assert_eq!(sound.follow(Some(&large), HERE).as_deref(), Some(why));
        assert_eq!(sound.why_silent(), Some(why));
        let other = LiveState::Refused(LiveRefusal::Because("no room".to_owned()));
        assert_eq!(
            sound.follow(Some(&other), None).as_deref(),
            Some("This sound cannot be played from the keyboard here: no room")
        );
        assert_eq!(sound.follow(Some(&LiveState::Ready), None), None);
        assert_eq!(sound.why_silent(), None);
    }

    #[test]
    fn a_device_that_cannot_wake_the_sound_is_answered_with_what_can() {
        let mut sound = KeyboardSound::default();
        let asleep = Some(&LiveState::Suspended);
        assert_eq!(sound.follow(asleep, HERE), None, "a press here wakes it");
        let why = "Press any key to turn the sound on.";
        assert_eq!(sound.follow(asleep, DEVICE).as_deref(), Some(why));
        assert_eq!(sound.follow(asleep, DEVICE), None);
        assert_eq!(sound.why_silent(), Some(why));
        assert_eq!(sound.follow(Some(&LiveState::Ready), None), None);
        assert_eq!(sound.why_silent(), None);
        assert_eq!(sound.follow(asleep, DEVICE).as_deref(), Some(why));
    }
}
