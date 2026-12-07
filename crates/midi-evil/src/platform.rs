//! Which build is running: the desktop's or the browser's. It is decided once, where the
//! application is made, and kept in egui's memory beside the widgets, so every module reads the
//! same value from the context it already has and a test can run the browser's behaviour
//! natively by installing it. What a platform shows is decided here too, in one list: each
//! control asks it whether to draw itself, and the one place a view is selected asks it whether
//! that view may be shown. So is how much a platform renders before it plays.

use eframe::egui;
use evil_project::{ControllerEvent, InstrumentSource, Part, Pattern, Project, Track};

use crate::workspace::View;

mod zip;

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
    /// Dragging the side panel's edge to resize it, which is then a stop of its own.
    ResizingTheSidePanel,
}

/// What the browser build leaves out, each until the batch that gives it its own gate removes
/// its line: the views that have no keyboard model yet, the controls that need a file, a device
/// or a renderer a page does not give this build, and the stops only a pointer can drag.
const LEFT_OUT_OF_THE_BROWSER: [Shown; 8] = [
    Shown::View(View::Mixer),
    Shown::View(View::Synth),
    Shown::View(View::Keyboard),
    Shown::View(View::Pads),
    Shown::Automation,
    Shown::RelinkMidi,
    Shown::MovingWindows,
    Shown::ResizingTheSidePanel,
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

    /// What this platform leaves out of what the desktop shows.
    pub fn left_out(self) -> &'static [Shown] {
        match self {
            Self::Desktop => &[],
            Self::Browser => &LEFT_OUT_OF_THE_BROWSER,
        }
    }

    /// Whether a preview of `project` that ends at `end_tick` — at the song's end, when none —
    /// and sends `request_bytes` besides its sound is more than this platform renders. The
    /// browser renders in a worker whose memory is bounded, so it renders what that memory is
    /// estimated to hold with room to spare; the desktop renders on a thread of its own and
    /// renders anything.
    pub fn renders_too_much(
        self,
        project: &Project,
        end_tick: Option<u64>,
        request_bytes: usize,
    ) -> bool {
        match self {
            Self::Desktop => false,
            Self::Browser => {
                estimated_worker_mebibytes(project, end_tick, request_bytes)
                    > BROWSER_WORKER_MEBIBYTES
            }
        }
    }

    /// Whether a WAV of `project` from `start_tick` to `end_tick` — to where its sound ends, when
    /// none — that sends `request_bytes` is more than this platform renders: a render's estimate,
    /// and beside it the WAV's bytes, which the worker holds as well as the sound they encode.
    pub fn wav_renders_too_much(
        self,
        project: &Project,
        start_tick: u64,
        end_tick: Option<u64>,
        request_bytes: usize,
    ) -> bool {
        match self {
            Self::Desktop => false,
            Self::Browser => {
                estimated_wav_mebibytes(project, start_tick, end_tick, request_bytes)
                    > BROWSER_WORKER_MEBIBYTES
            }
        }
    }

    /// Whether an export of the project's Standard MIDI File that sends `request_bytes` is more
    /// than this platform makes: it renders no sound, so its worker holds the request alone.
    pub fn exports_too_much(self, request_bytes: usize) -> bool {
        match self {
            Self::Desktop => false,
            Self::Browser => request_mebibytes(request_bytes) > BROWSER_WORKER_MEBIBYTES,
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

    /// Whether a text field that an Enter or an Escape ended keeps its place. On the desktop
    /// egui leaves nothing focused, as it always has; in the browser that would send the next
    /// Tab back to the page's first control, so the field stays what is current and Tab moves on
    /// from it.
    pub fn keeps_the_place_of_an_ended_edit(self) -> bool {
        self == Self::Browser
    }
}

/// The most the browser renders, in mebibytes of the worker's estimated memory: a quarter of the
/// four gibibytes a worker's wasm memory can reach, since the whole browser peaks near twice
/// what its worker holds, and the machine it runs on is someone's.
const BROWSER_WORKER_MEBIBYTES: f64 = 1024.0;

/// What a render costs the worker, in mebibytes, as measured in Chromium: the longest track a
/// minute — its own sound, the mix and the output — and every track again for each of its own
/// minutes, the silence the output is padded with to the range's end, and the request's bytes
/// four and a half times over: its text, its copy and what it parses to. A given patch or kit is
/// charged that for being posted and again for each instrument parsing it; measured in both
/// browsers, a kit and a sample-oscillator patch of 32 and 64 MiB each played at the
/// track-minutes' limit within this estimate, and at three times over a patch did not.
const LONGEST_TRACK_MEBIBYTES_A_MINUTE: f64 = 59.5;
const EACH_TRACK_MEBIBYTES_A_MINUTE: f64 = 15.5;
const SILENCE_MEBIBYTES_A_MINUTE: f64 = 22.0;
const REQUEST_TIMES_OVER: f64 = 4.5;

/// What a drum-kit track costs the worker beside what a synth's does. Each built-in kit and two
/// loaded ones were played on one track from a quarter of a minute to thirteen and a half, in
/// both browsers alike: a kit's track peaked at up to 92.3 MiB a minute, at three quarters of a
/// minute, where a synth's is charged 75, and 4.2 MiB over 75 a minute at a quarter of one.
const KIT_TRACK_MEBIBYTES_A_MINUTE: f64 = 17.0;
const KIT_TRACK_MEBIBYTES: f64 = 4.5;

/// The most events a browser render may lay out — notes, bends, aftertouch, controllers and
/// mixer automation, with parts repeated — the bound measured for one zip entry.
const RENDER_LIMIT_EVENTS: u64 = 5_000_000;

/// Worker memory measured for five million expanded notes in a one-minute song. The same charge
/// for every event kind is conservative: five million controllers measured less.
const EXPANDED_EVENT_MEBIBYTES: f64 = 386.0 / RENDER_LIMIT_EVENTS as f64;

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

/// Every kind of event a pattern lays out in one repeat.
fn pattern_event_count(pattern: &Pattern) -> u64 {
    [
        pattern.notes.len(),
        pattern.pitch_bends.len(),
        pattern.aftertouch.len(),
        pattern.controllers.len(),
        pattern.mixer_automation.len(),
    ]
    .iter()
    .map(|count| *count as u64)
    .fold(0, u64::saturating_add)
}

/// A track's own events before `end_tick`, its parts apart.
fn direct_event_count(track: &Track, end_tick: Option<u64>) -> u64 {
    let before_end = |tick| end_tick.is_none_or(|end| tick < end);
    [
        track
            .notes
            .iter()
            .filter(|note| before_end(note.start_tick))
            .count(),
        track
            .pitch_bends
            .iter()
            .filter(|event| before_end(event.tick))
            .count(),
        track
            .aftertouch
            .iter()
            .filter(|event| before_end(event.tick))
            .count(),
        track
            .controllers
            .iter()
            .filter(|event| before_end(event.tick))
            .count(),
        track
            .mixer_automation
            .iter()
            .filter(|event| before_end(event.tick))
            .count(),
    ]
    .iter()
    .map(|count| *count as u64)
    .fold(0, u64::saturating_add)
}

/// The events a preview lays out, counted from each pattern once and each part once, stopping as
/// soon as the count passes the browser's bound. A partial last repeat is deliberately charged
/// whole, as the zip's estimate charges it.
fn expanded_event_count(project: &Project, end_tick: Option<u64>) -> u64 {
    let pattern_events: Vec<u64> = project.patterns.iter().map(pattern_event_count).collect();
    let mut events = 0_u64;
    for track in project.tracks.iter().filter(|track| !track.muted) {
        events = events.saturating_add(direct_event_count(track, end_tick));
        for part in track
            .parts
            .iter()
            .filter(|part| end_tick.is_none_or(|end| part.start_tick < end))
        {
            let Some(pattern) = project.patterns.get(part.pattern) else {
                continue;
            };
            let length = end_tick.map_or(part.length_ticks, |end| {
                part.length_ticks.min(end.saturating_sub(part.start_tick))
            });
            let repeats = length.div_ceil(pattern.length_ticks.max(1));
            events = events.saturating_add(
                repeats.saturating_mul(pattern_events.get(part.pattern).copied().unwrap_or(0)),
            );
            if events > RENDER_LIMIT_EVENTS {
                return events;
            }
        }
    }
    events
}

/// Bound the index on each track without expanding parts. Only one track's index lives at a time.
/// A partial final repeat is charged as a whole repeat so a shared pattern is counted once.
fn largest_controller_index_events(project: &Project, end_tick: Option<u64>) -> u64 {
    let pattern_counts: Vec<_> = project
        .patterns
        .iter()
        .map(|pattern| voice_controller_count(&pattern.controllers, None))
        .collect();
    project
        .tracks
        .iter()
        .filter(|track| !track.muted && uses_voice_controller_index(project, track))
        .map(|track| {
            track.parts.iter().fold(
                voice_controller_count(&track.controllers, end_tick),
                |count, part| {
                    let Some(pattern) = project.patterns.get(part.pattern) else {
                        return count;
                    };
                    let length = end_tick.map_or(part.length_ticks, |end| {
                        part.length_ticks.min(end.saturating_sub(part.start_tick))
                    });
                    let repeats = length.div_ceil(pattern.length_ticks.max(1));
                    count.saturating_add(pattern_counts[part.pattern].saturating_mul(repeats))
                },
            )
        })
        .max()
        .unwrap_or(0)
}

/// The estimate of a render up to `end_tick` that sends `request_bytes` besides its sound, in
/// mebibytes of the worker's memory. Every length is in track-minutes, already scaled by the
/// sample rate and scaled nowhere else: each sounding track to where its own sound ends, the
/// longest of those, and the range itself when an end is given, whose silence past the longest
/// is the output's alone.
fn estimated_worker_mebibytes(
    project: &Project,
    end_tick: Option<u64>,
    request_bytes: usize,
) -> f64 {
    let events = expanded_event_count(project, end_tick);
    if events > RENDER_LIMIT_EVENTS {
        return f64::INFINITY;
    }
    let range_end = end_tick.unwrap_or_else(|| project.end_tick());
    let lengths: Vec<f64> = sound_ends(project, range_end)
        .map(|tick| minutes_to(project, tick))
        .collect();
    let longest = lengths.iter().copied().fold(0.0, f64::max);
    let all: f64 = lengths.iter().sum();
    let range = end_tick.map_or(longest, |end_tick| minutes_to(project, end_tick));
    let kits: Vec<f64> = kit_sound_ends(project, range_end)
        .map(|tick| minutes_to(project, tick))
        .collect();
    LONGEST_TRACK_MEBIBYTES_A_MINUTE * longest
        + EACH_TRACK_MEBIBYTES_A_MINUTE * all
        + SILENCE_MEBIBYTES_A_MINUTE * (range - longest).max(0.0)
        + KIT_TRACK_MEBIBYTES_A_MINUTE * kits.iter().sum::<f64>()
        + KIT_TRACK_MEBIBYTES * kits.len() as f64
        + request_mebibytes(request_bytes)
        + controller_index_mebibytes(largest_controller_index_events(project, end_tick))
        + events as f64 * EXPANDED_EVENT_MEBIBYTES
}

/// What a request's bytes cost the worker, in mebibytes.
fn request_mebibytes(request_bytes: usize) -> f64 {
    REQUEST_TIMES_OVER * request_bytes as f64 / 1_048_576.0
}

/// What a WAV costs the worker beside the render's estimate, a minute of the range it keeps. Its
/// bytes alone are 11 — sixteen bits, two channels — and in Chromium a WAV of a sounding song
/// peaked no higher than Play of it did. A quiet section is the costly one: Play of it peaked at
/// 32.9 a minute where the render's estimate is 22, and its WAV 352 MiB above Play at 21.9 and at
/// 31 minutes alike. This term is a tenth over what keeps that peak within the worker's estimate
/// at the longest quiet section it admits.
const WAV_BYTES_MEBIBYTES_A_MINUTE: f64 = 31.2;

/// The estimate of a WAV from `start_tick` to `end_tick`: the render's, and the bytes of the range
/// it keeps, which is to the longest track's sound when no end is given.
fn estimated_wav_mebibytes(
    project: &Project,
    start_tick: u64,
    end_tick: Option<u64>,
    request_bytes: usize,
) -> f64 {
    if expanded_event_count(project, end_tick) > RENDER_LIMIT_EVENTS {
        return f64::INFINITY;
    }
    let range_end = end_tick.unwrap_or_else(|| project.end_tick());
    let longest = sound_ends(project, range_end)
        .map(|tick| minutes_to(project, tick))
        .fold(0.0, f64::max);
    let end = end_tick.map_or(longest, |end_tick| minutes_to(project, end_tick));
    let kept = (end - minutes_to(project, start_tick)).max(0.0);
    estimated_worker_mebibytes(project, end_tick, request_bytes)
        + WAV_BYTES_MEBIBYTES_A_MINUTE * kept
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
    let end_tick = end_tick.unwrap_or_else(|| project.end_tick());
    sound_ends(project, end_tick)
        .map(|tick| minutes_to(project, tick.max(end_tick)))
        .sum()
}

/// Where the sound of each unmuted track that sounds before `end_tick` ends, one a track.
fn sound_ends(project: &Project, end_tick: u64) -> impl Iterator<Item = u64> + '_ {
    sounding_tracks(project, end_tick).map(|(_, tick)| tick)
}

/// Where the sound of each of those tracks whose instrument is a drum kit ends.
fn kit_sound_ends(project: &Project, end_tick: u64) -> impl Iterator<Item = u64> + '_ {
    sounding_tracks(project, end_tick)
        .filter(|(track, _)| plays_a_kit(project, track))
        .map(|(_, tick)| tick)
}

/// Whether `track`'s instrument is a drum kit, which costs the worker more than a synth.
fn plays_a_kit(project: &Project, track: &Track) -> bool {
    project
        .instruments
        .get(track.instrument)
        .is_some_and(|instrument| matches!(instrument.source, InstrumentSource::DrumKit { .. }))
}

/// Each unmuted track that sounds before `end_tick`, and where its sound ends.
fn sounding_tracks(project: &Project, end_tick: u64) -> impl Iterator<Item = (&Track, u64)> + '_ {
    project
        .tracks
        .iter()
        .filter(|track| !track.muted)
        .filter_map(move |track| Some((track, last_sounding_tick(project, track, end_tick)?)))
}

/// The minutes from the song's start to `tick`, scaled by the sample rate; none when the
/// project's timing is invalid, which its render refuses and says why.
fn minutes_to(project: &Project, tick: u64) -> f64 {
    project.timing().map_or(0.0, |timing| {
        timing.seconds_at(tick) * f64::from(project.sample_rate) / MEASURED_SAMPLE_RATE / 60.0
    })
}

/// Where the sound of a track played up to `end_tick` ends, or `None` when nothing of it starts
/// before then: where its last note that starts before `end_tick` ends, which may be past it.
fn last_sounding_tick(project: &Project, track: &Track, end_tick: u64) -> Option<u64> {
    let own_notes = track
        .notes
        .iter()
        .filter(|note| note.start_tick < end_tick)
        .map(|note| note.start_tick.saturating_add(note.duration_ticks));
    let part_notes = track
        .parts
        .iter()
        .filter(|part| part.start_tick < end_tick)
        .filter_map(|part| last_tick_of_a_part(project, part, end_tick));
    own_notes.chain(part_notes).max()
}

/// Where the last of a part's notes ends, of those that start before `end_tick` and before the
/// part's own end. The part's repeats are not walked: each note of the pattern is placed in the
/// last repeat in which it still starts in time, which is where it ends latest.
fn last_tick_of_a_part(project: &Project, part: &Part, end_tick: u64) -> Option<u64> {
    let pattern = project.patterns.get(part.pattern)?;
    let last_start = part
        .start_tick
        .saturating_add(part.length_ticks)
        .min(end_tick)
        .checked_sub(1)?;
    pattern
        .notes
        .iter()
        .filter_map(|note| {
            let first_start = part.start_tick.checked_add(note.start_tick)?;
            let repeats_before = last_start.checked_sub(first_start)? / pattern.length_ticks.max(1);
            Some(
                first_start
                    .saturating_add(repeats_before.saturating_mul(pattern.length_ticks))
                    .saturating_add(note.duration_ticks),
            )
        })
        .max()
}

fn memory_id() -> egui::Id {
    egui::Id::new("platform")
}

fn shown_memory_id() -> egui::Id {
    egui::Id::new("platform-shown")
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
    !shown_as
        .unwrap_or_else(|| of(context))
        .left_out()
        .contains(&thing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use evil_project::{Instrument, Note, Pattern};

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
        assert!(!Platform::Browser.renders_too_much(&fixture("bach"), None, 0));
    }

    #[test]
    fn preview_and_wav_pay_for_the_largest_sounding_tracks_controller_index() {
        let mut project = two_tracks_of(1);
        let end_tick = Some(1_440);
        let plain_preview = estimated_worker_mebibytes(&project, end_tick, 0);
        let plain_wav = estimated_wav_mebibytes(&project, 0, end_tick, 0);
        let plain_events = expanded_event_count(&project, end_tick);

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
        let event_mebibytes = (expanded_event_count(&project, end_tick) - plain_events) as f64
            * EXPANDED_EVENT_MEBIBYTES;
        let preview = estimated_worker_mebibytes(&project, end_tick, 0);
        let wav = estimated_wav_mebibytes(&project, 0, end_tick, 0);
        assert!((preview - plain_preview - index_mebibytes - event_mebibytes).abs() < 1e-12);
        assert!((wav - plain_wav - index_mebibytes - event_mebibytes).abs() < 1e-12);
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
        assert!(!Platform::Browser.renders_too_much(&at_the_bound, None, 0));
        let estimate = estimated_worker_mebibytes(&at_the_bound, None, 0);
        assert!((estimate - 386.0).abs() < 1e-6, "{estimate}");

        let over_the_bound = dense(20_000, RENDER_LIMIT_EVENTS / 20 + 1);
        let started = std::time::Instant::now();
        assert!(Platform::Browser.renders_too_much(&over_the_bound, None, 0));
        assert!(Platform::Browser.wav_renders_too_much(&over_the_bound, 0, None, 0));
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        assert!(!Platform::Browser.renders_too_much(&over_the_bound, Some(10), 0));
        assert!(!Platform::Browser.wav_renders_too_much(&over_the_bound, 0, Some(10), 0));
        assert!(!Platform::Desktop.renders_too_much(&over_the_bound, None, 0));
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
            let estimate = estimated_worker_mebibytes(&project, None, bytes);
            assert!(
                estimate <= BROWSER_WORKER_MEBIBYTES && estimate > BROWSER_WORKER_MEBIBYTES - 15.0,
                "{name}: {estimate}"
            );
            assert!(
                !Platform::Browser.renders_too_much(&project, None, bytes),
                "{name}"
            );
        }
        let longer = fixture("chords-over-the-limit");
        let bytes = request_bytes(&longer);
        assert!(Platform::Browser.renders_too_much(&longer, None, bytes));
        let bar = longer.bar_ticks();
        assert!(!Platform::Browser.renders_too_much(&longer, Some(2 * bar), bytes));
        assert!(!Platform::Desktop.renders_too_much(&longer, None, bytes));
    }

    #[test]
    fn the_estimate_now_admits_a_fixture_the_track_minute_rule_refused() {
        let project = fixture("one-track-at-the-limit");
        assert!(track_minutes(&project, None) > 13.0);
        assert!(!Platform::Browser.renders_too_much(&project, None, request_bytes(&project)));
    }

    /// One track of a note a beat at 120 beats a minute, `minutes` long, at `sample_rate`.
    #[test]
    fn a_wav_is_charged_its_bytes_beside_the_render_for_the_range_it_keeps() {
        let project = one_track_of(4, 48_000);
        let render = estimated_worker_mebibytes(&project, None, 0);
        let whole = estimated_wav_mebibytes(&project, 0, None, 0);
        assert!(
            (whole - render - 4.0 * WAV_BYTES_MEBIBYTES_A_MINUTE).abs() < 0.01,
            "{whole}"
        );
        // A section keeps only its own minutes, though it is rendered from the song's start.
        let two_minutes = 2 * 60 * 2 * u64::from(project.ticks_per_quarter);
        let section = estimated_wav_mebibytes(&project, two_minutes, None, 0);
        assert!(
            (section - render - 2.0 * WAV_BYTES_MEBIBYTES_A_MINUTE).abs() < 0.01,
            "{section}"
        );
        // At twice the rate, twice the bytes.
        let faster = one_track_of(4, 96_000);
        let faster_whole = estimated_wav_mebibytes(&faster, 0, None, 0);
        let faster_render = estimated_worker_mebibytes(&faster, None, 0);
        assert!((faster_whole - faster_render - 8.0 * WAV_BYTES_MEBIBYTES_A_MINUTE).abs() < 0.01);
    }

    #[test]
    fn a_wav_of_a_fixture_play_admits_may_be_refused_and_the_desktop_refuses_none() {
        let project = fixture("one-track-at-the-limit");
        let bytes = request_bytes(&project);
        assert!(!Platform::Browser.renders_too_much(&project, None, bytes));
        assert!(Platform::Browser.wav_renders_too_much(&project, 0, None, bytes));
        assert!(!Platform::Desktop.wav_renders_too_much(&project, 0, None, bytes));
        let bach = fixture("bach");
        assert!(!Platform::Browser.wav_renders_too_much(&bach, 0, None, request_bytes(&bach)));
    }

    /// The end bar of the longest section of `quiet-for-a-section` a WAV admits: the gate's rows
    /// set it, and the next bar's, as web-app-made-files-rows.mjs's `QUIET_SECTION_END_BAR` does.
    const QUIET_SECTION_END_BAR: u64 = 576;

    #[test]
    fn the_wav_fixtures_are_as_long_as_a_wav_admits_and_a_bar_more_is_refused() {
        for name in ["one-track-at-the-wav-limit", "chords-at-the-wav-limit"] {
            let project = fixture(name);
            let bytes = request_bytes(&project);
            let estimate = estimated_wav_mebibytes(&project, 0, None, bytes);
            assert!(
                estimate <= BROWSER_WORKER_MEBIBYTES && estimate > BROWSER_WORKER_MEBIBYTES - 15.0,
                "{name}: {estimate}"
            );
            assert!(!Platform::Browser.wav_renders_too_much(&project, 0, None, bytes));
        }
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
        assert!(!Platform::Browser.wav_renders_too_much(&quiet, start, admitted, bytes));
        let estimate = estimated_wav_mebibytes(&quiet, start, admitted, bytes);
        assert!(estimate > BROWSER_WORKER_MEBIBYTES - 35.0, "{estimate}");
        let (start, longer) = section(QUIET_SECTION_END_BAR + 1);
        assert!(Platform::Browser.wav_renders_too_much(&quiet, start, longer, 0));
        assert!(!Platform::Browser.renders_too_much(&quiet, longer, bytes));
    }

    fn one_track_of(minutes: u64, sample_rate: u32) -> Project {
        let mut project = two_tracks_of(minutes * 120);
        project.tracks.truncate(1);
        project.sample_rate = sample_rate;
        project
    }

    /// `tracks` tracks of `minutes` each, at 48 kHz.
    fn tracks_of(tracks: usize, minutes: u64) -> Project {
        let mut project = one_track_of(minutes, 48_000);
        let track = project.tracks[0].clone();
        for _ in 1..tracks {
            project.add_track(track.clone()).unwrap();
        }
        project
    }

    #[test]
    fn the_estimate_is_at_or_over_every_render_the_worker_was_measured_at() {
        // Tracks, minutes each, and the worker's memory measured for them, in mebibytes.
        for (tracks, minutes, measured) in [
            (1, 30, 1922.0),
            (2, 15, 1195.0),
            (4, 15, 1662.0),
            (2, 30, 2388.0),
            (1, 60, 3842.0),
        ] {
            let estimate = estimated_worker_mebibytes(&tracks_of(tracks, minutes), None, 0);
            assert!(
                estimate >= measured,
                "{tracks} of {minutes}: {estimate} for {measured}"
            );
        }
        let project = tracks_of(1, 30);
        let one_of_thirty = estimated_worker_mebibytes(&project, None, 0);
        let events = expanded_event_count(&project, None) as f64 * EXPANDED_EVENT_MEBIBYTES;
        assert!(
            (one_of_thirty - 2250.0 - events).abs() < 1e-6,
            "{one_of_thirty}"
        );
    }

    #[test]
    fn a_songs_sound_scales_with_its_rate_and_its_event_memory_does_not() {
        let project = one_track_of(2, 48_000);
        let at_48 = estimated_worker_mebibytes(&project, None, 0);
        let events = expanded_event_count(&project, None) as f64 * EXPANDED_EVENT_MEBIBYTES;
        for rate in [8_000, 44_100, 96_000, 192_000] {
            let estimate = estimated_worker_mebibytes(&one_track_of(2, rate), None, 0);
            let expected = (at_48 - events) * f64::from(rate) / 48_000.0 + events;
            assert!(
                (estimate - expected).abs() < 1e-6,
                "{rate}: {estimate}, not {expected}"
            );
        }
    }

    #[test]
    fn a_long_pad_with_ten_short_parts_is_charged_for_each_track_s_own_minutes() {
        let project = fixture("pad-and-ten-parts");
        let estimate = estimated_worker_mebibytes(&project, None, request_bytes(&project));
        assert!(estimate <= BROWSER_WORKER_MEBIBYTES, "{estimate}");
        // Each track charged for the longest, as the rule before it counted them, is eleven
        // times the pad.
        let charged_the_longest = 75.0 * track_minutes(&project, None);
        assert!(
            charged_the_longest > 11.0 * 75.0 * 11.9,
            "{charged_the_longest}"
        );
        assert!(
            charged_the_longest > BROWSER_WORKER_MEBIBYTES,
            "{charged_the_longest}"
        );
    }

    #[test]
    fn a_range_whose_end_is_far_past_the_last_sound_is_charged_for_its_silence() {
        let project = one_track_of(1, 48_000);
        let to_its_end = estimated_worker_mebibytes(&project, None, 0);
        let ten_minutes = Some(10 * 120 * 480);
        let past_it = estimated_worker_mebibytes(&project, ten_minutes, 0);
        assert!(
            (past_it - to_its_end - 9.0 * 22.0).abs() < 1e-6,
            "{past_it}"
        );
        // A range in which nothing sounds is charged for its silence alone.
        let mut silent = project.clone();
        silent.tracks[0].muted = true;
        let silence = estimated_worker_mebibytes(&silent, ten_minutes, 0);
        assert!((silence - 10.0 * 22.0).abs() < 1e-6, "{silence}");
        assert!(Platform::Browser.renders_too_much(&silent, Some(47 * 120 * 480), 0));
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
    fn a_kit_s_track_is_charged_at_or_over_every_kit_render_measured() {
        // Minutes played and the worker's memory measured for the built-in kit that cost most.
        for (minutes, measured) in [
            (0.25, 22.6),
            (0.75, 68.8),
            (1.5, 134.6),
            (3.0, 266.8),
            (6.0, 530.4),
            (11.75, 1046.9),
        ] {
            let beats = (minutes * 120.0) as u64;
            let kit = hits_of(beats, Instrument::drum_kit("Kit", "maxwell"));
            let estimate = estimated_worker_mebibytes(&kit, None, request_bytes(&kit));
            assert!(
                estimate >= measured,
                "{minutes} minutes: {estimate} < {measured}"
            );
            let synth = hits_of(beats, Instrument::synth("Lead", "lead"));
            let charged =
                estimate - estimated_worker_mebibytes(&synth, None, request_bytes(&synth));
            let sounding = (beats as f64 - 0.5) / 120.0;
            assert!(
                (charged - (KIT_TRACK_MEBIBYTES_A_MINUTE * sounding + KIT_TRACK_MEBIBYTES)).abs()
                    < 0.01,
                "{minutes} minutes: a kit is charged {charged} more than a synth"
            );
        }
        // A muted kit costs nothing.
        let mut muted = hits_of(120, Instrument::drum_kit("Kit", "maxwell"));
        muted.tracks[0].muted = true;
        assert_eq!(estimated_worker_mebibytes(&muted, None, 0), 0.0);
    }

    #[test]
    fn the_request_s_bytes_are_counted_four_and_a_half_times_over() {
        let project = one_track_of(1, 48_000);
        let without = estimated_worker_mebibytes(&project, None, 0);
        let with = estimated_worker_mebibytes(&project, None, 100 * 1_048_576);
        assert!((with - without - 450.0).abs() < 1e-6, "{with}");
        assert!(Platform::Browser.renders_too_much(&project, None, 400 * 1_048_576));
        assert!(!Platform::Browser.renders_too_much(&project, None, 0));
    }

    #[test]
    fn an_export_is_judged_by_its_request_alone_and_only_in_the_browser() {
        let mebibyte = 1_048_576;
        assert!(!Platform::Browser.exports_too_much(227 * mebibyte));
        assert!(Platform::Browser.exports_too_much(228 * mebibyte));
        assert!(!Platform::Desktop.exports_too_much(usize::MAX));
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
}
