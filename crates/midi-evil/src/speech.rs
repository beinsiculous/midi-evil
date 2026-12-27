//! What the application says. Every string a screen reader, the status line or a later web
//! bridge reads about a note, the roll or the transport is made here, from the model and a
//! stated origin, so no surface words the same thing differently.

use evil_project::{Note, Project};
use evil_render::RenderProgress;

use crate::arranger::cursor::{self as arranger_cursor, SongCursor};
use crate::arranger::edits::{SongCommand, SongOutcome};
use crate::key_help::{self, AppCommand};
use crate::lane::edits::LaneCommand;
use crate::midi_ports::MidiStanding;
use crate::piano_roll::edits::{Outcome, RollCommand};
use crate::platform::{Platform, Shown};
use crate::workspace::View;

mod controls;
pub mod drafts;
pub(crate) mod files;
pub(crate) mod keyboard;
pub(crate) mod live;
pub(crate) mod mixer;
pub(crate) mod pads;
pub(crate) mod recovery;
pub(crate) mod sounds;
pub(crate) mod synth;
pub use controls::*;

const PITCH_CLASS_NAMES: [&str; 12] = [
    "C", "C sharp", "D", "D sharp", "E", "F", "F sharp", "G", "G sharp", "A", "A sharp", "B",
];

/// The project's meter, which turns ticks into bars and beats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meter {
    pub ticks_per_quarter: u16,
    pub beats_per_bar: u32,
    pub beat_unit: u32,
}

impl Meter {
    pub fn of(project: &Project) -> Self {
        Self {
            ticks_per_quarter: project.ticks_per_quarter,
            beats_per_bar: project.beats_per_bar,
            beat_unit: project.beat_unit,
        }
    }

    /// One beat of the meter: an eighth in 6/8, a quarter in 4/4.
    pub fn beat_ticks(self) -> u64 {
        (u64::from(self.ticks_per_quarter.max(1)) * 4 / u64::from(self.beat_unit.max(1))).max(1)
    }

    pub fn bar_ticks(self) -> u64 {
        (u64::from(self.ticks_per_quarter.max(1)) * 4 * u64::from(self.beats_per_bar.max(1))
            / u64::from(self.beat_unit.max(1)))
        .max(1)
    }
}

/// Where a note's position is counted from. A shared pattern sounds at several song positions,
/// so its notes are described within the pattern, never at one of those positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Song,
    Pattern { sharing_parts: usize },
}

/// "C sharp 4": middle C is C 4.
pub fn pitch_name(pitch: u8) -> String {
    let octave = i32::from(pitch) / 12 - 1;
    let octave_text = if octave < 0 {
        format!("minus {}", -octave)
    } else {
        octave.to_string()
    };
    format!(
        "{} {octave_text}",
        PITCH_CLASS_NAMES[usize::from(pitch % 12)]
    )
}

/// "bar 3 beat 2.5", or "pattern bar 1 beat 3" in a shared pattern.
pub fn position(tick: u64, meter: Meter, origin: Origin) -> String {
    let bar_ticks = meter.bar_ticks();
    let bar = tick / bar_ticks + 1;
    let beat = 1.0 + (tick % bar_ticks) as f64 / meter.beat_ticks() as f64;
    let prefix = match origin {
        Origin::Song => "bar",
        Origin::Pattern { .. } => "pattern bar",
    };
    format!("{prefix} {bar} beat {}", decimal(beat))
}

/// "1 beat", "0.5 beats".
pub fn length(duration_ticks: u64, meter: Meter) -> String {
    let text = decimal(duration_ticks as f64 / meter.beat_ticks() as f64);
    if text == "1" {
        "1 beat".to_owned()
    } else {
        format!("{text} beats")
    }
}

/// "E 4, bar 2 beat 1, 0.5 beats, velocity 90".
pub fn describe_note(note: &Note, meter: Meter, origin: Origin) -> String {
    format!(
        "{}, {}, {}, velocity {}",
        pitch_name(note.pitch),
        position(note.start_tick, meter, origin),
        length(note.duration_ticks, meter),
        note.velocity
    )
}

/// The roll's accessible name: what the cursor is on now and how many notes are selected with
/// it, and nothing else. What a key did is an outcome, announced separately, so the name never
/// says "deleted" or "already".
pub fn roll_name(
    cursor: Option<&Note>,
    cursor_is_marked: bool,
    selected_count: usize,
    note_count: usize,
    meter: Meter,
    origin: Origin,
) -> String {
    let marked = if cursor_is_marked { ", marked" } else { "" };
    let state = match cursor {
        Some(note) if selected_count > 1 => format!(
            "{}{marked}, {selected_count} notes selected",
            describe_note(note, meter, origin)
        ),
        Some(note) => format!("{}{marked}", describe_note(note, meter, origin)),
        None if note_count == 0 => "empty".to_owned(),
        None => "no note selected".to_owned(),
    };
    format!("Piano roll, {state}")
}

/// "1 part", "2 parts": how many there are of anything, wherever it is written or said.
pub fn counted(count: usize, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}

/// "1 note", "5 notes".
pub fn notes_counted(count: usize) -> String {
    counted(count, "note")
}

/// What one edit did, for the polite announcement. `None` when the roll's name alone says it.
/// An edit to a pattern that several parts share says how far it reached, because a listener
/// cannot see the repeated blocks.
/// How many parts an edit reached, when it reached more than the one shown: the parts that play
/// a shared pattern.
fn parts_reached(origin: Origin) -> Option<usize> {
    match origin {
        Origin::Pattern { sharing_parts } if sharing_parts > 1 => Some(sharing_parts),
        _ => None,
    }
}

pub fn describe_outcome(outcome: Outcome, origin: Origin) -> Option<String> {
    let text = match (outcome, parts_reached(origin)) {
        (Outcome::Moved, _) | (Outcome::Edited, None) => return None,
        (Outcome::Edited, Some(parts)) => format!("Changed in {parts} parts."),
        (Outcome::Added, None) => "Added.".to_owned(),
        (Outcome::Added, Some(parts)) => format!("Added to {parts} parts."),
        (Outcome::Deleted { count: 1 }, None) => "Removed.".to_owned(),
        (Outcome::Deleted { count: 1 }, Some(parts)) => format!("Removed from {parts} parts."),
        (Outcome::Deleted { count }, None) => format!("Removed {}.", notes_counted(count)),
        (Outcome::Deleted { count }, Some(parts)) => {
            format!("Removed {} from {parts} parts.", notes_counted(count))
        }
        (Outcome::AlreadyFirst, _) => "Nothing before this one.".to_owned(),
        (Outcome::AlreadyLast, _) => "Nothing after this one.".to_owned(),
        (Outcome::AlreadyHighest, _) => "Cannot go higher.".to_owned(),
        (Outcome::AlreadyLowest, _) => "Cannot go lower.".to_owned(),
        (Outcome::AlreadyAtStart, _) => "Cannot move earlier.".to_owned(),
        (Outcome::AlreadyAtEnd, _) => "Cannot move later.".to_owned(),
        (Outcome::AlreadyShortest, _) => "Cannot be shorter.".to_owned(),
        (Outcome::AlreadyLongest, _) => "Cannot be longer.".to_owned(),
        (Outcome::Marked { count }, _) => format!("Marked {}.", notes_counted(count)),
        (Outcome::Unmarked, _) => {
            "Mark taken off: this note is selected until the cursor leaves it.".to_owned()
        }
        (Outcome::AlreadyAllSelected, _) => "Every note is selected already.".to_owned(),
        (Outcome::NoRoom, _) => "Nothing added: the pattern ends here.".to_owned(),
        (Outcome::NoNoteDrawn, _) => {
            "No note drawn: the pointer is adding to the selection.".to_owned()
        }
        (Outcome::NoSelection, _) => unavailable_reason(Unavailable::NoNoteSelected).to_owned(),
        (Outcome::Empty, _) => "Nothing here yet.".to_owned(),
        (Outcome::Cleared, _) => {
            "No note selected; Quantize, transpose and Copy apply to all notes.".to_owned()
        }
        (Outcome::SelectionReset, _) => "The selection was reset.".to_owned(),
        (Outcome::SelectionNarrowed, _) => "Only the cursor's note is still selected.".to_owned(),
    };
    Some(text)
}

/// "Automation lane, Pitch bend, 3 points": a lane's accessible name, what it automates and how
/// many points it holds, so a point removed or kept can be heard.
pub fn describe_lane(kind: &str, automates: &str, point_count: usize) -> String {
    let points = if point_count == 1 { "point" } else { "points" };
    format!("{kind}, {automates}, {point_count} {points}")
}

/// How each lane's name begins.
pub const AUTOMATION_LANE: &str = "Automation lane";
pub const MIXER_AUTOMATION_LANE: &str = "Mixer automation lane";

/// "point 2 of 3, bar 1 beat 2, bend 1024": a lane's point, where it is among the lane's points
/// and in time, and its value in the lane's own words.
pub fn describe_lane_point(
    place: usize,
    point_count: usize,
    tick: u64,
    value: &str,
    meter: Meter,
    origin: Origin,
) -> String {
    format!(
        "point {} of {point_count}, {}, {value}",
        place + 1,
        position(tick, meter, origin)
    )
}

/// A lane's accessible name: what its cursor is on now, or, with no cursor, how many points it
/// holds. Like the roll's, it never says what a key did.
pub fn lane_name(kind: &str, automates: &str, point: Option<&str>, point_count: usize) -> String {
    match point {
        Some(point) => format!("{kind}, {automates}, {point}"),
        None => describe_lane(kind, automates, point_count),
    }
}

/// Where a lane's cursor is, said as a sentence of its own: after a button's command, whose
/// button keeps the focus, so the lane's name is not heard.
pub fn lane_state(point: Option<&str>, point_count: usize) -> String {
    match point {
        Some(point) => {
            let mut letters = point.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        }
        None if point_count == 0 => LANE_EMPTY.to_owned(),
        None => NO_POINT_SELECTED.to_owned(),
    }
}

const LANE_EMPTY: &str = "No points yet.";
const NO_POINT_SELECTED: &str = "No point selected.";

/// What one lane edit did. The roll's words wherever the meaning is the same; a lane's own where
/// the roll's would speak of notes or of the roll's own commands.
pub fn describe_lane_outcome(outcome: Outcome, origin: Origin) -> Option<String> {
    match outcome {
        Outcome::NoSelection => Some(unavailable_reason(Unavailable::NoPointSelected).to_owned()),
        Outcome::Empty => Some(LANE_EMPTY.to_owned()),
        Outcome::Cleared => Some(NO_POINT_SELECTED.to_owned()),
        other => describe_outcome(other, origin),
    }
}

/// "bend 1024": a pitch bend point's value.
pub fn bend_words(value: f64) -> String {
    format!("bend {}", value.round() as i64)
}

/// "value 64", "value 0.25": a lane's value with at most `decimals` decimals and no trailing
/// zeros.
pub fn lane_value_words(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    let text = if text == "-0" { "0" } else { text };
    format!("value {text}")
}

/// What "Ramp to next" did, and in how many parts when the lane is a shared pattern's.
pub fn ramped(added: usize, origin: Origin) -> String {
    let points = match added {
        1 => "1 point".to_owned(),
        count => format!("{count} points"),
    };
    match parts_reached(origin) {
        Some(parts) => format!("Ramped with {points} in {parts} parts."),
        None => format!("Ramped with {points}."),
    }
}

/// The hint line under a lane's controls: the pointer's gestures and the keys that do the same,
/// from the lane's table, then what is particular to the lane.
pub fn lane_hint(command_key: &str, particular: &str) -> String {
    let chord = |command: LaneCommand| {
        let (modifier, key) = command.chord();
        format!(
            "{}{}",
            modifier.prefix(command_key),
            key_help::key_name(key)
        )
    };
    format!(
        "Click or {} to add · {}/{} to select · Drag, {}/{} or {}/{} to move · {} to remove · \
         {particular}",
        chord(LaneCommand::Add),
        chord(LaneCommand::Previous),
        chord(LaneCommand::Next),
        chord(LaneCommand::ValueUp),
        chord(LaneCommand::ValueDown),
        chord(LaneCommand::Earlier),
        chord(LaneCommand::Later),
        chord(LaneCommand::Delete),
    )
}

/// What the transport is doing, for the readout and for a person asking from inside an editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayingState {
    Stopped,
    Rendering,
    Cancelling,
    /// The render has answered and its sound is still being handed to the device: a state of
    /// its own, which reads as rendering, since nothing is heard yet.
    HandingOver,
    Playing,
    Recording,
}

impl PlayingState {
    pub fn word(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Rendering | Self::HandingOver => "rendering",
            Self::Cancelling => "cancelling",
            Self::Playing => "playing",
            Self::Recording => "recording",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportState {
    pub playing: PlayingState,
    /// How far the render has got, while one is under way that says.
    pub rendering: Option<RenderProgress>,
    pub tempo_beats_per_minute: f32,
    pub meter: Meter,
    /// Where the playhead is in the song.
    pub position_tick: u64,
    /// How long the song has been playing, as the clock beside the readout shows it.
    pub position_milliseconds: u128,
}

/// "bar 3 beat 2": the whole beat the playhead is in, which is what a listener counts.
pub fn bar_and_beat(tick: u64, meter: Meter) -> (u64, u64) {
    let bar_ticks = meter.bar_ticks();
    (
        tick / bar_ticks + 1,
        tick % bar_ticks / meter.beat_ticks() + 1,
    )
}

/// "45 of 92 tracks done", then "mixing 92 tracks" once all are. A song of one track has nothing
/// to count until it is mixed.
fn render_progress(progress: RenderProgress) -> Option<String> {
    let RenderProgress {
        rendered_tracks,
        tracks,
    } = progress;
    let noun = if tracks == 1 { "track" } else { "tracks" };
    if rendered_tracks >= tracks {
        Some(format!("mixing {tracks} {noun}"))
    } else if tracks == 1 {
        None
    } else {
        Some(format!("{rendered_tracks} of {tracks} {noun} done"))
    }
}

/// Said at intervals while a render to play goes on, so that a long wait is never silence.
pub fn still_rendering(progress: Option<RenderProgress>) -> String {
    progress.and_then(render_progress).map_or_else(
        || "Still rendering.".to_owned(),
        |progress| format!("Still rendering, {progress}."),
    )
}

/// What the readout shows in place of the playhead's bar and beat while a render says how far it
/// has got: nothing moves the playhead until the song is heard. "45 OF 92 TRACKS", the "done" of
/// the spoken sentence left out, since the readout pushes what follows it along.
pub fn rendering_shown(progress: RenderProgress) -> Option<String> {
    render_progress(progress).map(|progress| progress.trim_end_matches(" done").to_uppercase())
}

/// "Transport, playing, tempo 120 beats per minute, 4 4 time, bar 3 beat 2, position 1 minute,
/// 5 seconds".
pub fn describe_transport(transport: &TransportState) -> String {
    let total_seconds = transport.position_milliseconds / 1_000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    let (bar, beat) = bar_and_beat(transport.position_tick, transport.meter);
    let progress = transport
        .rendering
        .and_then(render_progress)
        .map_or_else(String::new, |progress| format!(" {progress},"));
    format!(
        "Transport, {},{progress} tempo {} beats per minute, {} {} time, bar {bar} beat {beat}, \
         position {minutes} {}, {seconds} {}",
        transport.playing.word(),
        decimal(f64::from(transport.tempo_beats_per_minute)),
        transport.meter.beats_per_bar,
        transport.meter.beat_unit,
        if minutes == 1 { "minute" } else { "minutes" },
        if seconds == 1 { "second" } else { "seconds" },
    )
}

/// The transport readout's description: fixed help, never state, because a focused node whose
/// description changes is spoken at every change.
pub const TRANSPORT_READOUT_HELP: &str = "Enter reads the transport again";

/// Why a control is unavailable, said by its description and its hover text while it is: a
/// screen reader is never told that a button is disabled, so the reason is how it learns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    NoNoteSelected,
    NothingCopied,
    NoPointSelected,
    NothingToRampTo,
    NothingToUndo,
    NothingToRedo,
    WhileRecording,
    NoTrack,
    NoOtherSound,
    NoPartSelected,
    AllInsertSlotsInUse,
    AlreadyTheFirstInsert,
    AlreadyTheLastInsert,
    ComparingPatches,
    AnotherOscillatorSamples,
    OnlyOneOscillator,
    RingNeedsTwoOscillators,
    AllOscillatorsInUse,
    AllPartialsInUse,
    AllLfosInUse,
    AllRoutesInUse,
    NoLfo,
    NoOtherLfo,
    FollowsTheBeat,
    OnlyOneZone,
    EveryZoneIsOneKey,
    NoResetToUndo,
    WhileTheMicrophoneRecords,
}

pub fn unavailable_reason(reason: Unavailable) -> &'static str {
    match reason {
        Unavailable::NoNoteSelected => "Select a note first.",
        Unavailable::NothingCopied => "Nothing has been copied.",
        Unavailable::NoPointSelected => "Select a point first.",
        Unavailable::NothingToRampTo => "No later point far enough away to ramp to.",
        Unavailable::NothingToUndo => "Nothing to undo.",
        Unavailable::NothingToRedo => "Nothing to redo.",
        Unavailable::WhileRecording => "Not while recording.",
        Unavailable::NoTrack => "Add a track first.",
        Unavailable::NoOtherSound => "No other sound in this list.",
        Unavailable::NoPartSelected => "Select a part first.",
        Unavailable::AllInsertSlotsInUse => "All four insert slots are in use.",
        Unavailable::AlreadyTheFirstInsert => "Already the first insert.",
        Unavailable::AlreadyTheLastInsert => "Already the last insert.",
        Unavailable::ComparingPatches => "Stop comparing to edit.",
        Unavailable::AnotherOscillatorSamples => {
            "Another oscillator uses samples. Change its waveform first."
        }
        Unavailable::OnlyOneOscillator => "A patch needs one oscillator.",
        Unavailable::RingNeedsTwoOscillators => "Ring mode needs oscillators A and B.",
        Unavailable::AllOscillatorsInUse => "All eight oscillators are in use.",
        Unavailable::AllPartialsInUse => "All 16 partials are in use.",
        Unavailable::AllLfosInUse => "All eight LFOs are in use.",
        Unavailable::AllRoutesInUse => "All 12 routes are in use.",
        Unavailable::NoLfo => "Add an LFO first.",
        Unavailable::NoOtherLfo => "Add another LFO first.",
        Unavailable::FollowsTheBeat => "Not while it follows the beat.",
        Unavailable::OnlyOneZone => "A sample needs one zone.",
        Unavailable::EveryZoneIsOneKey => "Every zone is one key wide.",
        Unavailable::NoResetToUndo => "No reset to undo.",
        Unavailable::WhileTheMicrophoneRecords => "Stop the microphone recording first.",
    }
}

/// Said when a preview is refused because rendering it would stop the page for too long.
pub const TOO_MUCH_TO_PLAY: &str = "Too much to play in the browser build yet.";
/// A WAV whose render and bytes are more than the browser's worker holds.
pub const TOO_MUCH_TO_RENDER: &str = "Too much to render in the browser build yet.";

/// Said when a preview is given up because its device never ran or stopped running.
pub const PREVIEW_NOT_HEARD: &str = "The browser is not playing the sound; press Play again.";

/// Why a take has no preview when its device never ran or stopped running: the take goes on, so
/// pressing Play, which would end it, is not offered.
pub const PREVIEW_DEVICE_NOT_RUNNING: &str = "the browser is not playing the sound.";

/// Said when a render begins where it runs elsewhere, so a person who pressed Play knows the page
/// is working and goes on answering; the desktop shows the same words without saying them.
pub const RENDERING_ELSEWHERE: &str = "Rendering in the background…";

/// Said when a render elsewhere or the hand-over of its sound is cancelled.
pub const RENDER_STOPPED: &str = "Render stopped.";

/// Said when Record is pressed where the song renders elsewhere: the take is made, and begins,
/// with its clock, only when the song is heard.
pub const TAKE_WAITS_FOR_THE_SONG: &str = "Rendering; the take begins when the song does.";

/// Said when a take that was waiting for its song is stopped before it began.
pub const TAKE_STOPPED_BEFORE_IT_BEGAN: &str =
    "Stopped before the take began; nothing was recorded.";

/// Why the desktop's audio refuses a sound held outside the application, which it is never
/// given; after "Could not start audio preview: ".
#[cfg(not(target_arch = "wasm32"))]
pub const DESKTOP_PLAYS_ONLY_SAMPLES: &str =
    "the desktop plays only the samples it rendered itself";

/// Why a render that ran elsewhere ended without a sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderWorkerFailure {
    /// The worker could not be made, or its script, its glue or its module did not load; with
    /// the reason the browser gave, when it gave one.
    CouldNotLoad(Option<String>),
    /// It did not say it was ready, or that it had started, within its deadline.
    DidNotStartInTime,
    /// Its script or its module belongs to another release of the page than the page's own.
    AnotherRelease,
    /// It stopped unexpectedly, and its panic's own message was handed over.
    Panicked(String),
    /// It stopped with nothing said: an exhausted memory reaches no panic hook, so running out
    /// of memory and any other stop cannot honestly be told apart.
    StoppedUnexpectedly,
    /// It sent something that could not be read.
    CouldNotRead,
    /// The page was left while it rendered, and has been come back to.
    PageLeft,
    /// A draft's recording could not be read, or was read at another length than it was picked
    /// with.
    RecordingUnread,
    /// A draft's recording was not read within its deadline.
    RecordingReadLate,
    /// A loaded file given to the worker could not be read, was read at another length than it
    /// was picked with, or was not read within its deadline: named, for the person to load again.
    GivenFileUnread { name: String },
    /// An inspection of a loaded file did not answer within its deadline.
    InspectionTooLong,
}

/// What a render that ended elsewhere without a sound says, after "Could not render audio: ".
pub fn render_worker_failure(failure: &RenderWorkerFailure) -> String {
    match failure {
        RenderWorkerFailure::CouldNotLoad(None) => "the render worker did not load".to_owned(),
        RenderWorkerFailure::CouldNotLoad(Some(reason)) => {
            format!("the render worker did not load: {reason}")
        }
        RenderWorkerFailure::DidNotStartInTime => {
            "the render worker did not start in time".to_owned()
        }
        RenderWorkerFailure::AnotherRelease => {
            "the render worker belongs to another release of this page; reload the page".to_owned()
        }
        RenderWorkerFailure::Panicked(message) => {
            format!("the render stopped unexpectedly: {message}")
        }
        RenderWorkerFailure::StoppedUnexpectedly => {
            "the render ran out of memory or stopped unexpectedly".to_owned()
        }
        RenderWorkerFailure::CouldNotRead => {
            "what the render worker sent could not be read".to_owned()
        }
        RenderWorkerFailure::PageLeft => {
            "the render stopped when the page was left; press Play again".to_owned()
        }
        // Only a draft reads a recording, and its sentence names it: `recovery::draft_worker_failure`.
        RenderWorkerFailure::RecordingUnread => recovery::recording_changed("the recording"),
        RenderWorkerFailure::RecordingReadLate => {
            recovery::recording_not_read_in_time("the recording")
        }
        RenderWorkerFailure::GivenFileUnread { name } => sounds::loaded_file_unread(name),
        RenderWorkerFailure::InspectionTooLong => sounds::INSPECTION_TOO_LONG.to_owned(),
    }
}

/// What a sound that could not be handed to the page's audio says, after "Could not render
/// audio: ".
pub fn hand_over_failed(reason: &str) -> String {
    format!("the sound could not be handed to the browser's audio: {reason}")
}

/// What a page says in place of the editor when the workstation could not start on it, with the
/// reason.
pub fn start_failure(reason: &str) -> String {
    format!("MIDI Evil did not start: {reason}")
}

/// Why a page whose named bundle address is not a directory's cannot start: every file of the
/// bundle is found by adding its name to that address.
pub fn bundle_base_without_slash(base: &str) -> String {
    format!("the bundle address the page names, {base}, does not end in a slash")
}

/// What a take says whenever it goes on without its preview, whatever the reason: the take is
/// not lost with the sound, and saying only that the preview failed would leave a person to
/// guess whether the take did.
pub fn recording_without_preview(reason: &str) -> String {
    format!("Recording with the independent clock; audio preview unavailable: {reason}")
}

/// The MIDI input before anyone has asked for access: the browser's standing from the start.
pub const MIDI_NOT_ASKED: &str = "Press Refresh MIDI inputs to look for a MIDI input.";

/// The MIDI input's label while no port is chosen, as the desktop has always shown it.
pub const NO_MIDI_INPUT_CONNECTED: &str = "No MIDI input connected";

/// Said when the chosen port is no longer among the ports there are.
pub const MIDI_INPUT_GONE: &str = "The selected MIDI input is no longer available.";

/// What the MIDI input says of where access stands, with the number of inputs when it is had.
pub fn midi_standing(standing: &MidiStanding, input_count: usize) -> String {
    match standing {
        MidiStanding::Unsupported => "This browser has no MIDI input.".to_owned(),
        MidiStanding::NotAsked => MIDI_NOT_ASKED.to_owned(),
        MidiStanding::Asking => "Waiting for the browser's permission for MIDI.".to_owned(),
        MidiStanding::Refused => {
            "The browser refused MIDI input; allow it in the browser's settings for this page."
                .to_owned()
        }
        MidiStanding::Granted if input_count == 0 => "No MIDI input found.".to_owned(),
        MidiStanding::Granted => format!("MIDI inputs: {input_count}."),
        MidiStanding::Failed(reason) => reason.clone(),
    }
}

/// Said when a chosen port is open and its messages reach the take.
pub fn recording_midi_from(port: &str) -> String {
    format!("Recording MIDI from {port}")
}

/// Said when a chosen port could not be opened, which leaves nothing chosen.
pub fn midi_input_failed(reason: &str) -> String {
    format!("Could not open the MIDI input: {reason}")
}

/// "Bass, 4 of 12 synth sounds": which sound a track has and where it is in the list that
/// Previous and Next walk. A sound the list does not hold says so.
/// What a platform leaves out of what the desktop shows, as the page's list of what is
/// desktop-only says it.
pub fn left_out_name(thing: Shown) -> &'static str {
    match thing {
        Shown::View(View::Mixer) => "The Mixer",
        Shown::View(View::Synth) => "The Synth view and its patch lab",
        Shown::View(View::Keyboard) => "The Keyboard view",
        Shown::View(View::Pads) => {
            "The Pads view; a drum track's notes are edited in the piano roll"
        }
        Shown::View(View::Song) => "The Song view",
        Shown::View(View::Notes) => "The piano roll",
        Shown::Automation => "The piano roll's automation lanes",
        Shown::ImportMidi => "Importing a MIDI file",
        Shown::RecoverRhythmFromWav => "Recovering a rhythm from a WAV file",
        Shown::RelinkMidi => "Relinking the MIDI file a project was imported from",
        Shown::ExportMidi => "Exporting MIDI",
        Shown::WavRenders => "Rendering a WAV of the mix or a section",
        Shown::StemsAndParts => "Rendering track stems and arrangement parts",
        Shown::LoadSoundFiles => "Loading sound files into the library",
        Shown::MovingWindows => "Moving a window by its title bar",
        Shown::ResizingPanels => "Resizing the side panel or the Automation panel",
        Shown::Microphone => "Recording the microphone into a synth patch",
    }
}

pub fn describe_sound(name: &str, position: Option<usize>, count: usize, kind: &str) -> String {
    let kind = kind.to_lowercase();
    let noun = if count == 1 { "sound" } else { "sounds" };
    match position {
        Some(index) => format!("{name}, {} of {count} {kind} {noun}", index + 1),
        None => format!("{name}, not one of the {count} {kind} {noun} listed"),
    }
}

/// "track 1 of 2, Lead, muted, sound Lead": which track the arranger's cursor is on.
pub fn describe_track(index: usize, count: usize, name: &str, muted: bool, sound: &str) -> String {
    format!(
        "track {} of {count}, {name}{}, sound {sound}",
        index + 1,
        if muted { ", muted" } else { "" }
    )
}

/// "Added Track 2, a synth track with the Lead sound."
pub fn track_added(name: &str, kind: &str, sound: &str) -> String {
    format!("Added {name}, a {kind} track with the {sound} sound.")
}

/// "Removed Track 2; 1 track left."
pub fn track_removed(name: &str, remaining: usize) -> String {
    let tracks = if remaining == 1 { "track" } else { "tracks" };
    format!("Removed {name}; {remaining} {tracks} left.")
}

/// One part as the arranger's cursor finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartPlace<'a> {
    /// Its place among the track's parts in the order they play, from 0.
    pub place: usize,
    pub part_count: usize,
    pub pattern: &'a str,
    pub start_tick: u64,
    pub length_ticks: u64,
    /// How many parts, on any track, play its pattern.
    pub sharing: usize,
}

/// "part 2 of 3, Pattern 1, bar 3 beat 1, 1 bar, shared by 2 parts": a part, where it sits in
/// the song and how far an edit of its pattern reaches.
pub fn describe_part(part: PartPlace<'_>, meter: Meter) -> String {
    let bars = meter.bar_ticks();
    let span = if part.length_ticks.is_multiple_of(bars) {
        let count = part.length_ticks / bars;
        format!("{count} {}", if count == 1 { "bar" } else { "bars" })
    } else {
        length(part.length_ticks, meter)
    };
    let sharing = if part.sharing > 1 {
        format!("shared by {} parts", part.sharing)
    } else {
        "the only part playing it".to_owned()
    };
    format!(
        "part {} of {}, {}, {}, {span}, {sharing}",
        part.place + 1,
        part.part_count,
        part.pattern,
        position(part.start_tick, meter, Origin::Song),
    )
}

/// The arranger's accessible name: the track the cursor is on and, on it, the part or the
/// unique timeline. A track whose unique timeline holds notes says so wherever the cursor is.
pub fn song_name(project: &Project, cursor: Option<SongCursor>, sound: &str) -> String {
    let Some(cursor) = cursor else {
        return "Song, no tracks".to_owned();
    };
    let track = &project.tracks[cursor.track];
    let notes = track.notes.len();
    let note_count = format!("{notes} {}", if notes == 1 { "note" } else { "notes" });
    let parts = track.parts.len();
    let part_count = match parts {
        0 => "no parts".to_owned(),
        1 => "1 part".to_owned(),
        count => format!("{count} parts"),
    };
    let place = match cursor.part {
        None if notes == 0 => format!("unique timeline, empty, {part_count}"),
        None => format!("unique timeline, {note_count}, {part_count}"),
        Some(index) => {
            let part = track.parts[index];
            let described = describe_part(
                PartPlace {
                    place: arranger_cursor::parts_in_time_order(track)
                        .iter()
                        .position(|&walked| walked == index)
                        .unwrap_or(0),
                    part_count: parts,
                    pattern: &project.patterns[part.pattern].name,
                    start_tick: part.start_tick,
                    length_ticks: part.length_ticks,
                    sharing: arranger_cursor::parts_sharing(project, part.pattern),
                },
                Meter::of(project),
            );
            if notes == 0 {
                described
            } else {
                format!("{described}; the unique timeline has {note_count}")
            }
        }
    };
    format!(
        "Song, {}, {place}",
        describe_track(
            cursor.track,
            project.tracks.len(),
            &track.name,
            track.muted,
            sound
        )
    )
}

/// What one arranger command did, for the polite announcement. `None` when the arranger's name
/// alone says it: a move of the cursor, or a part moved to where its name now places it.
pub fn describe_song_outcome(outcome: &SongOutcome, meter: Meter) -> Option<String> {
    let text = match outcome {
        SongOutcome::Moved | SongOutcome::Edited | SongOutcome::Opened => return None,
        SongOutcome::AlreadyFirst => return describe_outcome(Outcome::AlreadyFirst, Origin::Song),
        SongOutcome::AlreadyLast => return describe_outcome(Outcome::AlreadyLast, Origin::Song),
        SongOutcome::AlreadyAtStart => {
            return describe_outcome(Outcome::AlreadyAtStart, Origin::Song);
        }
        SongOutcome::NoTrackAbove => "No track above.".to_owned(),
        SongOutcome::NoTrackBelow => "No track below.".to_owned(),
        SongOutcome::NoPart => unavailable_reason(Unavailable::NoPartSelected).to_owned(),
        SongOutcome::Removed => {
            return describe_outcome(Outcome::Deleted { count: 1 }, Origin::Song);
        }
        SongOutcome::PartAdded { pattern } => {
            format!("Added a part playing the new {pattern}.")
        }
        SongOutcome::SectionDuplicated { copied: 0 } => {
            "Nothing in the loop to duplicate.".to_owned()
        }
        SongOutcome::SectionDuplicated { copied } => format!(
            "Duplicated {copied} {} after the loop.",
            if *copied == 1 {
                "event or part"
            } else {
                "events and parts"
            }
        ),
        SongOutcome::Looping {
            start_tick,
            end_tick,
        } => format!(
            "Looping from {} to {}.",
            position(*start_tick, meter, Origin::Song),
            position(*end_tick, meter, Origin::Song)
        ),
        SongOutcome::PlaybackStartsAt { bar } => format!("Playback starts at bar {bar}."),
        SongOutcome::PartDuplicated { sharing, pattern } => {
            format!("Duplicated the part; {sharing} parts now play {pattern}.")
        }
        SongOutcome::MadeUnique { pattern } => {
            format!("This part now plays its own pattern, {pattern}.")
        }
        SongOutcome::Merged => "Merged into the unique timeline.".to_owned(),
        SongOutcome::Failed(error) => error.clone(),
    };
    Some(text)
}

/// "Pattern 1 of Track 1, in the piano roll": what the roll was opened on, said once focus has
/// arrived there.
pub fn opened_in_roll(track: &str, pattern: Option<&str>) -> String {
    match pattern {
        Some(pattern) => format!("{pattern} of {track}, in the piano roll."),
        None => format!("The unique timeline of {track}, in the piano roll."),
    }
}

/// The desktop's roll description.
#[cfg(test)]
pub fn roll_key_help(command_key: &str) -> String {
    roll_key_help_on(command_key, Platform::Desktop)
}

/// The roll's accessible description: every chord of its keyboard model on this platform, read
/// once on focus. `command_key` is what the platform calls the key that `Modifiers::command`
/// means.
pub fn roll_key_help_on(command_key: &str, platform: Platform) -> String {
    key_help::editor_description(key_help::Surface::Roll, command_key, platform)
}

/// The arranger's accessible description, from the same kind of table.
pub fn song_key_help_on(command_key: &str, platform: Platform) -> String {
    key_help::editor_description(key_help::Surface::Song, command_key, platform)
}

/// The lane's accessible description, from its table.
pub fn lane_key_help_on(command_key: &str, platform: Platform) -> String {
    key_help::editor_description(key_help::Surface::Lane, command_key, platform)
}

/// The name of the key that `Modifiers::command` stands for on this platform.
pub fn platform_command_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "Command"
    } else {
        "Control"
    }
}

pub fn roll_command_action(command: RollCommand) -> &'static str {
    match command {
        RollCommand::Previous => "previous note",
        RollCommand::Next => "next note",
        RollCommand::First => "first note",
        RollCommand::Last => "last note",
        RollCommand::PitchUp => "a semitone higher",
        RollCommand::PitchDown => "a semitone lower",
        RollCommand::OctaveUp => "an octave higher",
        RollCommand::OctaveDown => "an octave lower",
        RollCommand::Earlier => "moves the selection earlier",
        RollCommand::Later => "moves the selection later",
        RollCommand::Shorter => "shorter",
        RollCommand::Longer => "longer",
        RollCommand::ExtendPrevious => "extends the selection to the previous note",
        RollCommand::ExtendNext => "extends the selection to the next note",
        RollCommand::ExtendFirst => "extends the selection to the first note",
        RollCommand::ExtendLast => "extends the selection to the last note",
        RollCommand::SelectAll => "selects every note",
        RollCommand::Mark => {
            "marks the selected notes, which stay selected as the arrows move on, or takes a mark off"
        }
        RollCommand::Add => "adds a note",
        RollCommand::Delete => "removes the selection",
        RollCommand::ClearSelection => "clears the selection",
        RollCommand::ReadTransport => "reads the transport",
    }
}

pub fn lane_command_action(command: LaneCommand) -> &'static str {
    match command {
        LaneCommand::Previous => "previous point",
        LaneCommand::Next => "next point",
        LaneCommand::First => "first point",
        LaneCommand::Last => "last point",
        LaneCommand::ValueUp => "raises the value a step",
        LaneCommand::ValueDown => "lowers the value a step",
        LaneCommand::ValueUpFar => "raises the value a large step",
        LaneCommand::ValueDownFar => "lowers the value a large step",
        LaneCommand::Earlier => "moves the point earlier",
        LaneCommand::Later => "moves the point later",
        LaneCommand::Add => "adds a point",
        LaneCommand::Delete => "removes the point",
        LaneCommand::ClearSelection => "clears the selection",
        LaneCommand::ReadTransport => "reads the transport",
    }
}

pub fn song_command_action(command: SongCommand) -> &'static str {
    match command {
        SongCommand::Previous => "previous part, then the track's unique timeline",
        SongCommand::Next => "next part",
        SongCommand::TrackAbove => "track above, at the same point in the song",
        SongCommand::TrackBelow => "track below, at the same point in the song",
        SongCommand::First => "the track's unique timeline",
        SongCommand::Last => "the track's last part",
        SongCommand::Earlier => "moves the part a bar earlier",
        SongCommand::Later => "moves the part a bar later",
        SongCommand::Open => "opens it in the piano roll",
        SongCommand::Delete => "removes the part",
        SongCommand::StartHere => "starts playback at the part's first bar",
        SongCommand::ReadTransport => "reads the transport",
        SongCommand::AddPatternPart => "adds a part with a new pattern",
        SongCommand::DuplicateLoop => "duplicates the loop",
        SongCommand::UniqueTimeline => "opens the track's unique timeline",
        SongCommand::LoopPart => "loops the part",
        SongCommand::DuplicateShared => "duplicates the part",
        SongCommand::MakeUnique => "gives the part its own pattern",
        SongCommand::MergeToTimeline => "merges the part into the unique timeline",
        SongCommand::Select(_) => "selects",
        SongCommand::MoveTo(_) => "moves the part",
        SongCommand::Resize(_) => "resizes the part",
        SongCommand::StartAtBar(_) => "starts playback at the bar",
    }
}

/// The regions F6 moves between where the Automation panel is shown, and where it is not: the
/// one place they are listed, as macros so the key table's static sentence is built from them.
macro_rules! regions_with_the_automation_panel {
    () => {
        "the toolbar, the side panel, the editor and the Automation panel"
    };
}
macro_rules! regions_without_the_automation_panel {
    () => {
        "the toolbar, the side panel and the editor"
    };
}

/// The regions F6 moves between, as a sentence lists them: the Automation panel is one only
/// where the platform shows it.
pub fn regions_listed(platform: Platform) -> &'static str {
    if platform.shows(Shown::Automation) {
        regions_with_the_automation_panel!()
    } else {
        regions_without_the_automation_panel!()
    }
}

/// "The piano roll is open. F6 moves between the toolbar, the side panel, the editor and the
/// Automation panel.": what Start composing says, naming the regions this platform has.
/// The Track or the More panel was opened from the bars.
pub fn side_panel_opened(panel: &str, next_region_chord: &str) -> String {
    format!("The {panel} panel is open; {next_region_chord} reaches it, and Escape closes it.")
}

pub fn side_panel_closed(panel: &str) -> String {
    format!("The {panel} panel is closed.")
}

pub fn piano_roll_opened(next_region_chord: &str, platform: Platform) -> String {
    format!(
        "The piano roll is open. {next_region_chord} moves between {}.",
        regions_listed(platform)
    )
}

pub fn app_command_action(command: AppCommand, platform: Platform) -> &'static str {
    match command {
        AppCommand::NewProject => "a new project",
        AppCommand::OpenProject => "opens a project",
        AppCommand::SaveProject => "saves the project",
        AppCommand::Undo => "undoes the last edit",
        AppCommand::Redo => "redoes it",
        AppCommand::PreviousSound => "the previous sound for the selected track",
        AppCommand::NextSound => "the next sound for the selected track",
        AppCommand::PlayOrStop => {
            "plays or stops the song, where the focused control does not take Space"
        }
        AppCommand::NextRegion if platform.shows(Shown::Automation) => {
            concat!("the next region: ", regions_with_the_automation_panel!())
        }
        AppCommand::NextRegion => {
            concat!("the next region: ", regions_without_the_automation_panel!())
        }
        AppCommand::PreviousRegion => "the region before",
    }
}

/// A number with at most three decimals and no trailing zeros: 1, 2.5, 1.333.
fn decimal(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests;
