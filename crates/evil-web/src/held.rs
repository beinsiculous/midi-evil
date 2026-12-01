//! The one rendered sound the page holds outside the application's memory: the two channels a
//! worker transferred, kept here under a number from the moment they arrive until they are
//! handed to the page's audio or let go. Holding one more lets go of the one before, so the page
//! never holds two.

use std::cell::{Cell, RefCell};

use web_sys::js_sys::Float32Array;

/// A held sound's two channels, planar, as the worker transferred them.
pub struct Channels {
    pub left: Float32Array,
    pub right: Float32Array,
}

thread_local! {
    static HELD: RefCell<Option<(u64, Channels)>> = const { RefCell::new(None) };
    static NEXT_NUMBER: Cell<u64> = const { Cell::new(1) };
}

/// Holds `channels`, letting go of any sound held before, and gives the number they are held by.
pub fn hold(channels: Channels) -> u64 {
    let number = NEXT_NUMBER.with(|next| next.replace(next.get() + 1));
    HELD.with(|held| *held.borrow_mut() = Some((number, channels)));
    number
}

/// The channels held under `number`, which are no longer held; none when they were let go.
pub fn take(number: u64) -> Option<Channels> {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        if held.as_ref().is_some_and(|(holding, _)| *holding == number) {
            held.take().map(|(_, channels)| channels)
        } else {
            None
        }
    })
}

/// Lets go of the sound held under `number`, if it is still held.
pub fn let_go(number: u64) {
    drop(take(number));
}

/// Lets go of whatever sound is held.
pub fn let_go_any() {
    HELD.with(|held| held.borrow_mut().take());
}

/// How many sounds are held: none or one.
#[cfg(feature = "gate")]
pub fn count() -> usize {
    HELD.with(|held| usize::from(held.borrow().is_some()))
}
