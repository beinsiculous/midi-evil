//! The worker's entry: what `worker.js` calls once the module is ready. A request comes in as its
//! form and its buffers and goes out as the answer's, each buffer a fresh array the script can
//! transfer to the page; nothing is kept between calls but the function a panic is reported to. A
//! made file goes out as one `Blob`, made from the module's own memory, which the script posts as
//! it is: a `Blob` crosses to the page without its bytes being copied again.

use std::cell::RefCell;

use js_sys::{Array, Float32Array, Function, Uint8Array};
use wasm_bindgen::{JsCast, prelude::*};

use crate::wire::{self, Answer, Failure, FailureStage};

thread_local! {
    /// The script's function a panic's message is handed to, as the panic happens.
    static PANIC_REPORTER: RefCell<Option<Function>> = const { RefCell::new(None) };
}

/// What this module was built from, which the script compares with its own stamp.
#[wasm_bindgen]
pub fn build_identity() -> String {
    crate::BUILD_IDENTITY.to_owned()
}

/// Hands every panic's message to `report` before the module stops: the wasm build aborts on a
/// panic, and an abort reaches the script only as a trap that says nothing of why.
#[wasm_bindgen]
pub fn set_panic_reporter(report: Function) {
    PANIC_REPORTER.with(|reporter| *reporter.borrow_mut() = Some(report));
    std::panic::set_hook(Box::new(|panic| {
        // The panic's own words, without the place in the source it was raised at.
        let message = panic
            .payload_as_str()
            .map_or_else(|| panic.to_string(), str::to_owned);
        PANIC_REPORTER.with(|reporter| {
            if let Ok(reporter) = reporter.try_borrow()
                && let Some(report) = reporter.as_ref()
            {
                let _ = report.call1(&JsValue::NULL, &JsValue::from_str(&message));
            }
        });
    }));
}

/// The answer to the request `form` and `buffers` make: `[form, left, right, meter blocks]`, a
/// byte array and three arrays of `f32`, each made here and owned by nobody else; and for a made
/// file a fifth, the file as a `Blob`.
#[wasm_bindgen]
pub fn answer_request(form: &[u8], buffers: Array) -> Array {
    let buffers = buffers
        .iter()
        .map(|buffer| buffer.unchecked_into::<Uint8Array>().to_vec())
        .collect();
    let answer = match wire::decode_request(form, buffers) {
        Ok(request) => crate::work::answer(request),
        Err(error) => Answer::Failed(Failure {
            stage: FailureStage::Resolution,
            message: format!("the request could not be read: {error}"),
            cancelled: false,
        }),
    };
    let encoded = encode(answer);
    let answered = Array::new();
    answered.push(&Uint8Array::from(encoded.form.as_slice()));
    for channel in [&encoded.left, &encoded.right, &encoded.meter_blocks] {
        answered.push(&Float32Array::from(channel.as_slice()));
    }
    if !encoded.file.is_empty() {
        answered.push(&blob_of(&encoded.file));
    }
    answered
}

/// The bytes as a `Blob`, copied once, straight from the module's memory. A `Blob` the browser
/// will not make is none, which the page reads as an answer it cannot read.
fn blob_of(bytes: &[u8]) -> JsValue {
    let options = web_sys::BlobPropertyBag::new();
    let parts = Array::new();
    // SAFETY: a view of the module's memory is good until that memory grows, which only an
    // allocation in this module can make it do. The view is taken last, after everything the
    // constructor is given but the view itself; it is put in the parts by a call into JavaScript,
    // which allocates nothing here; and the constructor copies it before it returns.
    let view = unsafe { Uint8Array::view(bytes) };
    parts.push(&view);
    web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .map_or(JsValue::UNDEFINED, JsValue::from)
}

#[cfg(not(feature = "gate"))]
fn encode(answer: Answer) -> wire::EncodedAnswer {
    wire::encode_answer(answer)
}

/// The gate's worker says how large its memory is with every answer, which is the only way a
/// page that is not isolated can learn it.
#[cfg(feature = "gate")]
fn encode(answer: Answer) -> wire::EncodedAnswer {
    let pages = core::arch::wasm32::memory_size(0) as u64;
    wire::encode_answer_with_memory(answer, pages * 65_536)
}

/// Whether the script is to hold `form` back without saying it has started.
#[cfg(feature = "gate")]
#[wasm_bindgen]
pub fn holds_back_start(form: &[u8]) -> bool {
    wire::never_starts(form)
}

/// Compiled in by the gate's feature alone, so a check of the worker's wasm can tell the gate's
/// build from a visitor's; given out so the build keeps it.
#[cfg(feature = "gate")]
const GATE_MARKER: &str = "midi-evil-gate-worker-with-test-requests";

#[cfg(feature = "gate")]
#[wasm_bindgen]
pub fn gate_marker() -> String {
    GATE_MARKER.to_owned()
}
