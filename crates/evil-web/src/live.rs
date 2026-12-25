//! The page's live sound: one audio worklet node on the page's context, running the workstation's
//! own synth and drum machine on the browser's audio thread, kept for the page's life once it is
//! up. The keyboard and the pads are handed an instrument each and share all the rest. What it was
//! given, what it has taken up and which attempt is under way are `evil_live_worklet::page`'s to
//! know; here are the script, the module, the node and the time they are given.
//!
//! The script's registration is the page's and no attempt's: a script that registered must not be
//! run a second time, so its promise is kept, whoever waits for it, and only one that failed is
//! asked for again — at another address, since a browser answers for a script it could not fetch
//! once without fetching it again.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use eframe::egui;
use evil_beats::{DrumKit, PadInput};
use evil_live_worklet::page::{Moment, Outgoing, Page, Refusal, Repeated, Standing};
use evil_live_worklet::{rate, wire};
use evil_synth::{LiveControls, PERFORMANCE_SOURCE_COUNT, Patch};
use midi_evil::{
    LIVE_BANK_SAMPLE_LIMIT_BYTES, LiveFailure, LiveInstrument, LiveOutput, LivePads, LiveRefusal,
    LiveState, NoteEvent, PadStrike, RepeatHit,
};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::js_sys::{Array, Float32Array, Object, Promise, Reflect, Uint8Array, WebAssembly};
use web_sys::{
    AudioContext, AudioContextState, AudioWorklet, AudioWorkletNode, AudioWorkletNodeOptions,
    MessageEvent, MessagePort, Response,
};
use web_time::Instant;

use crate::{BUILD_IDENTITY, describe};

/// The name `live-worklet.js` registers its processor under.
const PROCESSOR: &str = "midi-evil-live";

/// What a whole start is given: the script's registration, the module, the node, and the
/// worklet's answer that it holds the sound.
const START_MILLISECONDS: i32 = 10_000;

thread_local! {
    static ADDRESSES: RefCell<Addresses> = RefCell::new(Addresses::default());
    /// The registration of the script under way, or done.
    static REGISTRATION: RefCell<Option<Promise>> = const { RefCell::new(None) };
    /// How often the script was asked for.
    static ASKED: Cell<u32> = const { Cell::new(0) };
    /// The most bytes of samples a sound may have, which the gate's bundle may lower.
    static SAMPLE_LIMIT: Cell<usize> = const { Cell::new(midi_evil::LIVE_SAMPLE_LIMIT_BYTES) };
}

#[cfg(feature = "gate")]
thread_local! {
    static LEAVING_UNSAID: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Default)]
struct Addresses {
    script: String,
    module: String,
}

/// Settles where the worklet's script and its module are; `midi_evil::bundle_file_address` makes
/// both from what the page names.
pub fn set_addresses(script: String, module: String) {
    ADDRESSES.set(Addresses { script, module });
}

/// Lowers the most samples a sound may have, before the workstation is made, so a row reaches it.
#[cfg(feature = "gate")]
pub fn limit_samples_for_the_gate(bytes: usize) {
    SAMPLE_LIMIT.set(bytes);
}

/// The worklet is silenced as the page is left, and the application is not told: the control of
/// the row that leaves the page between two frames.
#[cfg(feature = "gate")]
pub fn leave_the_leaving_unsaid_for_the_gate() {
    LEAVING_UNSAID.set(true);
}

/// What a row reads of the live sound.
#[cfg(feature = "gate")]
#[derive(Clone, Copy)]
pub struct Published {
    pub standing: &'static str,
    pub nodes_made: u32,
    /// How often the keyboard's sound crossed since the page was opened, and how many arrays of
    /// samples did, which cross only when they change.
    pub sounds_sent: u32,
    pub sound_samples_sent: u32,
    pub pads: PublishedPads,
}

/// What a row reads of the pads: how they stand, and how often each thing crossed since the page
/// was opened.
#[cfg(feature = "gate")]
#[derive(Clone, Copy)]
pub struct PublishedPads {
    pub standing: &'static str,
    pub kits_sent: u32,
    /// Arrays of samples, which cross only when they change.
    pub samples_sent: u32,
    /// Changes of what is held, and silences.
    pub inputs_sent: u32,
    /// Blocks of audio in which the worklet struck a held pad by itself.
    pub repeats_heard: u32,
}

#[cfg(feature = "gate")]
thread_local! {
    static PUBLISHED: Cell<Published> = const {
        Cell::new(Published {
            standing: "none",
            nodes_made: 0,
            sounds_sent: 0,
            sound_samples_sent: 0,
            pads: PublishedPads {
                standing: "none",
                kits_sent: 0,
                samples_sent: 0,
                inputs_sent: 0,
                repeats_heard: 0,
            },
        })
    };
}

/// The live sound as the last frame left it, and how often its script was asked for.
#[cfg(feature = "gate")]
pub fn published_for_the_gate() -> (Published, u32) {
    (PUBLISHED.get(), ASKED.get())
}

#[cfg(feature = "gate")]
fn publish(change: impl FnOnce(&mut Published)) {
    let mut published = PUBLISHED.get();
    change(&mut published);
    PUBLISHED.set(published);
}

/// Counts a sound, and a message that is the pads', by what it is: whatever road it was sent by.
#[cfg(feature = "gate")]
fn count_what_crosses(sent: &Outgoing) {
    let Ok(message) = wire::decode(&sent.bytes) else {
        return;
    };
    publish(|published| match message {
        wire::Message::Sound(_) => {
            published.sounds_sent += 1;
            published.sound_samples_sent += sent.samples.len() as u32;
        }
        wire::Message::Kit(_) => {
            published.pads.kits_sent += 1;
            published.pads.samples_sent += sent.samples.len() as u32;
        }
        wire::Message::PadInput { .. } | wire::Message::SilencePads => {
            published.pads.inputs_sent += 1;
        }
        _ => {}
    });
}

/// The node that is starting or up, with what listens to it.
struct Node {
    node: AudioWorkletNode,
    port: MessagePort,
    _message: Closure<dyn FnMut(MessageEvent)>,
    _error: Closure<dyn FnMut()>,
}

/// One of the two instruments the node plays, as the application holds it.
#[derive(Clone, Copy, Default)]
struct HandedOut {
    /// Which was handed out last: only that one still plays.
    number: u64,
    /// The application has been told of the failure that ended the last node, so another start it
    /// asks for is a person's Retry.
    failure_told: bool,
}

#[derive(Clone, Copy)]
enum Plays {
    Keyboard,
    Pads,
}

struct Live {
    context: egui::Context,
    page: Page<LiveFailure>,
    keyboard: HandedOut,
    pads: HandedOut,
    /// Where the page's clock begins, which the audio context's time is placed on.
    opened_at: Instant,
    node: Option<Node>,
    timer: Option<(i32, Closure<dyn FnMut()>)>,
    /// Listeners taken off, kept until none of them can be what is running.
    retired: Vec<Box<dyn Any>>,
    /// When the page was left, until the application has heard of it.
    left_at: Option<Instant>,
}

/// The application's way to the page's live sound.
pub struct PageLiveOutput(Rc<RefCell<Live>>);

impl PageLiveOutput {
    /// Wakes the application's context at every completion, so one is heard of with nobody
    /// pressing a key, and ends what sounds when the page is hidden or loses the focus: the
    /// application, which may draw no frame then, cannot, and is told at its next one.
    pub fn new(context: egui::Context) -> Self {
        let live = Rc::new(RefCell::new(Live {
            context,
            page: Page::new(SAMPLE_LIMIT.get(), LIVE_BANK_SAMPLE_LIMIT_BYTES),
            keyboard: HandedOut::default(),
            pads: HandedOut::default(),
            opened_at: Instant::now(),
            node: None,
            timer: None,
            retired: Vec::new(),
            left_at: None,
        }));
        silence_when_the_page_is_left(&live);
        Self(live)
    }
}

fn silence_when_the_page_is_left(live: &Rc<RefCell<Live>>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let left = {
        let live = Rc::clone(live);
        move || {
            let mut live = live.borrow_mut();
            let silence = live.page.silence();
            live.post(silence);
            let now = live.now();
            let silence = live.page.silence_pads(now);
            live.post(silence);
            // The first of the two events a page that is hidden may send before a frame.
            live.left_at.get_or_insert_with(Instant::now);
            live.context.request_repaint();
        }
    };
    let blurred = Closure::<dyn FnMut()>::new(left.clone());
    let _ = window.add_event_listener_with_callback("blur", blurred.as_ref().unchecked_ref());
    if let Some(document) = window.document() {
        let shown = document.clone();
        let hidden = Closure::<dyn FnMut()>::new(move || {
            // Coming back is told by the same event.
            if shown.hidden() {
                left();
            }
        });
        let _ = document
            .add_event_listener_with_callback("visibilitychange", hidden.as_ref().unchecked_ref());
        hidden.forget();
    }
    // Both are for the page's life.
    blurred.forget();
}

impl LiveOutput for PageLiveOutput {
    fn starts_with_the_view(&self) -> bool {
        true
    }

    fn take_leaving(&mut self) -> Option<Instant> {
        let left_at = self.0.borrow_mut().left_at.take();
        #[cfg(feature = "gate")]
        if LEAVING_UNSAID.get() {
            return None;
        }
        left_at
    }

    fn start(
        &mut self,
        patch: &Patch,
        controls: &LiveControls,
    ) -> Result<Box<dyn LiveInstrument>, String> {
        {
            let mut live = self.0.borrow_mut();
            let outgoing = live.page.show(patch.clone(), controls.clone());
            live.post(outgoing);
        }
        Ok(Box::new(PageInstrument {
            live: Rc::clone(&self.0),
            instrument: self.hand_out(Plays::Keyboard),
        }))
    }

    fn start_pads(&mut self, kit: &DrumKit) -> Result<Box<dyn LivePads>, String> {
        {
            let mut live = self.0.borrow_mut();
            let now = live.now();
            let outgoing = live.page.show_pads(kit, now);
            live.post(outgoing);
        }
        Ok(Box::new(PagePads {
            live: Rc::clone(&self.0),
            instrument: self.hand_out(Plays::Pads),
        }))
    }
}

impl PageLiveOutput {
    /// Numbers the instrument that is handed out now, and starts the node if there is none.
    fn hand_out(&self, plays: Plays) -> u64 {
        let (number, waits_for_retry) = {
            let mut live = self.0.borrow_mut();
            let has_failed = live.page.has_failed();
            let handed_out = live.handed_out(plays);
            handed_out.number += 1;
            // A failure the application has not heard of waits for its Retry all the same.
            (handed_out.number, has_failed && !handed_out.failure_told)
        };
        if !waits_for_retry {
            begin(&self.0);
        }
        number
    }
}

fn context_is_running() -> bool {
    crate::audio::context().is_ok_and(|context| context.state() == AudioContextState::Running)
}

/// Starts the node, unless the page's context has one that is starting or up.
fn begin(live: &Rc<RefCell<Live>>) {
    let context = crate::audio::context();
    let rate = context
        .as_ref()
        .map_or(0, |context| context.sample_rate() as u32);
    let attempt = {
        let mut live = live.borrow_mut();
        if live.page.has_a_node(rate) {
            return;
        }
        live.end_the_node();
        live.retired.clear();
        live.keyboard.failure_told = false;
        live.pads.failure_told = false;
        live.page.begin(rate)
    };
    let worklet = context
        .map_err(LiveFailure::NoContext)
        .and_then(|context| Ok((worklet_of(&context)?, context)))
        .and_then(|found| {
            rate::is_playable(rate)
                .then_some(found)
                .ok_or(LiveFailure::SampleRate(rate))
        });
    match worklet {
        Ok((worklet, context)) => {
            limit_the_start(live, attempt);
            let live = Rc::downgrade(live);
            spawn_local(async move {
                if let Err(failure) = bring_up(&live, attempt, context, worklet).await {
                    fail(&live, attempt, failure);
                }
            });
        }
        Err(failure) => fail(&Rc::downgrade(live), attempt, failure),
    }
}

/// The context's worklets, which a page served without encryption is not given: there is no such
/// property then, which the binding would hand over as if there were.
fn worklet_of(context: &AudioContext) -> Result<AudioWorklet, LiveFailure> {
    Reflect::get(context, &"audioWorklet".into())
        .ok()
        .filter(JsValue::is_object)
        .map(JsCast::unchecked_into)
        .ok_or(LiveFailure::NoWorklets)
}

fn limit_the_start(live: &Rc<RefCell<Live>>, attempt: u64) {
    let weak = Rc::downgrade(live);
    let out_of_time = Closure::<dyn FnMut()>::new(move || {
        let starting = weak
            .upgrade()
            .is_some_and(|live| live.borrow().page.is_starting(attempt));
        if starting {
            fail(&weak, attempt, LiveFailure::DidNotStartInTime);
        }
    });
    let timer = web_sys::window().and_then(|window| {
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                out_of_time.as_ref().unchecked_ref(),
                START_MILLISECONDS,
            )
            .ok()
    });
    live.borrow_mut().timer = timer.map(|timer| (timer, out_of_time));
}

/// The attempt, or the node it made, ends for this reason; one given up already ends nothing.
fn fail(live: &Weak<RefCell<Live>>, attempt: u64, failure: LiveFailure) {
    let Some(live) = live.upgrade() else {
        return;
    };
    let mut live = live.borrow_mut();
    if live.page.failed(attempt, failure) {
        live.end_the_node();
    }
    live.context.request_repaint();
}

/// The script registered, waited for by whoever needs it.
async fn registered(worklet: &AudioWorklet) -> Result<(), JsValue> {
    let kept = REGISTRATION.with(|registration| registration.borrow().clone());
    let registration = match kept {
        Some(registration) => registration,
        None => {
            let mut address = ADDRESSES.with(|addresses| addresses.borrow().script.clone());
            let asked_before = ASKED.replace(ASKED.get() + 1);
            if asked_before > 0 {
                address.push_str(&format!("&{asked_before}"));
            }
            let asked = worklet.add_module(&address)?;
            REGISTRATION.with(|registration| *registration.borrow_mut() = Some(asked.clone()));
            asked
        }
    };
    let answer = JsFuture::from(registration.clone()).await;
    if answer.is_err() {
        REGISTRATION.with(|kept| {
            // Another may have been asked for since, by an attempt that heard of this one first.
            kept.borrow_mut()
                .take_if(|kept| JsValue::as_ref(kept) == JsValue::as_ref(&registration));
        });
    }
    answer.map(|_| ())
}

async fn compiled() -> Result<WebAssembly::Module, JsValue> {
    let address = ADDRESSES.with(|addresses| addresses.borrow().module.clone());
    let window = web_sys::window().ok_or("the page has no window")?;
    let response: Response = JsFuture::from(window.fetch_with_str(&address))
        .await?
        .dyn_into()?;
    if !response.ok() {
        return Err(format!("the server answered {}", response.status()).into());
    }
    let bytes = JsFuture::from(response.array_buffer()?).await?;
    JsFuture::from(WebAssembly::compile(&bytes))
        .await?
        .dyn_into()
}

async fn bring_up(
    live: &Weak<RefCell<Live>>,
    attempt: u64,
    context: AudioContext,
    worklet: AudioWorklet,
) -> Result<(), LiveFailure> {
    let did_not_load = |error: JsValue| LiveFailure::CouldNotLoad(describe(&error));
    registered(&worklet).await.map_err(did_not_load)?;
    let module = compiled().await.map_err(did_not_load)?;
    let Some(live) = live.upgrade() else {
        return Ok(());
    };
    // The time ran out, and another attempt may be under way.
    if !live.borrow().page.is_current(attempt) {
        return Ok(());
    }
    let node = Node::make(&live, attempt, &context, &module).map_err(did_not_load)?;
    live.borrow_mut().node = Some(node);
    Ok(())
}

impl Node {
    fn make(
        live: &Rc<RefCell<Live>>,
        attempt: u64,
        context: &AudioContext,
        module: &WebAssembly::Module,
    ) -> Result<Self, JsValue> {
        let given = Object::new();
        Reflect::set(&given, &"module".into(), module)?;
        let options = AudioWorkletNodeOptions::new();
        options.set_number_of_inputs(0);
        options.set_number_of_outputs(1);
        options.set_output_channel_count(&Array::of1(&2.into()));
        options.set_processor_options(Some(&given));
        let node = AudioWorkletNode::new_with_options(context, PROCESSOR, &options)?;
        #[cfg(feature = "gate")]
        publish(|published| published.nodes_made += 1);
        let port = node.port()?;
        let weak = Rc::downgrade(live);
        let message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            heard(&weak, attempt, &event.data());
        });
        port.set_onmessage(Some(message.as_ref().unchecked_ref()));
        let weak = Rc::downgrade(live);
        let error = Closure::<dyn FnMut()>::new(move || {
            fail(&weak, attempt, LiveFailure::Stopped(None));
        });
        node.set_onprocessorerror(Some(error.as_ref().unchecked_ref()));
        node.connect_with_audio_node(&context.destination())?;
        Ok(Self {
            node,
            port,
            _message: message,
            _error: error,
        })
    }

    /// Ends the processor, which frees its synth, and lets go of the node.
    fn end(&self) {
        self.node.set_onprocessorerror(None);
        self.port.set_onmessage(None);
        let end = Object::new();
        let _ = Reflect::set(&end, &"end".into(), &true.into());
        let _ = self.port.post_message(&end);
        self.port.close();
        let _ = self.node.disconnect();
    }
}

/// What the worklet says: that it is up, an answer to a sound or a kit, the pads' own repeats, or
/// that it stopped.
fn heard(live: &Weak<RefCell<Live>>, attempt: u64, said: &JsValue) {
    let field = |name: &str| Reflect::get(said, &name.into()).unwrap_or(JsValue::UNDEFINED);
    let text = |name: &str| field(name).as_string();
    let raw = |name: &str| {
        let bytes = field(name).dyn_into::<Uint8Array>();
        bytes.ok().map(|bytes| bytes.to_vec())
    };
    let bytes = |name: &str| raw(name).map(|raw| String::from_utf8_lossy(&raw).into_owned());
    match text("kind").as_deref() {
        Some("up") => {
            let this_release = text("script").as_deref() == Some(BUILD_IDENTITY)
                && bytes("module").as_deref() == Some(BUILD_IDENTITY);
            if !this_release {
                return fail(live, attempt, LiveFailure::AnotherRelease);
            }
            with(live, |live| {
                let outgoing = live.page.up(attempt);
                live.post(outgoing);
            });
        }
        Some("answer") => {
            let answer = bytes("refusal").map_or(Ok(()), Err);
            with(live, |live| {
                if let Some(number) = field("number").as_f64() {
                    // Only a kit waits for the one before it.
                    let waited = live.page.answered(attempt, number as u32, answer);
                    live.post(waited);
                }
            });
        }
        Some("repeats") => {
            let (Some(block), Some(repeats)) = (field("frame").as_f64(), raw("bytes")) else {
                return;
            };
            with(live, |live| {
                let now = live.now();
                live.page.pads_repeated(attempt, block, &repeats, now);
                #[cfg(feature = "gate")]
                publish(|published| published.pads.repeats_heard += 1);
            });
        }
        _ => fail(live, attempt, LiveFailure::Stopped(text("reason"))),
    }
}

fn with(live: &Weak<RefCell<Live>>, change: impl FnOnce(&mut Live)) {
    if let Some(live) = live.upgrade() {
        let mut live = live.borrow_mut();
        change(&mut live);
        live.context.request_repaint();
    }
}

impl Live {
    /// Sends these in order, each with its bytes and samples given away rather than copied again.
    fn post(&self, outgoing: Vec<Outgoing>) {
        let Some(node) = &self.node else {
            return;
        };
        for message in outgoing {
            if let Err(error) = post(&node.port, &message) {
                log::error!("the live sound's message: {}", describe(&error));
            }
            #[cfg(feature = "gate")]
            count_what_crosses(&message);
        }
    }

    fn handed_out(&mut self, plays: Plays) -> &mut HandedOut {
        match plays {
            Plays::Keyboard => &mut self.keyboard,
            Plays::Pads => &mut self.pads,
        }
    }

    /// The page's clock and the audio context's, which stands still while it is suspended.
    fn now(&self) -> Moment {
        Moment {
            on_the_page: self.opened_at.elapsed().as_secs_f64(),
            in_the_context: crate::audio::context().map_or(0.0, |context| context.current_time()),
            running: context_is_running(),
        }
    }

    fn hits(&self, repeats: Vec<Repeated>) -> Vec<RepeatHit> {
        repeats
            .into_iter()
            .filter_map(|repeat| {
                Some(RepeatHit {
                    slot: repeat.slot,
                    velocity: repeat.velocity,
                    at: self.opened_at + Duration::try_from_secs_f64(repeat.at_seconds).ok()?,
                })
            })
            .collect()
    }

    /// What the application is told of one of the two; a failure it is told of is one a person
    /// may press Retry for.
    fn state(&mut self, plays: Plays) -> LiveState {
        let standing = match plays {
            Plays::Keyboard => self.page.standing(),
            Plays::Pads => self.page.pads_standing(),
        };
        match standing {
            Standing::Loading => LiveState::Loading,
            Standing::Refused(refused) => LiveState::Refused(refusal(refused)),
            Standing::Failed(failure) => {
                self.handed_out(plays).failure_told = true;
                LiveState::Failed(failure.reason())
            }
            Standing::Ready => {
                if context_is_running() {
                    LiveState::Ready
                } else {
                    LiveState::Suspended
                }
            }
        }
    }

    fn end_the_node(&mut self) {
        if let Some((timer, callback)) = self.timer.take() {
            if let Some(window) = web_sys::window() {
                window.clear_timeout_with_handle(timer);
            }
            self.retired.push(Box::new(callback));
        }
        if let Some(node) = self.node.take() {
            node.end();
            self.retired.push(Box::new(node));
        }
    }
}

fn post(port: &MessagePort, message: &Outgoing) -> Result<(), JsValue> {
    let posted = Object::new();
    let given_away = Array::new();
    if let Some(number) = message.number {
        Reflect::set(&posted, &"number".into(), &number.into())?;
    }
    let bytes = Uint8Array::from(message.bytes.as_slice());
    given_away.push(&bytes.buffer());
    Reflect::set(&posted, &"bytes".into(), &bytes)?;
    let samples = Array::new();
    for audio in &message.samples {
        let audio = Float32Array::from(&**audio);
        given_away.push(&audio.buffer());
        samples.push(&audio);
    }
    Reflect::set(&posted, &"samples".into(), &samples)?;
    port.post_message_with_transferable(&posted, &given_away)
}

/// The page's instrument as the application holds it: letting go of it ends what sounds and keeps
/// the node for the next.
struct PageInstrument {
    live: Rc<RefCell<Live>>,
    instrument: u64,
}

impl Drop for PageInstrument {
    fn drop(&mut self) {
        let mut live = self.live.borrow_mut();
        if live.keyboard.number == self.instrument {
            let outgoing = live.page.leave();
            live.post(outgoing);
            #[cfg(feature = "gate")]
            publish(|published| published.standing = "none");
        }
    }
}

impl PageInstrument {
    fn send(
        &self,
        patch: Option<&Patch>,
        values: [f32; PERFORMANCE_SOURCE_COUNT],
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) {
        let notes: Vec<_> = events.into_iter().map(note).collect();
        let mut live = self.live.borrow_mut();
        let outgoing = live.page.update(patch, values, controls, sustain, &notes);
        live.post(outgoing);
    }
}

fn note(event: NoteEvent) -> wire::Note {
    match event {
        NoteEvent::On(pitch, velocity) => wire::Note::On { pitch, velocity },
        NoteEvent::Off(pitch) => wire::Note::Off { pitch },
        NoteEvent::Panic => wire::Note::Panic,
        NoteEvent::ReleaseSustained(pitch) => wire::Note::ReleaseSustained { pitch },
    }
}

#[cfg(feature = "gate")]
fn name_of(state: &LiveState) -> &'static str {
    match state {
        LiveState::Loading => "loading",
        LiveState::Ready => "ready",
        LiveState::Suspended => "suspended",
        LiveState::Refused(_) => "refused",
        LiveState::Failed(_) => "failed",
    }
}

fn refusal(refusal: Refusal) -> LiveRefusal {
    match refusal {
        Refusal::SamplesTooLarge => LiveRefusal::SamplesTooLarge,
        Refusal::Because(reason) => LiveRefusal::Because(reason),
    }
}

impl LiveInstrument for PageInstrument {
    fn state(&self) -> LiveState {
        let state = self.live.borrow_mut().state(Plays::Keyboard);
        #[cfg(feature = "gate")]
        publish(|published| published.standing = name_of(&state));
        state
    }

    fn sample_rate(&self) -> u32 {
        self.live
            .borrow()
            .page
            .given_sample_rate()
            .unwrap_or_default()
    }

    fn notes_at_once(&self) -> Option<u8> {
        self.live.borrow().page.notes_at_once()
    }

    fn take_refused_change(&mut self) -> Option<LiveRefusal> {
        self.live.borrow_mut().page.take_refused_edit().map(refusal)
    }

    fn update_performance_only(
        &mut self,
        values: [f32; PERFORMANCE_SOURCE_COUNT],
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) -> Result<(), String> {
        self.send(None, values, controls, sustain, events);
        Ok(())
    }

    fn update(
        &mut self,
        patch: &Patch,
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) -> Result<(), String> {
        let values = patch.effective_performance_values();
        self.send(Some(patch), values, controls, sustain, events);
        Ok(())
    }
}

/// The page's pads as the application holds them, on the same node: letting go of them ends what
/// they sound and leaves the keyboard's notes alone.
struct PagePads {
    live: Rc<RefCell<Live>>,
    instrument: u64,
}

impl Drop for PagePads {
    fn drop(&mut self) {
        let mut live = self.live.borrow_mut();
        if live.pads.number == self.instrument {
            let now = live.now();
            let outgoing = live.page.leave_pads(now);
            live.post(outgoing);
            #[cfg(feature = "gate")]
            publish(|published| published.pads.standing = "none");
        }
    }
}

impl LivePads for PagePads {
    fn state(&self) -> LiveState {
        let state = self.live.borrow_mut().state(Plays::Pads);
        #[cfg(feature = "gate")]
        publish(|published| published.pads.standing = name_of(&state));
        state
    }

    fn take_refused_change(&mut self) -> Option<LiveRefusal> {
        let refused = self.live.borrow_mut().page.take_refused_pads_change();
        refused.map(refusal)
    }

    fn update(&mut self, kit: &DrumKit) -> Result<(), String> {
        let mut live = self.live.borrow_mut();
        let outgoing = live.page.update_pads(kit);
        live.post(outgoing);
        Ok(())
    }

    fn play(&mut self, strikes: &[PadStrike], then: PadInput) {
        let strikes = strikes.iter().map(|strike| (strike.slot, strike.velocity));
        let mut live = self.live.borrow_mut();
        let now = live.now();
        let outgoing = live.page.play_pads(strikes, then, now);
        live.post(outgoing);
    }

    fn repeated_hits(&mut self) -> Vec<RepeatHit> {
        let mut live = self.live.borrow_mut();
        let now = live.now();
        let repeats = live.page.take_pads_repeats(now);
        live.hits(repeats)
    }

    fn finish_the_take(&mut self) -> Vec<RepeatHit> {
        let mut live = self.live.borrow_mut();
        let now = live.now();
        let (repeats, outgoing) = live.page.finish_the_pads_take(now);
        live.post(outgoing);
        live.hits(repeats)
    }

    fn silence(&mut self) {
        let mut live = self.live.borrow_mut();
        let now = live.now();
        let outgoing = live.page.silence_pads(now);
        live.post(outgoing);
    }
}
