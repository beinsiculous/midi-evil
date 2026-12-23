//! The worker's entry: what `worker.js` calls once the module is ready. A request comes in as its
//! form and its buffers and goes out as the answer's, each buffer a fresh array the script can
//! transfer to the page; nothing is kept between calls but the functions a panic and a render's
//! progress are reported to. A made file goes out as one `Blob`, made from the module's own memory, which the script posts as
//! it is: a `Blob` crosses to the page without its bytes being copied again. A zip goes out as
//! nothing at all: the script opens the file of the origin's private file system the request
//! names, and the entry writes the archive into it through its sync access handle as it is made.

use std::cell::RefCell;

use evil_render::RenderProgress;
use js_sys::{Array, Float32Array, Function, Uint8Array};
use wasm_bindgen::{JsCast, prelude::*};

use crate::wire::{self, Answer, Failure, FailureStage, ZipRefusal};
use crate::work::{Sink, SinkError, ZipBreakage};

thread_local! {
    /// The script's function a panic's message is handed to, as the panic happens.
    static PANIC_REPORTER: RefCell<Option<Function>> = const { RefCell::new(None) };
    /// The script's function a render's progress is handed to, as each track is rendered.
    static PROGRESS_REPORTER: RefCell<Option<Function>> = const { RefCell::new(None) };
    /// What the gate asked the next zip to do wrong.
    static BREAKAGE: RefCell<Breakage> = RefCell::new(Breakage::default());
}

/// What the gate's worker is asked to do wrong: the work's, and the sink's own.
#[derive(Default, Clone, Copy)]
struct Breakage {
    work: ZipBreakage,
    count_unread: bool,
    not_cut: bool,
    quota_taken_for_a_failure: bool,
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

/// Hands how far a render has got to `report` while it goes on: how many tracks, or entries of
/// a zip, are rendered, and of how many.
#[wasm_bindgen]
pub fn set_progress_reporter(report: Function) {
    PROGRESS_REPORTER.set(Some(report));
}

fn report_progress(progress: RenderProgress) {
    PROGRESS_REPORTER.with_borrow(|reporter| {
        if let Some(report) = reporter {
            let _ = report.call2(
                &JsValue::NULL,
                &JsValue::from_f64(progress.rendered_tracks as f64),
                &JsValue::from_f64(progress.tracks as f64),
            );
        }
    });
}

/// The answer to the request `form` and `buffers` make: `[form, left, right, meter blocks]`, a
/// byte array and three arrays of `f32`, each made here and owned by nobody else; and for a made
/// file a fifth, the file as a `Blob`.
#[wasm_bindgen]
pub fn answer_request(form: &[u8], buffers: Array) -> Array {
    let answer = match decode(form, buffers) {
        Ok(request) => crate::work::answer_reporting(request, &mut report_progress),
        Err(answer) => answer,
    };
    answered(answer)
}

/// The answer to a zip's request, its archive written through `opened`: the sync access handle
/// of the file the request names, or what the script was refused on the way to it, an object
/// with `refusedAt` — `"store"` when the private file system itself was refused, `"file"` when
/// its file or its handle was — and the `error` it was refused with. The handle is closed on
/// every road out, flushed first when the zip was made; the file is the page's to remove.
#[wasm_bindgen]
pub fn answer_zip_request(form: &[u8], buffers: Array, opened: JsValue) -> Array {
    let breakage = BREAKAGE.with(|breakage| *breakage.borrow());
    let answer = match decode(form, buffers) {
        Err(answer) => answer,
        Ok(request) => match opened.dyn_into::<SyncAccessHandle>() {
            Ok(handle) => write_zip(request, handle, breakage),
            Err(refusal) => refused_on_the_way(&refusal, breakage),
        },
    };
    answered(answer)
}

/// The request, or the failure to read it.
fn decode(form: &[u8], buffers: Array) -> Result<wire::Request, Answer> {
    let buffers = buffers
        .iter()
        .map(|buffer| buffer.unchecked_into::<Uint8Array>().to_vec())
        .collect();
    wire::decode_request(form, buffers).map_err(|error| {
        Answer::Failed(Failure {
            stage: FailureStage::Resolution,
            message: format!("the request could not be read: {error}"),
            cancelled: false,
        })
    })
}

/// The answer as the script posts it.
fn answered(answer: Answer) -> Array {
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

/// Write the archive through `handle`, cut to nothing first, closed by a guard however the batch
/// ends and flushed before that when it was made.
fn write_zip(request: wire::Request, handle: SyncAccessHandle, breakage: Breakage) -> Answer {
    let guard = Closing(handle);
    let mut sink = HandleSink {
        handle: &guard.0,
        position: 0,
        breakage,
    };
    if !breakage.not_cut
        && let Err(error) = guard.0.truncate(0.0)
    {
        return sink.ended(&error);
    }
    let answer =
        crate::work::answer_into_reporting(request, &mut sink, breakage.work, &mut report_progress);
    if !matches!(answer, Answer::MadeInStore { .. }) {
        return answer;
    }
    // Made: flushed and closed before the answer goes, so the page's take sees every byte. The
    // guard's close after this one does nothing.
    if let Err(error) = guard.0.flush().and_then(|()| guard.0.close()) {
        return sink.ended(&error);
    }
    answer
}

/// What a store refused on the way to the file is: no store, no room, or a failure.
fn refused_on_the_way(refusal: &JsValue, breakage: Breakage) -> Answer {
    let at = js_sys::Reflect::get(refusal, &"refusedAt".into())
        .ok()
        .and_then(|at| at.as_string());
    let error = js_sys::Reflect::get(refusal, &"error".into()).unwrap_or(JsValue::UNDEFINED);
    if is_quota(&error) && !breakage.quota_taken_for_a_failure {
        return Answer::ZipRefused(ZipRefusal::NoRoom);
    }
    // Only the store's refusal of this window, as a private window's is, is no store; any other
    // error on the way is a failure in the browser's words.
    if at.as_deref() == Some("store") && error_name(&error).as_deref() == Some("SecurityError") {
        return Answer::ZipRefused(ZipRefusal::NoStore);
    }
    Answer::Failed(Failure {
        stage: FailureStage::Render,
        message: format!(
            "the browser would not open the zip's file: {}",
            described(&error)
        ),
        cancelled: false,
    })
}

/// Whether an error is the store's quota exceeded.
fn is_quota(error: &JsValue) -> bool {
    error_name(error).as_deref() == Some("QuotaExceededError")
}

fn error_name(error: &JsValue) -> Option<String> {
    js_sys::Reflect::get(error, &"name".into())
        .ok()
        .and_then(|name| name.as_string())
}

/// An error's name and message, as a sentence carries them.
fn described(error: &JsValue) -> String {
    error.dyn_ref::<js_sys::Error>().map_or_else(
        || format!("{error:?}"),
        |error| {
            format!(
                "{}: {}",
                String::from(error.name()),
                String::from(error.message())
            )
        },
    )
}

#[wasm_bindgen]
extern "C" {
    /// A `FileSystemSyncAccessHandle`, or the gate's stand-in for one, which has the same four
    /// methods: declared by what is called on it, so a stand-in that is a plain object passes.
    #[wasm_bindgen(extends = js_sys::Object, is_type_of = is_a_handle)]
    type SyncAccessHandle;

    #[wasm_bindgen(method, structural, catch)]
    fn write(
        this: &SyncAccessHandle,
        bytes: &Uint8Array,
        options: &js_sys::Object,
    ) -> Result<f64, JsValue>;

    #[wasm_bindgen(method, structural, catch)]
    fn truncate(this: &SyncAccessHandle, size: f64) -> Result<(), JsValue>;

    #[wasm_bindgen(method, structural, catch)]
    fn flush(this: &SyncAccessHandle) -> Result<(), JsValue>;

    #[wasm_bindgen(method, structural, catch)]
    fn close(this: &SyncAccessHandle) -> Result<(), JsValue>;
}

/// Whether `value` has a handle's `write`: what the script hands when it opened the file.
fn is_a_handle(value: &JsValue) -> bool {
    js_sys::Reflect::get(value, &"write".into()).is_ok_and(|write| write.is_function())
}

/// Closes its handle when it is dropped: dropping a handle in Rust closes nothing, and an open
/// handle keeps its file from being removed.
struct Closing(SyncAccessHandle);

impl Drop for Closing {
    fn drop(&mut self) {
        let _ = self.0.close();
    }
}

/// The archive's bytes written through a handle, each write at the end of the last, and each
/// write's count read: a store that is full writes short, or answers a count that is none.
struct HandleSink<'handle> {
    handle: &'handle SyncAccessHandle,
    position: u64,
    breakage: Breakage,
}

impl HandleSink<'_> {
    /// The batch ended by `error` from the handle: refused for room when it is the quota's,
    /// failed otherwise.
    fn ended(&self, error: &JsValue) -> Answer {
        match self.sink_error(error) {
            SinkError::Full => Answer::ZipRefused(ZipRefusal::NoRoom),
            SinkError::Failed(message) => Answer::Failed(Failure {
                stage: FailureStage::Render,
                message,
                cancelled: false,
            }),
        }
    }

    fn sink_error(&self, error: &JsValue) -> SinkError {
        if is_quota(error) && !self.breakage.quota_taken_for_a_failure {
            SinkError::Full
        } else {
            SinkError::Failed(format!(
                "the browser would not write the zip: {}",
                described(error)
            ))
        }
    }
}

impl Sink for HandleSink<'_> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError> {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"at".into(), &(self.position as f64).into());
        // SAFETY: a view of the module's memory is good until that memory grows, which only an
        // allocation in this module can make it do; nothing here allocates between the view and
        // the write, which copies the bytes before it returns.
        let view = unsafe { Uint8Array::view(bytes) };
        let written = self
            .handle
            .write(&view, &options)
            .map_err(|error| self.sink_error(&error))?;
        if written != bytes.len() as f64 && !self.breakage.count_unread {
            return Err(SinkError::Full);
        }
        self.position += bytes.len() as u64;
        Ok(())
    }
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

/// Whether the next requests' given files are parsed without their CRC-32 compared: the gate's
/// negative control for a loaded file rewritten at its own length.
#[cfg(feature = "gate")]
#[wasm_bindgen]
pub fn set_crc_uncompared(uncompared: bool) {
    crate::work::leave_crc_uncompared(uncompared);
}

/// Whether the next inspections answer a patch's tail as its stored envelope's release alone: the
/// gate's negative control for a tail its performance routes and its delay lengthen.
#[cfg(feature = "gate")]
#[wasm_bindgen]
pub fn set_tail_from_the_stored_envelope(stored_alone: bool) {
    crate::work::answer_tails_from_the_stored_envelope(stored_alone);
}

/// Whether the next renders keep every voice they meet, whatever its bytes: the gate's negative
/// control for the kept voices' budget.
#[cfg(feature = "gate")]
#[wasm_bindgen]
pub fn set_kept_voices_unbounded(unbounded: bool) {
    evil_synth::keep_voices_unbounded_for_the_gate(unbounded);
}

/// What the gate asks the next zips to do wrong, by the names of its stand-ins and its negative
/// controls, separated by commas: `fail-entry-N` fails the render of the plan's entry N, counted
/// from one, and `panic-entry-N` panics as it reaches it; `crc-of-zeros`, `size-wrong-in-the-directory`, `bytes-limit-unheld`,
/// `entries-limit-unheld`, `write-count-unread`, `file-not-cut` and `quota-taken-for-a-failure`
/// are its controls.
#[cfg(feature = "gate")]
#[wasm_bindgen]
pub fn set_zip_breakage(names: &str) {
    let mut breakage = Breakage::default();
    for name in names.split(',') {
        match name {
            "crc-of-zeros" => breakage.work.crc_of_zeros = true,
            "size-wrong-in-the-directory" => breakage.work.size_wrong_in_the_directory = true,
            "bytes-limit-unheld" => breakage.work.bytes_limit_unheld = true,
            "entries-limit-unheld" => breakage.work.entries_limit_unheld = true,
            "write-count-unread" => breakage.count_unread = true,
            "file-not-cut" => breakage.not_cut = true,
            "quota-taken-for-a-failure" => breakage.quota_taken_for_a_failure = true,
            other => {
                if let Some(place) = other
                    .strip_prefix("fail-entry-")
                    .and_then(|place| place.parse::<usize>().ok())
                {
                    breakage.work.failing_entry = place.checked_sub(1);
                }
                if let Some(place) = other
                    .strip_prefix("panic-entry-")
                    .and_then(|place| place.parse::<usize>().ok())
                {
                    breakage.work.panicking_entry = place.checked_sub(1);
                }
            }
        }
    }
    BREAKAGE.with(|current| *current.borrow_mut() = breakage);
}
