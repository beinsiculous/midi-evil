//! Which build is running: the desktop's or the browser's. It is decided once, where the
//! application is made, and kept in egui's memory beside the widgets, so every module reads the
//! same value from the context it already has and a test can run the browser's behaviour
//! natively by installing it. What a platform shows is decided here too, in one list: each
//! control asks it whether to draw itself, and the one place a view is selected asks it whether
//! that view may be shown. So is how much a platform renders before it plays.

use eframe::egui;
use evil_project::{
    ControllerEvent, InstrumentSource, MixerAutomationEvent, MixerParameter, Project, Track,
};
use evil_render::{SoundCosts, SourceKind};
use evil_synth::SEND_COUNT;

use crate::workspace::View;

mod memory;
mod work;
mod zip;

use memory::RenderMemory;
use work::{
    RENDER_LIMIT_EVENTS, SongFacts, TEMPO_WORK_LIMIT, expanded_event_count, render_tempo_work,
};
pub(crate) use zip::{EstimateBroken, ZipEstimate, ZipJudgement, ZipLimits};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Platform {
    #[default]
    Desktop,
    Browser,
}

/// Something the desktop shows that a platform may leave out. A thing left out is not drawn, so
/// it is neither a Tab stop nor in the frame's tree, and nothing else leads to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// A view: its tab, and every button that opens it.
    View(View),
    /// The Notes view's Automation panel, its toggle, and the side panel's Automation button.
    Automation,
    /// The Mixer's bars that move while the song plays; the last render's levels are read without
    /// them.
    LiveLevelMeters,
    /// Import MIDI, in the Project menu and in the About window.
    ImportMidi,
    RecoverRhythmFromWav,
    RelinkMidi,
    /// Export MIDI, in the Project menu and in the export row.
    ExportMidi,
    /// Render WAV and Render section WAV, in the Project menu and in the export row.
    WavRenders,
    /// The track stems and the arrangement parts, wherever they are offered.
    StemsAndParts,
    /// The toolbar's Export toggle and the row it shows.
    ExportRow,
    /// Load files…, in the sound bar and in the sound library.
    LoadSoundFiles,
    /// Moving a window by its title bar, which is then a stop of its own.
    MovingWindows,
    /// Dragging the side panel's edge or the Automation panel's to resize it, each then a stop
    /// of its own.
    ResizingPanels,
}

/// What the browser build leaves out, each until the batch that gives it its own gate removes
/// its line: the views that have no keyboard model yet, the controls that need a file, a device,
/// a renderer or a measure a page does not give this build, and the stops only a pointer can drag.
const LEFT_OUT_OF_THE_BROWSER: [Shown; 6] = [
    Shown::LiveLevelMeters,
    Shown::View(View::Synth),
    Shown::View(View::Pads),
    Shown::RelinkMidi,
    Shown::MovingWindows,
    Shown::ResizingPanels,
];

impl Platform {
    /// The build this binary is. The only place the library asks the compiler which it is.
    pub const fn of_this_build() -> Self {
        if cfg!(target_arch = "wasm32") {
            Self::Browser
        } else {
            Self::Desktop
        }
    }

    /// Whether this platform shows `thing`.
    pub fn shows(self, thing: Shown) -> bool {
        !self.left_out().contains(&thing)
    }

    /// What this platform leaves out of what the desktop shows.
    pub fn left_out(self) -> &'static [Shown] {
        match self {
            Self::Desktop => &[],
            Self::Browser => &LEFT_OUT_OF_THE_BROWSER,
        }
    }

    /// Whether a preview of `project` that ends at `end_tick` — at the song's end, when none —
    /// and sends `request_bytes` besides its sound is more than this platform renders, its loaded
    /// sound files' tails read from `files`. The browser renders in a worker whose memory is
    /// bounded, so it renders what that memory is estimated to hold with room to spare, and no
    /// more work than the page lays out in a frame; the desktop renders on a thread of its own
    /// and renders anything. `work` is how the laid-out work is counted: rightly, but under a
    /// negative control of the gate's.
    pub fn renders_too_much(
        self,
        project: &Project,
        files: &dyn SoundFiles,
        end_tick: Option<u64>,
        request_bytes: usize,
        work: WorkBroken,
    ) -> bool {
        match self {
            Self::Desktop => false,
            Self::Browser => {
                let events = work.counted(|| expanded_event_count(project, end_tick, false));
                events > RENDER_LIMIT_EVENTS
                    || render_tempo_work(project, events) > TEMPO_WORK_LIMIT
                    || {
                        let song = Judged::of(project, SongFacts::of(project), files);
                        estimated_worker_mebibytes(
                            &song,
                            end_tick,
                            request_bytes,
                            work.charged(events),
                        ) > BROWSER_WORKER_MEBIBYTES
                    }
            }
        }
    }

    /// Whether a WAV of `project` from `start_tick` to `end_tick` — to where its sound ends, when
    /// none — that sends `request_bytes` is more than this platform renders: the render's work and
    /// estimate, and beside it the WAV's bytes, which the worker holds as well as the sound they
    /// encode.
    pub fn wav_renders_too_much(
        self,
        project: &Project,
        files: &dyn SoundFiles,
        start_tick: u64,
        end_tick: Option<u64>,
        request_bytes: usize,
        work: WorkBroken,
    ) -> bool {
        match self {
            Self::Desktop => false,
            Self::Browser => {
                let events = work.counted(|| expanded_event_count(project, end_tick, false));
                events > RENDER_LIMIT_EVENTS
                    || render_tempo_work(project, events) > TEMPO_WORK_LIMIT
                    || {
                        let song = Judged::of(project, SongFacts::of(project), files);
                        estimated_wav_mebibytes(
                            &song,
                            start_tick,
                            end_tick,
                            request_bytes,
                            work.charged(events),
                        ) > BROWSER_WORKER_MEBIBYTES
                    }
            }
        }
    }

    /// Whether an export of `project`'s Standard MIDI File that sends `request_bytes` is more
    /// than this platform makes: it lays out every track, muted ones too, and renders no sound,
    /// so its worker holds the request alone.
    pub fn exports_too_much(
        self,
        project: &Project,
        request_bytes: usize,
        work: WorkBroken,
    ) -> bool {
        match self {
            Self::Desktop => false,
            Self::Browser => {
                work.counted(|| expanded_event_count(project, None, true)) > RENDER_LIMIT_EVENTS
                    || request_mebibytes(request_bytes) > BROWSER_WORKER_MEBIBYTES
            }
        }
    }

    /// Whether the library's user sounds are remembered between visits: on the desktop each names
    /// a file on its disk; in the browser a loaded file lasts only for the visit.
    pub fn remembers_sounds(self) -> bool {
        self == Self::Desktop
    }

    /// Whether a section can be resampled into a patch: it becomes samples in the patch, and
    /// where renders run elsewhere the rendered sound never reaches the application.
    pub fn resamples(self) -> bool {
        !self.renders_elsewhere()
    }

    /// Whether a render runs elsewhere than on a thread of the application's own, from a request
    /// gathered for it: the browser's page has no thread to give, so its renders run in a worker.
    pub fn renders_elsewhere(self) -> bool {
        self == Self::Browser
    }

    /// Whether a document's files are chosen, read and written elsewhere than on a file system of
    /// the application's own: the browser's page holds them, and New, Open, Save and Save As go
    /// through the application's own questions and the files seam.
    pub fn keeps_files_elsewhere(self) -> bool {
        self == Self::Browser
    }

    /// Whether an unavailable control keeps its place in the Tab order. A desktop screen reader
    /// finds a disabled control by reviewing the window; a canvas in a page offers no review, so
    /// in the browser an unavailable control can still be reached, and says why.
    pub fn keeps_unavailable_controls_reachable(self) -> bool {
        self == Self::Browser
    }

    /// Whether an outcome waits for a second pass, so a front end that writes one string a frame
    /// says it with the controls as its action left them. A desktop screen reader is told the
    /// outcome and then each change as it comes, and nothing there is run twice.
    pub fn pairs_an_outcome_with_the_controls_it_changed(self) -> bool {
        self == Self::Browser
    }

    /// Whether what a control's value is said to be reaches a screen reader in words, "62
    /// percent", and not as a bare number.
    pub fn says_values_in_words(self) -> bool {
        self == Self::Browser
    }

    /// Whether the apostrophe is one of the keyboard's letters, its eighteenth and highest. A
    /// browser may keep the key for itself — Firefox opens Quick Find on it — and a page that
    /// swallowed it would take that from a person who wants it.
    pub fn plays_the_apostrophe(self) -> bool {
        self == Self::Desktop
    }

    /// Whether a text field that an Enter or an Escape ended keeps its place. On the desktop
    /// egui leaves nothing focused, as it always has; in the browser that would send the next
    /// Tab back to the page's first control, so the field stays what is current and Tab moves on
    /// from it.
    pub fn keeps_the_place_of_an_ended_edit(self) -> bool {
        self == Self::Browser
    }
}

/// Each way a negative control of the gate's breaks how the judges of a render, a WAV and an
/// export count the laid-out work, to see a row fail; none, outside the gate's bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkBroken {
    /// No laid-out work counted: neither bounded nor charged.
    pub uncounted: bool,
    /// The work bounded, but its term left out of the estimate.
    pub term_left_out: bool,
}

impl WorkBroken {
    /// The events `count` finds, or none where the work is not counted.
    fn counted(self, count: impl FnOnce() -> u64) -> u64 {
        if self.uncounted { 0 } else { count() }
    }

    /// The events the estimate charges of `events`.
    fn charged(self, events: u64) -> u64 {
        if self.term_left_out { 0 } else { events }
    }
}

/// The most the browser renders, in mebibytes of the worker's estimated memory: a quarter of the
/// four gibibytes a worker's wasm memory can reach, since the whole browser peaks near twice
/// what its worker holds, and the machine it runs on is someone's.
const BROWSER_WORKER_MEBIBYTES: f64 = 1024.0;

/// What a request's bytes cost the worker, times over: its text, its copy and what it parses to. A
/// given patch or kit is charged that for being posted and again for each instrument parsing it;
/// measured in both browsers, a kit and a sample-oscillator patch of 32 and 64 MiB each played at
/// the track-minutes' limit within this estimate, and at three times over a patch did not.
const REQUEST_TIMES_OVER: f64 = 4.5;

/// The sample rate the costs were measured at; a project at another rate makes more or less
/// sound a minute, in proportion.
const MEASURED_SAMPLE_RATE: f64 = 48_000.0;

fn uses_voice_controller_index(project: &Project, track: &Track) -> bool {
    project
        .instruments
        .get(track.instrument)
        .is_some_and(|instrument| matches!(instrument.source, InstrumentSource::Synth { .. }))
}

fn voice_controller_count(events: &[ControllerEvent], end_tick: Option<u64>) -> u64 {
    events
        .iter()
        .filter(|event| {
            end_tick.is_none_or(|end| event.tick < end)
                && evil_synth::controller_is_voice_automation(event.controller)
        })
        .count() as u64
}

/// Voice rendering keeps one wasm32 index per CC 1 or CC 11 event on the current track.
fn controller_index_mebibytes(events: u64) -> f64 {
    events as f64 * 4.0 / 1_048_576.0
}

/// Bound the index on each track without expanding parts. Only one track's index lives at a time.
/// A partial final repeat is charged as a whole repeat so a shared pattern is counted once.
fn largest_controller_index_events(song: &Judged, end_tick: Option<u64>) -> u64 {
    song.project
        .tracks
        .iter()
        .filter(|track| !track.muted && uses_voice_controller_index(song.project, track))
        .map(|track| {
            track.parts.iter().fold(
                voice_controller_count(&track.controllers, end_tick),
                |count, part| {
                    let Some(facts) = song.facts.of_part(part) else {
                        return count;
                    };
                    count.saturating_add(
                        facts
                            .voice_controllers
                            .saturating_mul(facts.repeats(part, end_tick)),
                    )
                },
            )
        })
        .max()
        .unwrap_or(0)
}

/// What a laid-out event costs the worker, in mebibytes: the events the layout holds and the
/// performance made of them. Five million expanded notes in a one-minute song, or overlapping
/// parts of a dense pattern, peaked at 386.7 MiB, where four million of either peaked at 194.5;
/// beside a twelve-minute song, three or four million raised its peak by 160. The same charge for
/// every event kind is conservative: controllers measured less.
const EXPANDED_EVENT_MEBIBYTES: f64 = 387.0 / 5_000_000.0;

/// What `events` laid-out events cost the worker, in mebibytes.
fn expanded_event_mebibytes(events: u64) -> f64 {
    events as f64 * EXPANDED_EVENT_MEBIBYTES
}

/// The sound files loaded where the platform keeps files elsewhere, as their inspections found
/// them: what the browser's judges know of a sound they cannot open.
pub trait SoundFiles {
    /// What the loaded file of `kind` that satisfies `reference` costs a render; none when no
    /// loaded file does, and the render that needs it is refused for that.
    fn sound_costs(&self, kind: SourceKind, reference: &str) -> Option<SoundCosts>;
}

/// No sound files loaded: a song of built-in sounds.
pub struct NoSoundFiles;

impl SoundFiles for NoSoundFiles {
    fn sound_costs(&self, _kind: SourceKind, _reference: &str) -> Option<SoundCosts> {
        None
    }
}

/// A sound that costs a render nothing past its notes, for a file not given.
pub(crate) const NO_COSTS: SoundCosts = SoundCosts {
    channels: 1,
    held_tail_seconds: 0.0,
    ring_seconds: 0.0,
    feeds_sends: [false; SEND_COUNT],
};

/// A project as the browser's judges read it: its patterns read once, and what each instrument's
/// tracks cost past their notes.
struct Judged<'a> {
    project: &'a Project,
    facts: SongFacts,
    channels: Vec<JudgedChannel>,
    send_tail: f64,
}

/// What an instrument's tracks cost a render, its tails in the estimate's minutes.
#[derive(Debug, Clone, Copy, Default)]
struct JudgedChannel {
    /// The channels its sound is held in.
    channels: u8,
    /// How far past its last note a track is held.
    held_tail: f64,
    /// How far past its last note a track is mixed, its delay and its inserts included.
    mixed_tail: f64,
    feeds_sends: [bool; SEND_COUNT],
    /// Whether its render keeps its voices to sound again, as a synth's does.
    keeps_voices: bool,
    /// The most the voices a track of it keeps come to.
    kept_voices: f64,
}

#[cfg(test)]
thread_local! {
    /// The sounds' costs the judges asked for, so a test can hold that an instrument no track
    /// plays is never asked.
    static COSTS_ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl<'a> Judged<'a> {
    /// Each instrument's tails are its sound's — a built-in sound's asked of the renderer's crate, a
    /// loaded file's as its inspection found it, none for a file not given — and its channel's
    /// inserts'. Only an instrument a track plays is asked: no track sounds the others.
    fn of(project: &'a Project, facts: SongFacts, files: &dyn SoundFiles) -> Self {
        let minutes = |seconds: f64| seconds_to_minutes(project, seconds);
        let mut played = vec![false; project.instruments.len()];
        for track in &project.tracks {
            if let Some(played) = played.get_mut(track.instrument) {
                *played = true;
            }
        }
        let channels = project
            .instruments
            .iter()
            .zip(played)
            .map(|(instrument, played)| {
                if !played {
                    return JudgedChannel::default();
                }
                let (kind, reference) = evil_render::instrument_reference(&instrument.source);
                #[cfg(test)]
                COSTS_ASKED.with(|asked| asked.set(asked.get() + 1));
                let sound = evil_render::built_in_sound_costs(kind, reference)
                    .or_else(|| files.sound_costs(kind, reference))
                    .unwrap_or(NO_COSTS);
                JudgedChannel {
                    channels: sound.channels,
                    held_tail: minutes(sound.held_tail_seconds),
                    mixed_tail: minutes(evil_render::channel_tail_seconds(
                        instrument,
                        sound.tail_seconds(),
                    )),
                    feeds_sends: std::array::from_fn(|send| {
                        sound.feeds_sends[send] || instrument.send_gains[send] > 0.0
                    }),
                    keeps_voices: kind == SourceKind::Patch,
                    kept_voices: 0.0,
                }
            })
            .collect();
        Self {
            project,
            facts,
            channels,
            send_tail: minutes(evil_render::send_tail_seconds(project)),
        }
    }

    /// What `track` costs its render: once any of its sends is automated, the mix holds every one.
    fn channel(&self, track: &Track) -> JudgedChannel {
        let channel = self
            .channels
            .get(track.instrument)
            .copied()
            .unwrap_or_default();
        let automated = automates_a_send(&track.mixer_automation)
            || track.parts.iter().any(|part| {
                self.facts
                    .of_part(part)
                    .is_some_and(|facts| facts.automates_a_send)
            });
        JudgedChannel {
            feeds_sends: channel.feeds_sends.map(|fed| fed || automated),
            kept_voices: if channel.keeps_voices {
                self.kept_voices_minutes(track, channel.held_tail)
            } else {
                0.0
            },
            ..channel
        }
    }

    /// The most the voices a render of `track` keeps come to, whichever they are: its longest
    /// notes', as many as are kept, at the song's slowest tempo and each with `held_tail`. A part
    /// repeats its pattern's notes, so its longest may be every one of them.
    fn kept_voices_minutes(&self, track: &Track, held_tail: f64) -> f64 {
        let in_parts = track
            .parts
            .iter()
            .filter_map(|part| Some(self.facts.of_part(part)?.longest_note_ticks))
            .filter(|ticks| *ticks > 0)
            .max();
        let repeated = in_parts
            .into_iter()
            .flat_map(|ticks| std::iter::repeat_n(ticks, evil_synth::KEPT_VOICES_LIMIT));
        let mut lengths: Vec<u64> = track
            .notes
            .iter()
            .map(|note| note.duration_ticks)
            .chain(repeated)
            .collect();
        if lengths.len() > evil_synth::KEPT_VOICES_LIMIT {
            lengths.select_nth_unstable_by_key(evil_synth::KEPT_VOICES_LIMIT, |ticks| {
                std::cmp::Reverse(*ticks)
            });
            lengths.truncate(evil_synth::KEPT_VOICES_LIMIT);
        }
        let slowest_bpm = self
            .project
            .tempo_changes
            .iter()
            .map(|change| change.bpm)
            .fold(self.project.tempo_bpm, f32::min);
        let seconds_a_tick =
            60.0 / f64::from(slowest_bpm) / f64::from(self.project.ticks_per_quarter);
        let ticks: f64 = lengths.iter().map(|ticks| *ticks as f64).sum();
        seconds_to_minutes(self.project, ticks * seconds_a_tick) + lengths.len() as f64 * held_tail
    }

    /// The memory of a render of `tracks`, each what it costs and the minutes from the song's
    /// start to where its notes end.
    fn memory(&self, tracks: impl Iterator<Item = (JudgedChannel, f64)>) -> RenderMemory {
        let mut memory = RenderMemory::default();
        memory.ring_minutes = self.send_tail;
        let mut sends = [false; SEND_COUNT];
        for (channel, minutes) in tracks {
            memory.sound(
                channel.channels,
                minutes + channel.held_tail,
                minutes + channel.mixed_tail,
                channel.kept_voices,
            );
            for (send, fed) in sends.iter_mut().zip(channel.feeds_sends) {
                *send |= fed;
            }
        }
        memory.sends = sends.into_iter().filter(|fed| *fed).count();
        memory
    }

    /// What each unmuted track of events and no notes before `end_tick` costs: it is mixed as the
    /// others are, metered to the mix's end, and what its effects ring is sent.
    fn silent_tracks_mixed(&self, end_tick: u64) -> impl Iterator<Item = JudgedChannel> + '_ {
        self.project
            .tracks
            .iter()
            .filter(move |track| {
                !track.muted
                    && last_sounding_tick(&self.facts, track, end_tick).is_none()
                    && (work::direct_event_count(track, Some(end_tick)) > 0
                        || track.parts.iter().any(|part| {
                            part.start_tick < end_tick
                                && self
                                    .facts
                                    .of_part(part)
                                    .is_some_and(|facts| facts.events > 0)
                        }))
            })
            .map(|track| {
                let channel = self.channel(track);
                let ring = channel.mixed_tail - channel.held_tail;
                JudgedChannel {
                    held_tail: 0.0,
                    mixed_tail: ring,
                    feeds_sends: channel.feeds_sends.map(|fed| fed && ring > 0.0),
                    kept_voices: 0.0,
                    ..channel
                }
            })
    }

    /// The memory of a render up to `end_tick`, to where its sound ends when none: its silence
    /// past the longest track is the mix's alone.
    fn memory_to(&self, end_tick: Option<u64>) -> RenderMemory {
        let range_end = end_tick.unwrap_or_else(|| self.end_tick());
        let mut tracks: Vec<_> = sounding_tracks(self.project, &self.facts, range_end)
            .map(|(track, tick)| (self.channel(track), minutes_to(self.project, tick)))
            .collect();
        // With nothing sounding there is no mix, and the render is refused.
        if !tracks.is_empty() {
            // A whole song is laid out with nothing cut from it, an event on its last tick kept.
            tracks.extend(
                self.silent_tracks_mixed(end_tick.unwrap_or(u64::MAX))
                    .map(|channel| (channel, 0.0)),
            );
        }
        let mut memory = self.memory(tracks.into_iter());
        memory.range_minutes = end_tick.map_or(0.0, |end_tick| minutes_to(self.project, end_tick));
        memory
    }

    /// Where the song ends when a range gives no end.
    fn end_tick(&self) -> u64 {
        self.facts.end_tick(self.project)
    }
}

/// The estimate of a render up to `end_tick` that lays out `events` and sends `request_bytes`
/// besides its sound, in mebibytes of the worker's memory.
fn estimated_worker_mebibytes(
    song: &Judged,
    end_tick: Option<u64>,
    request_bytes: usize,
    events: u64,
) -> f64 {
    song.memory_to(end_tick).mebibytes()
        + estimated_mebibytes_beside_the_sound(song, end_tick, request_bytes, events)
}

/// What a render costs the worker besides its sound.
fn estimated_mebibytes_beside_the_sound(
    song: &Judged,
    end_tick: Option<u64>,
    request_bytes: usize,
    events: u64,
) -> f64 {
    request_mebibytes(request_bytes)
        + controller_index_mebibytes(largest_controller_index_events(song, end_tick))
        + expanded_event_mebibytes(events)
}

/// What a request's bytes cost the worker, in mebibytes.
fn request_mebibytes(request_bytes: usize) -> f64 {
    REQUEST_TIMES_OVER * request_bytes as f64 / 1_048_576.0
}

/// The estimate of a WAV from `start_tick` to `end_tick`: the render's, and the bytes of the range
/// it keeps, which is to the longest track's sound, its tail included, when no end is given.
fn estimated_wav_mebibytes(
    song: &Judged,
    start_tick: u64,
    end_tick: Option<u64>,
    request_bytes: usize,
    events: u64,
) -> f64 {
    let mut memory = song.memory_to(end_tick);
    let end = end_tick.map_or(memory.sound_minutes(), |_| memory.range_minutes);
    memory.wav_minutes = (end - minutes_to(song.project, start_tick)).max(0.0);
    memory.mebibytes() + estimated_mebibytes_beside_the_sound(song, end_tick, request_bytes, events)
}

/// What the browser's rule counted while it rendered on the page's own thread: for each track
/// that sounds before `end_tick`, the minutes from the song's start to the range's end, or to
/// where its sound ends when a note that starts before the end runs past it — the renderer
/// always works from the start, whatever range it hands back, and a note that starts before the
/// end is made whole — scaled by the sample rate. Read from the project's timing, without
/// expanding the song into a performance, which is most of what a render costs. A project whose
/// timing is invalid counts nothing: the render refuses it and says why. The estimate measures
/// each track to its own sound's end instead, so a short track beside a long one is not charged
/// for the long one's length; this is kept beside it with its cases, which the estimate's
/// measure differs from only where a track falls silent before the range ends.
#[cfg(test)]
fn track_minutes(project: &Project, end_tick: Option<u64>) -> f64 {
    let facts = SongFacts::of(project);
    let end_tick = end_tick.unwrap_or_else(|| facts.end_tick(project));
    sounding_tracks(project, &facts, end_tick)
        .map(|(_, tick)| minutes_to(project, tick.max(end_tick)))
        .sum()
}

/// Whether `events` automate a send.
fn automates_a_send(events: &[MixerAutomationEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event.parameter, MixerParameter::SendGain { .. }))
}

/// Each unmuted track that sounds before `end_tick`, and where its notes end.
fn sounding_tracks<'a>(
    project: &'a Project,
    facts: &'a SongFacts,
    end_tick: u64,
) -> impl Iterator<Item = (&'a Track, u64)> + 'a {
    project
        .tracks
        .iter()
        .filter(|track| !track.muted)
        .filter_map(move |track| Some((track, last_sounding_tick(facts, track, end_tick)?)))
}

/// The minutes from the song's start to `tick`, scaled by the sample rate; none when the
/// project's timing is invalid, which its render refuses and says why.
fn minutes_to(project: &Project, tick: u64) -> f64 {
    project.timing().map_or(0.0, |timing| {
        seconds_to_minutes(project, timing.seconds_at(tick))
    })
}

/// `seconds` of `project`'s sound in the estimate's minutes, scaled by its sample rate.
fn seconds_to_minutes(project: &Project, seconds: f64) -> f64 {
    seconds * f64::from(project.sample_rate) / MEASURED_SAMPLE_RATE / 60.0
}

/// Where the notes of a track played up to `end_tick` end, or `None` when nothing of it starts
/// before then: where its last note that starts before `end_tick` ends, which may be past it.
fn last_sounding_tick(facts: &SongFacts, track: &Track, end_tick: u64) -> Option<u64> {
    let own_notes = track
        .notes
        .iter()
        .filter(|note| note.start_tick < end_tick)
        .map(|note| note.start_tick.saturating_add(note.duration_ticks));
    let part_notes = track
        .parts
        .iter()
        .filter(|part| part.start_tick < end_tick)
        .filter_map(|part| facts.of_part(part)?.last_note_end(part, end_tick));
    own_notes.chain(part_notes).max()
}

fn memory_id() -> egui::Id {
    egui::Id::unique("platform")
}

fn shown_memory_id() -> egui::Id {
    egui::Id::unique("platform-shown")
}

/// Records which build this is, for every later frame of this context.
pub fn install(context: &egui::Context, platform: Platform) {
    context.data_mut(|data| data.insert_temp(memory_id(), platform));
}

/// The build recorded for this context; the desktop's when none was.
pub fn of(context: &egui::Context) -> Platform {
    context.data(|data| data.get_temp(memory_id()).unwrap_or_default())
}

/// Has this context show what `platform` shows while it goes on behaving as the build it is: how
/// a gate shows that its walk would find a control the browser leaves out, were it drawn.
#[cfg(feature = "gate")]
pub fn install_shown(context: &egui::Context, platform: Platform) {
    context.data_mut(|data| data.insert_temp(shown_memory_id(), platform));
}

/// Whether this context draws `thing`.
pub fn shows(context: &egui::Context, thing: Shown) -> bool {
    let shown_as = context.data(|data| data.get_temp(shown_memory_id()));
    shown_as.unwrap_or_else(|| of(context)).shows(thing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use evil_project::{Instrument, Note, Part, Pattern};

    /// The render's estimate of `project` as the browser judges it, its sounds all built in.
    fn render_estimate(project: &Project, end_tick: Option<u64>, request_bytes: usize) -> f64 {
        let events = expanded_event_count(project, end_tick, false);
        let song = Judged::of(project, SongFacts::of(project), &NoSoundFiles);
        estimated_worker_mebibytes(&song, end_tick, request_bytes, events)
    }

    /// The WAV's estimate of `project` as the browser judges it, its sounds all built in.
    fn wav_estimate(
        project: &Project,
        start_tick: u64,
        end_tick: Option<u64>,
        request_bytes: usize,
    ) -> f64 {
        let events = expanded_event_count(project, end_tick, false);
        let song = Judged::of(project, SongFacts::of(project), &NoSoundFiles);
        estimated_wav_mebibytes(&song, start_tick, end_tick, request_bytes, events)
    }

    /// The built-in lead's tail in `project`'s estimate's minutes: what each of its tracks is
    /// charged past its last note.
    fn lead_tail(project: &Project) -> f64 {
        let seconds = evil_render::built_in_tail_seconds(SourceKind::Patch, "lead").unwrap();
        seconds_to_minutes(project, seconds)
    }

    /// What the events a render of `project` to `end_tick` lays out are charged.
    fn events_charged(project: &Project, end_tick: Option<u64>) -> f64 {
        expanded_event_mebibytes(expanded_event_count(project, end_tick, false))
    }

    fn repository() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn fixture(name: &str) -> Project {
        Project::load(repository().join(format!("coordination/web/probes/fixtures/{name}.evil")))
            .unwrap()
    }

    /// Two tracks of one-beat notes at 120 beats a minute, so each beat is half a second.
    fn two_tracks_of(beats: u64) -> Project {
        let mut project = Project::new("Lines");
        project.sample_rate = 48_000;
        for name in ["One", "Two"] {
            let instrument = project
                .add_instrument(Instrument::synth(name, "lead"))
                .unwrap();
            project
                .add_track(Track {
                    name: name.to_owned(),
                    instrument,
                    notes: (0..beats)
                        .map(|beat| Note {
                            pitch: 60,
                            velocity: 100,
                            start_tick: beat * 480,
                            duration_ticks: 480,
                        })
                        .collect(),
                    ..Track::default()
                })
                .unwrap();
        }
        project
    }

    #[test]
    fn the_bach_invention_is_three_and_three_eighths_track_minutes() {
        let minutes = track_minutes(&fixture("bach"), None);
        assert!((minutes - 3.375).abs() < 1e-9, "{minutes}");
        assert!(!Platform::Browser.renders_too_much(
            &fixture("bach"),
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
    }

    #[test]
    fn preview_and_wav_pay_for_the_largest_sounding_tracks_controller_index() {
        let mut project = two_tracks_of(1);
        let end_tick = Some(1_440);
        let plain_preview = render_estimate(&project, end_tick, 0);
        let plain_wav = wav_estimate(&project, 0, end_tick, 0);
        let plain_events = expanded_event_count(&project, end_tick, false);

        let controller = ControllerEvent {
            tick: 0,
            controller: 1,
            value: 64,
        };
        let pattern = project
            .add_pattern(Pattern {
                length_ticks: 480,
                controllers: vec![
                    controller,
                    ControllerEvent {
                        controller: 11,
                        ..controller
                    },
                    ControllerEvent {
                        controller: 7,
                        ..controller
                    },
                ],
                ..Pattern::default()
            })
            .unwrap();
        project.tracks[0].controllers.extend([
            controller,
            ControllerEvent {
                tick: 1_440,
                ..controller
            },
        ]);
        project.tracks[0].parts.push(Part {
            pattern,
            start_tick: 0,
            length_ticks: 1_920,
        });
        project.tracks[0].parts.push(Part {
            pattern,
            start_tick: 1_440,
            length_ticks: 48_000,
        });
        project.tracks[1].controllers = vec![controller; 2];
        let muted = Track {
            name: "Muted".into(),
            instrument: project.tracks[0].instrument,
            muted: true,
            controllers: vec![controller; 20],
            ..Track::default()
        };
        project.add_track(muted).unwrap();

        let index_mebibytes = 7.0 * 4.0 / 1_048_576.0;
        let event_mebibytes = (expanded_event_count(&project, end_tick, false) - plain_events)
            as f64
            * EXPANDED_EVENT_MEBIBYTES;
        let preview = render_estimate(&project, end_tick, 0);
        let wav = wav_estimate(&project, 0, end_tick, 0);
        assert!((preview - plain_preview - index_mebibytes - event_mebibytes).abs() < 1e-9);
        assert!((wav - plain_wav - index_mebibytes - event_mebibytes).abs() < 1e-9);
    }

    /// The bytes of the request a fixture's render sends: its text, as Play writes it.
    fn request_bytes(project: &Project) -> usize {
        serde_json::to_string(project).unwrap().len()
    }

    #[test]
    fn the_fixtures_at_the_limit_play_and_the_one_a_bar_longer_does_not() {
        for name in [
            "bach-at-the-limit",
            "chords-at-the-limit",
            "one-track-at-the-limit",
        ] {
            let project = fixture(name);
            let bytes = request_bytes(&project);
            let estimate = render_estimate(&project, None, bytes);
            assert!(
                estimate <= BROWSER_WORKER_MEBIBYTES && estimate > BROWSER_WORKER_MEBIBYTES - 15.0,
                "{name}: {estimate}"
            );
            assert!(
                !Platform::Browser.renders_too_much(
                    &project,
                    &NoSoundFiles,
                    None,
                    bytes,
                    Default::default()
                ),
                "{name}"
            );
        }
        let longer = fixture("chords-over-the-limit");
        let bytes = request_bytes(&longer);
        assert!(Platform::Browser.renders_too_much(
            &longer,
            &NoSoundFiles,
            None,
            bytes,
            Default::default()
        ));
        let bar = longer.bar_ticks();
        assert!(!Platform::Browser.renders_too_much(
            &longer,
            &NoSoundFiles,
            Some(2 * bar),
            bytes,
            Default::default()
        ));
        assert!(!Platform::Desktop.renders_too_much(
            &longer,
            &NoSoundFiles,
            None,
            bytes,
            Default::default()
        ));
    }

    #[test]
    fn the_estimate_now_admits_a_fixture_the_track_minute_rule_refused() {
        let project = fixture("one-track-at-the-limit");
        assert!(track_minutes(&project, None) > 16.0);
        assert!(!Platform::Browser.renders_too_much(
            &project,
            &NoSoundFiles,
            None,
            request_bytes(&project),
            Default::default()
        ));
    }

    #[test]
    fn a_wav_of_sound_costs_what_its_render_does_and_one_of_silence_its_bytes_besides() {
        // The bytes go where the mixed track was.
        let project = one_track_of(4, 48_000);
        assert_eq!(
            wav_estimate(&project, 0, None, 0),
            render_estimate(&project, None, 0)
        );
        // Of ten minutes, all but the first silent, they outgrow that by what is kept.
        let project = one_track_of(1, 48_000);
        let ten_minutes = Some(10 * 120 * 480);
        let render = render_estimate(&project, ten_minutes, 0);
        let mixed = 2.0 * (1.0 + lead_tail(&project));
        let whole = wav_estimate(&project, 0, ten_minutes, 0) - render;
        assert!((whole - 12.0 * (10.0 - mixed)).abs() < 1e-6, "{whole}");
        let section = wav_estimate(&project, 2 * 120 * 480, ten_minutes, 0) - render;
        assert!((section - 12.0 * (8.0 - mixed)).abs() < 1e-6, "{section}");
    }

    #[test]
    fn a_wav_of_a_fixture_play_admits_is_admitted_and_the_desktop_refuses_none() {
        for name in ["bach-at-the-limit", "one-track-at-the-limit"] {
            let project = fixture(name);
            assert!(
                !Platform::Browser.wav_renders_too_much(
                    &project,
                    &NoSoundFiles,
                    0,
                    None,
                    request_bytes(&project),
                    Default::default()
                ),
                "{name}"
            );
        }
        let longer = fixture("chords-over-the-limit");
        for (platform, refused) in [(Platform::Browser, true), (Platform::Desktop, false)] {
            assert_eq!(
                platform.wav_renders_too_much(
                    &longer,
                    &NoSoundFiles,
                    0,
                    None,
                    request_bytes(&longer),
                    Default::default()
                ),
                refused
            );
        }
    }

    /// The end bar of the longest section of `quiet-for-a-section` a WAV admits: the gate's rows
    /// set it, and the next bar's, as web-app-made-files-rows.mjs's `QUIET_SECTION_END_BAR` does.
    const QUIET_SECTION_END_BAR: u64 = 851;

    #[test]
    fn the_quiet_section_is_as_long_as_a_wav_admits_and_a_bar_more_is_refused() {
        let quiet = fixture("quiet-for-a-section");
        let bytes = request_bytes(&quiet);
        let bar = quiet.bar_ticks();
        // The range as the transport makes it of its two boxes and Repeat section.
        let section = |end_bar: u64| {
            let mut transport = crate::transport::Transport::new(bar);
            transport.set_bars(1, end_bar, bar);
            transport.repeat = true;
            transport.range()
        };
        let (start, admitted) = section(QUIET_SECTION_END_BAR);
        assert!(!Platform::Browser.wav_renders_too_much(
            &quiet,
            &NoSoundFiles,
            start,
            admitted,
            bytes,
            Default::default()
        ));
        let estimate = wav_estimate(&quiet, start, admitted, bytes);
        assert!(estimate > BROWSER_WORKER_MEBIBYTES - 35.0, "{estimate}");
        let (start, longer) = section(QUIET_SECTION_END_BAR + 1);
        assert!(Platform::Browser.wav_renders_too_much(
            &quiet,
            &NoSoundFiles,
            start,
            longer,
            0,
            Default::default()
        ));
        assert!(!Platform::Browser.renders_too_much(
            &quiet,
            &NoSoundFiles,
            longer,
            bytes,
            Default::default()
        ));
    }

    /// What the voices a lead track of 128 half-second notes or more keeps are charged.
    fn lead_voices(project: &Project) -> f64 {
        12.0 * 128.0 * (seconds_to_minutes(project, 0.5) + lead_tail(project))
    }

    /// One track of a note a beat at 120 beats a minute, `minutes` long, at `sample_rate`.
    fn one_track_of(minutes: u64, sample_rate: u32) -> Project {
        let mut project = two_tracks_of(minutes * 120);
        project.tracks.truncate(1);
        project.sample_rate = sample_rate;
        project
    }

    #[test]
    fn a_track_is_charged_its_sound_the_mix_and_its_own_mixing() {
        let project = one_track_of(12, 48_000);
        let minutes = 12.0 + lead_tail(&project);
        // One channel held, two mixed, two of the mix, and the track's meter; its voices; and the
        // worker's own two mebibytes.
        let charged = (5.0 + 2.0 / 64.0) * 12.0 * minutes
            + lead_voices(&project)
            + 2.0
            + events_charged(&project, None);
        let estimate = render_estimate(&project, None, 0);
        assert!((estimate - charged).abs() < 1e-6, "{estimate}");
    }

    #[test]
    fn a_send_is_charged_when_a_sounding_track_feeds_it_or_automates_one() {
        let mut project = one_track_of(6, 48_000);
        let minutes = 6.0 + lead_tail(&project);
        let plain = render_estimate(&project, None, 0);
        let send = 24.0 * minutes;
        project.instruments[0].send_gains = [0.0, 0.5];
        let one = render_estimate(&project, None, 0);
        assert!((one - plain - send).abs() < 1e-6, "{one}");
        // Automating either has the mix hold both.
        project.instruments[0].send_gains = [0.0; SEND_COUNT];
        let automation = MixerAutomationEvent {
            tick: 0,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.5,
        };
        project.tracks[0].mixer_automation = vec![automation];
        let automated = render_estimate(&project, None, 0) - expanded_event_mebibytes(1);
        assert!((automated - plain - 2.0 * send).abs() < 1e-6, "{automated}");
        project.tracks[0].mixer_automation.clear();
        let pattern = project
            .add_pattern(Pattern {
                length_ticks: 480,
                mixer_automation: vec![automation],
                ..Pattern::default()
            })
            .unwrap();
        project.tracks[0].parts.push(Part {
            pattern,
            start_tick: 0,
            length_ticks: 480,
        });
        let in_a_part = render_estimate(&project, None, 0) - expanded_event_mebibytes(1);
        assert!((in_a_part - plain - 2.0 * send).abs() < 1e-6, "{in_a_part}");
        // A muted track feeds none.
        project.tracks[0].muted = true;
        assert_eq!(render_estimate(&project, None, 0), 2.0);
    }

    #[test]
    fn a_track_of_events_and_no_notes_is_charged_its_meter_and_its_effects_sends() {
        let mut project = one_track_of(6, 48_000);
        let minutes = 6.0 + lead_tail(&project);
        let plain = render_estimate(&project, None, 0);
        let instrument = project
            .add_instrument(Instrument::synth("Silent", "lead"))
            .unwrap();
        project.instruments[instrument].send_gains = [0.5, 0.0];
        project
            .add_track(Track {
                name: "Silent".to_owned(),
                instrument,
                controllers: vec![ControllerEvent {
                    tick: 0,
                    controller: 1,
                    value: 64,
                }],
                ..Track::default()
            })
            .unwrap();
        // An event, and its place in the voices' controllers.
        let laid_out = expanded_event_mebibytes(1) + 4.0 / 1_048_576.0;
        let meter = 12.0 * 2.0 / 64.0 * minutes;
        let silent = render_estimate(&project, None, 0) - laid_out;
        assert!((silent - plain - meter).abs() < 1e-3, "{silent} {plain}");
        // Its insert rings, and what rings is sent: a send as long as the mix.
        project.instruments[instrument].inserts =
            vec![evil_synth::InsertEffect::Delay(evil_synth::Delay::default())];
        let ringing = render_estimate(&project, None, 0) - laid_out;
        let send = 24.0 * minutes;
        assert!((ringing - silent - send).abs() < 1e-3, "{ringing} {silent}");
        // Its one event on the song's last tick is kept by the whole song, and cut by a range.
        let last_tick = 6 * 120 * 480;
        project.tracks[1].controllers[0].tick = last_tick;
        let at_the_end = render_estimate(&project, None, 0) - laid_out;
        assert!((at_the_end - ringing).abs() < 1e-3, "{at_the_end}");
        let cut = render_estimate(&project, Some(last_tick), 0);
        assert!((cut - plain).abs() < 1e-3, "{cut} {plain}");
        project.tracks[1].muted = true;
        assert_eq!(render_estimate(&project, None, 0), plain);
    }

    #[test]
    fn a_loaded_sound_is_charged_its_channels_its_sends_and_its_ring_once() {
        let project = short_notes_on_a_loaded_patch(100, false);
        let estimate = |costs| render_estimate_with(&project, &Loaded(costs));
        let held = SoundCosts {
            held_tail_seconds: 59.0,
            ..NO_COSTS
        };
        let plain = estimate(held);
        // A minute held by each of a hundred tracks, and in stereo a minute more of each: the
        // one voice a track keeps leaves over no more than a buffer either way.
        let stereo = estimate(SoundCosts {
            channels: 2,
            ..held
        });
        assert!((stereo - plain - 12.0 * 100.0).abs() < 1e-6, "{stereo}");
        // A ring of a minute is mixed one track at a time: the tracks hold none of it.
        let ringing = estimate(SoundCosts {
            ring_seconds: 60.0,
            ..held
        });
        let ring_held = estimate(SoundCosts {
            held_tail_seconds: 119.0,
            ..NO_COSTS
        });
        assert!(ringing - plain < 100.0, "{ringing} beside {plain}");
        assert!(ring_held - plain > 1_200.0, "{ring_held} beside {plain}");
        let fed = estimate(SoundCosts {
            feeds_sends: [true; SEND_COUNT],
            ring_seconds: 240.0,
            ..held
        });
        let unfed = estimate(SoundCosts {
            ring_seconds: 240.0,
            ..held
        });
        assert!((fed - unfed - 48.0 * 5.0).abs() < 1e-6, "{fed} {unfed}");
    }

    #[test]
    fn a_songs_sound_scales_with_its_rate_and_its_event_memory_does_not() {
        let project = one_track_of(12, 48_000);
        let unscaled = 2.0 + events_charged(&project, None);
        let at_48 = render_estimate(&project, None, 0) - unscaled;
        for rate in [44_100, 96_000, 192_000] {
            let estimate = render_estimate(&one_track_of(12, rate), None, 0);
            let expected = at_48 * f64::from(rate) / 48_000.0 + unscaled;
            assert!(
                (estimate - expected).abs() < 1e-6,
                "{rate}: {estimate}, not {expected}"
            );
        }
    }

    #[test]
    fn a_long_pad_with_ten_short_parts_is_charged_for_each_track_s_own_minutes() {
        let project = fixture("pad-and-ten-parts");
        let estimate = render_estimate(&project, None, request_bytes(&project));
        assert!(estimate <= BROWSER_WORKER_MEBIBYTES, "{estimate}");
        // Each track charged for the longest, as the rule before it counted them, is eleven
        // times the pad.
        let charged_the_longest = 12.0 * track_minutes(&project, None);
        assert!(
            charged_the_longest > 11.0 * 12.0 * 11.9,
            "{charged_the_longest}"
        );
        assert!(
            charged_the_longest > BROWSER_WORKER_MEBIBYTES,
            "{charged_the_longest}"
        );
    }

    #[test]
    fn a_range_whose_end_is_far_past_the_last_sound_is_charged_for_its_silence() {
        let project = one_track_of(4, 48_000);
        let to_its_end = render_estimate(&project, None, 0);
        let ten_minutes = Some(10 * 120 * 480);
        let past_it = render_estimate(&project, ten_minutes, 0);
        // The silence runs from where the track's tail ends.
        assert!(
            (past_it - to_its_end - (6.0 - lead_tail(&project)) * 24.0).abs() < 1e-6,
            "{past_it}"
        );
        // A range in which nothing sounds is charged for its silence alone.
        let mut silent = project.clone();
        silent.tracks[0].muted = true;
        let silence = render_estimate(&silent, ten_minutes, 0);
        assert!((silence - 10.0 * 24.0 - 2.0).abs() < 1e-6, "{silence}");
        assert!(Platform::Browser.renders_too_much(
            &silent,
            &NoSoundFiles,
            Some(43 * 120 * 480),
            0,
            Default::default()
        ));
    }

    /// One track of `beats` half-beat hits on `instrument`, at 120 beats a minute: what the kits'
    /// measurement played.
    fn hits_of(beats: u64, instrument: Instrument) -> Project {
        let mut project = Project::new("Hits");
        project.sample_rate = 48_000;
        let instrument = project.add_instrument(instrument).unwrap();
        project
            .add_track(Track {
                name: "Hits".to_owned(),
                instrument,
                notes: (0..beats)
                    .map(|beat| Note {
                        pitch: 36,
                        velocity: 110,
                        start_tick: beat * 480,
                        duration_ticks: 240,
                    })
                    .collect(),
                ..Track::default()
            })
            .unwrap();
        project
    }

    #[test]
    fn a_kit_s_track_is_charged_a_channel_more_than_a_synth_s() {
        let beats = 12 * 120;
        let kit = hits_of(beats, Instrument::drum_kit("Kit", "maxwell"));
        let synth = hits_of(beats, Instrument::synth("Lead", "lead"));
        let sounding = (beats as f64 - 0.5) / 120.0;
        // Each track is charged to its own tail's end.
        let kit_tail = seconds_to_minutes(
            &kit,
            evil_render::built_in_tail_seconds(SourceKind::Kit, "maxwell").unwrap(),
        );
        let meter = 2.0 / 64.0;
        let charged = render_estimate(&kit, None, 0) - render_estimate(&synth, None, 0);
        let expected = 12.0
            * ((6.0 + meter) * (sounding + kit_tail)
                - (5.0 + meter) * (sounding + lead_tail(&synth)))
            - 12.0 * 128.0 * (0.25 / 60.0 + lead_tail(&synth));
        assert!((charged - expected).abs() < 1e-6, "{charged} {expected}");
        // A muted kit costs nothing but the worker.
        let mut muted = hits_of(120, Instrument::drum_kit("Kit", "maxwell"));
        muted.tracks[0].muted = true;
        assert_eq!(render_estimate(&muted, None, 0), 2.0);
    }

    #[test]
    fn the_request_s_bytes_are_counted_four_and_a_half_times_over() {
        let project = one_track_of(1, 48_000);
        let without = render_estimate(&project, None, 0);
        let with = render_estimate(&project, None, 100 * 1_048_576);
        assert!((with - without - 450.0).abs() < 1e-6, "{with}");
        assert!(Platform::Browser.renders_too_much(
            &project,
            &NoSoundFiles,
            None,
            400 * 1_048_576,
            Default::default()
        ));
        assert!(!Platform::Browser.renders_too_much(
            &project,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
    }

    #[test]
    fn an_export_is_judged_by_its_request_alone_and_only_in_the_browser() {
        let mebibyte = 1_048_576;
        let project = Project::new("Export");
        assert!(!Platform::Browser.exports_too_much(&project, 227 * mebibyte, Default::default()));
        assert!(Platform::Browser.exports_too_much(&project, 228 * mebibyte, Default::default()));
        assert!(!Platform::Desktop.exports_too_much(&project, usize::MAX, Default::default()));
    }

    #[test]
    fn a_range_counts_from_the_song_start_to_its_end() {
        let project = two_tracks_of(120);
        assert!((track_minutes(&project, None) - 2.0).abs() < 1e-9);
        assert!((track_minutes(&project, Some(30 * 480)) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_muted_track_and_one_with_nothing_before_the_end_make_no_sound() {
        let mut project = two_tracks_of(120);
        project.tracks[0].muted = true;
        assert!((track_minutes(&project, None) - 1.0).abs() < 1e-9);
        project.tracks[0].muted = false;
        for note in &mut project.tracks[1].notes {
            note.start_tick += 60 * 480;
        }
        assert!((track_minutes(&project, Some(30 * 480)) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn a_note_that_outlasts_the_range_counts_to_its_own_end() {
        let mut project = two_tracks_of(120);
        project.tracks[0].notes[0].duration_ticks = 240 * 480;
        let two_bars = Some(8 * 480);
        let expected = (120.0 + 4.0) / 60.0;
        assert!((track_minutes(&project, two_bars) - expected).abs() < 1e-9);
    }

    #[test]
    fn a_pattern_note_that_outlasts_the_range_counts_to_its_own_end() {
        let mut project = two_tracks_of(0);
        let pattern = project
            .add_pattern(Pattern {
                name: "Drone".to_owned(),
                length_ticks: 1_920,
                notes: vec![Note {
                    pitch: 60,
                    velocity: 100,
                    start_tick: 480,
                    duration_ticks: 120 * 480,
                }],
                ..Pattern::default()
            })
            .unwrap();
        let part = Part {
            pattern,
            start_tick: 0,
            length_ticks: 16 * 1_920,
        };
        project.add_part(0, part).unwrap();
        // Played to the end of bar two, the drone last starts at beat 6 and ends 120 beats on.
        let expected = (5.0 + 120.0) * 0.5 / 60.0;
        assert!((track_minutes(&project, Some(2 * 1_920)) - expected).abs() < 1e-9);
    }

    #[test]
    fn a_part_counts_its_track_and_a_higher_rate_counts_in_proportion() {
        let mut project = two_tracks_of(0);
        let pattern = project
            .add_pattern(Pattern {
                name: "Riff".to_owned(),
                length_ticks: 1_920,
                notes: vec![Note::default()],
                ..Pattern::default()
            })
            .unwrap();
        project
            .add_part(
                0,
                Part {
                    pattern,
                    start_tick: 0,
                    length_ticks: 120 * 480,
                },
            )
            .unwrap();
        assert!((track_minutes(&project, None) - 1.0).abs() < 1e-9);
        project.sample_rate = 96_000;
        assert!((track_minutes(&project, None) - 2.0).abs() < 1e-9);
    }

    /// A loaded sound's costs as its inspection finds them, for every reference.
    struct Loaded(SoundCosts);

    impl SoundFiles for Loaded {
        fn sound_costs(&self, _kind: SourceKind, _reference: &str) -> Option<SoundCosts> {
            Some(self.0)
        }
    }

    /// The lead with a release of `release_seconds`, as the measurement's loaded patches were.
    fn long_release(release_seconds: f32) -> Loaded {
        let mut patch = evil_synth::preset("lead").unwrap();
        patch.envelope.release_seconds = release_seconds;
        Loaded(SoundCosts::of_patch(&patch))
    }

    /// `tracks` tracks of one one-second note on a loaded patch, then, with `kept`, a track of
    /// 128 eighth notes of distinct pitch and velocity on it, rendered last.
    fn short_notes_on_a_loaded_patch(tracks: usize, kept: bool) -> Project {
        let mut project = Project::new("Tails");
        project.sample_rate = 48_000;
        let instrument = project
            .add_instrument(Instrument::synth("Long", "long.json"))
            .unwrap();
        for index in 0..tracks {
            project
                .add_track(Track {
                    name: format!("T{index}"),
                    instrument,
                    notes: vec![Note {
                        pitch: 60,
                        velocity: 100,
                        start_tick: 0,
                        duration_ticks: 960,
                    }],
                    ..Track::default()
                })
                .unwrap();
        }
        if kept {
            project.add_track(kept_voices(instrument)).unwrap();
        }
        project
    }

    /// 128 eighth notes of distinct pitch and velocity on `instrument`: a track that fills the
    /// kept voices.
    fn kept_voices(instrument: usize) -> Track {
        Track {
            name: "Kept".to_owned(),
            instrument,
            notes: (0..128_u8)
                .map(|index| Note {
                    pitch: 20 + index % 100,
                    velocity: 1 + index % 127,
                    start_tick: u64::from(index) * 120,
                    duration_ticks: 120,
                })
                .collect(),
            ..Track::default()
        }
    }

    fn render_estimate_with(project: &Project, files: &dyn SoundFiles) -> f64 {
        let events = expanded_event_count(project, None, false);
        let song = Judged::of(project, SongFacts::of(project), files);
        estimated_worker_mebibytes(&song, None, request_bytes(project), events)
    }

    #[test]
    fn a_loaded_sound_s_tail_is_charged_on_every_track_at_or_over_every_render_measured() {
        let tail = long_release(50.0);
        // Tracks of a one-second note on a 50-second release, and the worker's peak measured.
        for (tracks, kept, measured) in [
            (1, false, 48.4),
            (73, false, 741.9),
            (85, false, 857.2),
            (80, true, 889.3),
        ] {
            let project = short_notes_on_a_loaded_patch(tracks, kept);
            let estimate = render_estimate_with(&project, &tail);
            assert!(estimate >= measured, "{tracks}: {estimate} < {measured}");
        }
        let browser = Platform::Browser;
        let most = short_notes_on_a_loaded_patch(73, false);
        assert!(!browser.renders_too_much(
            &most,
            &tail,
            None,
            request_bytes(&most),
            Default::default()
        ));
        let many = short_notes_on_a_loaded_patch(512, false);
        assert!(browser.renders_too_much(
            &many,
            &tail,
            None,
            request_bytes(&many),
            Default::default()
        ));
        // Without the tail, which charged nothing for it before, five hundred and twelve tracks
        // that keep over four gibibytes are admitted.
        assert!(!browser.renders_too_much(
            &many,
            &NoSoundFiles,
            None,
            request_bytes(&many),
            Default::default()
        ));
    }

    #[test]
    fn full_kept_voices_beside_a_song_near_the_bound_are_held_by_its_estimate() {
        // A song of a quarter-beat note a beat, then 128 notes on a loaded 10-second release:
        // measured at 779.3 MiB with the kept voices full.
        let mut project = Project::new("Kept beside");
        project.sample_rate = 48_000;
        let lead = project
            .add_instrument(Instrument::synth("Lead", "lead"))
            .unwrap();
        let beats = 14 * 120;
        project
            .add_track(Track {
                name: "Long".to_owned(),
                instrument: lead,
                notes: (0..beats)
                    .map(|beat| Note {
                        pitch: 40 + (beat % 48) as u8,
                        velocity: 100,
                        start_tick: beat * 480,
                        duration_ticks: 240,
                    })
                    .collect(),
                ..Track::default()
            })
            .unwrap();
        let kept = project
            .add_instrument(Instrument::synth("Kept", "release.json"))
            .unwrap();
        project.add_track(kept_voices(kept)).unwrap();
        let estimate = render_estimate_with(&project, &long_release(10.0));
        assert!(
            (779.3..=BROWSER_WORKER_MEBIBYTES).contains(&estimate),
            "{estimate}"
        );
    }

    #[test]
    fn a_render_is_refused_at_the_expanded_event_bound_before_scanning_notes_per_part() {
        let dense = |notes: u16, parts| {
            let mut project = Project::new("Dense");
            let pattern = project
                .add_pattern(Pattern {
                    length_ticks: 120,
                    notes: (0..notes)
                        .map(|index| Note {
                            start_tick: 119,
                            pitch: 48 + (index % 36) as u8,
                            duration_ticks: 1,
                            ..Note::default()
                        })
                        .collect(),
                    ..Pattern::default()
                })
                .unwrap();
            project
                .add_track(Track {
                    parts: (0..parts)
                        .map(|start_tick| Part {
                            pattern,
                            start_tick,
                            length_ticks: 1,
                        })
                        .collect(),
                    ..Track::default()
                })
                .unwrap();
            project
        };

        let at_the_bound = dense(20, RENDER_LIMIT_EVENTS / 20);
        assert!(!Platform::Browser.renders_too_much(
            &at_the_bound,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
        let estimate = render_estimate(&at_the_bound, None, 0);
        let events = expanded_event_mebibytes(RENDER_LIMIT_EVENTS) + 2.0;
        assert!((estimate - events).abs() < 1e-6, "{estimate}");

        let over_the_bound = dense(20_000, RENDER_LIMIT_EVENTS / 20 + 1);
        let started = std::time::Instant::now();
        assert!(Platform::Browser.renders_too_much(
            &over_the_bound,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
        assert!(Platform::Browser.wav_renders_too_much(
            &over_the_bound,
            &NoSoundFiles,
            0,
            None,
            0,
            Default::default()
        ));
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        assert!(!Platform::Browser.renders_too_much(
            &over_the_bound,
            &NoSoundFiles,
            Some(10),
            0,
            Default::default()
        ));
        assert!(!Platform::Browser.wav_renders_too_much(
            &over_the_bound,
            &NoSoundFiles,
            0,
            Some(10),
            0,
            Default::default()
        ));
        assert!(!Platform::Desktop.renders_too_much(
            &over_the_bound,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
    }

    #[test]
    fn play_and_a_wav_are_refused_one_step_over_the_tempo_work_and_at_it_neither_is() {
        // A hundred thousand steps a walk, the first tempo among them, and two passes and three
        // walks an event: 166,666 notes are fifty billion steps exactly.
        let walking = |notes: u64| {
            let mut project = Project::new("Tempo");
            project.sample_rate = 48_000;
            project.tempo_changes = (1..100_000)
                .map(|change| evil_project::TempoChange {
                    tick: change,
                    bpm: if change % 2 == 0 { 120.0 } else { 121.0 },
                })
                .collect();
            let instrument = project
                .add_instrument(Instrument::synth("Lead", "lead"))
                .unwrap();
            project
                .add_track(Track {
                    name: "Notes".to_owned(),
                    instrument,
                    notes: (0..notes)
                        .map(|index| Note {
                            pitch: 60,
                            velocity: 100,
                            start_tick: index,
                            duration_ticks: 1,
                        })
                        .collect(),
                    ..Track::default()
                })
                .unwrap();
            project
        };
        let at = walking(166_666);
        assert_eq!(render_tempo_work(&at, 166_666), TEMPO_WORK_LIMIT);
        let over = walking(166_667);
        let browser = Platform::Browser;
        assert!(!browser.renders_too_much(&at, &NoSoundFiles, None, 0, Default::default()));
        assert!(!browser.wav_renders_too_much(&at, &NoSoundFiles, 0, None, 0, Default::default()));
        assert!(browser.renders_too_much(&over, &NoSoundFiles, None, 0, Default::default()));
        assert!(browser.wav_renders_too_much(&over, &NoSoundFiles, 0, None, 0, Default::default()));
        assert!(!Platform::Desktop.renders_too_much(
            &over,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
    }

    #[test]
    fn work_is_charged_at_or_over_what_the_worker_kept_laying_it_out() {
        // A one-beat song and parts of a pattern of a thousand skipped notes, laid out four
        // million times: the costliest shape measured, at 194.5 MiB.
        let mut project = one_track_of(0, 48_000);
        project.tracks[0].notes.truncate(1);
        project.tracks[0].notes.push(Note::default());
        let pattern = project
            .add_pattern(Pattern {
                name: "Dense".to_owned(),
                length_ticks: 480,
                notes: vec![Note::default(); 1_000],
                ..Pattern::default()
            })
            .unwrap();
        project.tracks[0].parts = (0..4_000)
            .map(|index| Part {
                pattern,
                start_tick: index % 4,
                length_ticks: 480,
            })
            .collect();
        let estimate = render_estimate(&project, None, 0);
        assert!(estimate >= 194.5, "{estimate}");
        // Its song's note puts it over the ceiling; a part fewer is under it, and admitted.
        assert!(Platform::Browser.renders_too_much(
            &project,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
        project.tracks[0].parts.pop();
        assert!(!Platform::Browser.renders_too_much(
            &project,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
    }

    #[test]
    fn an_instrument_no_track_plays_has_no_costs_asked() {
        let mut project = one_track_of(4, 48_000);
        for index in 0..512 {
            project
                .add_instrument(Instrument::drum_kit(format!("Kit {index}"), "maxwell"))
                .unwrap();
        }
        COSTS_ASKED.with(|asked| asked.set(0));
        assert!(!Platform::Browser.renders_too_much(
            &project,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
        assert!(!Platform::Browser.wav_renders_too_much(
            &project,
            &NoSoundFiles,
            0,
            None,
            0,
            Default::default()
        ));
        assert_eq!(
            COSTS_ASKED.with(std::cell::Cell::get),
            2,
            "one for each judgement"
        );
    }
}
