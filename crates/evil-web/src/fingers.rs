//! Tells the application of every finger on the canvas, before eframe hears of the same press:
//! eframe gives egui one pointer, lets it go when any finger lifts, and may never tell of the
//! lift of another. A pointer event names its finger and what kind of pointer it is.

use std::rc::Rc;

use eframe::egui;
use midi_evil::FingerPhase;
use wasm_bindgen::{JsCast, JsValue};

use crate::keyboard::{Shared, in_editor, listen};

pub fn install(
    window: &web_sys::Window,
    document: &web_sys::Document,
    canvas: &web_sys::HtmlCanvasElement,
    shared: &Rc<Shared>,
) -> Result<(), JsValue> {
    // Otherwise a browser may take a finger that moves for scrolling or zooming, and end its touch.
    canvas.style().set_property("touch-action", "none")?;
    for (name, phase) in [
        ("pointerdown", FingerPhase::Pressed),
        ("pointermove", FingerPhase::Moved),
        ("pointerup", FingerPhase::Lifted),
        ("pointercancel", FingerPhase::Cancelled),
    ] {
        let (document, canvas, shared) = (document.clone(), canvas.clone(), Rc::clone(shared));
        listen(window, name, true, move |event: web_sys::PointerEvent| {
            let feed = shared.fingers.borrow();
            let Some(feed) = feed.as_ref() else {
                return;
            };
            let on_the_canvas = event
                .target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|target| target == **canvas);
            let pressed = phase == FingerPhase::Pressed;
            if pressed && !on_the_canvas {
                return;
            }
            if event.pointer_type() == "touch" {
                // A browser gives it the focus as the finger lifts, and an instrument plays
                // as it comes down.
                if pressed && !in_editor(document.active_element(), &canvas) {
                    let options = web_sys::FocusOptions::new();
                    options.set_prevent_scroll(true);
                    let _ = canvas.focus_with_options(&options);
                }
                let corner = canvas.get_bounding_client_rect();
                feed.finger(
                    event.pointer_id(),
                    phase,
                    egui::pos2(
                        event.client_x() as f32 - corner.left() as f32,
                        event.client_y() as f32 - corner.top() as f32,
                    ),
                );
            } else if pressed {
                feed.another_pointer_pressed();
            }
        })?;
    }
    Ok(())
}
