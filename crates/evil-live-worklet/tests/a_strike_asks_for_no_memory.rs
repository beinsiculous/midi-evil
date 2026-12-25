//! An allocation that fails in the worklet ends it, so the room a kit is given has to be all that
//! its strikes will ever need. Counted here, in a process of its own, over everything the audio
//! thread does once a kit is taken up.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use evil_beats::{PadInput, maxwell_kit};
use evil_live_worklet::engine::Engine;
use evil_live_worklet::page::{Moment, Page};

struct Counting;
const NOW: Moment = Moment {
    on_the_page: 0.0,
    in_the_context: 0.0,
    running: true,
};

static ASKED: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is the system allocator's own.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ASKED.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: as the caller promised.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {
        // SAFETY: as the caller promised.
        unsafe { System.dealloc(place, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn a_kit_is_given_all_the_room_its_strikes_will_need() {
    /// What the engine makes sure of before it takes a kit up.
    const MADE_SURE_OF: usize = 256 * 1024;
    let mut kit = maxwell_kit().unwrap();
    for pad in kit.pads.iter_mut().flatten() {
        pad.voice.filter = Some(evil_beats::DrumFilter::default());
        pad.voice.loop_enabled = true;
    }
    let mut page: Page<()> = Page::new(0, usize::MAX);
    let attempt = page.begin(44_100);
    page.show_pads(&kit, NOW);
    let sent = page.up(attempt).remove(0);
    let mut engine = Engine::default();
    let write = |engine: &mut Engine, bytes: &[u8]| {
        let room = engine.message_room(bytes.len()).unwrap();
        room.copy_from_slice(bytes);
    };
    write(&mut engine, &sent.bytes);
    for samples in &sent.samples {
        let room = engine.sample_room(samples.len()).unwrap();
        room.copy_from_slice(samples);
    }
    let before = BYTES.load(Ordering::Relaxed);
    engine.take().unwrap();
    // The engine's own look for the room is counted with the rest.
    let taken = BYTES.load(Ordering::Relaxed) - before - MADE_SURE_OF;
    assert!(taken < MADE_SURE_OF / 4, "{taken}");
    page.answered(attempt, sent.number.unwrap(), Ok(()));

    let held = PadInput {
        held: 0xffff,
        velocity: 100,
        repeat: Some(32),
        tempo: 200.0,
    };
    let strikes = (0..100).map(|strike| (strike % 16, 100));
    let mut asked = 0;
    for message in page.play_pads(strikes, held, NOW) {
        write(&mut engine, &message.bytes);
        let before = ASKED.load(Ordering::Relaxed);
        engine.take().unwrap();
        engine.render();
        asked += ASKED.load(Ordering::Relaxed) - before;
    }
    for _ in 0..500 {
        let before = ASKED.load(Ordering::Relaxed);
        engine.render();
        asked += ASKED.load(Ordering::Relaxed) - before;
    }
    assert!(engine.left().iter().any(|sample| *sample != 0.0));
    assert_eq!(asked, 0);
}
