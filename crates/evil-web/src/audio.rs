//! The page's sound. One audio context for the page's life, made in the first key or pointer
//! press that reaches the page and resumed in every one after and as the pointer is let go, inside the event's own handler,
//! where no browser's rule about gestures can call it late. A preview is one buffer of the whole
//! rendered sound, played on the browser's own audio thread, so it keeps time whatever the page
//! is doing; its position is the context's own clock.
//!
//! A long sound is handed to its buffer in slices, one on each animation frame of the preview's
//! own — the application repaints only now and then when nothing moves — by the browser's own
//! copy from the arrays the worker transferred, so no slice passes through the application's
//! memory and no frame of the page is held for long; the sound starts when the last slice is in.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

use eframe::egui;
use midi_evil::{PreviewSound, PreviewStart};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::js_sys::Reflect;
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextState, AudioScheduledSourceNode,
};

use crate::describe;
use crate::held::{self, Channels};
use crate::meters::{ChannelMeasures, PlayingMeter};

/// The frames handed over in one animation frame: about 22 seconds at 48 kHz, which the browser
/// copies in a millisecond or two.
const SLICE_FRAMES: usize = 1_048_576;

thread_local! {
    static CONTEXT: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
    /// Why the last attempt to make the context failed, while none has been made.
    static REFUSAL: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Catches a refused resume. One for the page's life, so a press leaks nothing.
    static IGNORE_A_REFUSAL: Closure<dyn FnMut(JsValue)> = Closure::new(|_: JsValue| {});
}

/// Called inside every key, pointer press and release the page's listeners hear: makes the context the
/// first time a browser allows it, and resumes it every time, since a context made without a
/// gesture the browser counts, or suspended since, starts only when resumed in one. A refused
/// resume is not an error worth a line in the console: the next press tries again.
pub fn wake() {
    if let Ok(context) = context()
        && let Ok(resumed) = context.resume()
    {
        IGNORE_A_REFUSAL.with(|ignore| {
            let _ = resumed.catch(ignore);
        });
    }
}

/// The page's one context, made if there is none yet, or why the browser makes none. One made
/// outside a press may be suspended until the next.
pub fn context() -> Result<AudioContext, String> {
    if let Some(context) = CONTEXT.with(|context| context.borrow().clone()) {
        return Ok(context);
    }
    sound_as_music_does();
    match AudioContext::new() {
        Ok(made) => {
            CONTEXT.with(|context| *context.borrow_mut() = Some(made.clone()));
            REFUSAL.with(|refusal| refusal.borrow_mut().take());
            Ok(made)
        }
        Err(error) => {
            let reason = describe(&error);
            REFUSAL.with(|refusal| *refusal.borrow_mut() = Some(reason.clone()));
            Err(reason)
        }
    }
}

/// Asks an iPhone or iPad to treat the page's sound as a player's, which its silent mode leaves
/// alone; as a page's own effects, which it is otherwise taken for, silent mode mutes it. Only
/// Safari has the setting, and web-sys does not know it.
fn sound_as_music_does() {
    let session = web_sys::window()
        .and_then(|window| Reflect::get(&window.navigator(), &"audioSession".into()).ok())
        .filter(JsValue::is_object);
    if let Some(session) = session {
        let _ = Reflect::set(&session, &"type".into(), &"playback".into());
    }
}

/// The context's clock, if one has been made.
#[cfg(feature = "gate")]
pub fn clock_seconds() -> Option<f64> {
    CONTEXT.with(|context| {
        context
            .borrow()
            .as_ref()
            .map(|context| context.current_time())
    })
}

/// Plays previews on the page's context, waking the application's context when a long sound's
/// hand-over has ended, however it ended.
pub struct PageOutput(pub egui::Context);

impl midi_evil::PreviewOutput for PageOutput {
    fn play(
        &mut self,
        sound: PreviewSound,
        channel_meters: Vec<(usize, midi_evil::ChannelMeter)>,
        repeats: bool,
    ) -> Result<Box<dyn midi_evil::PlayingPreview>, String> {
        let (sound, measures) = Sound::of(sound, &channel_meters)?;
        let context = CONTEXT
            .with(|context| context.borrow().clone())
            .ok_or_else(|| {
                REFUSAL
                    .with(|refusal| refusal.borrow().clone())
                    .map_or_else(
                        || "the page has no audio yet; press a key or click in it".to_owned(),
                        |refusal| format!("the browser made no audio context: {refusal}"),
                    )
            })?;
        PagePreview::start(context, sound, measures, repeats, self.0.clone())
            .map_err(|error| describe(&error))
    }
}

/// A sound to hand over: in the application's memory, or in the arrays a worker transferred.
pub(crate) enum Sound {
    Samples(midi_evil::StereoSound),
    Held {
        channels: Channels,
        frames: usize,
        sample_rate: u32,
    },
}

impl Sound {
    /// The sound a preview is given, and its channels' measures; a held one is taken from where
    /// it is held, so it is let go whether or not the preview starts. A held sound's measures are
    /// held with it, and `channel_meters` are the measures of one that is not.
    fn of(
        sound: PreviewSound,
        channel_meters: &[(usize, midi_evil::ChannelMeter)],
    ) -> Result<(Self, ChannelMeasures), String> {
        let (sound, measures) = match sound {
            PreviewSound::Samples(samples) => (
                Self::Samples(samples),
                ChannelMeasures::of_samples(channel_meters),
            ),
            PreviewSound::Held(sound) => {
                let channels = held::take(sound.number)
                    .ok_or("the rendered sound was let go before it was played")?;
                let measures = channels.measures.clone();
                let sound = Self::Held {
                    channels,
                    frames: usize::try_from(sound.frames)
                        .map_err(|_| "the sound is too long to play")?,
                    sample_rate: sound.sample_rate,
                };
                (sound, measures)
            }
        };
        #[cfg(feature = "gate")]
        let sound = crate::gate::sound_in_place_of(sound);
        Ok((sound, measures))
    }

    fn frames(&self) -> usize {
        match self {
            Self::Samples(samples) => samples.left.len(),
            Self::Held { frames, .. } => *frames,
        }
    }

    fn sample_rate(&self) -> u32 {
        match self {
            Self::Samples(samples) => samples.sample_rate,
            Self::Held { sample_rate, .. } => *sample_rate,
        }
    }

    /// Copies the frames from `start` to `end` of both channels into `buffer`: a held sound by
    /// the browser's own copy from a view of its arrays, never through the application's memory.
    fn copy(&self, buffer: &AudioBuffer, start: usize, end: usize) -> Result<(), JsValue> {
        let offset = u32::try_from(start).map_err(|_| "the sound is too long to play")?;
        match self {
            Self::Samples(samples) => {
                buffer.copy_to_channel_with_start_in_channel(
                    &samples.left[start..end],
                    0,
                    offset,
                )?;
                buffer.copy_to_channel_with_start_in_channel(&samples.right[start..end], 1, offset)
            }
            Self::Held { channels, .. } => {
                let end = u32::try_from(end).map_err(|_| "the sound is too long to play")?;
                for (channel, array) in [(0, &channels.left), (1, &channels.right)] {
                    buffer.copy_to_channel_with_f32_array_and_start_in_channel(
                        &array.subarray(offset, end),
                        channel,
                        offset,
                    )?;
                }
                Ok(())
            }
        }
    }

    /// Lets go of a sound whose every frame is in its buffer.
    fn handed_over(self) {
        if let Self::Held { channels, .. } = self
            && let Some(worker) = channels.spent_worker
        {
            held::end_once_settled(worker);
        }
    }

    /// Through the application's memory after all, as only the gate's negative control asks.
    #[cfg(feature = "gate")]
    pub(crate) fn into_samples(self) -> Self {
        match self {
            Self::Held {
                channels,
                sample_rate,
                ..
            } => Self::Samples(midi_evil::StereoSound {
                left: channels.left.to_vec(),
                right: channels.right.to_vec(),
                sample_rate,
            }),
            samples => samples,
        }
    }
}

/// A sound being handed to its buffer, a slice at a time.
struct HandOver {
    sound: Sound,
    buffer: AudioBuffer,
    copied: usize,
    /// Animation frames since the last slice, against the frames a slice waits for.
    waited: u32,
}

struct Playing {
    context: AudioContext,
    /// Asked for a frame when a hand-over ends, so the application sees the sound begin, or the
    /// hand-over fail, at its next frame: it does not repaint while it waits.
    wake: egui::Context,
    repeats: bool,
    length_seconds: f64,
    /// Measures the sound as it is heard; none once it is stopped or has failed.
    meter: Option<PlayingMeter>,
    /// While the sound is still being handed over.
    hand_over: Option<HandOver>,
    /// Once the last slice is in.
    source: Option<AudioBufferSourceNode>,
    started_at_seconds: f64,
    /// Why the hand-over failed, once it has.
    failed: Option<String>,
    /// The animation frame the hand-over waits for.
    frame_request: Option<i32>,
}

/// The hand-over's animation-frame callback, kept apart from the state it reads so that the
/// preview, and never the callback itself, is what drops it.
type FrameCallback = Rc<FrameCallbackCell>;
type FrameCallbackCell = RefCell<Option<Closure<dyn FnMut()>>>;

struct PagePreview {
    playing: Rc<RefCell<Playing>>,
    frame_callback: FrameCallback,
}

impl PagePreview {
    /// A rate the browser will not make a buffer at fails here, as a device that could not
    /// start. A sound of under one slice starts at once; a longer one is handed over first. No
    /// listener is set on the node, so nothing of it outlives the preview.
    fn start(
        context: AudioContext,
        sound: Sound,
        measures: ChannelMeasures,
        repeats: bool,
        wake: egui::Context,
    ) -> Result<Box<dyn midi_evil::PlayingPreview>, JsValue> {
        let frames = sound.frames();
        // A buffer of no frames is refused; one silent frame is the same preview.
        let length = u32::try_from(frames.max(1)).map_err(|_| "the sound is too long to play")?;
        let buffer = context.create_buffer(2, length, sound.sample_rate() as f32)?;
        let meter = PlayingMeter::new(
            measures,
            buffer.clone(),
            frames,
            sound.sample_rate(),
            repeats,
        );
        let preview = Self {
            playing: Rc::new(RefCell::new(Playing {
                context,
                wake,
                repeats,
                length_seconds: frames as f64 / f64::from(sound.sample_rate()),
                meter: Some(meter),
                hand_over: None,
                source: None,
                started_at_seconds: 0.0,
                failed: None,
                frame_request: None,
            })),
            frame_callback: Rc::new(RefCell::new(None)),
        };
        if frames <= slice_frames() {
            sound.copy(&buffer, 0, frames)?;
            sound.handed_over();
            preview.playing.borrow_mut().begin(&buffer)?;
        } else {
            preview.playing.borrow_mut().hand_over = Some(HandOver {
                sound,
                buffer,
                copied: 0,
                waited: 0,
            });
            preview.hand_over_on_frames();
        }
        Ok(Box::new(preview))
    }

    /// Hands a slice over on each animation frame until the last is in. The callback asks for
    /// its next frame itself, and never drops itself; the preview drops it.
    fn hand_over_on_frames(&self) {
        let playing = Rc::downgrade(&self.playing);
        let callback = Rc::downgrade(&self.frame_callback);
        *self.frame_callback.borrow_mut() = Some(Closure::new(move || {
            Self::on_frame(&playing, &callback);
        }));
        request_frame(&self.playing, &self.frame_callback);
    }

    fn on_frame(playing: &Weak<RefCell<Playing>>, callback: &Weak<FrameCallbackCell>) {
        let (Some(playing), Some(callback)) = (playing.upgrade(), callback.upgrade()) else {
            return;
        };
        playing.borrow_mut().frame_request = None;
        let more = playing.borrow_mut().hand_over_a_slice();
        if more {
            request_frame(&playing, &callback);
        }
    }
}

/// Asks for the hand-over's next animation frame; a page that will not give one fails it.
fn request_frame(playing: &Rc<RefCell<Playing>>, callback: &FrameCallback) {
    let requested = callback.borrow().as_ref().map(|callback| {
        web_sys::window()
            .ok_or_else(|| JsValue::from_str("the page has no window"))
            .and_then(|window| window.request_animation_frame(callback.as_ref().unchecked_ref()))
    });
    let mut playing = playing.borrow_mut();
    match requested {
        Some(Ok(request)) => playing.frame_request = Some(request),
        Some(Err(error)) => playing.fail(describe(&error)),
        None => {}
    }
}

impl Playing {
    /// One slice, or a frame's wait for one; whether another frame is wanted. Every call it
    /// makes returns its error, and an error fails the hand-over rather than stopping the page.
    fn hand_over_a_slice(&mut self) -> bool {
        let Some(hand_over) = self.hand_over.as_mut() else {
            return false;
        };
        hand_over.waited += 1;
        if hand_over.waited < frames_between_slices() {
            return true;
        }
        hand_over.waited = 0;
        if self.context.state() == AudioContextState::Closed {
            self.fail("the audio context was closed".to_owned());
            return false;
        }
        let start = hand_over.copied;
        let end = (start + slice_frames()).min(hand_over.sound.frames());
        if let Err(error) = hand_over.sound.copy(&hand_over.buffer, start, end) {
            self.fail(describe(&error));
            return false;
        }
        hand_over.copied = end;
        if end < hand_over.sound.frames() {
            return true;
        }
        let Some(HandOver { buffer, sound, .. }) = self.hand_over.take() else {
            return false;
        };
        sound.handed_over();
        match self.begin(&buffer) {
            Ok(()) => self.wake.request_repaint(),
            Err(error) => self.fail(describe(&error)),
        }
        false
    }

    /// Starts the sound now that its buffer is whole.
    fn begin(&mut self, buffer: &AudioBuffer) -> Result<(), JsValue> {
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(buffer));
        source.set_loop(self.repeats);
        source.connect_with_audio_node(&self.context.destination())?;
        self.started_at_seconds = self.context.current_time();
        let scheduled: &AudioScheduledSourceNode = &source;
        scheduled.start()?;
        self.source = Some(source);
        Ok(())
    }

    fn fail(&mut self, reason: String) {
        self.hand_over = None;
        self.meter = None;
        self.failed = Some(reason);
        self.wake.request_repaint();
    }

    fn elapsed_seconds(&self) -> f64 {
        if self.source.is_none() {
            return 0.0;
        }
        (self.context.current_time() - self.started_at_seconds).max(0.0)
    }

    /// Stops the sound, or the hand-over where it is: the frame it waits for is cancelled and
    /// the arrays and the buffer let go now, not at a next frame a hidden page may never have.
    fn stop(&mut self) {
        if let Some(request) = self.frame_request.take()
            && let Some(window) = web_sys::window()
        {
            let _ = window.cancel_animation_frame(request);
        }
        self.hand_over = None;
        self.meter = None;
        if let Some(source) = self.source.take() {
            let scheduled: &AudioScheduledSourceNode = &source;
            let _ = scheduled.stop();
            let _ = source.disconnect();
        }
    }
}

impl midi_evil::PlayingPreview for PagePreview {
    fn stop(&self) {
        #[cfg(feature = "gate")]
        if crate::gate::hand_over_ignores_stop() && self.playing.borrow().hand_over.is_some() {
            crate::gate::keep_alive(Box::new((
                Rc::clone(&self.playing),
                Rc::clone(&self.frame_callback),
            )));
            return;
        }
        self.playing.borrow_mut().stop();
        self.frame_callback.borrow_mut().take();
    }

    fn start(&self) -> PreviewStart {
        let playing = self.playing.borrow();
        if let Some(reason) = &playing.failed {
            PreviewStart::Failed(reason.clone())
        } else if playing.hand_over.is_some() {
            PreviewStart::Starting
        } else {
            PreviewStart::Started
        }
    }

    fn is_finished(&self) -> bool {
        let playing = self.playing.borrow();
        playing.source.is_some()
            && !playing.repeats
            && playing.elapsed_seconds() >= playing.length_seconds
    }

    fn position(&self) -> Duration {
        let playing = self.playing.borrow();
        let elapsed = playing.elapsed_seconds();
        let position = if playing.repeats && playing.length_seconds > 0.0 {
            elapsed % playing.length_seconds
        } else {
            elapsed.min(playing.length_seconds)
        };
        Duration::from_secs_f64(position)
    }

    /// Firefox makes a context suspended and starts it a moment later, so this is read as the
    /// preview plays, never only when it starts.
    fn device_running(&self) -> bool {
        self.playing.borrow().context.state() == AudioContextState::Running
    }

    fn meter(&self) -> midi_evil::MeterSnapshot {
        let mut playing = self.playing.borrow_mut();
        let elapsed = playing.elapsed_seconds();
        playing
            .meter
            .as_mut()
            .map_or_else(Default::default, |meter| meter.master_at(elapsed))
    }

    fn channel_meters(&self) -> Vec<(usize, midi_evil::MeterSnapshot)> {
        let mut playing = self.playing.borrow_mut();
        let elapsed = playing.elapsed_seconds();
        playing
            .meter
            .as_mut()
            .map_or_else(Vec::new, |meter| meter.channels_at(elapsed))
    }
}

impl Drop for PagePreview {
    fn drop(&mut self) {
        midi_evil::PlayingPreview::stop(self);
    }
}

#[cfg(not(feature = "gate"))]
fn slice_frames() -> usize {
    SLICE_FRAMES
}

#[cfg(feature = "gate")]
fn slice_frames() -> usize {
    crate::gate::slice_frames(SLICE_FRAMES)
}

#[cfg(not(feature = "gate"))]
fn frames_between_slices() -> u32 {
    1
}

#[cfg(feature = "gate")]
fn frames_between_slices() -> u32 {
    crate::gate::frames_between_slices()
}
