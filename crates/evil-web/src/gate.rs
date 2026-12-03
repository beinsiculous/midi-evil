//! The gate's bundle: the workstation started from one of the gate's tracked projects, named by
//! the page's `?fixture=`, and shown as the desktop is by `?shows=desktop`. A visitor's bundle is
//! built without this module, so it has no fixtures and reads neither.
//!
//! The render worker's rows ask more of it, each by a setting of the page's query, and read what
//! it publishes beside its other markers: the transport's phase, the application's own wasm
//! memory, the workers running and the sounds held, and the last worker's memory. The settings:
//!
//! - `deadline-ms`: the worker's start deadlines, shortened; `hand-over-every`: animation frames
//!   between one slice of a hand-over and the next, so a row can act during it;
//! - `first-request`: the first render's request made the worker's `panic`, `exhaust-memory` or
//!   `never-start` instead;
//! - `give=large-kit`: the application given a kit of about 32 MiB, named `large.evilkit`;
//!   `generate=notes-150000`: a project of 150,000 notes in one minute in place of a fixture;
//! - `route`: `equal-to-in-place` renders the fixture in a worker and in place and says whether
//!   the two are equal sample for sample; `draft-pulse` and `draft-ten-minutes` send a recording
//!   to a worker for its recovery draft;
//! - the files' stand-ins, for the rows of the files group: `save-to=private` writes into the
//!   origin's private file system in place of the picker, `save-to=download` downloads,
//!   `picker=refuses` refuses as a framed page's picker does; `place=slow`, `read=slow`,
//!   `write=slow` and `download=slow` hold a private file's choice, a read, a write's close and a
//!   download for the gate's word, `write=never` a close until then too, `read=never` a read for
//!   good, `look=never` the look at a kept place's file for good, `stamp=unreadable-once` leaves
//!   the first closed write's time and size unrecorded, and `write=fails` fails a write;
//!   `files-deadline-ms` shortens the file deadlines. The
//!   bundle publishes the files held, the places kept, the writes abandoned, the name last
//!   offered and how the page saves, which the gate takes from it rather than from the browser's
//!   name;
//! - the negative controls, each the application doing what it must not: `render=in-place`,
//!   `hand-over=one-copy`, `hand-over=through-memory`, `hand-over=ignores-stop`,
//!   `take-clock=press` and `device-watch=during-hand-over`; and the files' `files-control=`
//!   `marks-saved-without-comparing`, `snapshot-replaces-the-live-project`,
//!   `question-takes-no-focus`, `question-lets-commands-through`, `body-from-the-live-project`
//!   and `adopts-without-looking-again`.

use std::any::Any;
use std::cell::{Cell, RefCell};

use eframe::egui;
use evil_render_worker::wire;
use midi_evil::{HeldSound, PlayingState, RenderError, RenderHandle, RenderRequest, RenderSuccess};
use wasm_bindgen::prelude::*;
use web_sys::js_sys::{Float32Array, Reflect};

use crate::bridge::Bridge;
use crate::held::{self, Channels};
use crate::worker::{Answered, WorkerJob};

/// Compiled in by this feature alone, so a check of the bundle can tell the gate's from a
/// visitor's: the fixtures' own names are ordinary words that prove nothing.
const MARKER: &str = "midi-evil-gate-bundle-with-fixtures";

/// The fixture set this bundle was compiled with, as sixteen hexadecimal digits of a 64-bit
/// FNV-1a over each fixture's name and text in turn, each followed by a zero byte. The gate
/// computes the same over the files and refuses a bundle built from any other set, so both gates
/// always open the same projects. Kept in a static so the digits stay in the wasm as written.
/// Folding the fixtures' bytes one at a time is a long evaluation for a compiler, and a known one.
#[allow(
    long_running_const_eval,
    reason = "the fixtures are folded byte by byte, a few hundred kilobytes, once per build"
)]
static FIXTURES_DIGEST: [u8; 16] = hexadecimal(digest(&FIXTURES));

const fn digest(fixtures: &[(&str, &str)]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut fixture = 0;
    while fixture < fixtures.len() {
        let (name, text) = fixtures[fixture];
        hash = fold(fold(hash, name.as_bytes()), text.as_bytes());
        fixture += 1;
    }
    hash
}

/// The bytes, then a zero byte, folded into the hash.
const fn fold(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut position = 0;
    while position <= bytes.len() {
        let byte = if position < bytes.len() {
            bytes[position]
        } else {
            0
        };
        hash = (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
        position += 1;
    }
    hash
}

const fn hexadecimal(value: u64) -> [u8; 16] {
    let digits = b"0123456789abcdef";
    let mut text = [0; 16];
    let mut place = 0;
    while place < 16 {
        text[place] = digits[((value >> (60 - 4 * place)) & 0xf) as usize];
        place += 1;
    }
    text
}

/// The gate's tracked projects, as the native gate copies them, by name in order.
const FIXTURES: [(&str, &str); 21] = [
    (
        "arrangement",
        include_str!("../../../coordination/web/probes/fixtures/arrangement.evil"),
    ),
    (
        "bach",
        include_str!("../../../coordination/web/probes/fixtures/bach.evil"),
    ),
    (
        "bach-at-the-limit",
        include_str!("../../../coordination/web/probes/fixtures/bach-at-the-limit.evil"),
    ),
    (
        "bass",
        include_str!("../../../coordination/web/probes/fixtures/bass.evil"),
    ),
    (
        "chords-at-the-limit",
        include_str!("../../../coordination/web/probes/fixtures/chords-at-the-limit.evil"),
    ),
    (
        "chords-over-the-limit",
        include_str!("../../../coordination/web/probes/fixtures/chords-over-the-limit.evil"),
    ),
    (
        "clean",
        include_str!("../../../coordination/web/probes/fixtures/clean.evil"),
    ),
    (
        "lane-point",
        include_str!("../../../coordination/web/probes/fixtures/lane-point.evil"),
    ),
    (
        "large-kit",
        include_str!("../../../coordination/web/probes/fixtures/large-kit.evil"),
    ),
    (
        "long",
        include_str!("../../../coordination/web/probes/fixtures/long.evil"),
    ),
    (
        "missing-patch",
        include_str!("../../../coordination/web/probes/fixtures/missing-patch.evil"),
    ),
    (
        "missing-patch-muted",
        include_str!("../../../coordination/web/probes/fixtures/missing-patch-muted.evil"),
    ),
    (
        "one-track-at-the-limit",
        include_str!("../../../coordination/web/probes/fixtures/one-track-at-the-limit.evil"),
    ),
    (
        "pad-and-ten-parts",
        include_str!("../../../coordination/web/probes/fixtures/pad-and-ten-parts.evil"),
    ),
    (
        "same-pitch-overlap",
        include_str!("../../../coordination/web/probes/fixtures/same-pitch-overlap.evil"),
    ),
    (
        "saved",
        include_str!("../../../coordination/web/probes/fixtures/saved.evil"),
    ),
    (
        "take-over-a-long-render",
        include_str!("../../../coordination/web/probes/fixtures/take-over-a-long-render.evil"),
    ),
    (
        "tempo",
        include_str!("../../../coordination/web/probes/fixtures/tempo.evil"),
    ),
    (
        "three-notes",
        include_str!("../../../coordination/web/probes/fixtures/three-notes.evil"),
    ),
    (
        "twins",
        include_str!("../../../coordination/web/probes/fixtures/twins.evil"),
    ),
    (
        "two-tracks",
        include_str!("../../../coordination/web/probes/fixtures/two-tracks.evil"),
    ),
];

/// The value of `name` in the page's query string, as given.
fn query(search: &str, name: &str) -> Option<String> {
    search.trim_start_matches('?').split('&').find_map(|pair| {
        pair.strip_prefix(name)?
            .strip_prefix('=')
            .map(str::to_owned)
    })
}

/// What the page's query asked of the gate's bundle.
#[derive(Default)]
struct Settings {
    deadline_milliseconds: Option<i32>,
    frames_between_slices: Option<u32>,
    hand_over: Option<String>,
    first_request: Option<String>,
    render_in_place: bool,
}

/// A route in progress, and what it has found.
enum Route {
    /// A route that begins a second after the workstation has, so its frames are its own and
    /// not the page's start.
    Waiting {
        name: String,
        fixture_text: Option<String>,
        begins_at: f64,
    },
    EqualToInPlace {
        job: WorkerJob,
        request: wire::Request,
    },
    Draft {
        job: WorkerJob,
        expected: Option<&'static str>,
        began_at: f64,
    },
}

thread_local! {
    static SETTINGS: RefCell<Settings> = RefCell::new(Settings::default());
    static ROUTE: RefCell<Option<Route>> = const { RefCell::new(None) };
    static LAST_WORKER_MEMORY: Cell<Option<u64>> = const { Cell::new(None) };
    /// What a negative control keeps alive past the stop that should have ended it.
    static KEPT_ALIVE: RefCell<Vec<Box<dyn Any>>> = const { RefCell::new(Vec::new()) };
}

const PULSE: &[u8] = include_bytes!("../../../wasm-tests/fixtures/pulse.wav");
const PULSE_DRAFT: &str = include_str!("../../../wasm-tests/fixtures/expected/pulse-draft.json");

/// The workstation the page's query asks for: its default project, the named fixture, or the
/// generated project, with the files and the settings the query asks for.
pub fn application(
    creation: &eframe::CreationContext<'_>,
    canvas: &web_sys::HtmlCanvasElement,
) -> Result<midi_evil::StudioApp, JsValue> {
    canvas.set_attribute("data-gate-bundle", MARKER)?;
    let digest = std::str::from_utf8(&FIXTURES_DIGEST).map_err(|error| error.to_string())?;
    canvas.set_attribute("data-gate-fixtures", digest)?;
    let search = web_sys::window()
        .ok_or("the page has no window")?
        .location()
        .search()?;
    if query(&search, "shows").as_deref() == Some("desktop") {
        midi_evil::StudioApp::show_what_the_desktop_shows(&creation.egui_ctx);
    }
    let settings = Settings {
        deadline_milliseconds: query(&search, "deadline-ms").and_then(|value| value.parse().ok()),
        frames_between_slices: query(&search, "hand-over-every")
            .and_then(|value| value.parse().ok()),
        hand_over: query(&search, "hand-over"),
        first_request: query(&search, "first-request"),
        render_in_place: query(&search, "render").as_deref() == Some("in-place"),
    };
    let render_elsewhere: Box<dyn midi_evil::RenderElsewhere> = if settings.render_in_place {
        Box::new(RendersInPlace)
    } else {
        Box::new(crate::worker::PageWorkers(creation.egui_ctx.clone()))
    };
    SETTINGS.with(|current| *current.borrow_mut() = settings);
    let fixture = query(&search, "fixture");
    let generated = query(&search, "generate");
    let named_text = match (generated.as_deref(), fixture.as_deref()) {
        (Some("notes-150000"), _) => Some(("notes-150000".to_owned(), many_notes(150_000)?)),
        (Some(other), _) => return Err(format!("the gate generates no {other}").into()),
        (None, Some(name)) => {
            let (_, text) = FIXTURES
                .iter()
                .find(|(fixture, _)| *fixture == name)
                .ok_or_else(|| format!("the gate has no fixture named {name}"))?;
            Some((name.to_owned(), (*text).to_owned()))
        }
        (None, None) => None,
    };
    let mut app = match &named_text {
        None => midi_evil::StudioApp::new(
            creation,
            midi_evil::LaunchOptions::default(),
            None,
            Box::new(()),
            Box::new(crate::audio::PageOutput(creation.egui_ctx.clone())),
            Box::new(crate::midi::PageMidi::new()),
            render_elsewhere,
        ),
        Some((name, text)) => midi_evil::StudioApp::with_project_text(
            creation,
            Box::new(()),
            Box::new(crate::audio::PageOutput(creation.egui_ctx.clone())),
            Box::new(crate::midi::PageMidi::new()),
            render_elsewhere,
            &format!("{name}.evil"),
            text,
        )?,
    };
    if query(&search, "give").as_deref() == Some("large-kit") {
        let (sources, bytes) = large_kit()?;
        canvas.set_attribute("data-gate-given-bytes", &bytes.to_string())?;
        app.give_files_for_the_gate(sources);
    }
    let mut app = app.keeping_files_elsewhere(Box::new(crate::files::PageFiles::new(
        creation.egui_ctx.clone(),
        files_stand_ins(&search),
    )));
    if let Some(milliseconds) =
        query(&search, "files-deadline-ms").and_then(|value| value.parse().ok())
    {
        app.shorten_file_deadlines_for_the_gate(std::time::Duration::from_millis(milliseconds));
    }
    if let Some(broken) = query(&search, "files-control").and_then(|name| files_broken(&name)) {
        app.break_files_for_the_gate(broken);
    }
    give_the_gate_its_words(&creation.egui_ctx)?;
    if query(&search, "take-clock").as_deref() == Some("press") {
        app.begin_takes_at_the_press_for_the_gate();
    }
    if query(&search, "device-watch").as_deref() == Some("during-hand-over") {
        app.watch_the_device_while_handing_over_for_the_gate();
    }
    if let Some(name) = query(&search, "route") {
        let route = Route::Waiting {
            name,
            fixture_text: named_text.map(|(_, text)| text),
            begins_at: now() + 1_000.0,
        };
        ROUTE.with(|current| *current.borrow_mut() = Some(route));
    }
    Ok(app)
}

/// What the query asks the page's files to do in place of the browser's own.
fn files_stand_ins(search: &str) -> crate::files::StandIns {
    let asks = |name: &str, value: &str| query(search, name).as_deref() == Some(value);
    crate::files::StandIns {
        save_to_private: asks("save-to", "private"),
        save_by_download: asks("save-to", "download"),
        picker_refuses: asks("picker", "refuses"),
        hold_place: asks("place", "slow"),
        look_never: asks("look", "never"),
        stamp_unreadable_once: asks("stamp", "unreadable-once"),
        hold_download: asks("download", "slow"),
        hold_read: asks("read", "slow"),
        hold_write: asks("write", "slow") || asks("write", "never"),
        read_never: asks("read", "never"),
        write_fails: asks("write", "fails"),
    }
}

/// The application's own negative controls of the file commands, by the query's name.
fn files_broken(name: &str) -> Option<midi_evil::FilesBroken> {
    use midi_evil::FilesBroken;
    Some(match name {
        "marks-saved-without-comparing" => FilesBroken::MarksSavedWithoutComparing,
        "snapshot-replaces-the-live-project" => FilesBroken::SnapshotReplacesTheLiveProject,
        "question-takes-no-focus" => FilesBroken::QuestionTakesNoFocus,
        "question-lets-commands-through" => FilesBroken::QuestionLetsCommandsThrough,
        "body-from-the-live-project" => FilesBroken::BodyFromTheLiveProject,
        "adopts-without-looking-again" => FilesBroken::AdoptsWithoutLookingAgain,
        _ => return None,
    })
}

/// The page's two functions a row speaks to the files with: `midiEvilGateWord(what)` lets a
/// held read, write or download go on, and `midiEvilGateNextFile(name)` names the private file
/// the next place asked for is to be. Each asks for a frame.
fn give_the_gate_its_words(context: &egui::Context) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("the page has no window")?;
    let woken = context.clone();
    let word = Closure::<dyn FnMut(String)>::new(move |what: String| {
        crate::files::give_word(&what);
        woken.request_repaint();
    });
    let woken = context.clone();
    let next_file = Closure::<dyn FnMut(String)>::new(move |name: String| {
        crate::files::name_the_next_private_file(name);
        woken.request_repaint();
    });
    Reflect::set(&window, &"midiEvilGateWord".into(), word.as_ref())?;
    Reflect::set(&window, &"midiEvilGateNextFile".into(), next_file.as_ref())?;
    // The page's own functions, for the page's life.
    word.forget();
    next_file.forget();
    Ok(())
}

/// Begins the route `name`, on `fixture_text` when it renders one.
fn begin_route(
    name: &str,
    fixture_text: Option<String>,
    context: &egui::Context,
) -> Result<Route, String> {
    let began_at = now();
    Ok(match name {
        "equal-to-in-place" => {
            let text = fixture_text.ok_or("equal-to-in-place renders a fixture")?;
            let request = wire::Request::Render {
                project_text: text,
                start_tick: 0,
                end_tick: None,
                files: Vec::new(),
            };
            Route::EqualToInPlace {
                job: WorkerJob::begin(&request, context.clone()),
                request,
            }
        }
        "draft-pulse" => Route::Draft {
            job: WorkerJob::begin(
                &wire::Request::Draft {
                    file_name: "pulse.wav".to_owned(),
                    recording: PULSE.to_vec(),
                    beats_per_minute: Some(120.0),
                    grid: 16,
                },
                context.clone(),
            ),
            expected: Some(PULSE_DRAFT),
            began_at,
        },
        "draft-ten-minutes" => Route::Draft {
            job: WorkerJob::begin(
                &wire::Request::Draft {
                    file_name: "ten-minutes.wav".to_owned(),
                    recording: ten_minutes_of_clicks(),
                    beats_per_minute: None,
                    grid: 16,
                },
                context.clone(),
            ),
            expected: None,
            began_at,
        },
        other => return Err(format!("the gate has no route {other}")),
    })
}

/// What the gate's bundle publishes each frame, beside its other markers, and the route's
/// finding once it has one.
pub fn each_frame(bridge: &mut Bridge, app: &midi_evil::StudioApp, context: &egui::Context) {
    bridge.set_attribute(
        "data-transport-phase",
        phase_name(app.transport_phase()).to_owned(),
    );
    let pages = core::arch::wasm32::memory_size(0) as u64;
    bridge.set_attribute("data-wasm-memory", (pages * 65_536).to_string());
    bridge.set_attribute(
        "data-live-workers",
        crate::worker::live_workers().to_string(),
    );
    bridge.set_attribute("data-held-sounds", held::count().to_string());
    bridge.set_attribute("data-held-files", crate::held_files::count().to_string());
    let (kept_places, abandoned_writes) = crate::files::kept_and_abandoned();
    bridge.set_attribute("data-kept-places", kept_places.to_string());
    bridge.set_attribute("data-abandoned-writes", abandoned_writes.to_string());
    bridge.set_attribute(
        "data-saves-by",
        crate::files::how_the_page_saves().to_owned(),
    );
    if let Some(offered) = crate::files::last_offered() {
        bridge.set_attribute("data-offered-name", offered);
    }
    if let Some(bytes) = LAST_WORKER_MEMORY.with(Cell::get) {
        bridge.set_attribute("data-worker-memory", bytes.to_string());
    }
    let finding = ROUTE.with(|route| {
        let mut route = route.borrow_mut();
        let finding = match route.as_mut()? {
            Route::Waiting { begins_at, .. } if now() < *begins_at => return None,
            Route::Waiting {
                name, fixture_text, ..
            } => {
                let began = now();
                let begun = begin_route(name, fixture_text.take(), context);
                let finding = match &begun {
                    Ok(_) => ("data-gate-route-began", format!("{began:.0}")),
                    Err(error) => ("data-gate-route-began", format!("refused: {error}")),
                };
                *route = begun.ok();
                return Some(finding);
            }
            Route::EqualToInPlace { job, request } => {
                let outcome = job.outcome()?;
                (
                    "data-gate-equal",
                    equal_to_in_place(outcome, request.clone()),
                )
            }
            Route::Draft {
                job,
                expected,
                began_at,
            } => {
                let outcome = job.outcome()?;
                (
                    "data-gate-draft",
                    drafted(outcome, *expected, now() - *began_at),
                )
            }
        };
        *route = None;
        Some(finding)
    });
    if let Some((attribute, finding)) = finding {
        bridge.set_attribute(attribute, finding);
    }
}

fn phase_name(phase: PlayingState) -> &'static str {
    match phase {
        PlayingState::Stopped => "stopped",
        PlayingState::Rendering => "rendering",
        PlayingState::Cancelling => "cancelling",
        PlayingState::HandingOver => "handing-over",
        PlayingState::Playing => "playing",
        PlayingState::Recording => "recording",
    }
}

/// The worker's render beside the same render in place, sample for sample.
fn equal_to_in_place(outcome: Result<Answered, RenderError>, request: wire::Request) -> String {
    let rendered = match outcome {
        Ok(Answered::Rendered(success)) => success,
        Ok(Answered::Drafted(_)) => return "differ: the worker answered a draft".to_owned(),
        Err(error) => return format!("differ: the worker failed: {error}"),
    };
    let Some(held) = rendered
        .sound
        .held()
        .and_then(|sound| held::take(sound.number))
    else {
        return "differ: the worker's sound was not held".to_owned();
    };
    let wire::Answer::Rendered(in_place) = evil_render_worker::work::answer(request) else {
        return "differ: the render in place failed".to_owned();
    };
    for (channel, (worker, here)) in [
        (held.left.to_vec(), &in_place.sound.left),
        (held.right.to_vec(), &in_place.sound.right),
    ]
    .iter()
    .enumerate()
    {
        if worker.len() != here.len() {
            return format!(
                "differ: channel {channel} is {} frames, not {}",
                worker.len(),
                here.len()
            );
        }
        if let Some(frame) = worker
            .iter()
            .zip(here.iter())
            .position(|(worker, here)| worker.to_bits() != here.to_bits())
        {
            return format!("differ: channel {channel} at frame {frame}");
        }
    }
    format!("equal: {} frames", in_place.sound.left.len())
}

fn drafted(
    outcome: Result<Answered, RenderError>,
    expected: Option<&str>,
    milliseconds: f64,
) -> String {
    match (outcome, expected) {
        (Ok(Answered::Drafted(json)), Some(expected)) if json.clone() + "\n" == expected => {
            format!("equal in {milliseconds:.0} ms")
        }
        (Ok(Answered::Drafted(_)), Some(_)) => "differs from the expected draft".to_owned(),
        (Ok(Answered::Drafted(json)), None) => {
            format!("drafted {} bytes in {milliseconds:.0} ms", json.len())
        }
        (Ok(Answered::Rendered(_)), _) => "the worker answered a render".to_owned(),
        (Err(error), _) => format!("failed: {error}"),
    }
}

fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0.0, |performance| performance.now())
}

/// A project of `notes` short notes in one minute on one track, as text.
fn many_notes(notes: u64) -> Result<String, JsValue> {
    let mut project = evil_project::Project::new("notes-150000");
    project.sample_rate = 48_000;
    let instrument = project
        .add_instrument(evil_project::Instrument::synth("Many", "lead"))
        .map_err(|error| error.to_string())?;
    let ticks_a_minute = 120 * 480;
    project
        .add_track(evil_project::Track {
            name: "Many".to_owned(),
            instrument,
            notes: (0..notes)
                .map(|index| evil_project::Note {
                    pitch: 48 + (index % 36) as u8,
                    velocity: 100,
                    start_tick: index * ticks_a_minute / notes,
                    duration_ticks: 60,
                })
                .collect(),
            ..evil_project::Track::default()
        })
        .map_err(|error| error.to_string())?;
    Ok(project
        .to_json_pretty()
        .map_err(|error| error.to_string())?)
}

/// A kit of sixteen pads whose file is about 32 MiB, as `large.evilkit`, and its size. Each pad
/// plays half a second of its long sample, so its render is short whatever the file's size.
fn large_kit() -> Result<(evil_render::MemorySources, usize), JsValue> {
    let mut kit = evil_beats::DrumKit::empty("Large");
    for (index, pad) in kit.pads.iter_mut().enumerate() {
        let samples = (0..190_000)
            .map(|frame| {
                let seconds = frame as f32 / 48_000.0;
                0.5 * (-seconds * 3.0).exp()
                    * (seconds * (220.0 + 20.0 * index as f32) * std::f32::consts::TAU).sin()
            })
            .collect();
        let mut voice = evil_beats::DrumPad::new(samples, 48_000);
        voice.playback_end_frame = Some(24_000);
        *pad = Some(evil_beats::KitPad::new(voice));
    }
    let bytes = kit
        .to_json()
        .map_err(|error| error.to_string())?
        .into_bytes();
    let size = bytes.len();
    let mut sources = evil_render::MemorySources::default();
    sources.insert(evil_render::SourceKind::Kit, "large.evilkit", bytes);
    Ok((sources, size))
}

/// Ten minutes of `pulse.wav`'s kind of recording: a decaying click every half second, 22,050
/// samples a second, mono, sixteen bits.
fn ten_minutes_of_clicks() -> Vec<u8> {
    const RATE: u32 = 22_050;
    let frames = RATE as usize * 600;
    let click = RATE as usize / 100;
    let mut samples = vec![0i16; frames];
    for start in (0..frames).step_by(RATE as usize / 2) {
        for offset in 0..click.min(frames - start) {
            let decay = (-(offset as f32) / (click as f32 / 4.0)).exp();
            let tone = (offset as f32 * 1_000.0 / RATE as f32 * std::f32::consts::TAU).sin();
            samples[start + offset] = (20_000.0 * decay * tone) as i16;
        }
    }
    let data_bytes = (frames * 2) as u32;
    let mut wav = Vec::with_capacity(44 + frames * 2);
    for part in [
        b"RIFF".as_slice(),
        &(36 + data_bytes).to_le_bytes(),
        b"WAVEfmt ",
        &16u32.to_le_bytes(),
        &1u16.to_le_bytes(),
        &1u16.to_le_bytes(),
        &RATE.to_le_bytes(),
        &(RATE * 2).to_le_bytes(),
        &2u16.to_le_bytes(),
        &16u16.to_le_bytes(),
        b"data",
        &data_bytes.to_le_bytes(),
    ] {
        wav.extend_from_slice(part);
    }
    for sample in samples {
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

/// The request the first render sends: a gate request in its place when the query asks for one.
pub fn request_in_place_of(request: wire::Request) -> wire::Request {
    let first = SETTINGS.with(|settings| settings.borrow_mut().first_request.take());
    let gate = match first.as_deref() {
        Some("panic") => wire::GateRequest::Panic {
            message: "the gate asked for a panic".to_owned(),
        },
        Some("exhaust-memory") => wire::GateRequest::ExhaustMemory,
        Some("never-start") => wire::GateRequest::NeverStart,
        _ => return request,
    };
    wire::Request::Gate(gate)
}

pub fn heard_worker_memory(bytes: Option<u64>) {
    if bytes.is_some() {
        LAST_WORKER_MEMORY.with(|last| last.set(bytes));
    }
}

pub fn start_deadline_milliseconds() -> i32 {
    SETTINGS
        .with(|settings| settings.borrow().deadline_milliseconds)
        .unwrap_or(crate::worker::START_DEADLINE_MILLISECONDS)
}

pub fn slice_frames(slice: usize) -> usize {
    if hand_over_is("one-copy") {
        usize::MAX
    } else {
        slice
    }
}

pub fn frames_between_slices() -> u32 {
    SETTINGS
        .with(|settings| settings.borrow().frames_between_slices)
        .unwrap_or(1)
        .max(1)
}

pub fn hand_over_ignores_stop() -> bool {
    hand_over_is("ignores-stop")
}

pub fn sound_in_place_of(sound: crate::audio::Sound) -> crate::audio::Sound {
    if hand_over_is("through-memory") {
        sound.into_samples()
    } else {
        sound
    }
}

fn hand_over_is(name: &str) -> bool {
    SETTINGS.with(|settings| settings.borrow().hand_over.as_deref() == Some(name))
}

pub fn keep_alive(kept: Box<dyn Any>) {
    KEPT_ALIVE.with(|kept_alive| kept_alive.borrow_mut().push(kept));
}

/// Renders on the page's own thread, before the job is returned, and holds the sound as a
/// worker's would be held: the render the batch moved out of the page, put back for the
/// negative control that shows a row would see it.
struct RendersInPlace;

impl midi_evil::RenderElsewhere for RendersInPlace {
    fn begin(&mut self, request: RenderRequest) -> Box<dyn RenderHandle> {
        held::let_go_any();
        let answer = match evil_render_worker::work::answer(crate::worker::render_request(request))
        {
            wire::Answer::Rendered(output) => {
                let channels = Channels {
                    left: Float32Array::from(output.sound.left.as_slice()),
                    right: Float32Array::from(output.sound.right.as_slice()),
                };
                let encoded = wire::encode_answer(wire::Answer::Rendered(output));
                let lengths = wire::AnswerBuffers {
                    left: encoded.left.len(),
                    right: encoded.right.len(),
                    meter_blocks: encoded.meter_blocks.len(),
                };
                match wire::decode_answer(&encoded.form, lengths).map(|decoded| decoded.form) {
                    Ok(wire::AnswerForm::Rendered(rendered)) => {
                        Ok(crate::worker::held_success(rendered, held::hold(channels)))
                    }
                    _ => Err(in_place_failure("the render in place could not be read")),
                }
            }
            wire::Answer::Failed(failure) => Err(in_place_failure(&failure.message)),
            wire::Answer::Drafted { .. } => Err(in_place_failure("a render answered a draft")),
        };
        Box::new(AnsweredInPlace(Some(answer)))
    }

    fn let_go(&mut self, sound: HeldSound) {
        held::let_go(sound.number);
    }
}

fn in_place_failure(message: &str) -> RenderError {
    RenderError {
        stage: midi_evil::RenderStage::Render,
        message: message.to_owned(),
        cancelled: false,
    }
}

struct AnsweredInPlace(Option<Result<RenderSuccess, RenderError>>);

impl RenderHandle for AnsweredInPlace {
    fn answer(&mut self) -> Option<Result<RenderSuccess, RenderError>> {
        self.0.take()
    }

    fn cancel(&mut self) {
        if let Some(Ok(success)) = self.0.take()
            && let Some(sound) = success.sound.held()
        {
            held::let_go(sound.number);
        }
    }
}
