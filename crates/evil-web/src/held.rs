//! The one rendered sound the page holds outside the application's memory: the two channels a
//! worker transferred, kept here under a number from the moment they arrive until they are
//! handed to the page's audio or let go. Holding one more lets go of the one before, so the page
//! never holds two.
//!
//! The worker that rendered a sound goes with it, answered and idle, and is terminated once the
//! sound has settled: a second after the last of it is in the audio's buffer, playing or stopped
//! by then; or at once when it is stopped before the last of it is there or never played, when
//! another render begins, or when the page is left. A long song's worker holds most of a gibibyte,
//! and in Chromium, where it and the page are one process's, a frame that needs memory mapped, or
//! code compiled for the first time, waits while that is torn down: up to 50 ms. Both the frame
//! that makes the audio's buffer and the one that starts the sound do; those of a sound already
//! playing seldom do, and for less. The price is the worker's memory kept until then.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use wasm_bindgen::{JsCast, prelude::*};
use web_sys::Worker;
use web_sys::js_sys::Float32Array;

use crate::meters::ChannelMeasures;

/// A held sound's two channels, planar, as the worker transferred them.
pub struct Channels {
    pub left: Float32Array,
    pub right: Float32Array,
    /// What the render measured of each channel, for the meters that move while it plays.
    pub measures: ChannelMeasures,
    /// The worker that transferred them, terminated as they are dropped unless it is left to
    /// `end_once_settled`; none when no worker did.
    pub spent_worker: Option<SpentWorker>,
}

/// How long after a sound is handed over its worker is ended.
const SETTLED_MILLISECONDS: i32 = 1000;

/// A worker that has answered and is heard no longer: dropping it terminates it.
pub struct SpentWorker {
    _unended: Rc<Unended>,
}

/// The worker until it is terminated, which leaving the page does while its sound is still held.
struct Unended(RefCell<Option<Worker>>);

impl SpentWorker {
    pub fn new(worker: Worker) -> Self {
        let unended = Rc::new(Unended(RefCell::new(Some(worker))));
        SPENT_WORKERS.with(|spent| {
            let mut spent = spent.borrow_mut();
            spent.retain(|earlier| earlier.strong_count() > 0);
            spent.push(Rc::downgrade(&unended));
        });
        Self { _unended: unended }
    }
}

impl Unended {
    fn end(&self) {
        if let Some(worker) = self.0.take() {
            #[cfg(feature = "gate")]
            crate::gate::worker_ending();
            worker.terminate();
        }
    }
}

impl Drop for Unended {
    fn drop(&mut self) {
        self.end();
    }
}

thread_local! {
    static HELD: RefCell<Option<(u64, Channels)>> = const { RefCell::new(None) };
    /// The worker of the sound last handed over, until its ending, under a number of its own.
    static SETTLING: RefCell<Option<(u64, SpentWorker)>> = const { RefCell::new(None) };
    static NEXT_NUMBER: Cell<u64> = const { Cell::new(1) };
    /// Every worker that has answered with a sound, whoever holds it now: a sound being handed
    /// over is the audio's, out of `HELD`'s reach.
    static SPENT_WORKERS: RefCell<Vec<Weak<Unended>>> = const { RefCell::new(Vec::new()) };
}

/// How many workers have answered with a sound and are not yet ended.
#[cfg(feature = "gate")]
pub fn spent_workers() -> usize {
    SPENT_WORKERS.with(|spent| {
        spent
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|worker| worker.0.borrow().is_some())
            .count()
    })
}

/// Holds `channels`, letting go of any sound held before, and gives the number they are held by.
pub fn hold(channels: Channels) -> u64 {
    let number = NEXT_NUMBER.with(|next| next.replace(next.get() + 1));
    HELD.with(|held| *held.borrow_mut() = Some((number, channels)));
    number
}

/// Leaves `worker` with the sound held under `number`, to be terminated when that is let go; at
/// once when it already was.
pub fn keep_worker(number: u64, worker: SpentWorker) {
    HELD.with(|held| {
        if let Some((holding, channels)) = held.borrow_mut().as_mut()
            && *holding == number
        {
            channels.spent_worker = Some(worker);
        }
    });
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

/// The samples held under `number` in the application's memory, their worker ended before they are
/// copied there; none when they were let go.
pub fn take_samples(number: u64, sample_rate: u32) -> Option<midi_evil::StereoSound> {
    let Channels {
        left,
        right,
        spent_worker,
        measures: _,
    } = take(number)?;
    drop(spent_worker);
    Some(midi_evil::StereoSound {
        left: left.to_vec(),
        right: right.to_vec(),
        sample_rate,
    })
}

/// Lets go of the sound held under `number`, if it is still held.
pub fn let_go(number: u64) {
    drop(take(number));
}

/// Lets go of whatever sound is held, and ends every worker that answered with one. A sound being
/// handed over goes on without its worker: its arrays are the page's.
pub fn let_go_any() {
    drop(HELD.take());
    drop(SETTLING.take());
    for worker in SPENT_WORKERS.take().iter().filter_map(Weak::upgrade) {
        worker.end();
    }
}

/// Ends the worker of a sound handed over just now, once the sound has settled; at once when the
/// page gives no timer.
pub fn end_once_settled(worker: SpentWorker) {
    let number = NEXT_NUMBER.with(|next| next.replace(next.get() + 1));
    drop(SETTLING.replace(Some((number, worker))));
    let end = Closure::once_into_js(move || {
        // A later sound's worker has a timer of its own.
        let settled = SETTLING.with(|settling| {
            settling
                .borrow_mut()
                .take_if(|(settling, _)| *settling == number)
        });
        drop(settled);
    });
    let timer = web_sys::window().and_then(|window| {
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                end.unchecked_ref(),
                SETTLED_MILLISECONDS,
            )
            .ok()
    });
    if timer.is_none() {
        drop(SETTLING.take());
    }
}

/// How many sounds are held: none or one.
#[cfg(feature = "gate")]
pub fn count() -> usize {
    HELD.with(|held| usize::from(held.borrow().is_some()))
}
