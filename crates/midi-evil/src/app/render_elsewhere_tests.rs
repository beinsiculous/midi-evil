//! The browser's renders elsewhere, through whole frames of the application, run natively
//! against a seam and an output a test plays the page's part for: the request is gathered once at
//! Play and posted when the worker is ready; each failure is said once, in its own words; a
//! cancel stops the render and a late answer is never played; a queued render sends the project
//! as it was accepted; a held sound is played, or let go on every path that does not play it; a
//! sound still being handed over reads as rendering and stops with Space or Stop; and a take
//! waits for its song, takes nothing meanwhile, and begins with it.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use evil_render::RenderProgress;

use super::front_end_tests::*;
use super::midi_input_tests::{browser_reading, choose_by_keys, granted, send_note};
use super::test_harness::*;
use super::*;
use crate::preview_output::{HeldSound, PreviewSound, PreviewStart};
use crate::render_elsewhere::{RenderHandle, RenderRequest};
use crate::render_job::{RenderError, RenderStage, RenderSuccess};
use crate::speech::{self, PlayingState};
use crate::worker_conversation::{WorkerConversation, WorkerEvent, WorkerStep};

/// The release the scripted page is of; a worker of any other is another release's.
const PAGE: &str = "midi-evil-build-scripted-page";

/// One worker the scripted seam made: the request it was given, what it is to say, in order,
/// and what became of it.
pub(super) struct Worker {
    pub(super) request: RenderRequest,
    said: VecDeque<WorkerEvent>,
    /// What its answer reads as, once it has said it.
    answer: Option<Result<RenderSuccess, RenderError>>,
    /// How far it last said its render had got.
    progress: Option<RenderProgress>,
    posted: bool,
    cancelled: usize,
}

#[derive(Default)]
pub(super) struct Seam {
    workers: Vec<Rc<RefCell<Worker>>>,
    let_go: Vec<HeldSound>,
    /// What each held sound the application takes the samples of comes to, by its number, and the
    /// numbers taken.
    samples: std::collections::BTreeMap<u64, evil_synth::StereoSound>,
    taken: Vec<u64>,
}

/// A seam the test plays the page's part for: each request a worker, which says what the test
/// gives it to say and is heard through the same conversation the page's front end holds.
#[derive(Clone, Default)]
pub(super) struct ScriptedWorkers(Rc<RefCell<Seam>>);

impl ScriptedWorkers {
    pub(super) fn count(&self) -> usize {
        self.0.borrow().workers.len()
    }

    pub(super) fn worker(&self, index: usize) -> Rc<RefCell<Worker>> {
        Rc::clone(&self.0.borrow().workers[index])
    }

    fn last(&self) -> Rc<RefCell<Worker>> {
        Rc::clone(self.0.borrow().workers.last().expect("a worker was made"))
    }

    /// The last worker is to say these, and then answer `answer`.
    fn say(&self, events: impl IntoIterator<Item = WorkerEvent>) {
        self.last().borrow_mut().said.extend(events);
    }

    fn answer(&self, answer: Result<RenderSuccess, RenderError>) {
        let worker = self.last();
        let mut worker = worker.borrow_mut();
        worker.answer = Some(answer);
        worker
            .said
            .extend([ready(), WorkerEvent::Started, WorkerEvent::Answer]);
    }

    /// The last worker answers with a sound the page holds under `number`.
    pub(super) fn answer_with(&self, number: u64, sound: evil_synth::StereoSound) {
        let frames = sound.left.len() as u64;
        self.0.borrow_mut().samples.insert(number, sound);
        self.answer(Ok(held(number, frames)));
    }

    /// The numbers of the held sounds the application took the samples of.
    pub(super) fn taken(&self) -> Vec<u64> {
        self.0.borrow().taken.clone()
    }

    fn let_go(&self) -> Vec<HeldSound> {
        self.0.borrow().let_go.clone()
    }
}

impl crate::render_elsewhere::RenderElsewhere for ScriptedWorkers {
    fn begin(&mut self, request: RenderRequest) -> Box<dyn RenderHandle> {
        let worker = Rc::new(RefCell::new(Worker {
            request,
            said: VecDeque::new(),
            answer: None,
            progress: None,
            posted: false,
            cancelled: 0,
        }));
        self.0.borrow_mut().workers.push(Rc::clone(&worker));
        Box::new(ScriptedHandle {
            worker,
            conversation: WorkerConversation::new(PAGE),
            seam: self.clone(),
        })
    }

    fn let_go(&mut self, sound: HeldSound) {
        self.0.borrow_mut().let_go.push(sound);
    }

    fn take(&mut self, sound: HeldSound) -> Option<evil_synth::StereoSound> {
        let mut seam = self.0.borrow_mut();
        seam.taken.push(sound.number);
        seam.samples.remove(&sound.number)
    }

    fn begin_file(
        &mut self,
        _request: RenderRequest,
        _made: crate::render_elsewhere::FileMade,
    ) -> Box<dyn crate::render_elsewhere::FileHandle> {
        panic!("these workers render; none is asked to make a file")
    }

    fn begin_draft(
        &mut self,
        _recording: &crate::files_elsewhere::HeldFile,
        _beats_per_minute: Option<f64>,
        _grid: u8,
    ) -> Box<dyn crate::render_elsewhere::DraftHandle> {
        panic!("these workers render; none is asked to draft")
    }
}

struct ScriptedHandle {
    worker: Rc<RefCell<Worker>>,
    conversation: WorkerConversation,
    seam: ScriptedWorkers,
}

impl RenderHandle for ScriptedHandle {
    fn answer(&mut self) -> Option<Result<RenderSuccess, RenderError>> {
        let mut worker = self.worker.borrow_mut();
        while let Some(event) = worker.said.pop_front() {
            if let WorkerEvent::Progress(progress) = event {
                worker.progress = Some(progress);
            }
            match self.conversation.hear(event) {
                WorkerStep::SendRequest => worker.posted = true,
                WorkerStep::Wait => {}
                WorkerStep::ReadAnswer => {
                    return Some(worker.answer.take().expect("the test gave an answer"));
                }
                WorkerStep::Fail(failure) => {
                    return Some(Err(RenderError {
                        stage: RenderStage::Render,
                        message: speech::render_worker_failure(&failure),
                        cancelled: false,
                    }));
                }
            }
        }
        None
    }

    fn progress(&self) -> Option<RenderProgress> {
        self.worker.borrow().progress
    }

    /// The page ends the worker, and with it lets go of an answer it holds.
    fn cancel(&mut self) {
        let mut worker = self.worker.borrow_mut();
        worker.cancelled += 1;
        if let Some(held) = worker
            .answer
            .take()
            .and_then(|answer| answer.ok())
            .and_then(|answer| answer.sound.held())
        {
            self.seam.0.borrow_mut().let_go.push(held);
        }
    }
}

fn ready() -> WorkerEvent {
    WorkerEvent::Ready {
        identity: PAGE.to_owned(),
    }
}

/// A render's success whose sound the page holds under `number`.
fn held(number: u64, frames: u64) -> RenderSuccess {
    RenderSuccess {
        sound: PreviewSound::Held(HeldSound {
            frames,
            sample_rate: 48_000,
            number,
        }),
        mix_analysis: evil_synth::MixAnalysis::default(),
        channel_meters: Vec::new(),
        note_count: 3,
        track_count: 1,
        unsupported_controller_events: 0,
        unsupported_mixer_automation_events: 0,
        skipped_drum_notes: 0,
        published: false,
    }
}

#[derive(Default)]
pub(super) struct HandOver {
    played: Vec<Option<HeldSound>>,
    start: Option<PreviewStart>,
    position: Duration,
    device_stopped: bool,
    finished: bool,
    stops: usize,
    refusal: Option<String>,
}

/// An output a test plays the page's audio for: what it is handed, and how far its hand-over
/// has come, which the test moves on.
#[derive(Clone, Default)]
pub(super) struct HandOverOutput(Rc<RefCell<HandOver>>);

impl HandOverOutput {
    fn set(&self, start: PreviewStart) {
        self.0.borrow_mut().start = Some(start);
    }

    fn played(&self) -> Vec<Option<HeldSound>> {
        self.0.borrow().played.clone()
    }

    fn stops(&self) -> usize {
        self.0.borrow().stops
    }
}

impl crate::preview_output::PreviewOutput for HandOverOutput {
    fn play(
        &mut self,
        sound: PreviewSound,
        _channel_meters: Vec<(usize, evil_synth::ChannelMeter)>,
        _repeats: bool,
    ) -> Result<Box<dyn PlayingPreview>, String> {
        let mut state = self.0.borrow_mut();
        if let Some(refusal) = &state.refusal {
            return Err(refusal.clone());
        }
        state.played.push(sound.held());
        Ok(Box::new(HandingOver(Rc::clone(&self.0))))
    }
}

struct HandingOver(Rc<RefCell<HandOver>>);

impl PlayingPreview for HandingOver {
    fn stop(&self) {
        self.0.borrow_mut().stops += 1;
    }

    fn start(&self) -> PreviewStart {
        self.0
            .borrow()
            .start
            .clone()
            .unwrap_or(PreviewStart::Starting)
    }

    fn is_finished(&self) -> bool {
        self.0.borrow().finished
    }

    fn position(&self) -> Duration {
        self.0.borrow().position
    }

    fn device_running(&self) -> bool {
        !self.0.borrow().device_stopped
    }
}

/// The browser's build on `project`, rendering through scripted workers onto a scripted output.
pub(super) fn elsewhere(project: Project) -> (Harness, ScriptedWorkers, HandOverOutput) {
    let mut harness = browser(project);
    let workers = ScriptedWorkers::default();
    let output = HandOverOutput::default();
    harness.app.render_elsewhere = Box::new(workers.clone());
    harness.app.preview_output = Box::new(output.clone());
    focus_roll_in_the_browser(&mut harness);
    (harness, workers, output)
}

fn space(harness: &mut Harness) -> Vec<String> {
    spoken(harness, vec![plain(egui::Key::Space)])
        .announcement
        .into_iter()
        .collect()
}

fn frame(harness: &mut Harness) -> Vec<String> {
    spoken(harness, vec![]).announcement.into_iter().collect()
}

fn phase(harness: &Harness) -> PlayingState {
    harness.app.transport_phase()
}

/// Frames until `seconds` have passed, and everything announced in them.
fn frames_for(harness: &mut Harness, seconds: f64) -> Vec<String> {
    let until = harness.time + seconds;
    let mut heard = Vec::new();
    while harness.time < until {
        heard.extend(frame(harness));
    }
    heard
}

fn done(rendered_tracks: usize, tracks: usize) -> WorkerEvent {
    WorkerEvent::Progress(RenderProgress {
        rendered_tracks,
        tracks,
    })
}

#[test]
fn a_long_render_says_every_ten_seconds_how_far_it_has_got_and_the_transport_reads_it() {
    let (mut harness, workers, _) = elsewhere(three_notes());
    assert_eq!(space(&mut harness), ["Rendering in the background…"]);
    workers.say([ready(), WorkerEvent::Started, done(0, 92)]);
    assert!(frames_for(&mut harness, 9.0).is_empty(), "said too soon");
    workers.say([done(1, 92), done(45, 92)]);
    assert_eq!(
        frames_for(&mut harness, 2.0),
        ["Still rendering, 45 of 92 tracks done."],
        "each track is not a sentence of its own"
    );
    assert_eq!(harness.app.status, "Rendering in the background…");
    assert!(
        speech::describe_transport(&harness.app.transport_state())
            .starts_with("Transport, rendering, 45 of 92 tracks done, tempo ")
    );
    workers.say([done(92, 92)]);
    assert_eq!(
        frames_for(&mut harness, 10.0),
        ["Still rendering, mixing 92 tracks."]
    );
    workers.last().borrow_mut().answer = Some(Ok(held(1, 48_000)));
    workers.say([WorkerEvent::Answer]);
    frame(&mut harness);
    assert_eq!(phase(&harness), PlayingState::HandingOver);
    assert_eq!(harness.app.transport_state().rendering, None);
    assert!(frames_for(&mut harness, 12.0).is_empty(), "said once over");
}

#[test]
fn a_render_after_a_stopped_one_counts_its_ten_seconds_from_its_own_start() {
    let (mut harness, workers, _) = elsewhere(three_notes());
    space(&mut harness);
    workers.say([ready(), WorkerEvent::Started]);
    assert!(frames_for(&mut harness, 8.0).is_empty());
    space(&mut harness);
    assert_eq!(frames_for(&mut harness, 1.0), [speech::RENDER_STOPPED]);
    assert_eq!(space(&mut harness), ["Rendering in the background…"]);
    workers.say([ready(), WorkerEvent::Started]);
    assert!(frames_for(&mut harness, 8.0).is_empty());
    assert_eq!(
        frames_for(&mut harness, 3.0),
        ["Still rendering."],
        "a worker that has said nothing of its progress"
    );
}

#[test]
fn a_render_elsewhere_is_gathered_at_play_posted_on_ready_and_its_held_sound_played_once_started() {
    let (mut harness, workers, output) = elsewhere(three_notes());
    assert_eq!(space(&mut harness), ["Rendering in the background…"]);
    assert_eq!(workers.count(), 1);
    let request = workers.worker(0).borrow().request.clone();
    assert_eq!(
        Project::from_json(&request.project_text).unwrap(),
        harness.app.project
    );
    assert_eq!(
        (request.start_tick, request.end_tick),
        harness.app.transport.range()
    );
    assert!(request.files.is_empty());
    assert_eq!(phase(&harness), PlayingState::Rendering);
    frame(&mut harness);
    assert!(
        !workers.worker(0).borrow().posted,
        "nothing is posted before ready"
    );
    workers.say([ready()]);
    frame(&mut harness);
    assert!(workers.worker(0).borrow().posted);
    workers.say([WorkerEvent::Started]);
    frame(&mut harness);
    assert_eq!(phase(&harness), PlayingState::Rendering);

    workers.worker(0).borrow_mut().answer = Some(Ok(held(7, 96_000)));
    workers.say([WorkerEvent::Answer]);
    assert!(
        frame(&mut harness).is_empty(),
        "the hand-over says nothing new"
    );
    assert_eq!(
        output.played(),
        [Some(held(7, 96_000).sound.held().unwrap())]
    );
    assert_eq!(phase(&harness), PlayingState::HandingOver);
    assert_eq!(PlayingState::HandingOver.word(), "rendering");
    assert_eq!(harness.app.status, "Rendering in the background…");
    assert!(harness.app.render_job.is_none());

    output.set(PreviewStart::Started);
    frame(&mut harness);
    assert_eq!(phase(&harness), PlayingState::Playing);
    assert_eq!(harness.app.status, "Previewing 3 notes");
    assert!(
        workers.let_go().is_empty(),
        "a played sound is the output's to let go"
    );
}

#[test]
fn each_way_a_render_elsewhere_fails_is_said_once_and_play_works_again() {
    let (mut harness, workers, _output) = elsewhere(three_notes());
    let another = WorkerEvent::Ready {
        identity: "midi-evil-build-another".to_owned(),
    };
    let cases: Vec<(Vec<WorkerEvent>, &str)> = vec![
        (
            vec![WorkerEvent::Error { message: None }],
            "the render worker did not load",
        ),
        (
            vec![WorkerEvent::CouldNotLoad {
                reason: "its glue: HTTP 404".to_owned(),
            }],
            "the render worker did not load: its glue: HTTP 404",
        ),
        (
            vec![ready(), WorkerEvent::Deadline],
            "the render worker did not start in time",
        ),
        (
            vec![another],
            "the render worker belongs to another release of this page; reload the page",
        ),
        (
            vec![WorkerEvent::AnotherRelease],
            "the render worker belongs to another release of this page; reload the page",
        ),
        (
            vec![
                ready(),
                WorkerEvent::Started,
                WorkerEvent::Stopped {
                    panic: Some("the gate asked for a panic".to_owned()),
                },
            ],
            "the render stopped unexpectedly: the gate asked for a panic",
        ),
        (
            vec![
                ready(),
                WorkerEvent::Started,
                WorkerEvent::Stopped { panic: None },
            ],
            "the render ran out of memory or stopped unexpectedly",
        ),
        (
            vec![ready(), WorkerEvent::Answer],
            "what the render worker sent could not be read",
        ),
        (
            vec![ready(), WorkerEvent::Started, WorkerEvent::Unreadable],
            "what the render worker sent could not be read",
        ),
    ];
    for (index, (events, sentence)) in cases.into_iter().enumerate() {
        assert_eq!(space(&mut harness), ["Rendering in the background…"]);
        assert_eq!(workers.count(), index + 1);
        workers.say(events);
        let said = frame(&mut harness);
        assert_eq!(said, [format!("Could not render audio: {sentence}")]);
        assert!(frame(&mut harness).is_empty(), "said once");
        assert!(harness.app.render_job.is_none() && harness.app.preview.is_none());
        assert_eq!(phase(&harness), PlayingState::Stopped);
    }
    // A failure the render itself returned, in its own words.
    space(&mut harness);
    workers.answer(Err(RenderError {
        stage: RenderStage::Resolution,
        message: "could not resolve instrument source a.json: a.json is not among the files given"
            .to_owned(),
        cancelled: false,
    }));
    assert_eq!(
        frame(&mut harness),
        [
            "Could not render audio: could not resolve instrument source a.json: a.json is not \
          among the files given; Load files… gives it."
        ]
    );
    assert_eq!(
        space(&mut harness),
        ["Rendering in the background…"],
        "Play works again"
    );
}

#[test]
fn a_render_elsewhere_fails_with_the_stage_its_answer_names() {
    let mut workers = ScriptedWorkers::default();
    for stage in [RenderStage::Resolution, RenderStage::Render] {
        let snapshot = std::sync::Arc::new(evil_render::RenderSnapshot::new(
            three_notes(),
            evil_render::MemorySources::default(),
        ));
        let request = crate::render_elsewhere::gather(&three_notes(), &(), 0, None, false);
        let mut job = RenderJob::start_range(
            snapshot,
            0,
            None,
            &RenderOwner::default(),
            WorkerPlace::Elsewhere(request),
            &mut workers,
        );
        assert!(!job.is_resolving());
        assert!(!job.detach_if_stalled());
        assert!(job.try_finish().is_none());
        workers.answer(Err(RenderError {
            stage,
            message: "failed".to_owned(),
            cancelled: false,
        }));
        let error = job.try_finish().unwrap().err().unwrap();
        assert_eq!(
            (error.stage, error.message.as_str(), error.cancelled),
            (stage, "failed", false)
        );
    }
}

#[test]
fn a_cancel_ends_the_worker_says_so_once_and_a_late_answer_is_never_played() {
    let (mut harness, workers, output) = elsewhere(three_notes());
    space(&mut harness);
    workers.say([ready(), WorkerEvent::Started]);
    frame(&mut harness);
    // The answer has arrived at the page but the application has not yet asked for it.
    workers.worker(0).borrow_mut().answer = Some(Ok(held(3, 48_000)));
    let stopped = space(&mut harness);
    assert_eq!(workers.worker(0).borrow().cancelled, 1);
    let mut said = stopped;
    said.extend(frame(&mut harness));
    assert_eq!(said, ["Render stopped."]);
    assert_eq!(phase(&harness), PlayingState::Stopped);
    assert_eq!(workers.let_go(), [held(3, 48_000).sound.held().unwrap()]);
    workers.say([WorkerEvent::Answer]);
    for _ in 0..5 {
        assert!(frame(&mut harness).is_empty());
    }
    assert!(output.played().is_empty(), "nothing late is played");
    assert_eq!(workers.worker(0).borrow().cancelled, 1, "one cancel, once");
    assert_eq!(space(&mut harness), ["Rendering in the background…"]);
    assert_eq!(
        workers.count(),
        2,
        "Play straight after begins another worker"
    );
}

#[test]
fn a_render_queued_behind_a_cancel_sends_the_project_as_it_was_accepted() {
    let (mut harness, workers, _output) = elsewhere(three_notes());
    space(&mut harness);
    let accepted = harness.app.project.clone();
    // Stop and Play in one frame: the first is cancelling as the second is asked for.
    harness.app.cancel_active_render();
    harness.app.play(crate::platform::Platform::Browser);
    assert!(harness.app.queued_render.is_some());
    harness.app.project.tracks[0]
        .notes
        .push(note_at(72, 1_920, 480));
    frame(&mut harness);
    assert_eq!(
        workers.count(),
        2,
        "the queued render began once the first was cancelled"
    );
    let request = workers.worker(1).borrow().request.clone();
    assert_eq!(Project::from_json(&request.project_text).unwrap(), accepted);
    assert!(harness.app.render_job.is_some());
}

#[test]
fn a_render_queued_behind_a_cancel_counts_its_ten_seconds_from_its_own_start() {
    let (mut harness, workers, _output) = elsewhere(three_notes());
    space(&mut harness);
    workers.say([ready(), WorkerEvent::Started]);
    assert!(frames_for(&mut harness, 8.0).is_empty());
    // Stop and Play in one frame, so no frame passes with nothing rendering.
    harness.app.cancel_active_render();
    harness.app.play(crate::platform::Platform::Browser);
    frame(&mut harness);
    assert_eq!(workers.count(), 2);
    workers.say([ready(), WorkerEvent::Started]);
    let still = |heard: Vec<String>| {
        heard
            .iter()
            .filter(|said| said.starts_with("Still"))
            .count()
    };
    assert_eq!(still(frames_for(&mut harness, 8.0)), 0, "said too soon");
    assert_eq!(still(frames_for(&mut harness, 3.0)), 1);
}

#[test]
fn a_held_sound_too_long_for_a_sample_or_whose_play_fails_is_let_go() {
    let (mut harness, workers, output) = elsewhere(three_notes());
    harness.app.start_render(PendingRender::Resample {
        into: Box::new(ResampleFor::draft(&mut PatchLab::new_preset(0))),
        start_tick: 0,
        end_tick: Some(480),
    });
    let too_long = 30 * 48_000 + 1;
    workers.answer(Ok(held(11, too_long)));
    frame(&mut harness);
    assert!(
        harness.app.status.contains("A sample holds 30."),
        "{}",
        harness.app.status
    );
    assert_eq!(workers.let_go(), [held(11, too_long).sound.held().unwrap()]);
    assert!(
        workers.0.borrow().taken.is_empty(),
        "copied before it was judged"
    );

    output.0.borrow_mut().refusal = Some("the page has no audio yet".to_owned());
    space(&mut harness);
    workers.answer(Ok(held(12, 480)));
    assert_eq!(
        frame(&mut harness),
        ["Could not start audio preview: the page has no audio yet"]
    );
    assert_eq!(
        workers.let_go(),
        [
            held(11, too_long).sound.held().unwrap(),
            held(12, 480).sound.held().unwrap()
        ]
    );
    assert!(output.played().is_empty());
}

/// Play, and a held sound the output is still handing over.
fn handing_over(harness: &mut Harness, workers: &ScriptedWorkers, number: u64) {
    space(harness);
    workers.answer(Ok(held(number, 4_800_000)));
    frame(harness);
    assert_eq!(phase(harness), PlayingState::HandingOver);
}

#[test]
fn a_sound_still_handed_over_stops_with_space_or_stop_and_play_during_it_renders_again() {
    let (mut harness, workers, output) = elsewhere(three_notes());
    handing_over(&mut harness, &workers, 1);
    assert_eq!(space(&mut harness), ["Render stopped."]);
    assert_eq!(output.stops(), 1);
    assert_eq!(phase(&harness), PlayingState::Stopped);

    handing_over(&mut harness, &workers, 2);
    let stopped = spoken_click(&mut harness, "Stop");
    assert_eq!(stopped.announcement.as_deref(), Some("Render stopped."));
    assert_eq!(output.stops(), 2);
    assert_eq!(phase(&harness), PlayingState::Stopped);

    handing_over(&mut harness, &workers, 3);
    harness.app.play(crate::platform::Platform::Browser);
    assert_eq!(output.stops(), 3, "Play stops the sound being handed over");
    assert_eq!(workers.count(), 4, "and begins a new render");
    assert_eq!(phase(&harness), PlayingState::Rendering);
}

#[test]
fn a_hand_over_that_fails_says_so_once_and_play_works_again() {
    let (mut harness, workers, output) = elsewhere(three_notes());
    handing_over(&mut harness, &workers, 1);
    output.set(PreviewStart::Failed("the context was closed".to_owned()));
    assert_eq!(
        frame(&mut harness),
        [
            "Could not render audio: the sound could not be handed to the browser's audio: the \
          context was closed"
        ]
    );
    assert!(harness.app.preview.is_none());
    assert_eq!(phase(&harness), PlayingState::Stopped);
    assert!(frame(&mut harness).is_empty());
    output.set(PreviewStart::Starting);
    assert_eq!(space(&mut harness), ["Rendering in the background…"]);
}

#[test]
fn the_device_watch_does_not_look_until_the_sound_has_started() {
    let (mut harness, workers, output) = elsewhere(three_notes());
    output.0.borrow_mut().device_stopped = true;
    handing_over(&mut harness, &workers, 1);
    let mut said = Vec::new();
    let until = harness.time + 5.0;
    while harness.time < until {
        said.extend(frame(&mut harness));
    }
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(phase(&harness), PlayingState::HandingOver);
    output.set(PreviewStart::Started);
    let until = harness.time + 3.5;
    while harness.time < until {
        said.extend(frame(&mut harness));
    }
    assert_eq!(said, [speech::PREVIEW_NOT_HEARD]);
}

#[test]
fn a_held_sound_of_no_frames_plays_and_ends() {
    let (mut harness, workers, output) = elsewhere(three_notes());
    space(&mut harness);
    output.set(PreviewStart::Started);
    output.0.borrow_mut().finished = true;
    workers.answer(Ok(held(5, 0)));
    frame(&mut harness);
    assert_eq!(output.played().len(), 1);
    frame(&mut harness);
    assert!(harness.app.preview.is_none());
    assert_eq!(phase(&harness), PlayingState::Stopped);
}

/// The browser's build on an empty track, with a MIDI input chosen, rendering through scripted
/// workers: a take records into it.
fn take_elsewhere() -> (
    Harness,
    ScriptedWorkers,
    HandOverOutput,
    crate::midi_input::scripted::ScriptedMidi,
) {
    let midi = granted(&[("a", "Keys")]);
    let mut harness = browser_reading(project_with(&[&[]]), &midi);
    let workers = ScriptedWorkers::default();
    let output = HandOverOutput::default();
    harness.app.render_elsewhere = Box::new(workers.clone());
    harness.app.preview_output = Box::new(output.clone());
    choose_by_keys(&mut harness, "Keys");
    (harness, workers, output, midi)
}

fn record(harness: &mut Harness) -> Vec<String> {
    spoken_click(harness, "Record")
        .announcement
        .into_iter()
        .collect()
}

#[test]
fn a_take_waits_for_its_song_takes_nothing_meanwhile_and_begins_on_its_clock() {
    let (mut harness, workers, output, midi) = take_elsewhere();
    assert_eq!(record(&mut harness), [speech::TAKE_WAITS_FOR_THE_SONG]);
    assert!(harness.app.recorder.is_some());
    assert_eq!(phase(&harness), PlayingState::Rendering);
    send_note(&midi, "a", 60);
    frame(&mut harness);
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 0);
    assert_eq!(
        harness.app.recording_tick(),
        harness.app.transport.start_tick
    );

    workers.answer(Ok(held(1, 4_800_000)));
    frame(&mut harness);
    assert_eq!(phase(&harness), PlayingState::HandingOver);
    send_note(&midi, "a", 62);
    frame(&mut harness);
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 0);

    // The song started a second and a half ago, by the preview's own clock.
    let position = Duration::from_millis(1_500);
    output.0.borrow_mut().position = position;
    let before = web_time::Instant::now();
    output.set(PreviewStart::Started);
    assert_eq!(
        frame(&mut harness),
        ["Recording the unique timeline with the independent recording clock."]
    );
    let after = web_time::Instant::now();
    assert_eq!(phase(&harness), PlayingState::Recording);
    // A second and a half at 120 beats a minute is three beats of 480 ticks.
    let started_at = harness.app.recording_started_at.unwrap();
    let hand_over_instant = started_at + position;
    assert!((before..=after).contains(&hand_over_instant));
    assert_eq!(harness.app.recording_tick_at(hand_over_instant), 1_440);
    send_note(&midi, "a", 64);
    frame(&mut harness);
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 1);
}

#[test]
fn a_desktop_take_uses_the_previews_playback_clock() {
    let mut harness = Harness::new(project_with(&[&[note_at(69, 0, 1_920)]]));
    let output = HandOverOutput::default();
    harness.app.preview_output = Box::new(output.clone());
    harness.app.transport.end_tick = 3_840;

    harness
        .app
        .toggle_recording(crate::platform::Platform::Desktop);
    assert!(harness.app.recording_started_at.is_none());
    harness
        .app
        .record_note_events(&[crate::note_sources::NoteEvent::On(60, 100)]);
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 0);

    harness
        .app
        .render_job
        .as_mut()
        .unwrap()
        .join_worker_for_test();
    frame(&mut harness);
    assert_eq!(output.played(), [None]);
    assert!(harness.app.recording_started_at.is_none());

    let position = Duration::from_millis(1_500);
    output.0.borrow_mut().position = position;
    let before = web_time::Instant::now();
    output.set(PreviewStart::Started);
    frame(&mut harness);
    let after = web_time::Instant::now();
    let recording_start = harness.app.recording_started_at.unwrap();
    assert!((before..=after).contains(&(recording_start + position)));
    harness
        .app
        .record_note_events(&[crate::note_sources::NoteEvent::On(64, 100)]);
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 1);
}

#[test]
fn a_take_whose_render_fails_begins_at_once_and_says_it_goes_on() {
    let (mut harness, workers, _output, midi) = take_elsewhere();
    record(&mut harness);
    workers.say([WorkerEvent::Error { message: None }]);
    assert_eq!(
        frame(&mut harness),
        [speech::recording_without_preview(
            "the render worker did not load"
        )]
    );
    assert_eq!(phase(&harness), PlayingState::Recording);
    send_note(&midi, "a", 60);
    frame(&mut harness);
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 1);
}

#[test]
fn a_take_whose_hand_over_fails_begins_at_once_and_says_it_goes_on() {
    let (mut harness, workers, output, midi) = take_elsewhere();
    record(&mut harness);
    workers.answer(Ok(held(1, 4_800_000)));
    frame(&mut harness);
    output.set(PreviewStart::Failed("the context was closed".to_owned()));
    assert_eq!(
        frame(&mut harness),
        [speech::recording_without_preview(
            &speech::hand_over_failed("the context was closed")
        )]
    );
    assert_eq!(phase(&harness), PlayingState::Recording);
    send_note(&midi, "a", 60);
    frame(&mut harness);
    assert_eq!(harness.app.recorder.as_ref().unwrap().pending_events(), 1);
}

#[test]
fn a_stop_before_a_take_begins_ends_it_with_nothing_taken_and_says_so() {
    let (mut harness, workers, _output, midi) = take_elsewhere();
    let before = harness.app.project.clone();
    record(&mut harness);
    send_note(&midi, "a", 60);
    frame(&mut harness);
    let stopped = spoken_click(&mut harness, "Stop take");
    assert_eq!(
        stopped.announcement.as_deref(),
        Some(speech::TAKE_STOPPED_BEFORE_IT_BEGAN)
    );
    assert!(harness.app.recorder.is_none());
    assert_eq!(harness.app.project, before);
    assert_eq!(workers.worker(0).borrow().cancelled, 1);
    assert!(
        frame(&mut harness).is_empty(),
        "the cancel is not said again"
    );
    assert_eq!(phase(&harness), PlayingState::Stopped);
}

#[test]
fn a_file_only_a_muted_track_uses_is_neither_sent_nor_counted_and_one_not_held_is_left_out() {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Track 1", "patches/lead.json");
    let drums = project
        .add_instrument(Instrument::drum_kit("Drums", "kits/muted.evilkit"))
        .unwrap();
    project
        .add_track(Track {
            name: "Drums".to_owned(),
            instrument: drums,
            muted: true,
            notes: vec![note_at(evil_project::DEFAULT_DRUM_BASE_NOTE, 0, 480)],
            ..Track::default()
        })
        .unwrap();
    let mut loaded = super::files_elsewhere::LoadedFiles::default();
    loaded.insert(
        evil_render::SourceKind::Kit,
        held_sound(1, "muted.evilkit", 4_096),
        inspected_sound(1),
    );
    let request = crate::render_elsewhere::gather(&project, &loaded, 0, None, false).unwrap();
    assert!(request.files.is_empty(), "{:?}", request.files);
    assert_eq!(request.bytes(), request.project_text.len());
    loaded.insert(
        evil_render::SourceKind::Patch,
        held_sound(2, "lead.json", 2),
        inspected_sound(7),
    );
    let request = crate::render_elsewhere::gather(&project, &loaded, 0, None, false).unwrap();
    assert_eq!(request.files.len(), 1);
    let sent = &request.files[0];
    assert_eq!(
        (
            sent.reference.as_str(),
            sent.held.number,
            sent.crc,
            sent.resolved_by
        ),
        ("patches/lead.json", 2, 7, 1)
    );
    assert_eq!(
        request.bytes(),
        request.project_text.len() + 2 + 2,
        "posted once, and parsed once by its one instrument"
    );
}

fn held_sound(number: u64, name: &str, size: u64) -> crate::files_elsewhere::HeldFile {
    crate::files_elsewhere::HeldFile {
        number,
        name: name.to_owned(),
        size,
    }
}

fn inspected_sound(crc: u32) -> crate::files_elsewhere::Inspected {
    crate::files_elsewhere::Inspected {
        name: "Given".to_owned(),
        midi_program: None,
        send_gains: [0.0; evil_synth::SEND_COUNT],
        crc,
        costs: crate::platform::NO_COSTS,
    }
}

#[test]
fn a_file_posted_once_is_charged_once_and_again_for_every_instrument_parsing_it() {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Track 1", "patches/lead.json");
    let mut tracks = Vec::new();
    for reference in ["lead.json", "../x/lead.json", "lead.json"] {
        let instrument = project
            .add_instrument(Instrument::synth("Another", reference))
            .unwrap();
        tracks.push(instrument);
    }
    for instrument in tracks {
        project
            .add_track(Track {
                name: "Another".to_owned(),
                instrument,
                notes: vec![note_at(60, 0, 480)],
                ..Track::default()
            })
            .unwrap();
    }
    let mut loaded = super::files_elsewhere::LoadedFiles::default();
    loaded.insert(
        evil_render::SourceKind::Patch,
        held_sound(5, "lead.json", 1_000),
        inspected_sound(3),
    );
    let request = crate::render_elsewhere::gather(&project, &loaded, 0, None, false).unwrap();
    let references: Vec<(&str, u64)> = request
        .files
        .iter()
        .map(|sent| (sent.reference.as_str(), sent.resolved_by))
        .collect();
    assert_eq!(
        references,
        [
            ("patches/lead.json", 1),
            ("lead.json", 2),
            ("../x/lead.json", 1)
        ]
    );
    let posted = request.posted();
    assert_eq!(posted.len(), 1, "one held file, posted once");
    assert_eq!(
        posted[0].references,
        ["patches/lead.json", "lead.json", "../x/lead.json"]
    );
    let text = request.project_text.len();
    use crate::render_elsewhere::FilesCounted;
    assert_eq!(request.bytes(), text + 1_000 + 4 * 1_000);
    assert_eq!(request.bytes_counting(FilesCounted::Not), text);
    assert_eq!(request.bytes_counting(FilesCounted::Once), text + 1_000);
    assert_eq!(
        request.bytes_counting(FilesCounted::OnlyAsResolved),
        text + 4 * 1_000
    );
}

#[test]
fn a_midi_export_sends_every_track_s_patch_and_no_kit_nor_an_unused_instrument_s_file() {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Track 1", "patches/lead.json");
    project.tracks[0].muted = true;
    for kit in ["kits/first.evilkit", "kits/second.evilkit"] {
        let instrument = project
            .add_instrument(Instrument::drum_kit("Drums", kit))
            .unwrap();
        project
            .add_track(Track {
                name: "Drums".to_owned(),
                instrument,
                notes: vec![note_at(36, 0, 480)],
                ..Track::default()
            })
            .unwrap();
    }
    project
        .add_instrument(Instrument::synth("Unused", "unused.json"))
        .unwrap();
    let lead = evil_synth::preset("lead")
        .unwrap()
        .to_json_pretty()
        .unwrap()
        .into_bytes();

    // What the desktop's exporter reads: the muted track's patch, and neither kit nor the patch
    // no track uses.
    let mut sources = evil_render::MemorySources::default();
    let without_the_patch = evil_exports::export_native_project(&project, &sources);
    assert!(without_the_patch.is_err(), "a track's patch is read");
    sources.insert(evil_render::SourceKind::Patch, "patches/lead.json", lead);
    evil_exports::export_native_project(&project, &sources)
        .expect("the kits and the unused patch are never read");

    let mut loaded = super::files_elsewhere::LoadedFiles::default();
    let mebibytes_64 = 64 * 1024 * 1024;
    for (number, kind, name) in [
        (5, evil_render::SourceKind::Patch, "lead.json"),
        (6, evil_render::SourceKind::Kit, "first.evilkit"),
        (7, evil_render::SourceKind::Kit, "second.evilkit"),
        (8, evil_render::SourceKind::Patch, "unused.json"),
    ] {
        loaded.insert(
            kind,
            held_sound(number, name, mebibytes_64),
            inspected_sound(3),
        );
    }
    let request = crate::render_elsewhere::gather_for_an_export(&project, &loaded, false).unwrap();
    let sent: Vec<&str> = request
        .files
        .iter()
        .map(|sent| sent.reference.as_str())
        .collect();
    assert_eq!(sent, ["patches/lead.json"]);
    assert!(
        !crate::platform::Platform::Browser.exports_too_much(
            &project,
            request.bytes(),
            Default::default()
        ),
        "loaded kits do not count against an export"
    );
    let every = crate::render_elsewhere::gather_for_an_export(&project, &loaded, true).unwrap();
    assert_eq!(
        every.files.len(),
        4,
        "the negative control sends every file"
    );
    assert!(crate::platform::Platform::Browser.exports_too_much(
        &project,
        every.bytes(),
        Default::default()
    ));
}

/// `three_notes`, its built-in track sounding in the first bar, beside a track on `later.json`
/// whose one note begins in the third bar, after a section of the first two.
fn a_track_after_the_section(reference: &str) -> Project {
    let mut project = three_notes();
    let later = project
        .add_instrument(Instrument::synth("Later", reference))
        .unwrap();
    project
        .add_track(Track {
            name: "Later".to_owned(),
            instrument: later,
            notes: vec![note_at(60, 2 * 1_920 + 480, 480)],
            ..Track::default()
        })
        .unwrap();
    project
}

#[test]
fn a_changed_file_used_only_after_the_section_does_not_fail_it_and_one_within_it_does() {
    let lead = evil_synth::preset("lead")
        .unwrap()
        .to_json_pretty()
        .unwrap()
        .into_bytes();
    let mut harness = browser(a_track_after_the_section("later.json"));
    give_loaded_in_this_process(
        &mut harness.app,
        43,
        evil_render::SourceKind::Patch,
        "later.json",
        lead,
    );
    remove_file_in_this_process(43);
    let output = harness.play_on_a_scripted_output();
    harness.app.transport.repeat = true;
    harness.app.transport.set_bars(1, 2, 1_920);
    focus_roll_in_the_browser(&mut harness);
    let mut said: Vec<String> = spoken(&mut harness, vec![plain(egui::Key::Space)])
        .announcement
        .into_iter()
        .collect();
    said.extend(super::front_end_browser_tests::frames_until_rendered(
        &mut harness,
    ));
    assert!(!said.join(" ").contains("Could not"), "{said:?}");
    assert_eq!(output.plays(), 1, "the section played: {said:?}");
    harness.key(plain(egui::Key::Space));
    harness.run(vec![]);

    // A section that reaches the later track: its changed file fails the render.
    harness.app.transport.set_bars(1, 4, 1_920);
    let mut said: Vec<String> = spoken(&mut harness, vec![plain(egui::Key::Space)])
        .announcement
        .into_iter()
        .collect();
    said.extend(super::front_end_browser_tests::frames_until_rendered(
        &mut harness,
    ));
    assert!(
        said.join(" ").ends_with(
            "Could not render audio: later.json could not be read, or has changed; load it \
             again with Load files…."
        ),
        "{said:?}"
    );
}

#[test]
fn files_used_only_after_the_section_are_neither_sent_nor_charged_and_one_within_it_is() {
    let mut project = a_track_after_the_section("later.json");
    let also_later = project
        .add_instrument(Instrument::synth("Also later", "also-later.json"))
        .unwrap();
    project
        .add_track(Track {
            name: "Also later".to_owned(),
            instrument: also_later,
            notes: vec![note_at(60, 3 * 1_920, 480)],
            ..Track::default()
        })
        .unwrap();
    let within = project
        .add_instrument(Instrument::synth("Within", "within.json"))
        .unwrap();
    project
        .add_track(Track {
            name: "Within".to_owned(),
            instrument: within,
            notes: vec![note_at(62, 0, 480)],
            ..Track::default()
        })
        .unwrap();
    let mebibytes_64 = 64 * 1024 * 1024;
    let mut loaded = super::files_elsewhere::LoadedFiles::default();
    for (number, name) in [
        (5, "later.json"),
        (6, "also-later.json"),
        (7, "within.json"),
    ] {
        loaded.insert(
            evil_render::SourceKind::Patch,
            held_sound(number, name, mebibytes_64),
            inspected_sound(3),
        );
    }
    let section_end = Some(2 * 1_920);
    let sent = |request: &crate::render_elsewhere::RenderRequest| -> Vec<String> {
        request
            .files
            .iter()
            .map(|sent| sent.reference.clone())
            .collect()
    };
    let section =
        crate::render_elsewhere::gather(&project, &loaded, 0, section_end, false).unwrap();
    assert_eq!(sent(&section), ["within.json"]);
    let platform = crate::platform::Platform::Browser;
    assert!(
        !platform.wav_renders_too_much(
            &project,
            &crate::platform::NoSoundFiles,
            0,
            section_end,
            section.bytes(),
            Default::default()
        ),
        "two files at the limit after the section refuse it"
    );
    let whole = crate::render_elsewhere::gather(&project, &loaded, 0, None, false).unwrap();
    assert_eq!(
        sent(&whole),
        ["later.json", "also-later.json", "within.json"]
    );
    let by_mute = crate::render_elsewhere::gather(&project, &loaded, 0, section_end, true).unwrap();
    assert_eq!(
        sent(&by_mute).len(),
        3,
        "the negative control sends all three"
    );
    assert!(platform.wav_renders_too_much(
        &project,
        &crate::platform::NoSoundFiles,
        0,
        section_end,
        by_mute.bytes(),
        Default::default()
    ));
}

/// Sources that hold every file and can read none of them.
struct Unreadable;

impl evil_render::InstrumentSources for Unreadable {
    fn read(
        &self,
        _kind: evil_render::SourceKind,
        reference: &str,
        _limit_bytes: u64,
    ) -> Result<evil_render::SourceBytes, evil_render::SourceError> {
        Err(evil_render::SourceError::Io {
            reference: reference.to_owned(),
            path: std::path::PathBuf::from(reference),
            error: std::io::Error::other("the disk is gone"),
        })
    }

    fn shared(&self) -> std::sync::Arc<dyn evil_render::InstrumentSources + Send + Sync> {
        std::sync::Arc::new(Unreadable)
    }
}

#[test]
fn a_held_file_that_cannot_be_read_fails_the_render_at_resolution_naming_it() {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Track 1", "patches/lead.json");
    let mut harness = browser(project.clone());
    give_loaded_in_this_process(
        &mut harness.app,
        41,
        evil_render::SourceKind::Patch,
        "lead.json",
        evil_synth::preset("lead")
            .unwrap()
            .to_json_pretty()
            .unwrap()
            .into_bytes(),
    );
    remove_file_in_this_process(41);
    let output = harness.play_on_a_scripted_output();
    focus_roll_in_the_browser(&mut harness);
    let mut said: Vec<String> = spoken(&mut harness, vec![plain(egui::Key::Space)])
        .announcement
        .into_iter()
        .collect();
    said.extend(super::front_end_browser_tests::frames_until_rendered(
        &mut harness,
    ));
    assert!(
        said.join(" ").ends_with(
            "Could not render audio: lead.json could not be read, or has changed; load it \
             again with Load files…."
        ),
        "{said:?}"
    );
    assert_eq!(output.plays(), 0);
    assert!(
        harness
            .app
            .loaded_file_satisfying(crate::instruments::SoundKind::Synth, "lead.json")
            .is_some(),
        "the library's entry and the loaded file stay, for the file to be put back"
    );
    // A job whose request could not be gathered begins nothing and answers that failure.
    let error = RenderError {
        stage: RenderStage::Resolution,
        message: "could not write the project for its render: the disk is gone".to_owned(),
        cancelled: false,
    };
    let mut workers = ScriptedWorkers::default();
    let snapshot = std::sync::Arc::new(evil_render::RenderSnapshot::new(project, Unreadable));
    let mut job = RenderJob::start_range(
        snapshot,
        0,
        None,
        &RenderOwner::default(),
        WorkerPlace::Elsewhere(Err(error)),
        &mut workers,
    );
    assert_eq!(workers.count(), 0);
    let answered = job.try_finish().unwrap().err().unwrap();
    assert_eq!(answered.stage, RenderStage::Resolution);
    assert!(answered.message.contains("the disk is gone"));
}

#[test]
fn a_project_naming_a_missing_file_that_nothing_plays_goes_on_playing() {
    let mut project = three_notes();
    let missing = project
        .add_instrument(Instrument::synth("Missing", "patches/missing.json"))
        .unwrap();
    project
        .add_track(Track {
            name: "Missing".to_owned(),
            instrument: missing,
            muted: true,
            notes: vec![note_at(72, 0, 480)],
            ..Track::default()
        })
        .unwrap();
    let mut harness = browser(project);
    let output = harness.play_on_a_scripted_output();
    focus_roll_in_the_browser(&mut harness);
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    let said = super::front_end_browser_tests::frames_until_rendered(&mut harness);
    assert!(
        said.iter().all(|line| !line.starts_with("Could not")),
        "{said:?}"
    );
    assert_eq!(output.plays(), 1);
}

#[test]
fn everything_a_render_sends_between_threads_is_send() {
    let (sender, receiver) = std::sync::mpsc::channel::<Result<RenderSuccess, RenderError>>();
    std::thread::spawn(move || {
        sender.send(Ok(held(1, 1))).unwrap();
        let mut samples = held(2, 0);
        samples.sound = PreviewSound::Samples(evil_synth::StereoSound {
            left: vec![0.5],
            right: vec![-0.5],
            sample_rate: 48_000,
        });
        sender.send(Ok(samples)).unwrap();
        sender
            .send(Err(RenderError {
                stage: RenderStage::Render,
                message: "failed".to_owned(),
                cancelled: false,
            }))
            .unwrap();
    })
    .join()
    .unwrap();
    let received: Vec<_> = receiver.iter().collect();
    assert_eq!(received.len(), 3);
    assert!(
        received[0]
            .as_ref()
            .is_ok_and(|success| success.sound.held().is_some())
    );
    assert!(
        received[1]
            .as_ref()
            .is_ok_and(|success| success.sound.samples().left == [0.5])
    );
    assert!(received[2].is_err());
}

/// How a test stops a take that waits for its song.
#[derive(Clone, Copy, Debug)]
enum StopBy {
    RecordAgain,
    Space,
    TransportButton,
}

/// A take waiting for its song is stopped by `how`, while its render runs or, with `handing_over`,
/// while its sound is handed over: afterwards no render, no preview and no sound is left, the stop
/// is said once, and nothing sounds or begins later.
fn stop_a_waiting_take(how: StopBy, handing_over: bool) {
    let (mut harness, workers, output, _midi) = take_elsewhere();
    let label = format!("{how:?}, handing over {handing_over}");
    record(&mut harness);
    if handing_over {
        workers.answer(Ok(held(1, 4_800_000)));
        frame(&mut harness);
        assert_eq!(phase(&harness), PlayingState::HandingOver, "{label}");
    } else {
        // The answer has reached the page and not been asked for.
        workers.worker(0).borrow_mut().answer = Some(Ok(held(1, 4_800_000)));
        assert_eq!(phase(&harness), PlayingState::Rendering, "{label}");
    }
    let mut said: Vec<String> = match how {
        StopBy::RecordAgain => spoken_click(&mut harness, "Stop take").announcement,
        StopBy::Space => {
            focus_roll_in_the_browser(&mut harness);
            spoken(&mut harness, vec![plain(egui::Key::Space)]).announcement
        }
        StopBy::TransportButton => {
            let button = if handing_over {
                "Stop"
            } else {
                "Cancel the work"
            };
            spoken_click(&mut harness, button).announcement
        }
    }
    .into_iter()
    .collect();
    for _ in 0..5 {
        said.extend(frame(&mut harness));
    }
    assert_eq!(said, [speech::TAKE_STOPPED_BEFORE_IT_BEGAN], "{label}");
    assert!(harness.app.recorder.is_none(), "{label}");
    assert!(harness.app.render_job.is_none(), "{label}");
    assert!(harness.app.preview.is_none(), "{label}");
    if handing_over {
        assert_eq!(output.stops(), 1, "{label}: the hand-over was not stopped");
    } else {
        assert_eq!(
            workers.worker(0).borrow().cancelled,
            1,
            "{label}: the render was not cancelled"
        );
        assert_eq!(
            workers.let_go(),
            [held(1, 4_800_000).sound.held().unwrap()],
            "{label}"
        );
    }
    // Whatever comes later — the worker's answer, the hand-over's end — sounds and begins nothing.
    workers.say([ready(), WorkerEvent::Started, WorkerEvent::Answer]);
    output.set(PreviewStart::Started);
    for _ in 0..5 {
        assert!(frame(&mut harness).is_empty(), "{label}");
    }
    assert_eq!(output.played().len(), usize::from(handing_over), "{label}");
    assert!(
        harness.app.recorder.is_none() && harness.app.preview.is_none(),
        "{label}"
    );
}

#[test]
fn every_stop_of_a_take_waiting_for_its_song_cancels_its_render_and_its_hand_over() {
    for how in [StopBy::RecordAgain, StopBy::Space, StopBy::TransportButton] {
        for handing_over in [false, true] {
            stop_a_waiting_take(how, handing_over);
        }
    }
}

#[test]
fn record_on_a_project_now_too_much_cancels_the_render_in_flight() {
    let (mut harness, workers, output) =
        elsewhere(super::front_end_browser_tests::over_the_limit());
    harness.app.transport.repeat = true;
    harness.app.transport.set_bars(1, 3, 1_920);
    space(&mut harness);
    assert_eq!(workers.count(), 1);
    #[cfg(all(feature = "harness", debug_assertions, not(target_arch = "wasm32")))]
    assert!(harness.app.song_capture().contains("Phase rendering."));
    workers.worker(0).borrow_mut().answer = Some(Ok(held(4, 96_000)));
    // The whole song and a bar more, which is too much to play.
    harness.app.transport.set_bars(1, 212, 1_920);
    assert_eq!(
        record(&mut harness),
        [speech::recording_without_preview(speech::TOO_MUCH_TO_PLAY)]
    );
    assert_eq!(
        workers.worker(0).borrow().cancelled,
        1,
        "the render in flight runs on"
    );
    assert_eq!(workers.count(), 1, "a refused take began another render");
    frame(&mut harness);
    assert!(harness.app.render_job.is_none());
    assert_eq!(workers.let_go(), [held(4, 96_000).sound.held().unwrap()]);
    workers.say([ready(), WorkerEvent::Started, WorkerEvent::Answer]);
    for _ in 0..3 {
        frame(&mut harness);
    }
    assert!(
        output.played().is_empty(),
        "the cancelled render was played"
    );
    assert_eq!(phase(&harness), PlayingState::Recording);
    #[cfg(all(feature = "harness", debug_assertions, not(target_arch = "wasm32")))]
    assert!(
        harness
            .app
            .song_capture()
            .contains("playing false, recording true. Phase recording.")
    );
}

/// A hundred thousand parts of a two-thousand-note pattern on one track, each a sixteenth that
/// plays one of its notes, its patch the loaded `lead.json`: over three hours of notes, far over
/// what Play may render, every part of which the renderer's rule would lay out.
fn a_hundred_thousand_sounding_parts_on_a_loaded_patch() -> Project {
    let sixteenth = 120;
    let notes = 2_000;
    let mut project = Project::new("dense");
    let instrument = project
        .add_instrument(Instrument::synth("Parts", "lead.json"))
        .unwrap();
    let pattern = project
        .add_pattern(evil_project::Pattern {
            name: "Many".to_owned(),
            length_ticks: notes * sixteenth + 1,
            notes: (0..notes)
                .map(|index| note_at(48 + (index % 36) as u8, 1 + index * sixteenth, 60))
                .collect(),
            ..evil_project::Pattern::default()
        })
        .unwrap();
    project
        .add_track(Track {
            name: "Parts".to_owned(),
            instrument,
            parts: (0..100_000)
                .map(|index| evil_project::Part {
                    pattern,
                    start_tick: index * sixteenth,
                    length_ticks: sixteenth,
                })
                .collect(),
            ..Track::default()
        })
        .unwrap();
    project
}

fn rule_asked() -> usize {
    crate::render_elsewhere::RULE_ASKED.with(std::cell::Cell::get)
}

#[test]
fn play_too_much_without_its_files_is_refused_before_the_rule_lays_out_a_part() {
    let (mut harness, workers, _output) =
        elsewhere(a_hundred_thousand_sounding_parts_on_a_loaded_patch());
    harness.app.hold_loaded(
        evil_render::SourceKind::Patch,
        held_sound(5, "lead.json", 1_000),
        inspected_sound(3),
    );
    let asked = rule_asked();
    let said = space(&mut harness);
    assert_eq!(said, [speech::TOO_MUCH_TO_PLAY], "{said:?}");
    assert_eq!(rule_asked(), asked, "the rule was asked before the refusal");
    assert_eq!(workers.count(), 0);
}

#[test]
fn play_within_the_bound_without_its_files_but_over_it_with_them_is_still_refused() {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Track 1", "patches/lead.json");
    let (mut harness, workers, _output) = elsewhere(project);
    harness.app.hold_loaded(
        evil_render::SourceKind::Patch,
        held_sound(5, "lead.json", 200 * 1024 * 1024),
        inspected_sound(3),
    );
    let asked = rule_asked();
    let said = space(&mut harness);
    assert_eq!(said, [speech::TOO_MUCH_TO_PLAY], "{said:?}");
    assert_eq!(
        rule_asked(),
        asked + 1,
        "the files were gathered and judged"
    );
    assert_eq!(workers.count(), 0);
}

#[test]
fn a_take_that_carries_the_project_over_the_limit_is_refused_at_play_and_kept() {
    // Six minutes on eight tracks plays; a note taken three minutes past the song's end
    // on one of them does not.
    let (mut harness, workers, _output) =
        elsewhere(super::front_end_browser_tests::lines(8, 6 * 120));
    let late_tick = 18 * 60 * 480;
    let mut recorder = crate::recording::Recorder::new(
        crate::recording::RecordingTarget::Track(0),
        0,
        10 * 120 * 480,
        None,
    );
    recorder.hit(72, 100, late_tick, &harness.app.project);
    harness.app.recorder = Some(recorder);
    harness.app.recording_started_at = Some(std::time::Instant::now());
    harness.app.play(crate::platform::Platform::Browser);
    assert_eq!(
        harness.app.status,
        "Too much to play in the browser build yet."
    );
    assert!(harness.app.recorder.is_none(), "the take goes on");
    assert!(
        harness.app.project.tracks[0]
            .notes
            .iter()
            .any(|note| note.pitch == 72 && note.start_tick == late_tick),
        "the take was not kept"
    );
    assert_eq!(workers.count(), 0, "a render began");
    assert!(harness.app.render_job.is_none() && harness.app.preview.is_none());
}
