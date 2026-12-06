//! The render worker's zip entry closes the sync access handle it is given on every road out of
//! a batch: made, flushed first; refused by the work; failed by a render; and ended by the
//! handle's own write or cut throwing. A page cannot see a handle its ended worker left open, so
//! this holds the guard itself, over a handle that records what it is asked.

use evil_render::SourceKind;
use evil_render_worker::wire::{
    self, AnswerBuffers, AnswerForm, DosTime, GivenFile, Request, ZipBatch, ZipRefusal,
};
use js_sys::{Array, Function, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::wasm_bindgen_test;

const FOUR_TRACKS: &str =
    include_str!("../../coordination/web/probes/fixtures/zip-four-tracks.evil");
const LEAD: &[u8] = include_bytes!("../fixtures/lead.json");

/// A handle that records each call by name, and throws from `throws_in` when it is named.
fn recording_handle(throws_in: &str) -> JsValue {
    let make = Function::new_with_args(
        "throwsIn",
        "const calls = [];
         const call = (name) => {
           calls.push(name);
           if (name === throwsIn) {
             throw new DOMException('the store is full', name === 'write' ? 'QuotaExceededError' : 'InvalidStateError');
           }
         };
         return {
           calls,
           truncate() { call('truncate'); },
           write(buffer) { call('write'); return buffer.byteLength; },
           flush() { call('flush'); },
           close() { call('close'); },
           getSize() { return 0; },
         };",
    );
    make.call1(&JsValue::NULL, &throws_in.into()).unwrap()
}

fn calls(handle: &JsValue) -> Vec<String> {
    Reflect::get(handle, &"calls".into())
        .unwrap()
        .unchecked_into::<Array>()
        .iter()
        .map(|call| call.as_string().unwrap())
        .collect()
}

pub(crate) fn request(files: Vec<GivenFile>, limit_entries: u64) -> Request {
    Request::RenderZip {
        project_text: FOUR_TRACKS.to_owned(),
        files,
        batch: ZipBatch::Stems,
        modified: DosTime::of(2026, 12, 5, 13, 45, 30),
        limit_bytes: 3 * 1_024 * 1_024 * 1_024,
        limit_entries,
        file_name: "closing.zip".to_owned(),
    }
}

pub(crate) fn given() -> Vec<GivenFile> {
    vec![GivenFile {
        kind: SourceKind::Patch,
        reference: "patches/missing.json".to_owned(),
        bytes: LEAD.to_vec(),
    }]
}

/// The entry's answer to `request` written through `handle`.
pub(crate) fn answer(request: &Request, handle: &JsValue) -> AnswerForm {
    let encoded = wire::encode_request(request);
    let buffers = Array::new();
    for buffer in &encoded.buffers {
        buffers.push(&Uint8Array::from(*buffer));
    }
    let answered =
        evil_render_worker::entry::answer_zip_request(&encoded.form, buffers, handle.clone());
    let form = answered.get(0).unchecked_into::<Uint8Array>().to_vec();
    let lengths = AnswerBuffers {
        left: 0,
        right: 0,
        meter_blocks: 0,
    };
    wire::decode_answer(&form, lengths).unwrap().form
}

/// The handle was closed, and nothing but a close asked of it after: a real handle takes a
/// second close as nothing, which the guard's is on the road that closed it already.
fn closed_and_left_alone(calls: &[String]) {
    let first_close = calls.iter().position(|call| call == "close");
    let Some(first_close) = first_close else {
        panic!("the handle was never closed: {calls:?}");
    };
    assert!(
        calls[first_close..].iter().all(|call| call == "close"),
        "{calls:?}"
    );
}

#[wasm_bindgen_test]
fn a_made_zip_is_flushed_and_then_closed() {
    let handle = recording_handle("");
    assert!(matches!(
        answer(&request(given(), 5_000), &handle),
        AnswerForm::Made { .. }
    ));
    let calls = calls(&handle);
    closed_and_left_alone(&calls);
    let first_close = calls.iter().position(|call| call == "close").unwrap();
    assert_eq!(calls[first_close - 1], "flush", "{calls:?}");
    assert_eq!(calls[0], "truncate", "{calls:?}");
}

#[wasm_bindgen_test]
fn a_batch_the_work_refuses_closes_the_handle() {
    let handle = recording_handle("");
    assert!(matches!(
        answer(&request(given(), 1), &handle),
        AnswerForm::ZipRefused(ZipRefusal::TooManyEntries { .. })
    ));
    closed_and_left_alone(&calls(&handle));
}

#[wasm_bindgen_test]
fn a_batch_a_render_fails_closes_the_handle() {
    let handle = recording_handle("");
    assert!(matches!(
        answer(&request(Vec::new(), 5_000), &handle),
        AnswerForm::Failed(_)
    ));
    closed_and_left_alone(&calls(&handle));
}

#[wasm_bindgen_test]
fn a_write_that_throws_closes_the_handle() {
    let handle = recording_handle("write");
    assert!(matches!(
        answer(&request(given(), 5_000), &handle),
        AnswerForm::ZipRefused(ZipRefusal::NoRoom)
    ));
    closed_and_left_alone(&calls(&handle));
}

#[wasm_bindgen_test]
fn a_cut_that_throws_closes_the_handle() {
    let handle = recording_handle("truncate");
    assert!(matches!(
        answer(&request(given(), 5_000), &handle),
        AnswerForm::Failed(_)
    ));
    closed_and_left_alone(&calls(&handle));
}
