//! What a front end that speaks by writing text asks of the workstation after each frame. The
//! announcer makes the words; the application adds what only it knows: where Tab's ends are this
//! frame, and whether anything is unsaved.

use super::*;
use crate::key_help::{Focus, KeyTable};
use crate::spoken::SpokenFrame;

impl StudioApp {
    /// This frame, as a front end that writes text is told it: the focused control, what to
    /// announce, the ends of Tab's walk and whether the document is unsaved. Called after the
    /// frame, while its accessibility tree is still the context's.
    pub fn spoken_frame(&self, context: &egui::Context) -> SpokenFrame {
        let words = self.announcer.frame_words().clone();
        let order = crate::regions::tab_order(context);
        let (first_stop, last_stop) = (order.first().copied(), order.last().copied());
        // A field whose place is kept is where Tab moves on from.
        let focus = words.focused.as_ref().map(|control| control.id);
        // The text chords go to egui for a text that can only be read too: selecting and
        // copying it are egui's, and a browser would select the page around the canvas.
        let editing_text = words
            .focused
            .as_ref()
            .is_some_and(|control| control.is_text_entry || control.holds_selectable_text);
        // While a question is open it is the whole application: Tab stays within it, and the page
        // hands it its own keys alone.
        let asking = self.question_holds_the_application();
        let keys = if asking {
            KeyTable::question()
        } else {
            let key_focus = if editing_text {
                Focus::Text
            } else if focus.is_some() && focus == self.roll.widget_id {
                Focus::Roll
            } else {
                Focus::Elsewhere
            };
            let platform = crate::platform::of(context);
            let keys = KeyTable::of(platform, key_focus, context.os());
            match self.view() {
                _ if key_focus == Focus::Text => keys,
                View::Synth | View::Keyboard if self.keyboard.letters_play() => {
                    keys.with_playing_keys(crate::keyboard::playing_keys(platform))
                }
                View::Pads if self.beats.letters_play() => {
                    keys.with_playing_keys(crate::beats::playing_keys())
                }
                _ => keys,
            }
        };
        SpokenFrame {
            focused: words.focused,
            current: words.current,
            happened: words.happened,
            announcement: words.announcement,
            at_first_stop: !asking && focus.is_some() && focus == first_stop,
            at_last_stop: !asking && focus.is_some() && focus == last_stop,
            first_stop,
            last_stop,
            // A save not yet ended, its question included, is work the page must not let go; so
            // is a file being made, though the document is no less saved for it.
            input_waiting: !self.carried_input.is_empty(),
            unsaved: self.dirty
                || self.recorder.is_some()
                || self.has_sound_drafts()
                || self.saving_elsewhere()
                || self.making_a_file_elsewhere(),
            keys,
        }
    }
}
