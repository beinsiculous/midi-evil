//! A settlement of the page's files, held in wasm: the page's own file, compiled here by its path,
//! since the page itself is not built for these tests. Every pick, read and save the page begins
//! hands its answer over through this one function, so the frame it asks for is held here.

use std::cell::Cell;

use wasm_bindgen_test::wasm_bindgen_test;

#[path = "../../crates/evil-web/src/settle.rs"]
mod page_settle;

#[wasm_bindgen_test]
fn a_settlement_is_delivered_with_a_frame_asked_for_and_dropped_unheard_with_none() {
    let frames = Cell::new(0);
    let mut slot = None;
    assert!(page_settle::deliver(true, &mut slot, "answer", || frames.set(frames.get() + 1)));
    assert_eq!(slot, Some("answer"));
    assert_eq!(frames.get(), 1, "a settlement asks for a frame");
    let mut unheard = None;
    assert!(!page_settle::deliver(false, &mut unheard, "late", || {
        frames.set(frames.get() + 1)
    }));
    assert_eq!(unheard, None);
    assert_eq!(
        frames.get(),
        1,
        "nothing is asked for a handle that no longer listens"
    );
}
