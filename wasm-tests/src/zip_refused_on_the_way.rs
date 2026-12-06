//! What the worker answers when the browser refused it on the way to the zip's file: only the
//! store's refusal of the window, as a private window's is, is no store; the quota's error is no
//! room; any other error is a failure in the browser's words.

use evil_render_worker::wire::{AnswerForm, ZipRefusal};
use js_sys::{Error, Object, Reflect};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::wasm_bindgen_test;

use crate::zip_handle_closing::{answer, given, request};

/// What the worker script hands the entry in place of a handle: where it was refused, and the
/// error, by its name.
fn refused(at: &str, error_name: &str) -> JsValue {
    let error = Error::new("the browser said no");
    error.set_name(error_name);
    let refusal = Object::new();
    Reflect::set(&refusal, &"refusedAt".into(), &at.into()).unwrap();
    Reflect::set(&refusal, &"error".into(), &error).unwrap();
    refusal.into()
}

fn answered(at: &str, error_name: &str) -> AnswerForm {
    answer(&request(given(), 5_000), &refused(at, error_name))
}

#[wasm_bindgen_test]
fn the_stores_refusal_of_the_window_is_no_store() {
    assert!(matches!(
        answered("store", "SecurityError"),
        AnswerForm::ZipRefused(ZipRefusal::NoStore)
    ));
}

#[wasm_bindgen_test]
fn the_quota_on_the_way_is_no_room() {
    for at in ["store", "file"] {
        assert!(matches!(
            answered(at, "QuotaExceededError"),
            AnswerForm::ZipRefused(ZipRefusal::NoRoom)
        ));
    }
}

#[wasm_bindgen_test]
fn any_other_error_on_the_way_is_a_failure_in_its_words() {
    for (at, name) in [
        ("store", "InvalidStateError"),
        ("file", "SecurityError"),
        ("file", "NoModificationAllowedError"),
    ] {
        let AnswerForm::Failed(failure) = answered(at, name) else {
            panic!("{at} {name} was not a failure");
        };
        assert!(failure.message.contains(name), "{}", failure.message);
    }
}
