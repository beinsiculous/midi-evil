//! What a page's commands did, said and shown by whoever draws the view, and where the focus goes
//! once one has changed what is drawn: a command that takes its own button away must leave the
//! focus somewhere, and one that adds something leaves it where the adding goes on.

use eframe::egui::Response;

/// A control the focus is sent to, everything counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    OscillatorWaveform(usize),
    PartialRatio(usize),
    RemovePartial(usize),
    AddPartial,
    LfoDestination(usize),
    RemoveLfo(usize),
    AddLfo,
    RouteSource(usize),
    RemoveRoute(usize),
    AddRoute,
    ZoneLowestKey(usize),
    RemoveZone(usize),
}

/// How many frames a control may take to be drawn, one that folds open first, before the focus is
/// no longer sent to it: it would be taken from wherever the person has gone since.
const FRAMES_TO_ARRIVE: u8 = 10;

#[derive(Default)]
pub(super) struct Commands {
    next: Option<(Stop, u8)>,
    said: Vec<String>,
}

impl Commands {
    pub fn say(&mut self, sentence: impl Into<String>) {
        self.said.push(sentence.into());
    }

    pub fn go(&mut self, stop: Stop) {
        self.next = Some((stop, FRAMES_TO_ARRIVE));
    }

    /// After removing the one at `index` with `left` staying: the next one's Remove, the one
    /// before, or what adds one.
    pub fn go_on_removing(
        &mut self,
        index: usize,
        left: usize,
        remove: fn(usize) -> Stop,
        add: Stop,
    ) {
        self.go(match (index < left, index.checked_sub(1)) {
            (true, _) => remove(index),
            (false, Some(before)) => remove(before),
            (false, None) => add,
        });
    }

    /// Gives `control` the focus if it is where the focus goes.
    pub fn arrive(&mut self, stop: Stop, control: &Response) {
        if self.next.is_some_and(|(next, _)| next == stop) {
            control.request_focus();
            self.next = None;
        }
    }

    pub fn is_going(&self) -> bool {
        self.next.is_some()
    }

    /// Whether the focus goes to one of `stops`, whose fold must open for it.
    pub fn goes_to(&self, stops: &[Stop]) -> bool {
        self.next.is_some_and(|(next, _)| stops.contains(&next))
    }

    /// Ends the frame, giving what was said in it.
    pub fn finish(&mut self) -> Option<String> {
        self.next = self
            .next
            .take()
            .and_then(|(stop, frames)| Some((stop, frames.checked_sub(1)?)));
        let said = std::mem::take(&mut self.said);
        (!said.is_empty()).then(|| said.join(" "))
    }
}
