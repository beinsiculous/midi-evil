//! The gate's bundle: the workstation started from one of the gate's tracked projects, named by
//! the page's `?fixture=`, and shown as the desktop is by `?shows=desktop`. A visitor's bundle is
//! built without this module, so it has no fixtures and reads neither.
//!
//! The render worker's rows ask more of it, each by a setting of the page's query, and read what
//! it publishes beside its other markers: the transport's phase, the application's own wasm
//! memory, the workers running and the sounds held, the last worker's memory, and when the page
//! last ended a worker. The settings:
//!
//! - `deadline-ms`: the worker's start deadlines, shortened; `hand-over-every`: animation frames
//!   between one slice of a hand-over and the next, so a row can act during it;
//! - `first-request`: the first render's request made the worker's `panic`, `exhaust-memory` or
//!   `never-start` instead, or `fill-memory`, which writes every page of a mebibyte at a time
//!   until an allocation fails and says how far it got;
//! - `give=large-kit`: the application given a kit of about 32 MiB, loaded as `large.evilkit`;
//!   `generate=`, a project in place of a fixture: `notes-N`, N notes in one minute;
//!   `lane-points-N`, a track whose pitch-bend lane holds N points a sixteenth apart;
//!   `parts-20000-of-20000-notes`, a pattern of 20,000 notes in 20,000 parts;
//!   `parts-100000-too-short`, that pattern in 100,000 parts too short to keep a note of it;
//!   `parts-200-too-short`, that pattern in 200 such parts, the laid-out work's bound; and
//!   `sixteen-melodic-tracks`, more melodic instruments than MIDI has channels for; the zips'
//!   shapes, each said where it is made, `zip-dense-P-N-C`, P parts of one N-note pattern over C
//!   changes of tempo, `zip-repeats-P-N-T-L`, P parts L ticks long from bar 101 of one N-note
//!   pattern T ticks long, and `zip-shared-long-name-P-K`, P parts on a track named by K KiB;
//!   `give=patch`: the application given a synth patch file, loaded as `missing.json`, which
//!   satisfies `patches/missing.json`; each given file is held by the page and inspected on its
//!   own thread, and is a loaded file from then on, as one picked through Load files… is;
//! - the live sound's: `live-sample-limit-bytes` lowers the most bytes of samples the page sends
//!   its worklet, and `live-control=sample-limit-unheld` is the control that ignores it.
//!   `live-control=leaving-unsaid` keeps from the application that the page was left. The page
//!   publishes the live sound's standing, how many nodes it made and how often the script was
//!   asked for, and gives the row `midiEvilGateEditLivePatch(frames)`, which edits the patch in the
//!   keyboard's hands, as only the Synth view does, by a silent sample of as many frames;
//! - `route`: `equal-to-in-place` renders the fixture in a worker and in place and says whether
//!   the two are equal sample for sample; `draft-pulse` and `draft-ten-minutes` post a recording,
//!   as a `Blob`, to a worker for its recovery draft;
//! - the drafts': `draft-frames` and `draft-text-bytes` shrink the limits a worker drafts within,
//!   and `draft-read=fails`, `=short`, `=held` and `=slow` make the worker's read of the
//!   recording fail, come up a byte short, never finish or begin fifteen seconds late; the page publishes the bytes the last read said, and
//!   gives the row `midiEvilGateGiveFile(blob, name, size)`, which answers the pick waiting with a
//!   `Blob` the row made, said to be `size` bytes when the row gives one;
//! - `inspection=slow`: each inspection's worker started and its request held for the gate's word
//!   `inspection`, so a row can act during a load for as long as it needs;
//! - the files' stand-ins, for the rows of the files group: `save-to=private` writes into the
//!   origin's private file system in place of the picker, `save-to=download` downloads,
//!   `picker=refuses` refuses as a picker does, on a page `framed=yes` takes to be framed, and
//!   `picker=refuses-unless-named` refuses unless the gate has named the next private file;
//!   `look-at-choice=fails` and `=never` fail or hold the look at a made file's chosen place, and
//!   `=slow` holds the look again when its body is given for the gate's word;
//!   `place=absent` leaves a chosen private file absent until it is written; `place=slow`,
//!   `read=slow`, `write=slow` and `download=slow` hold a private file's choice, a read, a write's
//!   close and a download for the gate's word, `write=never` a close until then too, `read=never`
//!   a read for good, `look=never` the look at a kept place's file for good,
//!   `stamp=unreadable-once` leaves the first closed write's time and size unrecorded, and
//!   `write=fails` fails a write; `files-deadline-ms` shortens the file deadlines. The bundle
//!   publishes the files held, the places kept, the writes abandoned, the name last offered and
//!   how the page saves, which the gate takes from it rather than from the browser's name;
//! - the negative controls, each the application doing what it must not: `render=in-place`,
//!   `hand-over=one-copy`, `hand-over=through-memory`, `hand-over=ignores-stop`,
//!   `take-clock=press`, `device-watch=during-hand-over` and `kept-voices=unbounded`, whose
//!   worker keeps every voice a render meets whatever its bytes; and the files' `files-control=`
//!   `marks-saved-without-comparing`, `snapshot-replaces-the-live-project`,
//!   `question-takes-no-focus`, `question-lets-commands-through`, `body-from-the-live-project`,
//!   `adopts-without-looking-again`, `import-adopts-without-looking-again`, `export-marks-saved`,
//!   `written-without-comparing`, `leaves-without-asking`, `blob-kept`,
//!   `made-over-the-project`, `draft-adopts-saved` and `draft-adopts-without-asking`; the drafts'
//!   `draft-control=` `through-memory`, whose recording is read into the application's memory and
//!   posted as bytes, `not-cancelled`, whose cancel leaves the worker running, `read-unbounded`,
//!   whose worker reads the whole file, and `limits-unheld`, whose worker is given no limits; and
//!   the made files'
//!   `export-on-the-page`, whose bytes are made in the command's frame, and `wav-through-memory`,
//!   whose worker answers with channels the application makes the WAV of;
//! - the zips': `zip-limit-bytes` and `zip-limit-entries` change what the application judges a
//!   zip by and puts in its request, `zip-worker-limit-bytes` and `zip-worker-limit-entries` the
//!   request alone; `zip-store-limit-bytes` fills the worker's store after that many bytes, writing
//!   short or, with `zip-store-throws=yes`, throwing the quota's error; `zip-no-store=yes` refuses
//!   the private file system to the page and the worker, `zip-store-question=slow` holds the
//!   page's question of it for the word `store`, and `zip-prefill=yes` leaves four mebibytes in the
//!   worker's file when it is opened. `zip-breakage=` names, comma-separated, what the worker's
//!   work does wrong — `fail-entry-N` the Nth entry's render failed in its stead, `panic-entry-N`
//!   the worker trapping as it reaches the Nth, and the controls
//!   `crc-of-zeros`, `size-wrong-in-the-directory`, `bytes-limit-unheld`,
//!   `entries-limit-unheld`, `write-count-unread`, `file-not-cut` and
//!   `quota-taken-for-a-failure`; `zip-control=` names the page's controls,
//!   `never-removed`, `sweep-takes-held`, `last-download-kept`, `download-removed-at-once`,
//!   `mark-never-written`, `handed-before-mark`, `batch-not-cancelled`,
//!   `begin-without-deadline`, `mark-unread-as-absent`, `made-in-store-kept-at-leave`,
//!   `zip-making-unheard-at-leave` and `store-error-latched`; and
//!   `files-control=` the application's, `zip-estimate-skipped`, `muted-stems-files-left-out`,
//!   `muted-track-left-out-of-the-estimate`, `time-read-when-the-place-is-ready`,
//!   `pattern-read-for-every-part`, `zip-beside-an-unsettled-write`, `events-bound-skipped`,
//!   `repeats-uncounted`, `tempo-bound-skipped`, `events-left-out-of-the-tempo-work`,
//!   `take-judged-once`, `tails-uncharged`, `names-slugged-for-every-entry`,
//!   `archive-counted-without-tails`, `work-uncounted` and `work-term-left-out`; the Pads view's
//!   `files-control=` the application's `put-without-looking-again`,
//!   `put-in-whatever-bank-is-shown`, `kit-replaced-for-others-unasked`,
//!   `bank-linked-to-the-selected`, `bank-replaced-without-asking`, `bank-limits-skipped`,
//!   `another-tracks-bank-shown` and `pads-sound-uncounted`; the sound files'
//!   `files-control=` the application's
//!   `files-sizes-ignored`, `file-counted-once`, `posted-file-left-out`,
//!   `reference-compared-whole`, `reference-split-on-slash-alone`, `loaded-emptied-at-adoption`,
//!   `reference-rewritten-where-satisfied`, `assigned-to-the-selected`,
//!   `inspection-not-ended-at-cancel`, `refused-files-kept`, `forgetting-keeps-the-file`,
//!   `chooser-is-an-operation`, `storage-written`, `aliases-are-choices`,
//!   `waiting-requests-files-let-go`, `export-gathers-every-instrument` and
//!   `gathered-by-mute-alone`, and the page's `crc-not-compared`, whose
//!   worker parses a loaded file without comparing its CRC-32, `tail-from-the-stored-envelope`,
//!   whose inspection's worker answers a patch's tail as its stored envelope's release alone,
//!   `pick-inspected-in-one-request`, whose inspection's worker is given every file the page
//!   holds, `bytes-read-on-the-page`, whose page reads each inspected file into the application's
//!   memory and keeps it, `copy-kept-per-play`, whose page does so with every file each
//!   render is given, and `zip-files-taken-once-begun`, whose zip looks for its files only once
//!   its store is open; the bundle publishes how many sound files are loaded. The
//!   page's `midiEvilGateSweepsEnded()` counts the sweeps of the made zips' directory ended, the
//!   start's and each before a made file begins; its `midiEvilGateMoveClock(milliseconds)` moves
//!   its wall clock ahead, as
//!   `zip-clock-ahead-ms` does from the start; `zip-mark=fails` fails a download's mark, and
//!   `zip-mark-read=fails` its reading; `zip-begin=never` holds a zip's beginning before its
//!   worker exists, for ever, and `zip-begin=held` until the word `begin`; `zip-take=held` holds
//!   the taking of a made zip's file until the word `take`;
//!   `zip-store-error=NAME` refuses the page's private file system with an error of that name;
//!   and the bundle
//!   publishes the zips kept for a download's hour, the removals left behind, the references
//!   of the files the last made file's request gave its worker, the words waited for, and how
//!   many places have been asked for.

use std::any::Any;
use std::cell::{Cell, RefCell};

use eframe::egui;
use evil_render_worker::wire;
use midi_evil::{
    DraftHandle, Drafted, FailedDraft, FileHandle, FileMade, FileNotMade, HeldFile, HeldSound,
    Made, PlayingState, RenderError, RenderHandle, RenderRequest, RenderSuccess,
};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::Blob;
use web_sys::js_sys::{Array, Float32Array, Reflect, Uint8Array};

use crate::bridge::Bridge;
use crate::held::{self, Channels};
use crate::meters::ChannelMeasures;
use crate::worker::{Answered, PageDraft, WorkerJob};
use midi_evil::painted_bars::{self, BarsBroken};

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
const FIXTURES: [(&str, &str); 31] = [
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
        "keyboard",
        include_str!("../../../coordination/web/probes/fixtures/keyboard.evil"),
    ),
    (
        "lane-point",
        include_str!("../../../coordination/web/probes/fixtures/lane-point.evil"),
    ),
    (
        "lanes",
        include_str!("../../../coordination/web/probes/fixtures/lanes.evil"),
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
        "mixer",
        include_str!("../../../coordination/web/probes/fixtures/mixer.evil"),
    ),
    (
        "native-only-automation",
        include_str!("../../../coordination/web/probes/fixtures/native-only-automation.evil"),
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
        "pads",
        include_str!("../../../coordination/web/probes/fixtures/pads.evil"),
    ),
    (
        "pads-kits",
        include_str!("../../../coordination/web/probes/fixtures/pads-kits.evil"),
    ),
    (
        "quiet-for-a-section",
        include_str!("../../../coordination/web/probes/fixtures/quiet-for-a-section.evil"),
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
        "synth",
        include_str!("../../../coordination/web/probes/fixtures/synth.evil"),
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
    (
        "zip-four-tracks",
        include_str!("../../../coordination/web/probes/fixtures/zip-four-tracks.evil"),
    ),
    (
        "zip-hostile-names",
        include_str!("../../../coordination/web/probes/fixtures/zip-hostile-names.evil"),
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
    draft_frames: Option<u64>,
    draft_text_bytes: Option<u64>,
    draft_read: Option<String>,
    draft_control: Option<String>,
    /// Whether each inspection's request waits for the gate's word.
    inspections_held: bool,
    /// The negative control whose worker parses a loaded file without comparing its CRC-32.
    crc_uncompared: bool,
    /// The negative control whose inspection's worker is given every file the page holds.
    pick_inspected_together: bool,
    /// The negative control whose page reads each inspected file and keeps its bytes.
    bytes_read_on_the_page: bool,
    /// The negative control whose page reads every file a render is given and keeps its bytes.
    copy_kept_per_play: bool,
    /// The negative control whose zip looks for its files only once its store is open.
    zip_files_taken_once_begun: bool,
    /// The negative control whose inspections answer a patch's tail as its stored envelope's
    /// release alone.
    tail_from_the_stored_envelope: bool,
    /// The negative control whose renders keep every voice they meet, whatever its bytes.
    kept_voices_unbounded: bool,
    progress_unsaid: bool,
    /// The negative control whose every reading of the meters takes twice a frame's bound.
    bars_read_slowly: bool,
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
        job: PageDraft,
        expected: Option<&'static str>,
        began_at: f64,
    },
}

thread_local! {
    static SETTINGS: RefCell<Settings> = RefCell::new(Settings::default());
    static ROUTE: RefCell<Option<Route>> = const { RefCell::new(None) };
    static LAST_WORKER_MEMORY: Cell<Option<u64>> = const { Cell::new(None) };
    /// When the page last ended a worker, by the page's clock.
    static WORKER_ENDED_AT: Cell<Option<f64>> = const { Cell::new(None) };
    /// What a negative control keeps alive past the stop that should have ended it.
    static KEPT_ALIVE: RefCell<Vec<Box<dyn Any>>> = const { RefCell::new(Vec::new()) };
    /// The bytes the last draft's worker said it read.
    static LAST_READ: Cell<Option<u64>> = const { Cell::new(None) };
    /// The references of the files the last made file's request gave its worker.
    static LAST_GIVEN: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The frames of the sample the keyboard's patch is to be edited by.
    static LIVE_EDIT: Cell<Option<usize>> = const { Cell::new(None) };
}

const PULSE: &[u8] = include_bytes!("../../../wasm-tests/fixtures/pulse.wav");
const PULSE_DRAFT: &str = include_str!("../../../wasm-tests/fixtures/expected/pulse-draft.json");
/// The synth patch `give=patch` gives the application, under the name `missing-patch-muted` asks.
const HELD_PATCH: &[u8] = include_bytes!("../../../wasm-tests/fixtures/lead.json");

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
    if let Some(refusal) = given_where_nothing_reads_it(&search) {
        canvas.set_attribute("data-gate-refused", &refusal)?;
        return Err(refusal.into());
    }
    let settings = Settings {
        deadline_milliseconds: query(&search, "deadline-ms").and_then(|value| value.parse().ok()),
        frames_between_slices: query(&search, "hand-over-every")
            .and_then(|value| value.parse().ok()),
        hand_over: query(&search, "hand-over"),
        first_request: query(&search, "first-request"),
        render_in_place: query(&search, "render").as_deref() == Some("in-place"),
        draft_frames: query(&search, "draft-frames").and_then(|value| value.parse().ok()),
        draft_text_bytes: query(&search, "draft-text-bytes").and_then(|value| value.parse().ok()),
        draft_read: query(&search, "draft-read"),
        draft_control: query(&search, "draft-control"),
        inspections_held: query(&search, "inspection").as_deref() == Some("slow"),
        crc_uncompared: query(&search, "files-control").as_deref() == Some("crc-not-compared"),
        pick_inspected_together: query(&search, "files-control").as_deref()
            == Some("pick-inspected-in-one-request"),
        bytes_read_on_the_page: query(&search, "files-control").as_deref()
            == Some("bytes-read-on-the-page"),
        copy_kept_per_play: query(&search, "files-control").as_deref()
            == Some("copy-kept-per-play"),
        zip_files_taken_once_begun: query(&search, "files-control").as_deref()
            == Some("zip-files-taken-once-begun"),
        tail_from_the_stored_envelope: query(&search, "files-control").as_deref()
            == Some("tail-from-the-stored-envelope"),
        kept_voices_unbounded: query(&search, "kept-voices").as_deref() == Some("unbounded"),
        progress_unsaid: query(&search, "progress").as_deref() == Some("unsaid"),
        bars_read_slowly: query(&search, "bars-control").as_deref() == Some("bars-read-slowly"),
    };
    match query(&search, "bars-control").as_deref() {
        Some("bars-painted-empty") => {
            painted_bars::break_them(&creation.egui_ctx, BarsBroken::PaintedEmpty);
        }
        Some("bars-kept-after-stop") => {
            painted_bars::break_them(&creation.egui_ctx, BarsBroken::KeptAfterStop);
        }
        _ => {}
    }
    if query(&search, "live-control").as_deref() != Some("sample-limit-unheld")
        && let Some(bytes) =
            query(&search, "live-sample-limit-bytes").and_then(|value| value.parse().ok())
    {
        crate::live::limit_samples_for_the_gate(bytes);
    }
    if query(&search, "live-control").as_deref() == Some("leaving-unsaid") {
        crate::live::leave_the_leaving_unsaid_for_the_gate();
    }
    let render_elsewhere: Box<dyn midi_evil::RenderElsewhere> = if settings.render_in_place {
        Box::new(RendersInPlace)
    } else {
        match query(&search, "files-control").as_deref() {
            Some("export-on-the-page") => Box::new(FilesMadeOnThePage {
                workers: crate::worker::PageWorkers(creation.egui_ctx.clone()),
                through_memory: false,
            }),
            Some("wav-through-memory") => Box::new(FilesMadeOnThePage {
                workers: crate::worker::PageWorkers(creation.egui_ctx.clone()),
                through_memory: true,
            }),
            _ => Box::new(crate::worker::PageWorkers(creation.egui_ctx.clone())),
        }
    };
    SETTINGS.with(|current| *current.borrow_mut() = settings);
    crate::made_zips::set_for_the_gate(zips_asked(&search));
    crate::made_zips::ask_and_sweep_at_start();
    let fixture = query(&search, "fixture");
    let generate = query(&search, "generate");
    let named_text = match (generate.as_deref(), fixture.as_deref()) {
        (Some(name), _) => Some((name.to_owned(), generated(name)?)),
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
    match query(&search, "give").as_deref() {
        Some("large-kit") => {
            let bytes = large_kit()?;
            canvas.set_attribute("data-gate-given-bytes", &bytes.len().to_string())?;
            give_loaded(
                &mut app,
                evil_render::SourceKind::Kit,
                "large.evilkit",
                bytes,
            )?;
        }
        Some("patch") => give_loaded(
            &mut app,
            evil_render::SourceKind::Patch,
            "missing.json",
            HELD_PATCH.to_vec(),
        )?,
        _ => {}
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
    let number = |name: &str| query(&search, name).and_then(|value| value.parse::<u64>().ok());
    if number("zip-limit-bytes").is_some() || number("zip-limit-entries").is_some() {
        app.limit_zips_for_the_gate(number("zip-limit-bytes"), number("zip-limit-entries"));
    }
    if number("zip-worker-limit-bytes").is_some() || number("zip-worker-limit-entries").is_some() {
        app.limit_the_zip_worker_for_the_gate(
            number("zip-worker-limit-bytes"),
            number("zip-worker-limit-entries"),
        );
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

/// The refusal of a query that gives the application a loaded file beside a road that renders on
/// the page's own thread: a render is given no file on the page, so the road could only
/// fail as a sound it cannot find, which would hide what the row asked of it.
fn given_where_nothing_reads_it(search: &str) -> Option<String> {
    let given = query(search, "give")?;
    let road = if query(search, "render").as_deref() == Some("in-place") {
        "render=in-place"
    } else if query(search, "route").as_deref() == Some("equal-to-in-place") {
        "route=equal-to-in-place"
    } else if query(search, "files-control").as_deref() == Some("export-on-the-page") {
        "files-control=export-on-the-page"
    } else {
        return None;
    };
    Some(format!(
        "the gate refuses give={given} beside {road}: a road in place reads no loaded file"
    ))
}

/// What the query asks the page's files to do in place of the browser's own.
fn files_stand_ins(search: &str) -> crate::files::StandIns {
    let asks = |name: &str, value: &str| query(search, name).as_deref() == Some(value);
    crate::files::StandIns {
        save_to_private: asks("save-to", "private"),
        save_by_download: asks("save-to", "download"),
        picker_refuses: asks("picker", "refuses"),
        picker_refuses_unless_named: asks("picker", "refuses-unless-named"),
        framed: asks("framed", "yes"),
        look_at_choice_fails: asks("look-at-choice", "fails"),
        look_at_choice_never: asks("look-at-choice", "never"),
        hold_comparison: asks("look-at-choice", "slow"),
        hold_place: asks("place", "slow"),
        place_absent: asks("place", "absent"),
        look_never: asks("look", "never"),
        stamp_unreadable_once: asks("stamp", "unreadable-once"),
        hold_download: asks("download", "slow"),
        hold_read: asks("read", "slow"),
        hold_write: asks("write", "slow") || asks("write", "never"),
        read_never: asks("read", "never"),
        write_fails: asks("write", "fails"),
    }
}

/// What the query asks of the zips' store and worker.
fn zips_asked(search: &str) -> crate::made_zips::GateZips {
    let asks = |name: &str, value: &str| query(search, name).as_deref() == Some(value);
    crate::made_zips::GateZips {
        control: query(search, "zip-control"),
        no_store: asks("zip-no-store", "yes"),
        store_error: query(search, "zip-store-error"),
        store_question_held: asks("zip-store-question", "slow"),
        store_limit_bytes: query(search, "zip-store-limit-bytes")
            .and_then(|value| value.parse().ok()),
        store_throws: asks("zip-store-throws", "yes"),
        prefill: asks("zip-prefill", "yes"),
        breakage: query(search, "zip-breakage").unwrap_or_default(),
        mark_fails: asks("zip-mark", "fails"),
        mark_read_fails: asks("zip-mark-read", "fails"),
        begin_never_settles: asks("zip-begin", "never"),
        begin_held: asks("zip-begin", "held"),
        take_held: asks("zip-take", "held"),
        clock_ahead_milliseconds: query(search, "zip-clock-ahead-ms")
            .and_then(|value| value.parse().ok())
            .unwrap_or_default(),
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
        "adopts-without-looking-again" | "import-adopts-without-looking-again" => {
            FilesBroken::AdoptsWithoutLookingAgain
        }
        "export-marks-saved" => FilesBroken::ExportMarksSaved,
        "written-without-comparing" => FilesBroken::WrittenWithoutComparing,
        "leaves-without-asking" => FilesBroken::LeavesWithoutAsking,
        "blob-kept" => FilesBroken::BlobKept,
        "made-over-the-project" => FilesBroken::MadeOverTheProject,
        "draft-adopts-saved" => FilesBroken::DraftAdoptsSaved,
        "draft-adopts-without-asking" => FilesBroken::DraftAdoptsWithoutAsking,
        "zip-estimate-skipped" => FilesBroken::ZipEstimateSkipped,
        "muted-stems-files-left-out" => FilesBroken::MutedStemsFilesLeftOut,
        "muted-track-left-out-of-the-estimate" => FilesBroken::MutedTrackLeftOutOfTheEstimate,
        "time-read-when-the-place-is-ready" => FilesBroken::TimeReadWhenThePlaceIsReady,
        "pattern-read-for-every-part" => FilesBroken::PatternReadForEveryPart,
        "zip-beside-an-unsettled-write" => FilesBroken::ZipBesideAnUnsettledWrite,
        "events-bound-skipped" => FilesBroken::EventsBoundSkipped,
        "take-judged-once" => FilesBroken::TakeJudgedOnce,
        "tails-uncharged" => FilesBroken::TailsUncharged,
        "repeats-uncounted" => FilesBroken::RepeatsUncounted,
        "tempo-bound-skipped" => FilesBroken::TempoBoundSkipped,
        "events-left-out-of-the-tempo-work" => FilesBroken::EventsLeftOutOfTheTempoWork,
        "names-slugged-for-every-entry" => FilesBroken::NamesSluggedForEveryEntry,
        "files-sizes-ignored" => FilesBroken::FilesSizesIgnored,
        "file-counted-once" => FilesBroken::FileCountedOnce,
        "posted-file-left-out" => FilesBroken::PostedFileLeftOut,
        "reference-compared-whole" => FilesBroken::ReferenceComparedWhole,
        "reference-split-on-slash-alone" => FilesBroken::ReferenceSplitOnSlashAlone,
        "loaded-emptied-at-adoption" => FilesBroken::LoadedEmptiedAtAdoption,
        "reference-rewritten-where-satisfied" => FilesBroken::ReferenceRewrittenWhereSatisfied,
        "assigned-to-the-selected" => FilesBroken::AssignedToTheSelected,
        "inspection-not-ended-at-cancel" => FilesBroken::InspectionNotEndedAtCancel,
        "refused-files-kept" => FilesBroken::RefusedFilesKept,
        "forgetting-keeps-the-file" => FilesBroken::ForgettingKeepsTheFile,
        "chooser-is-an-operation" => FilesBroken::ChooserIsAnOperation,
        "storage-written" => FilesBroken::StorageWritten,
        "aliases-are-choices" => FilesBroken::AliasesAreChoices,
        "waiting-requests-files-let-go" => FilesBroken::WaitingRequestsFilesLetGo,
        "export-gathers-every-instrument" => FilesBroken::ExportGathersEveryInstrument,
        "gathered-by-mute-alone" => FilesBroken::GatheredByMuteAlone,
        "work-uncounted" => FilesBroken::WorkUncounted,
        "work-term-left-out" => FilesBroken::WorkTermLeftOut,
        "archive-counted-without-tails" => FilesBroken::ArchiveCountedWithoutTails,
        "put-without-looking-again" => FilesBroken::PutWithoutLookingAgain,
        "put-in-whatever-bank-is-shown" => FilesBroken::PutInWhateverBankIsShown,
        "kit-replaced-for-others-unasked" => FilesBroken::KitReplacedForOthersUnasked,
        "bank-linked-to-the-selected" => FilesBroken::BankLinkedToTheSelected,
        "bank-replaced-without-asking" => FilesBroken::BankReplacedWithoutAsking,
        "bank-limits-skipped" => FilesBroken::BankLimitsSkipped,
        "another-tracks-bank-shown" => FilesBroken::AnotherTracksBankShown,
        "pads-sound-uncounted" => FilesBroken::PadsSoundUncounted,
        "drafts-samples-uncounted" => FilesBroken::DraftsSamplesUncounted,
        "section-length-judged-once-rendered" => FilesBroken::SectionLengthJudgedOnceRendered,
        "section-let-go-untaken" => FilesBroken::SectionLetGoUntaken,
        _ => return None,
    })
}

/// The page's three functions a row speaks to the files with: `midiEvilGateWord(what)` lets a
/// held read, write or download go on, `midiEvilGateNextFile(name)` names the private file the
/// next place asked for is to be, and `midiEvilGateGiveFile(blob, name, size)` answers the pick
/// waiting, saying whether one was. Each asks for a frame.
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
    let woken = context.clone();
    let give_file = Closure::<dyn FnMut(Blob, String, JsValue) -> bool>::new(
        move |blob: Blob, name: String, size: JsValue| {
            let given = crate::files::give_file(blob, name, size.as_f64());
            woken.request_repaint();
            given
        },
    );
    Reflect::set(&window, &"midiEvilGateWord".into(), word.as_ref())?;
    Reflect::set(&window, &"midiEvilGateNextFile".into(), next_file.as_ref())?;
    Reflect::set(&window, &"midiEvilGateGiveFile".into(), give_file.as_ref())?;
    let woken = context.clone();
    let move_clock = Closure::<dyn FnMut(f64)>::new(move |milliseconds: f64| {
        crate::made_zips::move_the_clock_for_the_gate(milliseconds);
        woken.request_repaint();
    });
    Reflect::set(
        &window,
        &"midiEvilGateMoveClock".into(),
        move_clock.as_ref(),
    )?;
    move_clock.forget();
    // Read at once rather than published at a frame: a row reads it from a page it is not
    // looking at, whose frames may wait.
    let sweeps_ended =
        Closure::<dyn FnMut() -> f64>::new(|| crate::made_zips::sweeps_ended() as f64);
    Reflect::set(
        &window,
        &"midiEvilGateSweepsEnded".into(),
        sweeps_ended.as_ref(),
    )?;
    sweeps_ended.forget();
    let woken = context.clone();
    let edit_live_patch = Closure::<dyn FnMut(f64)>::new(move |frames: f64| {
        LIVE_EDIT.set(Some(frames as usize));
        woken.request_repaint();
    });
    Reflect::set(
        &window,
        &"midiEvilGateEditLivePatch".into(),
        edit_live_patch.as_ref(),
    )?;
    edit_live_patch.forget();
    Reflect::set(&window, &"midiEvilGateBars".into(), &Array::new())?;
    // The page's own functions, for the page's life.
    word.forget();
    next_file.forget();
    give_file.forget();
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
            job: draft_of_a_blob("pulse.wav", PULSE, Some(120.0), context)?,
            expected: Some(PULSE_DRAFT),
            began_at,
        },
        "draft-ten-minutes" => Route::Draft {
            job: draft_of_a_blob("ten-minutes.wav", &ten_minutes_of_clicks(), None, context)?,
            expected: None,
            began_at,
        },
        other => return Err(format!("the gate has no route {other}")),
    })
}

/// Makes the edit of the keyboard's patch a row asked for, before the frame that plays it.
pub fn before_each_frame(app: &mut midi_evil::StudioApp) {
    if let Some(frames) = LIVE_EDIT.take() {
        app.edit_the_live_patch_for_the_gate(frames);
    }
}

/// Adds this frame's painted bars to the page's `midiEvilGateBars`: the page's clock, the audio's
/// clock in seconds, how full each bar was from 0 to 1, and the transport's phase as the frame left
/// it. A frame that painted none adds nothing.
fn note_the_bars(context: &egui::Context, phase: &str) {
    /// The frames kept: some minutes of them.
    const KEPT_FRAMES: u32 = 20_000;
    let shares = painted_bars::take(context);
    if shares.is_empty() {
        return;
    }
    let Some(frames) = web_sys::window()
        .and_then(|window| Reflect::get(&window, &"midiEvilGateBars".into()).ok())
        .and_then(|frames| frames.dyn_into::<Array>().ok())
        .filter(|frames| frames.length() < KEPT_FRAMES)
    else {
        return;
    };
    let heard_at = crate::audio::clock_seconds().unwrap_or(0.0);
    let shares: Array = shares
        .into_iter()
        .map(|share| JsValue::from_f64(f64::from(share)))
        .collect();
    frames.push(&Array::of4(
        &now().into(),
        &heard_at.into(),
        &shares,
        &phase.into(),
    ));
}

/// Spins for twice a frame's bound, for the negative control that shows a slow reading is seen.
pub fn before_a_meter_is_read() {
    if SETTINGS.with(|settings| settings.borrow().bars_read_slowly) {
        let until = now() + 100.0;
        while now() < until {}
    }
}

/// What the gate's bundle publishes each frame, beside its other markers, and the route's
/// finding once it has one.
pub fn each_frame(bridge: &mut Bridge, app: &midi_evil::StudioApp, context: &egui::Context) {
    note_the_bars(context, phase_name(app.transport_phase()));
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
    bridge.set_attribute(
        "data-loaded-files",
        app.loaded_files_for_the_gate().to_string(),
    );
    let (live, scripts_asked) = crate::live::published_for_the_gate();
    bridge.set_attribute("data-live-sound", live.standing.to_owned());
    bridge.set_attribute("data-live-nodes-made", live.nodes_made.to_string());
    bridge.set_attribute("data-live-pads", live.pads.standing.to_owned());
    for (name, count) in [
        ("data-live-sounds-sent", live.sounds_sent),
        ("data-live-sound-samples-sent", live.sound_samples_sent),
        ("data-live-pads-kits-sent", live.pads.kits_sent),
        ("data-live-pads-samples-sent", live.pads.samples_sent),
        ("data-live-pads-inputs-sent", live.pads.inputs_sent),
        ("data-live-pads-repeats-heard", live.pads.repeats_heard),
    ] {
        bridge.set_attribute(name, count.to_string());
    }
    bridge.set_attribute("data-live-scripts-asked", scripts_asked.to_string());
    let (kept_places, abandoned_writes) = crate::files::kept_and_abandoned();
    bridge.set_attribute("data-kept-places", kept_places.to_string());
    bridge.set_attribute("data-abandoned-writes", abandoned_writes.to_string());
    let (zips_downloaded, zip_removals_left) = crate::made_zips::kept_and_left_behind();
    bridge.set_attribute("data-zips-downloaded", zips_downloaded.to_string());
    bridge.set_attribute("data-zip-removals-left", zip_removals_left.to_string());
    bridge.set_attribute(
        "data-saves-by",
        crate::files::how_the_page_saves().to_owned(),
    );
    bridge.set_attribute(
        "data-places-asked",
        crate::files::places_asked().to_string(),
    );
    if let Some(offered) = crate::files::last_offered() {
        bridge.set_attribute("data-offered-name", offered);
    }
    if let Some(bytes) = LAST_WORKER_MEMORY.with(Cell::get) {
        bridge.set_attribute("data-worker-memory", bytes.to_string());
    }
    if let Some(ended_at) = WORKER_ENDED_AT.with(Cell::get) {
        bridge.set_attribute("data-worker-ended-at", ended_at.to_string());
    }
    if let Some(bytes) = LAST_READ.with(Cell::get) {
        bridge.set_attribute("data-read-bytes", bytes.to_string());
    }
    bridge.set_attribute("data-words-waited", crate::files::words_waited());
    if let Some(references) = LAST_GIVEN.with(|given| given.borrow().clone()) {
        bridge.set_attribute("data-given-references", references);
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
                let outcome = job.answer()?;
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
        Ok(Answered::Drafted(_) | Answered::DraftRefused(_)) => {
            return "differ: the worker answered a draft".to_owned();
        }
        Ok(Answered::Made(_) | Answered::MadeInStore { .. } | Answered::ZipRefused(_)) => {
            return "differ: the worker answered a file".to_owned();
        }
        Ok(Answered::Inspected(_)) => {
            return "differ: the worker answered an inspection".to_owned();
        }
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

/// A draft of `bytes`, posted to a worker as a `Blob` named `name`, as a picked recording is.
fn draft_of_a_blob(
    name: &str,
    bytes: &[u8],
    beats_per_minute: Option<f64>,
    context: &egui::Context,
) -> Result<PageDraft, String> {
    let blob = blob_of(bytes).map_err(|error| crate::describe(&error))?;
    let recording = HeldFile {
        name: name.to_owned(),
        size: bytes.len() as u64,
        number: 0,
    };
    Ok(PageDraft::new(
        WorkerJob::begin_draft(&blob, &recording, beats_per_minute, 16, context.clone()),
        name,
    ))
}

fn drafted(
    outcome: Result<Drafted, RenderError>,
    expected: Option<&str>,
    milliseconds: f64,
) -> String {
    match (outcome, expected) {
        (Ok(drafted), Some(expected)) => match differs_from_expected(&drafted, expected) {
            None => format!("equal in {milliseconds:.0} ms"),
            Some(difference) => format!("differs from the expected draft: {difference}"),
        },
        (Ok(drafted), None) => format!(
            "drafted {} bytes in {milliseconds:.0} ms",
            drafted.project_text.len()
        ),
        (Err(error), _) => format!("failed: {error}"),
    }
}

/// Where a draft differs from the desktop's draft of the same recording: its project, value for
/// value, and its report's figures, each as the desktop writes it.
fn differs_from_expected(drafted: &Drafted, expected: &str) -> Option<String> {
    let expected: serde_json::Value = match serde_json::from_str(expected) {
        Ok(value) => value,
        Err(error) => return Some(format!("the expected draft is unreadable: {error}")),
    };
    let project: serde_json::Value = match serde_json::from_str(&drafted.project_text) {
        Ok(value) => value,
        Err(error) => return Some(format!("the project is unreadable: {error}")),
    };
    if project != expected["project"] {
        return Some("the project".to_owned());
    }
    // A figure is compared as the desktop's text of it, read back, so a float is compared as the
    // same digits read the same way.
    let as_written = |value: serde_json::Value| -> serde_json::Value {
        serde_json::from_str(&value.to_string()).unwrap_or(serde_json::Value::Null)
    };
    let figures = &drafted.figures;
    let candidates: Vec<serde_json::Value> = figures
        .tempo_candidates
        .iter()
        .map(|candidate| {
            serde_json::json!({ "bpm": candidate.beats_per_minute, "score": candidate.score })
        })
        .collect();
    for (name, ours) in [
        ("bpm", serde_json::json!(figures.beats_per_minute)),
        ("grid", serde_json::json!(figures.grid)),
        ("note_count", serde_json::json!(figures.note_count)),
        (
            "quantization_origin_seconds",
            serde_json::json!(figures.quantization_origin_seconds),
        ),
        ("tempo_candidates", serde_json::Value::Array(candidates)),
    ] {
        if as_written(ours) != expected[name] {
            return Some(format!("its {name}"));
        }
    }
    None
}

fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0.0, |performance| performance.now())
}

/// The project `generate=` names, as text.
fn generated(name: &str) -> Result<String, JsValue> {
    if let Some(notes) = name
        .strip_prefix("notes-")
        .and_then(|count| count.parse().ok())
    {
        return many_notes(name, notes);
    }
    if let Some(points) = name
        .strip_prefix("lane-points-")
        .and_then(|count| count.parse().ok())
    {
        return lane_of_points(name, points);
    }
    if let Some(shape) = name.strip_prefix("zip-shared-long-name-") {
        let (parts, kibibytes) = shape
            .split_once('-')
            .and_then(|(parts, kibibytes)| Some((parts.parse().ok()?, kibibytes.parse().ok()?)))
            .ok_or_else(|| format!("the gate generates no {name}"))?;
        let project =
            shared_long_name(name, parts, kibibytes).map_err(|error| error.to_string())?;
        return Ok(project
            .to_json_pretty()
            .map_err(|error| error.to_string())?);
    }
    if let Some(shape) = name.strip_prefix("zip-repeats-") {
        let counts: Vec<u64> = shape
            .split('-')
            .map(|count| {
                count
                    .parse()
                    .map_err(|_| format!("the gate generates no {name}"))
            })
            .collect::<Result<_, _>>()?;
        let [parts, notes, pattern_ticks, part_ticks] = counts[..] else {
            return Err(format!("the gate generates no {name}").into());
        };
        let project = repeated_parts(name, parts, notes, pattern_ticks, part_ticks)
            .map_err(|error| error.to_string())?;
        return Ok(project
            .to_json_pretty()
            .map_err(|error| error.to_string())?);
    }
    if let Some(shape) = name.strip_prefix("zip-dense-") {
        let counts: Vec<u64> = shape
            .split('-')
            .map(|count| {
                count
                    .parse()
                    .map_err(|_| format!("the gate generates no {name}"))
            })
            .collect::<Result<_, _>>()?;
        let [parts, notes, tempo_changes] = counts[..] else {
            return Err(format!("the gate generates no {name}").into());
        };
        let project =
            dense_parts(name, parts, notes, tempo_changes).map_err(|error| error.to_string())?;
        // Compact, as the application writes its request: a pattern of hundreds of thousands of
        // notes stays under the open limit.
        return Ok(serde_json::to_string(&project).map_err(|error| error.to_string())?);
    }
    let project = match name {
        "parts-20000-of-20000-notes" => parts_of_one_pattern(name, 20_000, 20_000, false),
        "parts-100000-too-short" => parts_of_one_pattern(name, 20_000, 100_000, true),
        // Two hundred parts of a pattern of twenty thousand notes: the laid-out work's bound
        // exactly, every repeat too short to keep a note.
        "parts-200-too-short" => parts_of_one_pattern(name, 20_000, 200, true),
        "sixteen-melodic-tracks" => melodic_tracks(name, 16),
        "loud-silent-loud" => held_notes(name, 2, &[(0, 960), (2_880, 960)]),
        "eight-sounding-tracks" => held_notes(name, 8, &[(0, 480 * 20)]),
        "zip-silent" => zip_project(name, &[ZipTrack::silent()]),
        "zip-empty-parts" => zip_project(name, &[ZipTrack::silent().with_empty_part()]),
        "zip-long-muted" => zip_project(
            name,
            &[
                ZipTrack::sounding(TICKS_A_MINUTE / 4),
                // Thirteen minutes, over an entry's bound, and a short part that ends past it too.
                ZipTrack::sounding(13 * TICKS_A_MINUTE)
                    .muted()
                    .with_part_at(13 * TICKS_A_MINUTE),
            ],
        ),
        // Long enough to stop, or to open a second page beside, and small enough that its zip and
        // its place's copy stay well inside a private window's storage, which memory bounds.
        "zip-slow" => zip_project(name, &[ZipTrack::sounding(2 * TICKS_A_MINUTE); 10]),
        // Six million events in a minute's part: over the laid-out work's bound, under every other.
        "zip-repeating-pattern" => repeating_pattern(name, 100, TICKS_A_MINUTE + 2_400, 0),
        // 1.3 million events over twenty thousand tempo changes: under the events' bound, over
        // the tempo map's work.
        "zip-tempo-work" => repeating_pattern(name, 20, 65_000, 20_000),
        // A muted track of direct notes over a stem's bound, and no part anywhere.
        "zip-direct-notes-only" => zip_project(
            name,
            &[
                ZipTrack::sounding(TICKS_A_MINUTE / 4),
                ZipTrack::sounding(13 * TICKS_A_MINUTE).muted(),
            ],
        ),
        // Every note in a part, none direct.
        "zip-notes-in-parts" => zip_project(
            name,
            &[
                ZipTrack::silent().with_part_at(0),
                ZipTrack::silent().with_part_at(480),
                ZipTrack::silent().with_part_at(960),
            ],
        ),
        "zip-long-note" => long_note_in_a_short_part(name),
        // Thirty-nine stems of seven minutes: about 3,000 MiB, at the bytes' limit, each stem's
        // estimate under the worker's bound.
        "zip-at-the-limit" => zip_project(name, &[ZipTrack::sounding(7 * TICKS_A_MINUTE); 39]),
        "zip-many-entries" => many_entries(name),
        other => return Err(format!("the gate generates no {other}").into()),
    }
    .map_err(|error| error.to_string())?;
    Ok(project
        .to_json_pretty()
        .map_err(|error| error.to_string())?)
}

/// One track playing a pattern of `notes` sixteenth notes in `parts` parts: each part the whole
/// pattern, one after another, or, when `too_short`, a tick long and before the pattern's first
/// note, so that walking every part keeps nothing.
fn parts_of_one_pattern(
    name: &str,
    notes: u64,
    parts: u64,
    too_short: bool,
) -> Result<evil_project::Project, evil_project::Error> {
    let sixteenth = 120;
    let mut project = evil_project::Project::new(name);
    project.sample_rate = 48_000;
    let instrument = project.add_instrument(evil_project::Instrument::synth("Parts", "lead"))?;
    let pattern_ticks = notes * sixteenth + 1;
    let pattern = project.add_pattern(evil_project::Pattern {
        name: "Many".to_owned(),
        length_ticks: pattern_ticks,
        notes: (0..notes)
            .map(|index| evil_project::Note {
                pitch: 48 + (index % 36) as u8,
                velocity: 100,
                start_tick: 1 + index * sixteenth,
                duration_ticks: sixteenth / 2,
            })
            .collect(),
        ..evil_project::Pattern::default()
    })?;
    let (spacing, length_ticks) = if too_short {
        (sixteenth, 1)
    } else {
        (pattern_ticks, pattern_ticks)
    };
    project.add_track(evil_project::Track {
        name: "Parts".to_owned(),
        instrument,
        parts: (0..parts)
            .map(|index| evil_project::Part {
                pattern,
                start_tick: index * spacing,
                length_ticks,
            })
            .collect(),
        ..evil_project::Track::default()
    })?;
    Ok(project)
}

/// `tracks` tracks of one note each, every one on its own melodic instrument.
fn melodic_tracks(name: &str, tracks: usize) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = evil_project::Project::new(name);
    project.sample_rate = 48_000;
    for index in 0..tracks {
        let track_name = format!("Melody {}", index + 1);
        let instrument =
            project.add_instrument(evil_project::Instrument::synth(&track_name, "lead"))?;
        project.add_track(evil_project::Track {
            name: track_name,
            instrument,
            notes: vec![evil_project::Note {
                pitch: 60,
                velocity: 100,
                start_tick: 0,
                duration_ticks: 480,
            }],
            ..evil_project::Track::default()
        })?;
    }
    Ok(project)
}

/// `tracks` tracks, each on an instrument of its own and each with a
/// note held at every place in `notes`, given by its first tick and its length.
fn held_notes(
    name: &str,
    tracks: usize,
    notes: &[(u64, u64)],
) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = melodic_tracks(name, tracks)?;
    for track in &mut project.tracks {
        track.notes = notes
            .iter()
            .map(|&(start_tick, duration_ticks)| evil_project::Note {
                pitch: 60,
                velocity: 100,
                start_tick,
                duration_ticks,
            })
            .collect();
    }
    Ok(project)
}

/// A minute's ticks at the generated projects' 120 beats a minute.
const TICKS_A_MINUTE: u64 = 120 * 480;

/// A track of the zips' generated projects: a beat's notes from the song's start to its length, or
/// none;
/// muted or not; and a part, of an empty pattern or of a beat's note, at a tick.
#[derive(Clone, Copy)]
struct ZipTrack {
    note_ticks: Option<u64>,
    muted: bool,
    part_at: Option<u64>,
    part_empty: bool,
}

impl ZipTrack {
    const fn silent() -> Self {
        Self {
            note_ticks: None,
            muted: false,
            part_at: None,
            part_empty: false,
        }
    }

    const fn sounding(note_ticks: u64) -> Self {
        Self {
            note_ticks: Some(note_ticks),
            ..Self::silent()
        }
    }

    const fn muted(self) -> Self {
        Self {
            muted: true,
            ..self
        }
    }

    const fn with_part_at(self, tick: u64) -> Self {
        Self {
            part_at: Some(tick),
            ..self
        }
    }

    const fn with_empty_part(self) -> Self {
        Self {
            part_at: Some(0),
            part_empty: true,
            ..self
        }
    }
}

/// A project of `tracks`, each on its own instrument, with the two patterns their parts play.
fn zip_project(
    name: &str,
    tracks: &[ZipTrack],
) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = evil_project::Project::new(name);
    project.sample_rate = 48_000;
    let beat = project.add_pattern(evil_project::Pattern {
        name: "Beat".to_owned(),
        length_ticks: 480,
        notes: vec![evil_project::Note {
            pitch: 67,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 480,
        }],
        ..evil_project::Pattern::default()
    })?;
    let empty = project.add_pattern(evil_project::Pattern {
        name: "Empty".to_owned(),
        length_ticks: 480,
        ..evil_project::Pattern::default()
    })?;
    for (index, track) in tracks.iter().enumerate() {
        let track_name = format!("Track {}", index + 1);
        let instrument =
            project.add_instrument(evil_project::Instrument::synth(&track_name, "lead"))?;
        project.add_track(evil_project::Track {
            name: track_name,
            instrument,
            muted: track.muted,
            // A beat's notes to its length: a synth note lasts at most a minute.
            notes: (0..track.note_ticks.unwrap_or(0).div_ceil(480))
                .map(|beat| evil_project::Note {
                    pitch: 48 + ((index + beat as usize) % 24) as u8,
                    velocity: 100,
                    start_tick: beat * 480,
                    duration_ticks: 480,
                })
                .collect(),
            parts: track
                .part_at
                .map(|start_tick| evil_project::Part {
                    pattern: if track.part_empty { empty } else { beat },
                    start_tick,
                    length_ticks: 480,
                })
                .into_iter()
                .collect(),
            ..evil_project::Track::default()
        })?;
    }
    Ok(project)
}

/// A one-beat part at the song's start whose one note lasts thirteen minutes, past the worker's bound
/// for a part, beside a short sounding track.
fn long_note_in_a_short_part(name: &str) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = zip_project(name, &[ZipTrack::sounding(480)])?;
    let pattern = project.add_pattern(evil_project::Pattern {
        name: "Long".to_owned(),
        length_ticks: 480,
        notes: vec![evil_project::Note {
            pitch: 60,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 13 * TICKS_A_MINUTE,
        }],
        ..evil_project::Pattern::default()
    })?;
    let instrument = project.add_instrument(evil_project::Instrument::synth("Long", "lead"))?;
    project.add_track(evil_project::Track {
        name: "Long".to_owned(),
        instrument,
        parts: vec![evil_project::Part {
            pattern,
            start_tick: 0,
            length_ticks: 480,
        }],
        ..evil_project::Track::default()
    })?;
    Ok(project)
}

/// `parts` parts of one pattern on one track named by `kibibytes` of separators, which a slug
/// reads to its end: the parts times the name read, were each entry's name slugged. A beat apart,
/// so the arranger draws a few of them and not all of them over each other; and the pattern's
/// name short: the editor lays out a name of a quarter of a mebibyte for a second and more a
/// frame, and a pattern's for every part it draws, before any command.
fn shared_long_name(
    name: &str,
    parts: usize,
    kibibytes: usize,
) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = zip_project(name, &[ZipTrack::silent()])?;
    let track = &mut project.tracks[0];
    track.name = "-".repeat(kibibytes * 1_024);
    track.parts = (0..parts as u64)
        .map(|index| evil_project::Part {
            pattern: 0,
            start_tick: index * 480,
            length_ticks: 480,
        })
        .collect();
    Ok(project)
}

/// The most parts the browser's zip holds.
const ZIP_ENTRIES_LIMIT: usize = 5_000;
/// How near the open limit the many entries' project is written: 18 MiB of its 19.
const NEAR_THE_OPEN_LIMIT_BYTES: usize = 18 * 1_048_576;

/// The entries' limit of parts on one track, every one a beat of one note from the song's start
/// but one, which repeats the beat as long as the worker's bound on an entry admits with three
/// mebibytes to spare; the project, as it is saved, padded near the open limit by a pattern no
/// part plays, so that the request every entry's render is charged is that large.
fn many_entries(name: &str) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = zip_project(name, &[ZipTrack::silent()])?;
    let beat = 0;
    project.tracks[0].parts = (0..ZIP_ENTRIES_LIMIT)
        .map(|_| evil_project::Part {
            pattern: beat,
            start_tick: 0,
            length_ticks: 480,
        })
        .collect();
    let padding = project.add_pattern(evil_project::Pattern {
        name: "Padding".to_owned(),
        length_ticks: 1,
        ..evil_project::Pattern::default()
    })?;
    // Padded once by a guess and again by what the guess came to, as the saved form's bytes a
    // note depend on its digits.
    let mut padding_notes: u64 = 100_000;
    for _ in 0..2 {
        project.patterns[padding].notes = (0..padding_notes)
            .map(|index| evil_project::Note {
                pitch: 36 + (index % 60) as u8,
                velocity: 100,
                start_tick: index,
                duration_ticks: 1,
            })
            .collect();
        project.patterns[padding].length_ticks = padding_notes + 1;
        let saved_bytes = project.to_json_pretty()?.len() as f64;
        padding_notes =
            (padding_notes as f64 * NEAR_THE_OPEN_LIMIT_BYTES as f64 / saved_bytes) as u64;
    }
    // The part's estimate, as platform/memory.rs makes it: 60.75 MiB a minute to its bound, two
    // more and sixteen for its voices, and four and a half times the request, which is the
    // project as the application sends it.
    let request_mebibytes = serde_json::to_string(&project)
        .map(|text| text.len())
        .unwrap_or(NEAR_THE_OPEN_LIMIT_BYTES) as f64
        / 1_048_576.0;
    let minutes = (768.0 - 3.0 - 2.0 - 16.0 - 4.5 * request_mebibytes) / 60.75;
    let bound_ticks = (minutes * TICKS_A_MINUTE as f64) as u64;
    // The last part repeats the beat to its bound, the beat's note a beat past its end: a synth
    // note lasts at most a minute.
    if let Some(part) = project.tracks[0].parts.last_mut() {
        part.length_ticks = bound_ticks - 480;
    }
    Ok(project)
}

/// One track of `parts` parts `part_ticks` long from bar 101, all of one pattern of `notes`
/// one-tick notes packed into `pattern_ticks`: few notes stored, so the request gathered at the
/// command is small, and many laid out, the parts times their repeats times the notes, were each
/// part laid out. Past what the arrangement shows at its start, the parts' marks are not drawn,
/// which in Chromium's software rendering takes frames longer than the command's.
/// Bar 101 of four beats of 480 ticks.
const REPEATED_PARTS_START_TICK: u64 = 100 * 4 * 480;

fn repeated_parts(
    name: &str,
    parts: u64,
    notes: u64,
    pattern_ticks: u64,
    part_ticks: u64,
) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = evil_project::Project::new(name);
    project.sample_rate = 48_000;
    let instrument = project.add_instrument(evil_project::Instrument::synth("Parts", "lead"))?;
    let pattern = project.add_pattern(evil_project::Pattern {
        name: "Packed".to_owned(),
        length_ticks: pattern_ticks,
        notes: (0..notes)
            .map(|index| evil_project::Note {
                pitch: 36 + (index % 60) as u8,
                velocity: 100,
                start_tick: index % pattern_ticks,
                duration_ticks: 1,
            })
            .collect(),
        ..evil_project::Pattern::default()
    })?;
    project.add_track(evil_project::Track {
        name: "Parts".to_owned(),
        instrument,
        parts: (0..parts)
            .map(|_| evil_project::Part {
                pattern,
                start_tick: REPEATED_PARTS_START_TICK,
                length_ticks: part_ticks,
            })
            .collect(),
        ..evil_project::Track::default()
    })?;
    Ok(project)
}

/// One track of `parts` parts of a thirty-second from the song's start, all of one pattern of
/// `notes` sixteenths, over `tempo_changes` changes of tempo after the first: a pattern read once
/// a part costs the estimate the parts times the notes, and each entry is a short WAV.
fn dense_parts(
    name: &str,
    parts: u64,
    notes: u64,
    tempo_changes: u64,
) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = parts_of_one_pattern(name, notes, 0, false)?;
    project.tracks[0].parts = (0..parts)
        .map(|_| evil_project::Part {
            pattern: 0,
            start_tick: 0,
            length_ticks: 60,
        })
        .collect();
    project.tempo_changes = (1..=tempo_changes)
        .map(|change| evil_project::TempoChange {
            tick: change * 3,
            bpm: if change % 2 == 0 { 120.0 } else { 121.0 },
        })
        .collect();
    Ok(project)
}

/// A muted track beside a sounding one-note track, its one part `part_ticks` long repeating a
/// pattern of a tick that holds `notes_a_repeat` notes, over `tempo_changes` changes of tempo.
fn repeating_pattern(
    name: &str,
    notes_a_repeat: u8,
    part_ticks: u64,
    tempo_changes: u64,
) -> Result<evil_project::Project, evil_project::Error> {
    let mut project = zip_project(name, &[ZipTrack::sounding(480)])?;
    project.tempo_changes = (1..=tempo_changes)
        .map(|change| evil_project::TempoChange {
            tick: change * 3,
            bpm: if change % 2 == 0 { 120.0 } else { 121.0 },
        })
        .collect();
    let pattern = project.add_pattern(evil_project::Pattern {
        name: "Tick".to_owned(),
        length_ticks: 1,
        notes: (0..notes_a_repeat)
            .map(|index| evil_project::Note {
                pitch: 36 + index % 60,
                velocity: 100,
                start_tick: 0,
                duration_ticks: 1,
            })
            .collect(),
        ..evil_project::Pattern::default()
    })?;
    let instrument =
        project.add_instrument(evil_project::Instrument::synth("Repeating", "lead"))?;
    project.add_track(evil_project::Track {
        name: "Repeating".to_owned(),
        instrument,
        muted: true,
        parts: vec![evil_project::Part {
            pattern,
            start_tick: 0,
            length_ticks: part_ticks,
        }],
        ..evil_project::Track::default()
    })?;
    Ok(project)
}

/// A project of `notes` short notes in one minute on one track, as text.
fn many_notes(name: &str, notes: u64) -> Result<String, JsValue> {
    let mut project = evil_project::Project::new(name);
    project.sample_rate = 48_000;
    let instrument = project
        .add_instrument(evil_project::Instrument::synth("Many", "lead"))
        .map_err(|error| error.to_string())?;
    let ticks_a_minute = TICKS_A_MINUTE;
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

/// One track of two notes whose pitch-bend lane holds `points` points a sixteenth apart, each at
/// the centre: a lane far denser than any written by hand, for the held nudge's frames. Made here
/// rather than tracked, since at that size it is hundreds of kilobytes of text.
fn lane_of_points(name: &str, points: u64) -> Result<String, JsValue> {
    let mut project = evil_project::Project::new(name);
    let instrument = project
        .add_instrument(evil_project::Instrument::synth("Lead", "lead"))
        .map_err(|error| error.to_string())?;
    project
        .add_track(evil_project::Track {
            name: "Lead".to_owned(),
            instrument,
            notes: [60, 62]
                .into_iter()
                .enumerate()
                .map(|(index, pitch)| evil_project::Note {
                    pitch,
                    velocity: 100,
                    start_tick: index as u64 * 480,
                    duration_ticks: 480,
                })
                .collect(),
            pitch_bends: (0..points)
                .map(|index| evil_project::PitchBend {
                    tick: index * 120,
                    value: 0,
                })
                .collect(),
            ..evil_project::Track::default()
        })
        .map_err(|error| error.to_string())?;
    Ok(serde_json::to_string(&project).map_err(|error| error.to_string())?)
}

/// Holds `bytes` as the page holds a file picked under `name`, inspects it as a worker does but on
/// the page's own thread, and loads it into the application: what Load files… of that file comes
/// to, without a chooser or a worker.
fn give_loaded(
    app: &mut midi_evil::StudioApp,
    kind: evil_render::SourceKind,
    name: &str,
    bytes: Vec<u8>,
) -> Result<(), JsValue> {
    let held = HeldFile {
        number: crate::held_files::hold(blob_of(&bytes)?),
        name: name.to_owned(),
        size: bytes.len() as u64,
    };
    match evil_render_worker::work::answer(wire::Request::Inspect {
        kind,
        file_name: name.to_owned(),
        bytes,
    }) {
        wire::Answer::Inspected(inspection) => {
            app.give_loaded_file_for_the_gate(kind, held, crate::worker::inspected(inspection));
            Ok(())
        }
        _ => Err(format!("the gate's {name} is no sound file").into()),
    }
}

/// A kit of sixteen pads whose file is about 32 MiB, to be given as `large.evilkit`. Each pad
/// plays half a second of its long sample, so its render is short whatever the file's size.
fn large_kit() -> Result<Vec<u8>, JsValue> {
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
    Ok(kit
        .to_json()
        .map_err(|error| error.to_string())?
        .into_bytes())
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
        Some("fill-memory") => wire::GateRequest::FillMemory,
        _ => return request,
    };
    wire::Request::Gate(gate)
}

/// A worker is about to be ended: a row finds the frame its ending held by when it was.
pub fn worker_ending() {
    WORKER_ENDED_AT.with(|ended_at| ended_at.set(Some(now())));
}

/// The references a made file's request gives its worker, sorted and joined by new lines: a row
/// reads which files went with it.
pub fn heard_given_files(files: &[wire::GivenFile]) {
    let mut references: Vec<&str> = files
        .iter()
        .flat_map(|file| file.references.iter().map(String::as_str))
        .collect();
    references.sort_unstable();
    LAST_GIVEN.with(|given| *given.borrow_mut() = Some(references.join("\n")));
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

fn draft_control_is(name: &str) -> bool {
    SETTINGS.with(|settings| settings.borrow().draft_control.as_deref() == Some(name))
}

/// The limits a draft's worker is given: shrunk where the query asks, and none at all for the
/// negative control whose worker holds none.
pub fn draft_limits_in_place_of(limits: wire::DraftLimits) -> wire::DraftLimits {
    if draft_control_is("limits-unheld") {
        return wire::DraftLimits {
            frames: u64::MAX,
            text_bytes: u64::MAX,
        };
    }
    SETTINGS.with(|settings| {
        let settings = settings.borrow();
        wire::DraftLimits {
            frames: settings.draft_frames.unwrap_or(limits.frames),
            text_bytes: settings.draft_text_bytes.unwrap_or(limits.text_bytes),
        }
    })
}

/// What the worker's read of the recording is to do in place of the browser's, said to the
/// worker beside its request.
pub fn read_stand_in() -> Option<&'static str> {
    let asked = SETTINGS.with(|settings| match settings.borrow().draft_read.as_deref() {
        Some("fails") => Some("fails"),
        Some("short") => Some("short"),
        Some("held") => Some("held"),
        Some("slow") => Some("slow"),
        _ => None,
    });
    // The negative control reads whole only a read no row has asked something else of.
    asked.or_else(|| draft_control_is("read-unbounded").then_some("whole"))
}

/// Whether a render's worker is to parse its loaded files without comparing their CRC-32.
pub fn crc_uncompared() -> bool {
    SETTINGS.with(|settings| settings.borrow().crc_uncompared)
}

/// The names of the negative controls the page's query asks of every worker, said beside each
/// request: inspections that answer a patch's tail as its stored envelope's release alone,
/// renders that keep every voice they meet, and renders that never say how far they have got.
pub fn worker_controls() -> Vec<&'static str> {
    SETTINGS.with(|settings| {
        let settings = settings.borrow();
        [
            (
                settings.tail_from_the_stored_envelope,
                "tailFromTheStoredEnvelope",
            ),
            (settings.kept_voices_unbounded, "keptVoicesUnbounded"),
            (settings.progress_unsaid, "progressUnsaid"),
        ]
        .into_iter()
        .filter_map(|(asked, name)| asked.then_some(name))
        .collect()
    })
}

/// Whether each inspection's request is to wait for the gate's word `inspection`.
pub fn inspections_held() -> bool {
    SETTINGS.with(|settings| settings.borrow().inspections_held)
}

/// Whether an inspection's worker is to be given every file the page holds, as a pick's files
/// inspected in one request would be.
pub fn pick_inspected_together() -> bool {
    SETTINGS.with(|settings| settings.borrow().pick_inspected_together)
}

/// Whether the page is to read each inspected file into the application's memory, as a page that
/// read a sound file's bytes itself would.
pub fn bytes_read_on_the_page() -> bool {
    SETTINGS.with(|settings| settings.borrow().bytes_read_on_the_page)
}

/// Whether the page is to read every file a render is given and keep it, as a page that copied
/// the file for each Play would.
pub fn copy_kept_per_play() -> bool {
    SETTINGS.with(|settings| settings.borrow().copy_kept_per_play)
}

/// Whether a zip is to look for its files only once its store is open, as a zip that took them
/// after its first wait would.
pub fn zip_files_taken_once_begun() -> bool {
    SETTINGS.with(|settings| settings.borrow().zip_files_taken_once_begun)
}

thread_local! {
    /// The copies those two negative controls keep, never let go.
    static KEPT_COPIES: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
}

/// `file`'s bytes read on the page and kept in the application's memory.
pub fn keep_a_copy(file: &Blob) {
    let read = file.array_buffer();
    spawn_local(async move {
        if let Ok(buffer) = JsFuture::from(read).await {
            let bytes = Uint8Array::new(&buffer).to_vec();
            KEPT_COPIES.with(|kept| kept.borrow_mut().push(bytes));
        }
    });
}

pub fn draft_cancel_leaves_the_worker() -> bool {
    draft_control_is("not-cancelled")
}

pub fn heard_read(bytes: u64) {
    LAST_READ.with(|last| last.set(Some(bytes)));
}

/// The negative control's draft, whose recording is read into the application's memory and
/// posted to the worker as bytes; none unless the query asks for it.
pub fn draft_in_place_of(
    file: &Blob,
    recording: &HeldFile,
    beats_per_minute: Option<f64>,
    grid: u8,
    context: &egui::Context,
) -> Option<Box<dyn DraftHandle>> {
    if !draft_control_is("through-memory") {
        return None;
    }
    let context = context.clone();
    Some(draft_after_reading(
        file,
        recording,
        beats_per_minute,
        grid,
        move |request, recording_name| {
            Box::new(PageDraft::new(
                WorkerJob::begin(&request, context),
                &recording_name,
            ))
        },
    ))
}

/// A draft whose recording is first read whole into the application's memory, then handed to
/// `begin` as a request carrying its bytes, with the recording's name its refusals are said by.
fn draft_after_reading(
    file: &Blob,
    recording: &HeldFile,
    beats_per_minute: Option<f64>,
    grid: u8,
    begin: impl FnOnce(wire::Request, String) -> Box<dyn DraftHandle> + 'static,
) -> Box<dyn DraftHandle> {
    let state = Rc::new(RefCell::new(ReadIntoMemory::Reading));
    let reading = Rc::clone(&state);
    let file = file.clone();
    let file_name = recording.name.clone();
    spawn_local(async move {
        let bytes = JsFuture::from(file.array_buffer())
            .await
            .map(|buffer| Uint8Array::new(&buffer).to_vec());
        let mut state = reading.borrow_mut();
        if matches!(*state, ReadIntoMemory::Cancelled) {
            return;
        }
        *state = match bytes {
            Ok(recording) => ReadIntoMemory::Drafting(begin(
                wire::Request::Draft {
                    file_name: file_name.clone(),
                    recording,
                    beats_per_minute,
                    grid,
                    limits: crate::worker::draft_limits(),
                },
                file_name,
            )),
            Err(error) => ReadIntoMemory::Drafting(FailedDraft::boxed(in_place_failure(
                &crate::describe(&error),
            ))),
        };
    });
    Box::new(DraftAfterReading(state))
}

enum ReadIntoMemory {
    Reading,
    Drafting(Box<dyn DraftHandle>),
    Cancelled,
}

struct DraftAfterReading(Rc<RefCell<ReadIntoMemory>>);

impl DraftHandle for DraftAfterReading {
    fn answer(&mut self) -> Option<Result<Drafted, RenderError>> {
        match &mut *self.0.borrow_mut() {
            ReadIntoMemory::Drafting(handle) => handle.answer(),
            ReadIntoMemory::Reading | ReadIntoMemory::Cancelled => None,
        }
    }

    fn cancel(&mut self) {
        let mut state = self.0.borrow_mut();
        if let ReadIntoMemory::Drafting(handle) = &mut *state {
            handle.cancel();
        }
        *state = ReadIntoMemory::Cancelled;
    }
}

/// A draft made on the page's own thread, once its recording is read into the application's
/// memory: the work the worker took out of the page, put back.
fn draft_made_in_place(request: wire::Request, recording_name: String) -> Box<dyn DraftHandle> {
    let answer = match evil_render_worker::work::answer(request) {
        wire::Answer::Drafted {
            project_text,
            figures,
        } => Ok(crate::worker::drafted(project_text, &figures)),
        wire::Answer::DraftRefused(refusal) => {
            Err(crate::worker::draft_refused(&recording_name, refusal))
        }
        wire::Answer::Failed(failure) => Err(in_place_failure(&failure.message)),
        _ => Err(in_place_failure("a draft answered something else")),
    };
    Box::new(DraftedInPlace(Some(answer)))
}

struct DraftedInPlace(Option<Result<Drafted, RenderError>>);

impl DraftHandle for DraftedInPlace {
    fn answer(&mut self) -> Option<Result<Drafted, RenderError>> {
        self.0.take()
    }

    fn cancel(&mut self) {
        self.0 = None;
    }
}

/// Renders on the page's own thread, before the job is returned, and holds the sound as a
/// worker's would be held: the render the batch moved out of the page, put back for the
/// negative control that shows a row would see it.
struct RendersInPlace;

impl midi_evil::RenderElsewhere for RendersInPlace {
    fn begin(&mut self, request: RenderRequest) -> Box<dyn RenderHandle> {
        held::let_go_any();
        // A loaded file's bytes are never on the page: a render needing one fails in place.
        let answer =
            match evil_render_worker::work::answer(crate::worker::render_request(request).0) {
                wire::Answer::Rendered(output) => {
                    let encoded = wire::encode_answer(wire::Answer::Rendered(output));
                    let lengths = wire::AnswerBuffers {
                        left: encoded.left.len(),
                        right: encoded.right.len(),
                        meter_blocks: encoded.meter_blocks.len(),
                    };
                    match wire::decode_answer(&encoded.form, lengths).map(|decoded| decoded.form) {
                        Ok(wire::AnswerForm::Rendered(rendered)) => {
                            let channels = Channels {
                                left: Float32Array::from(encoded.left.as_slice()),
                                right: Float32Array::from(encoded.right.as_slice()),
                                measures: ChannelMeasures::new(
                                    Float32Array::from(encoded.meter_blocks.as_slice()),
                                    crate::worker::block_counts(&rendered),
                                ),
                                spent_worker: None,
                            };
                            Ok(crate::worker::held_success(rendered, held::hold(channels)))
                        }
                        _ => Err(in_place_failure("the render in place could not be read")),
                    }
                }
                wire::Answer::Failed(failure) => Err(in_place_failure(&failure.message)),
                _ => Err(in_place_failure("a render answered something else")),
            };
        Box::new(AnsweredInPlace(Some(answer)))
    }

    fn let_go(&mut self, sound: HeldSound) {
        held::let_go(sound.number);
    }

    fn take(&mut self, sound: HeldSound) -> Option<midi_evil::StereoSound> {
        held::take_samples(sound.number, sound.sample_rate)
    }

    fn begin_file(&mut self, request: RenderRequest, made: FileMade) -> Box<dyn FileHandle> {
        file_made_in_place(request, made)
    }

    fn begin_draft(
        &mut self,
        recording: &HeldFile,
        beats_per_minute: Option<f64>,
        grid: u8,
    ) -> Box<dyn DraftHandle> {
        match crate::held_files::get(recording.number) {
            Some(file) => draft_after_reading(
                &file,
                recording,
                beats_per_minute,
                grid,
                draft_made_in_place,
            ),
            None => FailedDraft::boxed(in_place_failure("the recording is no longer held")),
        }
    }
}

/// A file made in the command's own frame, its bytes in the application's memory: what the
/// worker took out of the page, put back for the negative control that shows a row would see it.
fn file_made_in_place(request: RenderRequest, made: FileMade) -> Box<dyn FileHandle> {
    let answer = match evil_render_worker::work::answer(
        crate::worker::file_request(request, made, String::new()).0,
    ) {
        wire::Answer::Made { figures, bytes } => blob_of(&bytes)
            .map(|file| crate::worker::held_made(figures, file))
            .map_err(|_| in_place_failure("the file made in place could not be held")),
        wire::Answer::Failed(failure) => Err(in_place_failure(&failure.message)),
        _ => Err(in_place_failure("a file was answered with something else")),
    };
    Box::new(MadeInPlace(Some(answer.map_err(FileNotMade::from))))
}

fn blob_of(bytes: &[u8]) -> Result<web_sys::Blob, JsValue> {
    web_sys::Blob::new_with_u8_array_sequence(&web_sys::js_sys::Array::of1(&Uint8Array::from(
        bytes,
    )))
}

/// Renders through the page's workers, and makes files as the negative control asks: in the
/// command's frame, or a WAV from channels the worker answers with, made into a WAV in the
/// application's memory.
struct FilesMadeOnThePage {
    workers: crate::worker::PageWorkers,
    through_memory: bool,
}

impl midi_evil::RenderElsewhere for FilesMadeOnThePage {
    fn begin(&mut self, request: RenderRequest) -> Box<dyn RenderHandle> {
        self.workers.begin(request)
    }

    fn let_go(&mut self, sound: HeldSound) {
        self.workers.let_go(sound);
    }

    fn take(&mut self, sound: HeldSound) -> Option<midi_evil::StereoSound> {
        self.workers.take(sound)
    }

    fn begin_draft(
        &mut self,
        recording: &HeldFile,
        beats_per_minute: Option<f64>,
        grid: u8,
    ) -> Box<dyn DraftHandle> {
        self.workers.begin_draft(recording, beats_per_minute, grid)
    }

    fn keeps_zips(&self) -> Option<bool> {
        self.workers.keeps_zips()
    }

    fn begin_file(&mut self, request: RenderRequest, made: FileMade) -> Box<dyn FileHandle> {
        if matches!(made, FileMade::Zip(_)) {
            return self.workers.begin_file(request, made);
        }
        if self.through_memory && made == FileMade::Wav {
            let (request, given) = crate::worker::render_request(request);
            Box::new(WavThroughMemory(WorkerJob::begin_given(
                &request,
                given,
                Vec::new(),
                self.workers.0.clone(),
            )))
        } else {
            file_made_in_place(request, made)
        }
    }
}

/// A WAV whose sound comes back as channels and is copied into the application's memory to be
/// made into the file's bytes.
struct WavThroughMemory(WorkerJob);

impl FileHandle for WavThroughMemory {
    fn answer(&mut self) -> Option<Result<Made, FileNotMade>> {
        Some(
            match self.0.outcome()? {
                Ok(Answered::Rendered(success)) => wav_of(&success),
                Ok(_) => Err(in_place_failure("a render answered something else")),
                Err(error) => Err(error),
            }
            .map_err(FileNotMade::from),
        )
    }

    fn cancel(&mut self) {
        self.0.end();
    }
}

fn wav_of(success: &RenderSuccess) -> Result<Made, RenderError> {
    let held_sound = success
        .sound
        .held()
        .ok_or_else(|| in_place_failure("the render held no sound"))?;
    let channels = held::take(held_sound.number)
        .ok_or_else(|| in_place_failure("the render's sound was let go"))?;
    let sound = midi_evil::StereoSound {
        left: channels.left.to_vec(),
        right: channels.right.to_vec(),
        sample_rate: held_sound.sample_rate,
    };
    let bytes = sound
        .to_wav_bytes()
        .map_err(|error| in_place_failure(&error.to_string()))?;
    let file = blob_of(&bytes).map_err(|_| in_place_failure("the WAV could not be held"))?;
    Ok(crate::worker::held_made(
        wire::MadeFigures {
            kind: wire::MadeKind::Wav,
            note_count: success.note_count,
            track_count: success.track_count,
            native_only_automation_events: 0,
            unsupported_controller_events: success.unsupported_controller_events,
            unsupported_mixer_automation_events: success.unsupported_mixer_automation_events,
            skipped_drum_notes: success.skipped_drum_notes,
        },
        file,
    ))
}

struct MadeInPlace(Option<Result<Made, FileNotMade>>);

impl FileHandle for MadeInPlace {
    fn answer(&mut self) -> Option<Result<Made, FileNotMade>> {
        self.0.take()
    }

    fn cancel(&mut self) {
        if let Some(Ok(made)) = self.0.take() {
            crate::held_files::let_go(made.file.number);
        }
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
