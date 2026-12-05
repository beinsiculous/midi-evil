//! The page's side of the render worker, and the seam the application renders elsewhere through.
//! Each render is a module worker of its own, made when the render is asked for and terminated
//! however it ends — answered, failed, cancelled, out of time, or the page leaving — since
//! terminating is the only cancel a running render has and the only way a worker gives its memory
//! back. The request is copied out of the application's memory when the render begins and posted
//! once the worker says it is ready; the sound the worker transfers back is held, never copied
//! into the application's memory; and everything the worker says is heard through the
//! application's own conversation, which holds the order a worker speaks in. A file made in the
//! worker arrives as a `Blob`, kept with its job as an answer not yet read until the application
//! asks for it, when it is held among the page's files; an answer never read goes with its job. A
//! draft's recording is never copied: the picked file itself is posted, and the worker reads it,
//! within a deadline that grows with the size it was picked at.

use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use evil_render_worker::wire;
use midi_evil::{
    DraftFigures, DraftHandle, Drafted, FailedDraft, FileHandle, FileMade, HeldFile, HeldSound,
    Made, PreviewSound, RenderError, RenderHandle, RenderRequest, RenderStage, RenderSuccess,
    RenderWorkerFailure, TempoCandidate, WorkerConversation, WorkerEvent, WorkerStep,
};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::js_sys::{Array, Float32Array, Object, Reflect, Uint8Array};
use web_sys::{Blob, ErrorEvent, Event, MessageEvent, Worker, WorkerOptions, WorkerType};

use eframe::egui;

use crate::describe;
use crate::held::{self, Channels};
use crate::held_files::{self, Outliving};

/// How long a worker has to say it is ready once it is made, and to say it has started once it
/// is sent its request. Once started it has no deadline: a slow machine is not a broken one.
pub const START_DEADLINE_MILLISECONDS: i32 = 30_000;

thread_local! {
    /// Every render begun, so the page's leaving can end the ones still running.
    static RENDERS: RefCell<Vec<Weak<RefCell<Job>>>> = const { RefCell::new(Vec::new()) };
}

/// Renders in the page's workers, waking the application's context when each render ends.
pub struct PageWorkers(pub egui::Context);

impl midi_evil::RenderElsewhere for PageWorkers {
    fn begin(&mut self, request: RenderRequest) -> Box<dyn RenderHandle> {
        held::let_go_any();
        Box::new(PageRender(WorkerJob::begin(
            &render_request(request),
            self.0.clone(),
        )))
    }

    fn let_go(&mut self, sound: HeldSound) {
        held::let_go(sound.number);
    }

    fn begin_file(&mut self, request: RenderRequest, made: FileMade) -> Box<dyn FileHandle> {
        Box::new(PageFile(WorkerJob::begin(
            &file_request(request, made),
            self.0.clone(),
        )))
    }

    /// The recording's file as the page holds it, posted to a worker of its own; a file the page
    /// no longer holds is one that has changed.
    fn begin_draft(
        &mut self,
        recording: &HeldFile,
        beats_per_minute: Option<f64>,
        grid: u8,
    ) -> Box<dyn DraftHandle> {
        let Some(file) = held_files::get(recording.number) else {
            return FailedDraft::boxed(RenderError {
                stage: RenderStage::Render,
                message: midi_evil::draft_worker_failure(
                    &recording.name,
                    &RenderWorkerFailure::RecordingUnread,
                ),
                cancelled: false,
            });
        };
        #[cfg(feature = "gate")]
        if let Some(through_memory) =
            crate::gate::draft_in_place_of(&file, recording, beats_per_minute, grid, &self.0)
        {
            return through_memory;
        }
        Box::new(PageDraft::new(
            WorkerJob::begin_draft(&file, recording, beats_per_minute, grid, self.0.clone()),
            &recording.name,
        ))
    }
}

/// The most a draft's worker decodes and answers: the recording's frames and the project's text,
/// as the browser recovers and opens them.
pub fn draft_limits() -> wire::DraftLimits {
    let limits = wire::DraftLimits {
        frames: midi_evil::RECOVER_LIMIT_FRAMES,
        text_bytes: midi_evil::OPEN_LIMIT_BYTES,
    };
    #[cfg(feature = "gate")]
    let limits = crate::gate::draft_limits_in_place_of(limits);
    limits
}

/// The wire's form of the application's request to render, which it consumes.
pub fn render_request(request: RenderRequest) -> wire::Request {
    let (project_text, start_tick, end_tick, files) = wire_fields(request);
    let request = wire::Request::Render {
        project_text,
        start_tick,
        end_tick,
        files,
    };
    #[cfg(feature = "gate")]
    let request = crate::gate::request_in_place_of(request);
    request
}

/// The wire's form of the application's request to make a file of `made`. The gate's request
/// stands in for a render's alone, so a row can keep a made file's download before it.
pub fn file_request(request: RenderRequest, made: FileMade) -> wire::Request {
    let (project_text, start_tick, end_tick, files) = wire_fields(request);
    match made {
        FileMade::Wav => wire::Request::RenderWav {
            project_text,
            start_tick,
            end_tick,
            files,
        },
        FileMade::Midi => wire::Request::ExportMidi {
            project_text,
            start_tick,
            end_tick,
            files,
        },
    }
}

/// A request's project, range and files, in the order the wire's requests name them.
type WireFields = (String, u64, Option<u64>, Vec<wire::GivenFile>);

fn wire_fields(request: RenderRequest) -> WireFields {
    let files = request
        .files
        .into_iter()
        .map(|file| wire::GivenFile {
            kind: file.kind,
            reference: file.reference,
            bytes: file.bytes,
        })
        .collect();
    (
        request.project_text,
        request.start_tick,
        request.end_tick,
        files,
    )
}

/// A render as the application asks after it.
pub struct PageRender(pub WorkerJob);

impl RenderHandle for PageRender {
    fn answer(&mut self) -> Option<Result<RenderSuccess, RenderError>> {
        Some(match self.0.outcome()? {
            Ok(Answered::Rendered(success)) => Ok(success),
            Ok(Answered::Drafted(_) | Answered::DraftRefused(_) | Answered::Made(_)) => {
                Err(failure(&RenderWorkerFailure::CouldNotRead))
            }
            Err(error) => Err(error),
        })
    }

    fn cancel(&mut self) {
        self.0.end();
    }
}

/// A file being made, as the application asks after it.
pub struct PageFile(pub WorkerJob);

impl FileHandle for PageFile {
    fn answer(&mut self) -> Option<Result<Made, RenderError>> {
        Some(match self.0.outcome()? {
            Ok(Answered::Made(unread)) => Ok(held_made(unread.figures, unread.file.blob().clone())),
            Ok(Answered::Rendered(_) | Answered::Drafted(_) | Answered::DraftRefused(_)) => {
                Err(failure(&RenderWorkerFailure::CouldNotRead))
            }
            Err(error) => Err(error),
        })
    }

    fn cancel(&mut self) {
        self.0.end();
    }
}

/// A draft being made, as the application asks after it. Its worker's refusals are said by the
/// recording's name, which the worker never learns.
pub struct PageDraft {
    job: Option<WorkerJob>,
    recording_name: String,
}

impl PageDraft {
    pub fn new(job: WorkerJob, recording_name: &str) -> Self {
        Self {
            job: Some(job),
            recording_name: recording_name.to_owned(),
        }
    }
}

/// A draft refused at one of its limits, in the sentence that names the recording and the limit.
pub fn draft_refused(recording_name: &str, refusal: wire::DraftRefusal) -> RenderError {
    RenderError {
        stage: RenderStage::Render,
        message: match refusal {
            wire::DraftRefusal::TooLong {
                frame_limit,
                sample_rate,
            } => midi_evil::recording_too_long(recording_name, frame_limit, sample_rate),
            wire::DraftRefusal::TextTooLarge { limit_bytes } => {
                midi_evil::draft_too_large(limit_bytes)
            }
        },
        cancelled: false,
    }
}

impl DraftHandle for PageDraft {
    fn answer(&mut self) -> Option<Result<Drafted, RenderError>> {
        let job = self.job.as_mut()?;
        Some(match job.outcome()? {
            Ok(Answered::Drafted(drafted)) => Ok(drafted),
            Ok(Answered::DraftRefused(refusal)) => {
                Err(draft_refused(&self.recording_name, refusal))
            }
            Ok(Answered::Rendered(_) | Answered::Made(_)) => {
                Err(failure(&RenderWorkerFailure::CouldNotRead))
            }
            Err(error) => Err(error),
        })
    }

    fn cancel(&mut self) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        #[cfg(feature = "gate")]
        if crate::gate::draft_cancel_leaves_the_worker() {
            crate::gate::keep_alive(Box::new(job));
            return;
        }
        job.end();
    }
}

/// What a worker answered, as the page keeps it.
pub enum Answered {
    /// A render, its sound held under the number its success names.
    Rendered(RenderSuccess),
    /// A recovery draft: its project's text and its report's figures.
    Drafted(Drafted),
    /// A recovery draft refused at one of its limits.
    DraftRefused(wire::DraftRefusal),
    /// A file, not yet read: held among the page's files only once the application asks for it.
    Made(UnreadFile),
}

/// A made file's answer as it arrived: what its sentence needs, and its `Blob`.
pub struct UnreadFile {
    figures: wire::MadeFigures,
    file: Outliving,
}

/// One worker's render or draft, from its making to its end.
pub struct WorkerJob(Rc<RefCell<Job>>);

struct Job {
    conversation: WorkerConversation,
    /// The worker while it runs; none once the job has ended, which every listener reads first.
    worker: Option<Worker>,
    /// The request's form and buffers, copied out of the application's memory, until posted.
    request: Option<(Uint8Array, Array)>,
    /// A draft's recording: the picked file, posted beside the request and never copied, until
    /// posted; and its name and the size it was picked at for as long as the job lasts.
    recording: Option<Blob>,
    recording_name: Option<String>,
    recording_size: u64,
    outcome: Option<Result<Answered, RenderError>>,
    /// Asked for a frame when the outcome is set, so the application takes it at its next frame
    /// rather than at its next idle repaint.
    wake: egui::Context,
    listeners: Option<Listeners>,
    deadline: Option<Deadline>,
    /// Callbacks the job ended from inside: none is dropped while it may be running, so each
    /// waits here for the next asking or the job's own drop.
    retired: Vec<Box<dyn Any>>,
}

struct Listeners {
    message: Closure<dyn FnMut(MessageEvent)>,
    error: Closure<dyn FnMut(Event)>,
    message_error: Closure<dyn FnMut(MessageEvent)>,
}

struct Deadline {
    timer: i32,
    _callback: Closure<dyn FnMut()>,
}

/// An answer's form and the arrays beside it, as they arrived.
struct AnswerArrays {
    form: Uint8Array,
    left: Float32Array,
    right: Float32Array,
    meter_blocks: Float32Array,
    /// A made file, which comes as a `Blob` beside the arrays.
    file: Option<Blob>,
}

impl WorkerJob {
    /// Makes the worker for `request`, whose bytes are copied now, and listens to it; `wake` is
    /// asked for a frame when it has an outcome. A worker the browser will not make is the
    /// render's failure at once.
    pub fn begin(request: &wire::Request, wake: egui::Context) -> Self {
        let encoded = wire::encode_request(request);
        let buffers = Array::new();
        for buffer in &encoded.buffers {
            buffers.push(&Uint8Array::from(*buffer));
        }
        Self::start(
            Uint8Array::from(encoded.form.as_slice()),
            buffers,
            None,
            WorkerConversation::new(evil_render_worker::BUILD_IDENTITY),
            wake,
        )
    }

    /// Makes a draft's worker, to be posted `file`, held as `recording`, beside a request that
    /// names its size and the limits it is drafted within.
    pub fn begin_draft(
        file: &Blob,
        recording: &HeldFile,
        beats_per_minute: Option<f64>,
        grid: u8,
        wake: egui::Context,
    ) -> Self {
        let form = wire::encode_draft_form(
            &recording.name,
            recording.size,
            beats_per_minute,
            grid,
            draft_limits(),
        );
        Self::start(
            Uint8Array::from(form.as_slice()),
            Array::new(),
            Some((file.clone(), recording)),
            WorkerConversation::drafting(evil_render_worker::BUILD_IDENTITY, recording.size),
            wake,
        )
    }

    fn start(
        form: Uint8Array,
        buffers: Array,
        recording: Option<(Blob, &HeldFile)>,
        conversation: WorkerConversation,
        wake: egui::Context,
    ) -> Self {
        let (file, recording_name, recording_size) = match recording {
            Some((file, held)) => (Some(file), Some(held.name.clone()), held.size),
            None => (None, None, 0),
        };
        let job = Rc::new(RefCell::new(Job {
            conversation,
            worker: None,
            request: Some((form, buffers)),
            recording: file,
            recording_name,
            recording_size,
            outcome: None,
            wake,
            listeners: None,
            deadline: None,
            retired: Vec::new(),
        }));
        match make_worker() {
            Ok(worker) => {
                let listeners = listen(&job, &worker);
                let mut started = job.borrow_mut();
                started.worker = Some(worker);
                started.listeners = Some(listeners);
                started.arm_deadline(Rc::downgrade(&job), start_deadline_milliseconds());
                drop(started);
                RENDERS.with(|renders| {
                    let mut renders = renders.borrow_mut();
                    renders.retain(|render| render.strong_count() > 0);
                    renders.push(Rc::downgrade(&job));
                });
            }
            Err(reason) => {
                job.borrow_mut()
                    .settle(Err(failure(&RenderWorkerFailure::CouldNotLoad(Some(
                        reason,
                    )))));
            }
        }
        Self(job)
    }

    /// The outcome, once there is one; asked from the application's frame, never from a
    /// callback of the job's, so this is where the callbacks it ended are dropped.
    pub fn outcome(&mut self) -> Option<Result<Answered, RenderError>> {
        let mut job = self.0.borrow_mut();
        job.retired.clear();
        job.outcome.take()
    }

    /// Ends the job wherever it has got to and lets go of a sound or a file it was answered with.
    pub fn end(&mut self) {
        let mut job = self.0.borrow_mut();
        job.end();
        // An unread file's `Blob` goes with the outcome; a sound is held apart, and let go here.
        if let Some(Ok(Answered::Rendered(success))) = job.outcome.take()
            && let Some(sound) = success.sound.held()
        {
            held::let_go(sound.number);
        }
        job.retired.clear();
    }
}

impl Drop for WorkerJob {
    fn drop(&mut self) {
        self.end();
    }
}

impl Job {
    /// What the worker said or the browser said of it, heard in order.
    fn hear(job: &Rc<RefCell<Self>>, event: WorkerEvent, answer: Option<AnswerArrays>) {
        let weak = Rc::downgrade(job);
        let Ok(mut job) = job.try_borrow_mut() else {
            return;
        };
        if job.worker.is_none() {
            return;
        }
        let started = event == WorkerEvent::Started;
        let was_reading = job.conversation.is_reading();
        #[cfg(feature = "gate")]
        if let WorkerEvent::Read { bytes } = event {
            crate::gate::heard_read(bytes);
        }
        match job.conversation.hear(event) {
            WorkerStep::SendRequest => job.send_request(weak),
            // Started on a draft: the read's own deadline, which grows with the recording.
            WorkerStep::Wait if started && job.conversation.is_reading() => {
                job.clear_deadline();
                let read = midi_evil::read_deadline(
                    std::time::Duration::from_millis(start_deadline_milliseconds() as u64),
                    job.recording_size,
                );
                job.arm_deadline(weak, read.as_millis().try_into().unwrap_or(i32::MAX));
            }
            WorkerStep::Wait if started || was_reading => job.clear_deadline(),
            WorkerStep::Wait => {}
            WorkerStep::ReadAnswer => job.settle(answer.map_or_else(
                || Err(failure(&RenderWorkerFailure::CouldNotRead)),
                read_answer,
            )),
            WorkerStep::Fail(why) => {
                let failed = job.failure(&why);
                job.settle(Err(failed));
            }
        }
    }

    /// A failure of this job's worker: a draft's in its recording's name.
    fn failure(&self, why: &RenderWorkerFailure) -> RenderError {
        match &self.recording_name {
            Some(name) => RenderError {
                stage: RenderStage::Render,
                message: midi_evil::draft_worker_failure(name, why),
                cancelled: false,
            },
            None => failure(why),
        }
    }

    /// Posts the request, its buffers transferred: they are copies the application never sees.
    fn send_request(&mut self, weak: Weak<RefCell<Self>>) {
        let (Some(worker), Some((form, buffers))) = (&self.worker, self.request.take()) else {
            return;
        };
        let message = Object::new();
        let transfer = Array::new();
        transfer.push(&form.buffer());
        for buffer in buffers.iter() {
            transfer.push(&buffer.unchecked_ref::<Uint8Array>().buffer());
        }
        let mut posted = Reflect::set(&message, &"kind".into(), &"request".into())
            .and_then(|_| Reflect::set(&message, &"form".into(), &form))
            .and_then(|_| Reflect::set(&message, &"buffers".into(), &buffers));
        // A `Blob` is posted as it is, not transferred: it crosses without its bytes being copied.
        if let Some(file) = self.recording.take() {
            posted = posted
                .and_then(|_| Reflect::set(&message, &"file".into(), &file))
                .and_then(|_| {
                    Reflect::set(
                        &message,
                        &"size".into(),
                        &JsValue::from_f64(self.recording_size as f64),
                    )
                });
            #[cfg(feature = "gate")]
            if let Some(stand_in) = crate::gate::read_stand_in() {
                posted = posted
                    .and_then(|_| Reflect::set(&message, &"readStandIn".into(), &stand_in.into()));
            }
        }
        let posted = posted.and_then(|_| worker.post_message_with_transfer(&message, &transfer));
        match posted {
            Ok(()) => {
                self.clear_deadline();
                self.arm_deadline(weak, start_deadline_milliseconds());
            }
            Err(error) => self.settle(Err(failure(&RenderWorkerFailure::CouldNotLoad(Some(
                format!("its request could not be sent: {}", describe(&error)),
            ))))),
        }
    }

    /// The job's outcome: kept for the next asking, the worker ended, and the application woken
    /// to ask.
    fn settle(&mut self, outcome: Result<Answered, RenderError>) {
        self.outcome = Some(outcome);
        self.end();
        self.wake.request_repaint();
    }

    fn arm_deadline(&mut self, weak: Weak<RefCell<Self>>, milliseconds: i32) {
        let callback = Closure::<dyn FnMut()>::new(move || {
            if let Some(job) = weak.upgrade() {
                Self::hear(&job, WorkerEvent::Deadline, None);
            }
        });
        let timer = web_sys::window().and_then(|window| {
            window
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    callback.as_ref().unchecked_ref(),
                    milliseconds,
                )
                .ok()
        });
        if let Some(timer) = timer {
            self.deadline = Some(Deadline {
                timer,
                _callback: callback,
            });
        }
    }

    fn clear_deadline(&mut self) {
        if let Some(deadline) = self.deadline.take() {
            if let Some(window) = web_sys::window() {
                window.clear_timeout_with_handle(deadline.timer);
            }
            self.retired.push(Box::new(deadline));
        }
    }

    /// Every ending is this one: the listeners taken off before the worker is terminated and
    /// kept until no callback of theirs can be running, the deadline cleared, and the worker
    /// terminated, which is the only way it gives its memory back.
    fn end(&mut self) {
        let Some(worker) = self.worker.take() else {
            return;
        };
        if let Some(listeners) = self.listeners.take() {
            let target: &web_sys::EventTarget = &worker;
            let _ = target.remove_event_listener_with_callback(
                "message",
                listeners.message.as_ref().unchecked_ref(),
            );
            let _ = target.remove_event_listener_with_callback(
                "error",
                listeners.error.as_ref().unchecked_ref(),
            );
            let _ = target.remove_event_listener_with_callback(
                "messageerror",
                listeners.message_error.as_ref().unchecked_ref(),
            );
            self.retired.push(Box::new(listeners));
        }
        self.clear_deadline();
        #[cfg(feature = "gate")]
        crate::gate::worker_ending();
        worker.terminate();
        self.request = None;
        self.recording = None;
    }
}

/// A module worker from this release's script, whose address carries the release, so a cache
/// holding another release's script is never asked for this one.
fn make_worker() -> Result<Worker, String> {
    let options = WorkerOptions::new();
    options.set_type(WorkerType::Module);
    Worker::new_with_options(
        &format!("./worker.js?{}", evil_render_worker::BUILD_IDENTITY),
        &options,
    )
    .map_err(|error| describe(&error))
}

/// The three listeners a job hears its worker through, each holding the job only weakly.
fn listen(job: &Rc<RefCell<Job>>, worker: &Worker) -> Listeners {
    let weak = Rc::downgrade(job);
    let message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        if let Some(job) = weak.upgrade() {
            let (heard, answer) = read_message(&event);
            Job::hear(&job, heard, answer);
        }
    });
    let weak = Rc::downgrade(job);
    // A script that never loaded is reported by a plain event, not an ErrorEvent, so its message
    // is read where there is one and never assumed.
    let error = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
        if let Some(job) = weak.upgrade() {
            let message = event
                .dyn_ref::<ErrorEvent>()
                .map(ErrorEvent::message)
                .filter(|message| !message.is_empty());
            Job::hear(&job, WorkerEvent::Error { message }, None);
        }
    });
    let weak = Rc::downgrade(job);
    let message_error = Closure::<dyn FnMut(MessageEvent)>::new(move |_: MessageEvent| {
        if let Some(job) = weak.upgrade() {
            Job::hear(&job, WorkerEvent::Unreadable, None);
        }
    });
    let target: &web_sys::EventTarget = worker;
    for (name, callback) in [
        ("message", message.as_ref()),
        ("error", error.as_ref()),
        ("messageerror", message_error.as_ref()),
    ] {
        let _ = target.add_event_listener_with_callback(name, callback.unchecked_ref());
    }
    Listeners {
        message,
        error,
        message_error,
    }
}

/// What the script said, as the conversation hears it; an answer brings its arrays.
fn read_message(event: &MessageEvent) -> (WorkerEvent, Option<AnswerArrays>) {
    let data = event.data();
    let text = |name: &str| {
        Reflect::get(&data, &name.into())
            .ok()
            .and_then(|value| value.as_string())
    };
    let heard = match text("kind").as_deref() {
        Some("ready") => text("identity").map_or(WorkerEvent::Unreadable, |identity| {
            WorkerEvent::Ready { identity }
        }),
        Some("could-not-load") => WorkerEvent::CouldNotLoad {
            reason: text("reason").unwrap_or_default(),
        },
        Some("another-release") => WorkerEvent::AnotherRelease,
        Some("started") => WorkerEvent::Started,
        Some("read") => Reflect::get(&data, &"bytes".into())
            .ok()
            .and_then(|bytes| bytes.as_f64())
            .filter(|bytes| *bytes >= 0.0 && bytes.fract() == 0.0)
            .map_or(WorkerEvent::Unreadable, |bytes| WorkerEvent::Read {
                bytes: bytes as u64,
            }),
        Some("could-not-read") => WorkerEvent::CouldNotReadRecording,
        Some("stopped") => WorkerEvent::Stopped {
            panic: text("panic"),
        },
        Some("answer") => {
            return answer_arrays(&data).map_or((WorkerEvent::Unreadable, None), |arrays| {
                (WorkerEvent::Answer, Some(arrays))
            });
        }
        _ => WorkerEvent::Unreadable,
    };
    (heard, None)
}

fn answer_arrays(data: &JsValue) -> Option<AnswerArrays> {
    let form = Reflect::get(data, &"form".into())
        .ok()?
        .dyn_into::<Uint8Array>()
        .ok()?;
    let buffers = Reflect::get(data, &"buffers".into())
        .ok()?
        .dyn_into::<Array>()
        .ok()?;
    if buffers.length() != 3 {
        return None;
    }
    let array = |index: u32| buffers.get(index).dyn_into::<Float32Array>().ok();
    let file = Reflect::get(data, &"file".into())
        .ok()
        .and_then(|file| file.dyn_into::<Blob>().ok());
    Some(AnswerArrays {
        form,
        left: array(0)?,
        right: array(1)?,
        meter_blocks: array(2)?,
        file,
    })
}

/// The answer read: a render's sound held where it arrived and its meters' blocks let go, since
/// no surface the browser shows reads them; a made file held as the `Blob` it arrived as, once it
/// is the size the form says; a draft, or the limit it was refused at; or the failure the work
/// returned.
fn read_answer(arrays: AnswerArrays) -> Result<Answered, RenderError> {
    let lengths = wire::AnswerBuffers {
        left: arrays.left.length() as usize,
        right: arrays.right.length() as usize,
        meter_blocks: arrays.meter_blocks.length() as usize,
    };
    let decoded = wire::decode_answer(&arrays.form.to_vec(), lengths)
        .map_err(|_| failure(&RenderWorkerFailure::CouldNotRead))?;
    #[cfg(feature = "gate")]
    crate::gate::heard_worker_memory(decoded.worker_memory_bytes);
    match decoded.form {
        wire::AnswerForm::Rendered(rendered) => {
            let number = held::hold(Channels {
                left: arrays.left,
                right: arrays.right,
            });
            Ok(Answered::Rendered(held_success(rendered, number)))
        }
        wire::AnswerForm::Drafted {
            project_text,
            figures,
        } => Ok(Answered::Drafted(drafted(project_text, &figures))),
        wire::AnswerForm::DraftRefused(refusal) => Ok(Answered::DraftRefused(refusal)),
        wire::AnswerForm::Made { figures, size } => {
            let file = arrays
                .file
                .filter(|file| file.size() as usize == size)
                .ok_or_else(|| failure(&RenderWorkerFailure::CouldNotRead))?;
            Ok(Answered::Made(UnreadFile {
                figures,
                file: Outliving::new(file),
            }))
        }
        wire::AnswerForm::Failed(failed) => Err(RenderError {
            stage: match failed.stage {
                wire::FailureStage::Resolution => RenderStage::Resolution,
                wire::FailureStage::Render => RenderStage::Render,
            },
            message: failed.message,
            cancelled: failed.cancelled,
        }),
    }
}

/// A draft's answer as the application takes it.
pub fn drafted(project_text: String, figures: &wire::DraftFigures) -> Drafted {
    Drafted {
        project_text,
        figures: DraftFigures {
            beats_per_minute: figures.beats_per_minute,
            grid: figures.grid,
            note_count: figures.note_count,
            quantization_origin_seconds: figures.quantization_origin_seconds,
            tempo_candidates: figures
                .tempo_candidates
                .iter()
                .map(|candidate| TempoCandidate {
                    beats_per_minute: candidate.beats_per_minute,
                    score: candidate.score,
                })
                .collect(),
        },
    }
}

/// A made file's answer, its file held among the page's files from now.
pub fn held_made(figures: wire::MadeFigures, file: Blob) -> Made {
    Made {
        file: HeldFile {
            name: String::new(),
            size: file.size() as u64,
            number: held_files::hold(file),
        },
        note_count: figures.note_count,
        track_count: figures.track_count,
        native_only_automation_events: figures.native_only_automation_events,
        unsupported_controller_events: figures.unsupported_controller_events,
        unsupported_mixer_automation_events: figures.unsupported_mixer_automation_events,
        skipped_drum_notes: figures.skipped_drum_notes,
    }
}

/// A render's success whose sound is held under `number`, its meters without their blocks.
pub fn held_success(rendered: wire::RenderedForm, number: u64) -> RenderSuccess {
    let wire::RenderedForm {
        sample_rate,
        frames,
        mix_analysis,
        channel_meters,
        note_count,
        track_count,
        unsupported_controller_events,
        unsupported_mixer_automation_events,
        skipped_drum_notes,
    } = rendered;
    RenderSuccess {
        sound: PreviewSound::Held(HeldSound {
            frames: frames as u64,
            sample_rate,
            number,
        }),
        mix_analysis,
        channel_meters: channel_meters
            .into_iter()
            .map(|meter| {
                (
                    meter.channel,
                    midi_evil::ChannelMeter {
                        pre_sum_peak: meter.pre_sum_peak,
                        clipped_frames: meter.clipped_frames,
                        meter_blocks: Vec::new(),
                    },
                )
            })
            .collect(),
        note_count,
        track_count,
        unsupported_controller_events,
        unsupported_mixer_automation_events,
        skipped_drum_notes,
        published: false,
    }
}

fn failure(why: &RenderWorkerFailure) -> RenderError {
    RenderError {
        stage: RenderStage::Render,
        message: midi_evil::render_worker_failure(why),
        cancelled: false,
    }
}

#[cfg(not(feature = "gate"))]
fn start_deadline_milliseconds() -> i32 {
    START_DEADLINE_MILLISECONDS
}

#[cfg(feature = "gate")]
fn start_deadline_milliseconds() -> i32 {
    crate::gate::start_deadline_milliseconds()
}

/// Ends every render as the page leaves, and lets go of the sound it holds. A page kept for going
/// back comes back to its application, so each render it ended answers that it stopped: one still
/// running, and one whose sound or file arrived but was not yet asked for, which is let go here.
pub fn end_every_render() {
    let renders = RENDERS.with(|renders| std::mem::take(&mut *renders.borrow_mut()));
    for render in renders.iter().filter_map(Weak::upgrade) {
        if let Ok(mut job) = render.try_borrow_mut() {
            job.leave();
        }
    }
    held::let_go_any();
}

impl Job {
    fn leave(&mut self) {
        if self.worker.is_some() {
            match self.conversation.hear(WorkerEvent::PageLeft) {
                WorkerStep::Fail(why) => self.settle(Err(failure(&why))),
                _ => self.end(),
            }
        } else if matches!(
            self.outcome,
            Some(Ok(Answered::Rendered(_) | Answered::Made(_)))
        ) {
            self.settle(Err(failure(&RenderWorkerFailure::PageLeft)));
        }
    }
}

/// How many workers are running now.
#[cfg(feature = "gate")]
pub fn live_workers() -> usize {
    RENDERS.with(|renders| {
        renders
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|render| render.try_borrow().map_or(true, |job| job.worker.is_some()))
            .count()
    })
}
