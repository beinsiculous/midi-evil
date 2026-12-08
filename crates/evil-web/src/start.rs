//! The page's start, as one state on the canvas that the page and the workstation both read and
//! write: loading as the page is served, then started or failed, each final. The page owns what
//! goes wrong before the workstation runs and a start that never ends; the workstation owns the
//! rest. Whichever ends the start says so once, in the current element and the live region; the
//! other, finding it ended, says nothing more. What the page shows in each state is the page's
//! own, read from the state.

use wasm_bindgen::JsCast;

use crate::bridge::{CURRENT_ID, LIVE_ID};

/// The canvas's attribute that holds the state; the page names it with its first value.
const ATTRIBUTE: &str = "data-start";
const STARTED: &str = "started";
const FAILED: &str = "failed";

fn has_failed(canvas: &web_sys::Element) -> bool {
    canvas.get_attribute(ATTRIBUTE).as_deref() == Some(FAILED)
}

/// Whether the page has already given the start up — its deadline passed, or it failed — so the
/// workstation does not start behind what the page shows instead.
pub fn given_up(canvas: &web_sys::HtmlCanvasElement) -> bool {
    has_failed(canvas.unchecked_ref())
}

/// Marks the start ended well, once the editor's first frame is up; a start the page has given up
/// stays given up, and this says so.
pub fn mark_started(canvas: &web_sys::HtmlCanvasElement) -> bool {
    if given_up(canvas) {
        return false;
    }
    let _ = canvas.set_attribute(ATTRIBUTE, STARTED);
    true
}

/// Ends the start as failed and says why, in the current element and the live region, unless the
/// page ended it first, when nothing more is said there. The console hears it either way.
pub fn fail(reason: &str) {
    let sentence = midi_evil::start_failure(reason);
    web_sys::console::error_1(&sentence.as_str().into());
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if let Some(canvas) = document.get_element_by_id(crate::CANVAS_ID) {
        if has_failed(&canvas) {
            return;
        }
        let _ = canvas.set_attribute(ATTRIBUTE, FAILED);
    }
    for id in [CURRENT_ID, LIVE_ID] {
        if let Some(element) = document.get_element_by_id(id) {
            element.set_text_content(Some(&sentence));
        }
    }
}
