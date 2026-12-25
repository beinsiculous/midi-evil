//! The page's side of the render worker, and the seam the application renders elsewhere through.
//! Each render is a module worker of its own, made when the render is asked for and terminated
//! however it ends — answered, failed, cancelled, out of time, or the page leaving — since
//! terminating is the only cancel a running render has and the only way a worker gives its memory
//! back. One that answered with a sound is terminated once that sound has settled, as `held` says. The request is copied out of the application's memory when the render begins and posted
//! once the worker says it is ready; the sound the worker transfers back is held, never copied
//! into the application's memory; and everything the worker says is heard through the
//! application's own conversation, which holds the order a worker speaks in. A file made in the
//! worker arrives as a `Blob`, kept with its job as an answer not yet read until the application
//! asks for it, when it is held among the page's files; an answer never read goes with its job. A
//! draft's recording is never copied: the picked file itself is posted, and the worker reads it,
//! within a deadline that grows with the size it was picked at. A render's loaded sound files are
//! posted the same way, each held file once, read by the worker in the order the request counts
//! them; and a picked sound file is inspected by a worker of its own, which reads it the same way.
//!
//! A zip is written by its worker into a file of the origin's private file system, which
//! `made_zips` names and locks before the request is posted; the answer carries the figures and no
//! body, and the page then takes the file as the `Blob` the disk backs. Every made file's beginning
//! lets go of the last download, a whole command after it was handed over.

use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use evil_render::SourceKind;
use evil_render_worker::wire;
use midi_evil::{
    DraftFigures, DraftHandle, Drafted, FailedDraft, FileHandle, FileMade, FileNotMade, HeldFile,
    HeldSound, InspectHandle, Inspected, Made, PreviewSound, RenderError, RenderHandle,
    RenderProgress, RenderRequest, RenderStage, RenderSuccess, RenderWorkerFailure, TempoCandidate,
    WorkerConversation, WorkerEvent, WorkerStep, ZipBatch, ZipOrder, ZipRefusal,
};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::js_sys::{Array, Float32Array, Object, Reflect, Uint8Array};
use web_sys::{Blob, ErrorEvent, Event, MessageEvent, Worker, WorkerOptions, WorkerType};

use eframe::egui;

use crate::describe;
use crate::held::{self, Channels, SpentWorker};
use crate::held_files::{self, Outliving};
use crate::made_zips::{self, PrivateZip};
use crate::meters::ChannelMeasures;

/// How long a worker has to say it is ready once it is made, and to say it has started once it
/// is sent its request. Once started it has no deadline: a slow machine is not a broken one.
pub const START_DEADLINE_MILLISECONDS: i32 = 30_000;

thread_local! {
    /// Every render begun, so the page's leaving can end the ones still running.
    static RENDERS: RefCell<Vec<Weak<RefCell<Job>>>> = const { RefCell::new(Vec::new()) };
    /// Every zip begun, so the page's leaving can end the ones between their worker's phases.
    static ZIPS: RefCell<Vec<Weak<RefCell<ZipMaking>>>> = const { RefCell::new(Vec::new()) };
    /// Where this release's worker script is, settled when the workstation starts.
    static SCRIPT_ADDRESS: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Settles where every worker of this page is made from; `midi_evil::bundle_file_address`
/// makes it from what the page names.
pub fn set_script_address(address: String) {
    SCRIPT_ADDRESS.set(address);
}

/// Renders in the page's workers, waking the application's context when each render ends.
pub struct PageWorkers(pub egui::Context);

impl midi_evil::RenderElsewhere for PageWorkers {
    fn begin(&mut self, request: RenderRequest) -> Box<dyn RenderHandle> {
        held::let_go_any();
        let (request, given) = render_request(request);
        Box::new(PageRender(WorkerJob::begin_given(
            &request,
            given,
            Vec::new(),
            self.0.clone(),
        )))
    }

    fn let_go(&mut self, sound: HeldSound) {
        held::let_go(sound.number);
    }

    fn take(&mut self, sound: HeldSound) -> Option<midi_evil::StereoSound> {
        held::take_samples(sound.number, sound.sample_rate)
    }

    fn begin_file(&mut self, request: RenderRequest, made: FileMade) -> Box<dyn FileHandle> {
        if !made_zips::control_is("last-download-kept") {
            held_files::let_go_of_the_last_download();
        }
        match made {
            FileMade::Zip(order) => PageZip::begin(request, order, self.0.clone()),
            FileMade::Wav | FileMade::Midi => {
                // A WAV's or a MIDI file's request does not wait for the zips' removals.
                wasm_bindgen_futures::spawn_local(made_zips::remove_what_is_due());
                let (request, given) = file_request(request, made, String::new());
                Box::new(PageFile(WorkerJob::begin_given(
                    &request,
                    given,
                    Vec::new(),
                    self.0.clone(),
                )))
            }
        }
    }

    fn keeps_zips(&self) -> Option<bool> {
        made_zips::keeps_zips()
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

/// A zip's request between its command and its post.
enum ZipRequest {
    /// Its files in hand, as they are taken when it is begun.
    Taken(WireFields),
    /// The negative control's: its files looked for only once the store is open.
    #[cfg(feature = "gate")]
    NotYetTaken(RenderRequest),
}

/// A loaded file posted beside a request: the held file's `Blob`, its name, which the page says a
/// failure to read it by, and the size it was picked at, which is all the worker may read of it.
pub struct GivenBlob {
    name: String,
    file: Blob,
    size: u64,
}

/// The loaded files posted beside a request, in the order its form counts them; or the name of
/// the first the page no longer holds, which is the read's failure before any worker is made.
pub type Given = Result<Vec<GivenBlob>, String>;

/// The wire's form of the application's request to render, which it consumes, and the files
/// posted beside it.
pub fn render_request(request: RenderRequest) -> (wire::Request, Given) {
    let WireFields {
        project_text,
        start_tick,
        end_tick,
        files,
        given,
    } = wire_fields(request);
    let request = wire::Request::Render {
        project_text,
        start_tick,
        end_tick,
        files,
    };
    #[cfg(feature = "gate")]
    let request = crate::gate::request_in_place_of(request);
    (request, given)
}

/// The wire's form of the application's request to make a file of `made`, and the files posted
/// beside it; a zip's is written to the private file `zip_name`. The gate's request stands in for
/// a render's alone, so a row can keep a made file's download before it.
pub fn file_request(
    request: RenderRequest,
    made: FileMade,
    zip_name: String,
) -> (wire::Request, Given) {
    file_request_of(wire_fields(request), made, zip_name)
}

/// `file_request` of fields whose files the page has already taken in hand.
fn file_request_of(fields: WireFields, made: FileMade, zip_name: String) -> (wire::Request, Given) {
    let WireFields {
        project_text,
        start_tick,
        end_tick,
        files,
        given,
    } = fields;
    #[cfg(feature = "gate")]
    crate::gate::heard_given_files(&files);
    let request = match made {
        FileMade::Zip(order) => {
            let time = order.modified;
            wire::Request::RenderZip {
                project_text,
                files,
                batch: match order.batch {
                    ZipBatch::Stems => wire::ZipBatch::Stems,
                    ZipBatch::Parts => wire::ZipBatch::Parts,
                },
                modified: wire::DosTime::of(
                    time.year,
                    time.month,
                    time.day,
                    time.hour,
                    time.minute,
                    time.second,
                ),
                limit_bytes: order.limit_bytes,
                limit_entries: order.limit_entries,
                file_name: zip_name,
            }
        }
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
    };
    (request, given)
}

/// A request's project, range and files, in the order the wire's requests name them, and the
/// files posted beside it.
struct WireFields {
    project_text: String,
    start_tick: u64,
    end_tick: Option<u64>,
    /// Each posted file as the form counts it, without its bytes, which the worker reads from the
    /// file posted beside it at the same place.
    files: Vec<wire::GivenFile>,
    given: Given,
}

fn wire_fields(request: RenderRequest) -> WireFields {
    let posted = request.posted();
    let files = posted
        .iter()
        .map(|file| wire::GivenFile {
            kind: file.kind,
            references: file
                .references
                .iter()
                .map(|reference| (*reference).to_owned())
                .collect(),
            size: file.held.size,
            crc: file.crc,
            bytes: Vec::new(),
        })
        .collect();
    let given = posted
        .iter()
        .map(|file| {
            held_files::get(file.held.number)
                .map(|blob| GivenBlob {
                    name: file.held.name.clone(),
                    file: blob,
                    size: file.held.size,
                })
                .ok_or_else(|| file.held.name.clone())
        })
        .collect();
    WireFields {
        project_text: request.project_text,
        start_tick: request.start_tick,
        end_tick: request.end_tick,
        files,
        given,
    }
}

/// A picked sound file inspected in a worker of its own, as the application asks after it.
pub struct PageInspection(WorkerJob);

/// Inspects `held`, a picked file the page holds, as a sound of `kind`: posted as it is, read by
/// the worker at the size it was picked at, within the deadlines its size sets. A file the page
/// no longer holds is one that could not be read.
pub fn begin_inspection(
    held: &HeldFile,
    kind: SourceKind,
    wake: egui::Context,
) -> Box<dyn InspectHandle> {
    let Some(file) = held_files::get(held.number) else {
        return Box::new(PageInspection(WorkerJob::failed(
            inspection_failure(&RenderWorkerFailure::GivenFileUnread {
                name: held.name.clone(),
            }),
            wake,
        )));
    };
    let form = wire::encode_inspection_form(kind, &held.name, held.size);
    #[cfg(feature = "gate")]
    if crate::gate::bytes_read_on_the_page() {
        crate::gate::keep_a_copy(&file);
    }
    #[allow(unused_mut)]
    let mut files = vec![(file, held.size)];
    #[allow(unused_mut)]
    let mut conversation =
        WorkerConversation::inspecting(evil_render_worker::BUILD_IDENTITY, &held.name, held.size);
    // The negative control's worker reads every held file after the inspected one, and the
    // inspection's form names the first alone.
    #[cfg(feature = "gate")]
    if crate::gate::pick_inspected_together() {
        files.extend(held_files::all_but(held.number));
        let names = files
            .iter()
            .map(|(_, size)| (held.name.clone(), *size))
            .collect();
        conversation = WorkerConversation::given(evil_render_worker::BUILD_IDENTITY, names);
    }
    Box::new(PageInspection(WorkerJob::start(
        Uint8Array::from(form.as_slice()),
        Array::new(),
        files,
        Saying::Inspection,
        conversation,
        wake,
    )))
}

/// What the application keeps of an inspection the worker answered.
pub(crate) fn inspected(inspection: wire::Inspection) -> Inspected {
    Inspected {
        name: inspection.name,
        midi_program: inspection.midi_program,
        send_gains: inspection.send_gains,
        crc: inspection.crc,
        costs: inspection.costs,
    }
}

impl InspectHandle for PageInspection {
    fn answer(&mut self) -> Option<Result<Inspected, String>> {
        Some(match self.0.outcome()? {
            Ok(Answered::Inspected(inspection)) => Ok(inspected(inspection)),
            Ok(_) => Err(midi_evil::render_worker_failure(
                &RenderWorkerFailure::CouldNotRead,
            )),
            Err(error) => Err(error.message),
        })
    }
}

/// Why an inspection failed, as the load's sentence gives it after the file's name.
fn inspection_failure(why: &RenderWorkerFailure) -> RenderError {
    RenderError {
        stage: RenderStage::Resolution,
        message: match why {
            RenderWorkerFailure::GivenFileUnread { .. } => midi_evil::INSPECTION_UNREAD.to_owned(),
            other => midi_evil::render_worker_failure(other),
        },
        cancelled: false,
    }
}

/// A render as the application asks after it.
pub struct PageRender(pub WorkerJob);

impl RenderHandle for PageRender {
    fn answer(&mut self) -> Option<Result<RenderSuccess, RenderError>> {
        Some(match self.0.outcome()? {
            Ok(Answered::Rendered(success)) => Ok(success),
            Ok(_) => Err(failure(&RenderWorkerFailure::CouldNotRead)),
            Err(error) => Err(error),
        })
    }

    fn progress(&self) -> Option<RenderProgress> {
        self.0.0.borrow().progress
    }

    fn cancel(&mut self) {
        self.0.end();
    }
}

/// A file being made, as the application asks after it.
pub struct PageFile(pub WorkerJob);

impl FileHandle for PageFile {
    fn answer(&mut self) -> Option<Result<Made, FileNotMade>> {
        Some(match self.0.outcome()? {
            Ok(Answered::Made(unread)) => Ok(held_made(unread.figures, unread.file.blob().clone())),
            Ok(_) => Err(failure(&RenderWorkerFailure::CouldNotRead).into()),
            Err(error) => Err(error.into()),
        })
    }

    fn progress(&self) -> Option<RenderProgress> {
        self.0.0.borrow().progress
    }

    fn cancel(&mut self) {
        self.0.end();
    }
}

/// A zip being made, from its private file's lock to its taking, as the application asks after
/// it. Its file is held here until it is taken, and removed when it is let go of before then.
pub struct PageZip(Rc<RefCell<ZipMaking>>);

struct ZipMaking {
    job: Option<WorkerJob>,
    zip: Option<Rc<PrivateZip>>,
    outcome: Option<Result<Made, FileNotMade>>,
    cancelled: bool,
    /// The worker's answer is in and its file is being taken.
    taking: bool,
    /// Failed while its beginning or its taking was unsettled, as its start's deadline passed or
    /// its page was left; what either settles after is let go.
    failed_early: bool,
    wake: egui::Context,
}

impl PageZip {
    /// Removes what is due, takes the new file's lock, and only then posts the request; all of it
    /// within the start's deadline, as a worker's start is, or the zip fails as a worker that
    /// never started does. A beginning that settles after it is let go, its file removed. The
    /// request's files are taken in hand before anything is awaited: the application may let a
    /// file go once the request is begun, and the store may be slow to open.
    fn begin(request: RenderRequest, order: ZipOrder, wake: egui::Context) -> Box<dyn FileHandle> {
        #[cfg(feature = "gate")]
        let request = if crate::gate::zip_files_taken_once_begun() {
            ZipRequest::NotYetTaken(request)
        } else {
            ZipRequest::Taken(wire_fields(request))
        };
        #[cfg(not(feature = "gate"))]
        let request = ZipRequest::Taken(wire_fields(request));
        let making = Rc::new(RefCell::new(ZipMaking {
            job: None,
            zip: None,
            outcome: None,
            cancelled: false,
            taking: false,
            failed_early: false,
            wake: wake.clone(),
        }));
        ZIPS.with(|zips| {
            let mut zips = zips.borrow_mut();
            zips.retain(|zip| zip.strong_count() > 0);
            zips.push(Rc::downgrade(&making));
        });
        if !made_zips::control_is("begin-without-deadline") {
            let weak = Rc::downgrade(&making);
            let wake = wake.clone();
            wasm_bindgen_futures::spawn_local(async move {
                made_zips::sleep(start_deadline_milliseconds()).await;
                let Some(making) = weak.upgrade() else { return };
                let waiting = {
                    let making = making.borrow();
                    making.job.is_none() && making.outcome.is_none() && !making.cancelled
                };
                if waiting {
                    making.borrow_mut().failed_early = true;
                    let failed = failure(&RenderWorkerFailure::DidNotStartInTime);
                    PageZip::settle(&making, Err(failed.into()), &wake);
                }
            });
        }
        let weak = Rc::downgrade(&making);
        wasm_bindgen_futures::spawn_local(async move {
            let begun = made_zips::begin().await;
            let Some(making) = weak.upgrade() else { return };
            if making.borrow().failed_early {
                return;
            }
            let zip = match begun {
                Ok(zip) => zip,
                Err(made_zips::Beginning::NoStore) => {
                    return PageZip::settle(
                        &making,
                        Err(FileNotMade::Refused(ZipRefusal::NoStore)),
                        &wake,
                    );
                }
                Err(made_zips::Beginning::NoRoom) => {
                    return PageZip::settle(
                        &making,
                        Err(FileNotMade::Refused(ZipRefusal::NoRoom)),
                        &wake,
                    );
                }
                Err(made_zips::Beginning::Failed(cause)) => {
                    let failed = failure(&RenderWorkerFailure::CouldNotLoad(Some(cause)));
                    return PageZip::settle(&making, Err(failed.into()), &wake);
                }
            };
            if making.borrow().cancelled {
                return;
            }
            let job = PageZip::post(request, order, &zip, wake.clone());
            let mut making = making.borrow_mut();
            making.job = Some(job);
            making.zip = Some(Rc::new(zip));
        });
        Box::new(Self(making))
    }

    fn post(
        request: ZipRequest,
        order: ZipOrder,
        zip: &PrivateZip,
        wake: egui::Context,
    ) -> WorkerJob {
        // The match has a second arm in the gate's build alone.
        #[allow(clippy::infallible_destructuring_match)]
        let fields = match request {
            ZipRequest::Taken(fields) => fields,
            #[cfg(feature = "gate")]
            ZipRequest::NotYetTaken(request) => wire_fields(request),
        };
        let (wire_request, given) =
            file_request_of(fields, FileMade::Zip(order), zip.name().to_owned());
        let beside = made_zips::posted_beside(zip).unwrap_or_default();
        WorkerJob::begin_given(&wire_request, given, beside, wake)
    }

    fn settle(
        making: &Rc<RefCell<ZipMaking>>,
        outcome: Result<Made, FileNotMade>,
        wake: &egui::Context,
    ) {
        let mut making = making.borrow_mut();
        making.outcome = Some(outcome);
        making.job = None;
        wake.request_repaint();
    }

    /// The made zip's file taken, once the worker has answered; a take refused, or of another
    /// size than the worker counted, a failure.
    fn take(&self, figures: wire::MadeFigures, size: u64) {
        let weak = Rc::downgrade(&self.0);
        self.0.borrow_mut().taking = true;
        wasm_bindgen_futures::spawn_local(async move {
            let Some(zip) = PageZip::its_file(&weak).await else {
                if let Some(making) = weak.upgrade() {
                    making.borrow_mut().outcome =
                        Some(Err(failure(&RenderWorkerFailure::CouldNotRead).into()));
                }
                return;
            };
            let taken = made_zips::take(&zip, size).await;
            let Some(making) = weak.upgrade() else { return };
            if making.borrow().failed_early {
                return;
            }
            let outcome = match taken {
                Ok(blob) => Ok(held_zip(figures, blob, zip)),
                Err(cause) => Err(FileNotMade::Failed(RenderError {
                    stage: RenderStage::Render,
                    message: midi_evil::zip_not_taken(&cause),
                    cancelled: false,
                })),
            };
            let mut making = making.borrow_mut();
            making.outcome = Some(outcome);
            making.wake.request_repaint();
        });
    }

    /// Ends the zip as its page leaves where its worker's job does not: while it begins, while its
    /// file is taken, and once taken and not yet asked for; its file is let go, so removed, and
    /// nothing is handed over when the page comes back. A job still running, or answered and not
    /// yet asked after, ends as its own worker's job leaves.
    fn leave(making: &Rc<RefCell<ZipMaking>>) {
        let mut making = making.borrow_mut();
        if making.job.is_some() && !making.taking {
            return;
        }
        match &making.outcome {
            Some(Ok(made)) => held_files::let_go(made.file.number),
            Some(Err(_)) => return,
            None => making.failed_early = true,
        }
        making.outcome = Some(Err(failure(&RenderWorkerFailure::PageLeft).into()));
        making.job = None;
        making.zip = None;
        making.wake.request_repaint();
    }

    /// The zip's file, which is held from before its request is posted; only the gate's control
    /// that locks it late has it arrive after the answer, within a second.
    async fn its_file(making: &Weak<RefCell<ZipMaking>>) -> Option<Rc<PrivateZip>> {
        for _ in 0..20 {
            let zip = making.upgrade()?.borrow_mut().zip.take();
            if zip.is_some() {
                return zip;
            }
            made_zips::sleep(50).await;
        }
        None
    }
}

impl FileHandle for PageZip {
    fn answer(&mut self) -> Option<Result<Made, FileNotMade>> {
        if let Some(outcome) = self.0.borrow_mut().outcome.take() {
            return Some(outcome);
        }
        let answered = self.0.borrow_mut().job.as_mut()?.outcome()?;
        match answered {
            Ok(Answered::MadeInStore { figures, size }) => {
                self.take(figures, size);
                None
            }
            Ok(Answered::ZipRefused(refusal)) => {
                self.0.borrow_mut().zip = None;
                Some(Err(FileNotMade::Refused(zip_refusal(refusal))))
            }
            Ok(_) => {
                self.0.borrow_mut().zip = None;
                Some(Err(failure(&RenderWorkerFailure::CouldNotRead).into()))
            }
            Err(error) => {
                self.0.borrow_mut().zip = None;
                Some(Err(error.into()))
            }
        }
    }

    fn progress(&self) -> Option<RenderProgress> {
        self.0.borrow().job.as_ref()?.0.borrow().progress
    }

    fn cancel(&mut self) {
        let mut making = self.0.borrow_mut();
        making.cancelled = true;
        if let Some(mut job) = making.job.take() {
            #[cfg(feature = "gate")]
            if made_zips::control_is("batch-not-cancelled") {
                crate::gate::keep_alive(Box::new(job));
                making.zip = None;
                return;
            }
            job.end();
        }
        making.zip = None;
    }
}

fn zip_refusal(refusal: wire::ZipRefusal) -> ZipRefusal {
    match refusal {
        wire::ZipRefusal::TooLarge { limit_bytes } => ZipRefusal::TooLarge { limit_bytes },
        wire::ZipRefusal::TooManyEntries { limit } => ZipRefusal::TooManyEntries { limit },
        wire::ZipRefusal::NothingToExport => ZipRefusal::NothingToExport,
        wire::ZipRefusal::NoRoom => ZipRefusal::NoRoom,
        wire::ZipRefusal::NoStore => ZipRefusal::NoStore,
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
            Ok(_) => Err(failure(&RenderWorkerFailure::CouldNotRead)),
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
    /// A zip written to its private file, of `size` bytes, not yet taken.
    MadeInStore {
        figures: wire::MadeFigures,
        size: u64,
    },
    ZipRefused(wire::ZipRefusal),
    /// A picked sound file's inspection.
    Inspected(wire::Inspection),
}

/// A made file's answer as it arrived: what its sentence needs, and its `Blob`.
pub struct UnreadFile {
    figures: wire::MadeFigures,
    file: Outliving,
}

/// One worker's render, draft or inspection, from its making to its end.
pub struct WorkerJob(Rc<RefCell<Job>>);

struct Job {
    conversation: WorkerConversation,
    /// The worker while it runs; none once the job has ended, which every listener reads first.
    worker: Option<Worker>,
    /// The request's form and buffers, copied out of the application's memory, until posted.
    request: Option<(Uint8Array, Array)>,
    /// What is posted beside the request: a zip's private file, and the gate's asks of it.
    beside: Vec<(&'static str, JsValue)>,
    /// The files posted beside the request and never copied, a draft's recording or a render's
    /// loaded files, each with the size it was picked at, until posted.
    files: Vec<(Blob, u64)>,
    saying: Saying,
    /// How far the worker last said its render has got.
    progress: Option<RenderProgress>,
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

/// Whose failures a job says, and in whose words.
enum Saying {
    /// A render's, after "Could not render audio: ".
    Render,
    /// A draft's, in its recording's name.
    Draft { recording_name: String },
    /// An inspection's, after the file's name in the load's sentence.
    Inspection,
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
    #[cfg(feature = "gate")]
    pub fn begin(request: &wire::Request, wake: egui::Context) -> Self {
        Self::begin_given(request, Ok(Vec::new()), Vec::new(), wake)
    }

    /// As `begin`, with the loaded files `given` and `beside` posted beside the request. A file
    /// the page no longer holds fails the render before any worker is made.
    pub fn begin_given(
        request: &wire::Request,
        given: Given,
        beside: Vec<(&'static str, JsValue)>,
        wake: egui::Context,
    ) -> Self {
        let given = match given {
            Ok(given) => given,
            Err(name) => {
                return Self::failed(
                    failure(&RenderWorkerFailure::GivenFileUnread { name }),
                    wake,
                );
            }
        };
        let encoded = wire::encode_request(request);
        let buffers = Array::new();
        // A render's only buffers are its files' bytes, which the page never holds: its form is
        // written without them, and the worker reads each file posted beside it in their place.
        if given.is_empty() {
            for buffer in &encoded.buffers {
                buffers.push(&Uint8Array::from(*buffer));
            }
        }
        #[cfg(feature = "gate")]
        if crate::gate::copy_kept_per_play() {
            for file in &given {
                crate::gate::keep_a_copy(&file.file);
            }
        }
        let conversation = WorkerConversation::given(
            evil_render_worker::BUILD_IDENTITY,
            given
                .iter()
                .map(|file| (file.name.clone(), file.size))
                .collect(),
        );
        let job = Self::start(
            Uint8Array::from(encoded.form.as_slice()),
            buffers,
            given
                .into_iter()
                .map(|file| (file.file, file.size))
                .collect(),
            Saying::Render,
            conversation,
            wake,
        );
        job.0.borrow_mut().beside = beside;
        job
    }

    /// A job failed before any worker was made, its outcome `error`.
    fn failed(error: RenderError, wake: egui::Context) -> Self {
        let job = Self::job(
            Uint8Array::new_with_length(0),
            Array::new(),
            Vec::new(),
            Saying::Render,
            WorkerConversation::new(evil_render_worker::BUILD_IDENTITY),
            wake,
        );
        job.borrow_mut().settle(Err(error));
        Self(job)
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
            vec![(file.clone(), recording.size)],
            Saying::Draft {
                recording_name: recording.name.clone(),
            },
            WorkerConversation::drafting(evil_render_worker::BUILD_IDENTITY, recording.size),
            wake,
        )
    }

    fn job(
        form: Uint8Array,
        buffers: Array,
        files: Vec<(Blob, u64)>,
        saying: Saying,
        conversation: WorkerConversation,
        wake: egui::Context,
    ) -> Rc<RefCell<Job>> {
        Rc::new(RefCell::new(Job {
            conversation,
            worker: None,
            request: Some((form, buffers)),
            beside: Vec::new(),
            files,
            saying,
            progress: None,
            outcome: None,
            wake,
            listeners: None,
            deadline: None,
            retired: Vec::new(),
        }))
    }

    fn start(
        form: Uint8Array,
        buffers: Array,
        files: Vec<(Blob, u64)>,
        saying: Saying,
        conversation: WorkerConversation,
        wake: egui::Context,
    ) -> Self {
        let job = Self::job(form, buffers, files, saying, conversation, wake);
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
        if let WorkerEvent::Progress(progress) = event {
            job.progress = Some(progress);
        }
        let started = event == WorkerEvent::Started;
        let was_reading = job.conversation.is_reading();
        #[cfg(feature = "gate")]
        if let WorkerEvent::Read { bytes } = event {
            crate::gate::heard_read(bytes);
        }
        match job.conversation.hear(event) {
            #[cfg(feature = "gate")]
            WorkerStep::SendRequest
                if matches!(job.saying, Saying::Inspection) && crate::gate::inspections_held() =>
            {
                job.send_request_at_the_word(weak)
            }
            WorkerStep::SendRequest => job.send_request(weak),
            // Started on what it reads: the read's own deadline, which grows with what is read,
            // and for an inspection one for the whole of its work, which grows with it too.
            WorkerStep::Wait if started && job.conversation.is_reading() => {
                job.clear_deadline();
                let machine =
                    std::time::Duration::from_millis(start_deadline_milliseconds() as u64);
                let size = job.conversation.reading_bytes();
                let deadline = match job.saying {
                    Saying::Inspection => midi_evil::inspection_deadline(machine, size),
                    Saying::Render | Saying::Draft { .. } => {
                        midi_evil::read_deadline(machine, size)
                    }
                };
                job.arm_deadline(weak, deadline.as_millis().try_into().unwrap_or(i32::MAX));
            }
            WorkerStep::Wait if matches!(job.saying, Saying::Inspection) => {}
            WorkerStep::Wait if started || (was_reading && !job.conversation.is_reading()) => {
                job.clear_deadline()
            }
            WorkerStep::Wait => {}
            WorkerStep::ReadAnswer => {
                let outcome = match answer.map_or_else(
                    || Err(failure(&RenderWorkerFailure::CouldNotRead).into()),
                    read_answer,
                ) {
                    // The worker's place is the request's count; the page knows the name there.
                    Err(Unanswered::FileChanged { place }) => {
                        Err(job.failure(&RenderWorkerFailure::GivenFileUnread {
                            name: job
                                .conversation
                                .given_name(place)
                                .unwrap_or_default()
                                .to_owned(),
                        }))
                    }
                    Err(Unanswered::Failed(error)) => Err(error),
                    Ok(answered) => Ok(answered),
                };
                if let Ok(Answered::Rendered(success)) = &outcome
                    && let Some(sound) = success.sound.held()
                    && let Some(worker) = job.take_worker()
                {
                    held::keep_worker(sound.number, SpentWorker::new(worker));
                }
                job.settle(outcome);
            }
            WorkerStep::Fail(why) => {
                let failed = job.failure(&why);
                job.settle(Err(failed));
            }
        }
    }

    /// A failure of this job's worker: a draft's in its recording's name, an inspection's as the
    /// load's sentence gives it.
    fn failure(&self, why: &RenderWorkerFailure) -> RenderError {
        match &self.saying {
            Saying::Draft { recording_name } => RenderError {
                stage: RenderStage::Render,
                message: midi_evil::draft_worker_failure(recording_name, why),
                cancelled: false,
            },
            Saying::Inspection => inspection_failure(why),
            Saying::Render => failure(why),
        }
    }

    /// Posts the request once the gate gives the word `inspection`, the worker running and no
    /// deadline counting until then. A job ended meanwhile has no worker to post it to.
    #[cfg(feature = "gate")]
    fn send_request_at_the_word(&mut self, weak: Weak<RefCell<Self>>) {
        self.clear_deadline();
        wasm_bindgen_futures::spawn_local(async move {
            crate::files::word("inspection").await;
            if let Some(job) = weak.upgrade() {
                job.borrow_mut().send_request(weak);
            }
        });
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
        for (name, value) in std::mem::take(&mut self.beside) {
            posted = posted.and_then(|_| Reflect::set(&message, &name.into(), &value));
        }
        // A `Blob` is posted as it is, not transferred: it crosses without its bytes being copied.
        if !self.files.is_empty() {
            let files = Array::new();
            for (file, size) in std::mem::take(&mut self.files) {
                let entry = Object::new();
                posted = posted
                    .and_then(|_| Reflect::set(&entry, &"file".into(), &file))
                    .and_then(|_| {
                        Reflect::set(&entry, &"size".into(), &JsValue::from_f64(size as f64))
                    });
                files.push(&entry);
            }
            posted = posted.and_then(|_| Reflect::set(&message, &"files".into(), &files));
            #[cfg(feature = "gate")]
            if crate::gate::crc_uncompared() {
                posted = posted
                    .and_then(|_| Reflect::set(&message, &"crcUncompared".into(), &true.into()));
            }
            // The gate's stand-ins for a read are the draft's: a render's and an inspection's
            // files are read by the same function, which the draft's rows hold to its bounds.
            #[cfg(feature = "gate")]
            if let Some(stand_in) = matches!(self.saying, Saying::Draft { .. })
                .then(crate::gate::read_stand_in)
                .flatten()
            {
                posted = posted
                    .and_then(|_| Reflect::set(&message, &"readStandIn".into(), &stand_in.into()));
            }
        }
        #[cfg(feature = "gate")]
        for name in crate::gate::worker_controls() {
            posted = posted.and_then(|_| Reflect::set(&message, &name.into(), &true.into()));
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

    /// The job's worker, heard no longer, for its ending: the listeners taken off and kept until
    /// no callback of theirs can be running, and the deadline cleared.
    fn take_worker(&mut self) -> Option<Worker> {
        let worker = self.worker.take()?;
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
        self.request = None;
        self.files.clear();
        Some(worker)
    }

    /// Every ending is this one but a rendered sound's, whose worker its sound keeps: the worker
    /// terminated, which is the only way it gives its memory back.
    fn end(&mut self) {
        if let Some(worker) = self.take_worker() {
            #[cfg(feature = "gate")]
            crate::gate::worker_ending();
            worker.terminate();
        }
    }
}

/// A module worker from this release's script, at the address settled when the workstation
/// started.
fn make_worker() -> Result<Worker, String> {
    let options = WorkerOptions::new();
    options.set_type(WorkerType::Module);
    SCRIPT_ADDRESS
        .with_borrow(|address| Worker::new_with_options(address, &options))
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
    let count = |name: &str| {
        Reflect::get(&data, &name.into())
            .ok()
            .and_then(|value| value.as_f64())
            .filter(|value| *value >= 0.0 && value.fract() == 0.0)
            .map(|value| value as u64)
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
        Some("read") => {
            count("bytes").map_or(WorkerEvent::Unreadable, |bytes| WorkerEvent::Read { bytes })
        }
        Some("progress") => match (count("rendered"), count("tracks")) {
            (Some(rendered), Some(tracks)) => WorkerEvent::Progress(RenderProgress {
                rendered_tracks: rendered as usize,
                tracks: tracks as usize,
            }),
            _ => WorkerEvent::Unreadable,
        },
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

/// Why an answer is no outcome of its own: a given file that is not what was inspected, by its
/// place, which only the job can name; or a failure.
enum Unanswered {
    FileChanged { place: usize },
    Failed(RenderError),
}

impl From<RenderError> for Unanswered {
    fn from(error: RenderError) -> Self {
        Self::Failed(error)
    }
}

/// The answer read: a render's sound held where it arrived, its channels' measures with it; a made file held as the `Blob` it arrived as, once it
/// is the size the form says; a draft, or the limit it was refused at; an inspection; or the
/// failure the work returned.
fn read_answer(arrays: AnswerArrays) -> Result<Answered, Unanswered> {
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
            let measures = ChannelMeasures::new(arrays.meter_blocks, block_counts(&rendered));
            let number = held::hold(Channels {
                left: arrays.left,
                right: arrays.right,
                measures,
                spent_worker: None,
            });
            Ok(Answered::Rendered(held_success(rendered, number)))
        }
        wire::AnswerForm::Drafted {
            project_text,
            figures,
        } => Ok(Answered::Drafted(drafted(project_text, &figures))),
        wire::AnswerForm::DraftRefused(refusal) => Ok(Answered::DraftRefused(refusal)),
        wire::AnswerForm::Made { figures, size }
            if matches!(figures.kind, wire::MadeKind::Zip { .. }) =>
        {
            Ok(Answered::MadeInStore {
                figures,
                size: size as u64,
            })
        }
        wire::AnswerForm::ZipRefused(refusal) => Ok(Answered::ZipRefused(refusal)),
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
        wire::AnswerForm::Inspected(inspection) => Ok(Answered::Inspected(inspection)),
        wire::AnswerForm::FileChanged { place } => Err(Unanswered::FileChanged { place }),
        wire::AnswerForm::Failed(failed) => Err(Unanswered::Failed(RenderError {
            stage: match failed.stage {
                wire::FailureStage::Resolution => RenderStage::Resolution,
                wire::FailureStage::Render => RenderStage::Render,
            },
            message: failed.message,
            cancelled: failed.cancelled,
        })),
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
    let size = file.size() as u64;
    made(figures, size, held_files::hold(file))
}

/// A made zip's answer, its file held among the page's files from now with the private file it
/// is backed by.
fn held_zip(figures: wire::MadeFigures, file: Blob, zip: Rc<PrivateZip>) -> Made {
    let size = file.size() as u64;
    made(figures, size, held_files::hold_zip(file, zip))
}

fn made(figures: wire::MadeFigures, size: u64, number: u64) -> Made {
    let (entries_made, entries_skipped) = match figures.kind {
        wire::MadeKind::Zip {
            entries_made,
            entries_skipped,
        } => (entries_made, entries_skipped),
        wire::MadeKind::Wav | wire::MadeKind::Midi => (0, 0),
    };
    Made {
        file: HeldFile {
            name: String::new(),
            size,
            number,
        },
        entries_made,
        entries_skipped,
        note_count: figures.note_count,
        track_count: figures.track_count,
        native_only_automation_events: figures.native_only_automation_events,
        unsupported_controller_events: figures.unsupported_controller_events,
        unsupported_mixer_automation_events: figures.unsupported_mixer_automation_events,
        skipped_drum_notes: figures.skipped_drum_notes,
    }
}

/// Each channel's track and how many of the measures sent beside a render are its, in order.
pub fn block_counts(rendered: &wire::RenderedForm) -> impl Iterator<Item = (usize, usize)> + '_ {
    rendered
        .channel_meters
        .iter()
        .map(|meter| (meter.channel, meter.block_count))
}

/// A render's success whose sound is held under `number`, its meters without their blocks, which
/// are held with the sound.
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

/// A render's failure; a loaded file it could not read is one at resolution, as a file not given
/// is.
fn failure(why: &RenderWorkerFailure) -> RenderError {
    RenderError {
        stage: match why {
            RenderWorkerFailure::GivenFileUnread { .. } => RenderStage::Resolution,
            _ => RenderStage::Render,
        },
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
/// running, and one whose sound or file arrived but was not yet asked for, which is let go here;
/// and a zip still beginning or being taken, whose file is removed.
pub fn end_every_render() {
    let renders = RENDERS.with(|renders| std::mem::take(&mut *renders.borrow_mut()));
    for render in renders.iter().filter_map(Weak::upgrade) {
        if let Ok(mut job) = render.try_borrow_mut() {
            job.leave();
        }
    }
    let zips = ZIPS.with(|zips| std::mem::take(&mut *zips.borrow_mut()));
    if !made_zips::control_is("zip-making-unheard-at-leave") {
        for zip in zips.iter().filter_map(Weak::upgrade) {
            PageZip::leave(&zip);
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
        } else if match &self.outcome {
            Some(Ok(Answered::Rendered(_) | Answered::Made(_))) => true,
            Some(Ok(Answered::MadeInStore { .. })) => {
                !made_zips::control_is("made-in-store-kept-at-leave")
            }
            _ => false,
        } {
            self.settle(Err(failure(&RenderWorkerFailure::PageLeft)));
        }
    }
}

/// How many workers are running now, or have answered with a sound and are not yet ended.
#[cfg(feature = "gate")]
pub fn live_workers() -> usize {
    RENDERS.with(|renders| {
        renders
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|render| render.try_borrow().map_or(true, |job| job.worker.is_some()))
            .count()
    }) + held::spent_workers()
}
