//! The gate's worker, in wasm: a panic hands its message to the function the script gave the
//! hook, as it happens and before the trap that stops the module. The gate's build of these tests
//! compiles in nothing else, since the trap leaves the module where it stopped and the hook
//! replaces the runner's own.

use std::cell::RefCell;
use std::rc::Rc;

use evil_render_worker::wire::{self, GateRequest, Request};
use js_sys::{Array, Function};
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};
use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
fn a_panic_hands_its_message_to_the_function_the_hook_was_given_before_the_trap() {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let hearing = Rc::clone(&heard);
    let reporter = Closure::<dyn FnMut(String)>::new(move |message: String| {
        hearing.borrow_mut().push(message);
    });
    evil_render_worker::entry::set_panic_reporter(
        reporter.as_ref().unchecked_ref::<Function>().clone(),
    );
    let form = wire::encode_request(&Request::Gate(GateRequest::Panic {
        message: "the gate asked for a panic".to_owned(),
    }))
    .form;
    // Called from the script's side, as worker.js calls it, so the trap is caught there.
    let call = Closure::once_into_js(move || {
        evil_render_worker::entry::answer_request(&form, Array::new());
    });
    let trapped = call.unchecked_ref::<Function>().call0(&JsValue::NULL);
    assert!(trapped.is_err(), "the panic did not stop the call");
    let heard = heard.borrow();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].contains("the gate asked for a panic"), "{heard:?}");
    reporter.forget();
}
