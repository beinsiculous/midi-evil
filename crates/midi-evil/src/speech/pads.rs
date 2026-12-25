//! What the Pads view says: the names of its pads and controls, and what each command did, with
//! the pad's number and name. A strike is never spoken: the sound is the feedback, and speech
//! would cover it.

use std::path::Path;

use super::decimal;
use super::live::Words;
use super::mixer::parameter_value;
use crate::beats::cursor::{PadCommand, PadEdge};
use crate::controls::Unit;
use crate::effect_ui::EffectType;

/// What the scroll area of the view's controls is named after.
pub const PAD_CONTROLS: &str = "Pad controls";
pub const LETTER_KEYS_PLAY: &str = "Letter keys play pads";
pub const PLAY_PAGE: &str = "Play page";
pub const EDIT_PAGE: &str = "Edit pad page";
pub const OUTPUT_PAGE: &str = "Output page";
pub const SILENCE_ALL: &str = "Silence all";
pub const SILENCE_HINT: &str = "Stops every pad, as Escape does while the letter keys play";
pub const BANK_NAME: &str = "Bank name";
pub const BANK_GAIN: &str = "Bank gain";
pub const VELOCITY: &str = "Velocity";
pub const REPEAT_HELD_PADS: &str = "Repeat held pads";
pub const AUTO_BEAT_RATE: &str = "Auto beat rate";
pub const AUTO_BEAT_RATES: &str = "Auto beat rates";
pub const SAMPLE_EFFECT: &str = "Sample effect";
pub const SAMPLE_EFFECTS: &str = "Sample effects";
pub const UNDO_SAMPLE_EDIT: &str = "Undo sample edit";

/// "1/16": an auto beat rate as its list offers it.
pub fn rate_item(rate: u8) -> String {
    format!("1/{rate}")
}

/// Where a control of the Edit pad and Output pages acts, both counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Pad(usize),
    Bus(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Name,
    TrimStart,
    TrimEnd,
    Direction,
    Loop,
    ChokeGroup,
    Tuning,
    Attack,
    Decay,
    Sustain,
    TimedGate,
    GateLength,
    Release,
    Gain,
    Pan,
    Mute,
    /// To this bus, counted from 0.
    Send(usize),
    Filter,
    FilterCutoff,
    FilterResonance,
    FilterMode,
    FilterSlope,
}

fn place(place: Place) -> String {
    match place {
        Place::Pad(slot) => format!("Pad {}", slot + 1),
        Place::Bus(index) => format!("Bus {}", index + 1),
    }
}

/// "Pad 5, tuning", "Bus 2, filter cutoff".
pub fn control_name(at: Place, control: Control) -> String {
    let words = match control {
        Control::Name => "name",
        Control::TrimStart => "trim start",
        Control::TrimEnd => "trim end",
        Control::Direction => "direction",
        Control::Loop => "loop",
        Control::ChokeGroup => "choke group",
        Control::Tuning => "tuning",
        Control::Attack => "attack",
        Control::Decay => "decay",
        Control::Sustain => "sustain",
        Control::TimedGate => "timed gate",
        Control::GateLength => "gate length",
        Control::Release => "release",
        Control::Gain => "gain",
        Control::Pan => "pan",
        Control::Mute => "mute",
        Control::Send(bus) => return format!("{}, send to bus {}", place(at), bus + 1),
        Control::Filter => "filter",
        Control::FilterCutoff => "filter cutoff",
        Control::FilterResonance => "filter resonance",
        Control::FilterMode => "filter mode",
        Control::FilterSlope => "filter slope",
    };
    format!("{}, {words}", place(at))
}

/// "Pad 5, filter modes": the list one of these controls opens.
pub fn control_menu(at: Place, control: Control) -> String {
    format!("{}s", control_name(at, control))
}

/// "0.25 seconds", "1 second".
fn seconds(length: f64) -> String {
    if length > 0.0 && length < 0.0005 {
        return "under 0.001 seconds".to_owned();
    }
    parameter_value(&decimal(length), Unit::Seconds)
}

/// "12,000".
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// "12,000 frames, 0.25 seconds": a trim point.
pub fn trim_value(frames: usize, sample_rate: u32) -> String {
    format!(
        "{} {}, {}",
        grouped(frames),
        if frames == 1 { "frame" } else { "frames" },
        seconds(frames as f64 / f64::from(sample_rate))
    )
}

/// A trim point's description on the desktop, where a screen reader is given its value as a bare
/// number. It never changes with the value, which would be spoken at every step.
pub fn trim_help(sample_rate: u32) -> String {
    format!(
        "In frames, {} to a second.",
        grouped(usize::try_from(sample_rate).unwrap_or(usize::MAX))
    )
}

/// "Pad 5, A, Snare", "Pad 5, A, Snare, muted", "Pad 5, A, empty": the pad the cursor is on, with
/// the key that plays it. `pad` is its name and whether it is muted.
pub fn pad_name(slot: usize, key: &str, pad: Option<(&str, bool)>) -> String {
    let mut text = format!("Pad {}, {key}", slot + 1);
    match pad {
        None => text.push_str(", empty"),
        Some((name, muted)) => {
            if !name.trim().is_empty() {
                text.push_str(", ");
                text.push_str(name);
            }
            if muted {
                text.push_str(", muted");
            }
        }
    }
    text
}

/// What a move past the end of a row or a column says, the cursor staying where it is.
pub fn edge_reached(edge: PadEdge) -> &'static str {
    match edge {
        PadEdge::RowStart => "First pad of the row.",
        PadEdge::RowEnd => "Last pad of the row.",
        PadEdge::Top => "Top row.",
        PadEdge::Bottom => "Bottom row.",
    }
}

pub fn command_action(command: PadCommand) -> &'static str {
    match command {
        PadCommand::Left => "pad to the left",
        PadCommand::Right => "pad to the right",
        PadCommand::Up => "pad above",
        PadCommand::Down => "pad below",
        PadCommand::RowStart => "first pad of the row",
        PadCommand::RowEnd => "last pad of the row",
        PadCommand::Play => "plays the pad, repeated while held if Repeat held pads is on",
    }
}

/// The keyboard notes' line for the keys that play, from their names, lowest pad first.
pub fn letters_play(keys: &[&str]) -> String {
    format!(
        "{}: play pads 1 to {}, from anywhere in the view but a text field",
        keys.join(", "),
        keys.len()
    )
}

pub const ESCAPE_SILENCES: &str = "Escape: stops every pad, as Silence all does";

/// The keyboard notes' last line on the pads: the switch that takes these keys away.
pub fn switch_of_the_letters() -> String {
    format!(
        "{LETTER_KEYS_PLAY}: the switch, first in the view, that turns the letters, the digits \
         and Escape off"
    )
}

pub const LETTERS_ARE_OFF: &str = "Letter keys are off";
pub const SILENCED: &str = "All pads silenced.";

pub const LIVE_SOUND: Words = Words {
    loading: "Pads sound is loading.",
    ready: "Pads sound is ready.",
    samples_too_large: "This bank's samples are too large to play from the pads here. It still \
                        plays in the song.",
    refused: bank_refused,
};

fn bank_refused(reason: &str) -> String {
    format!("This bank cannot be played from the pads here: {reason}")
}

pub fn audio_not_started(error: &str) -> String {
    format!("Could not start the pads' audio: {error}")
}

pub fn audio_not_updated(error: &str) -> String {
    format!("Could not update the pads' audio: {error}")
}

/// "pad 5, Snare", or "pad 5" for one that is empty or has no name.
fn pad(slot: usize, name: &str) -> String {
    if name.trim().is_empty() {
        format!("pad {}", slot + 1)
    } else {
        format!("pad {}, {name}", slot + 1)
    }
}

/// The same with a sentence going on after it: the name is set off on both sides.
fn pad_then(slot: usize, name: &str) -> String {
    if name.trim().is_empty() {
        format!("Pad {}", slot + 1)
    } else {
        format!("Pad {}, {name},", slot + 1)
    }
}

/// What a sample command edits, for its undo and its failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleEdit {
    Crop,
    Normalize,
    Effect,
    Clear,
    Load,
}

impl SampleEdit {
    /// What the one-step undo would take back, as the view shows it beside its button.
    pub fn shown(self) -> &'static str {
        match self {
            Self::Crop => "crop",
            Self::Normalize => "normalize",
            Self::Effect => "effect",
            Self::Clear => "clear",
            Self::Load => "load",
        }
    }
}

pub fn cropped(slot: usize, name: &str, length: f64) -> String {
    format!("{} cropped to {}.", pad_then(slot, name), seconds(length))
}

pub fn nothing_to_crop(slot: usize, name: &str) -> String {
    format!(
        "{} is not trimmed, so there is nothing to crop.",
        pad_then(slot, name)
    )
}

pub fn normalized(slot: usize, name: &str) -> String {
    format!("{} normalized.", pad_then(slot, name))
}

pub fn already_normalized(slot: usize, name: &str) -> String {
    format!("{} is already normalized.", pad_then(slot, name))
}

pub fn silent(slot: usize, name: &str) -> String {
    format!(
        "{} is silent, so there is nothing to normalize.",
        pad_then(slot, name)
    )
}

pub fn effect_applied(effect: EffectType, slot: usize, name: &str) -> String {
    format!("{} applied to {}.", effect.label(), pad(slot, name))
}

pub fn effect_changes_nothing(effect: EffectType, slot: usize, name: &str) -> String {
    format!(
        "{} as it is set changes nothing on {}.",
        effect.label(),
        pad(slot, name)
    )
}

pub fn cleared(slot: usize, name: &str) -> String {
    format!("{} cleared.", pad_then(slot, name))
}

pub fn already_empty(slot: usize) -> String {
    format!("Pad {} is already empty.", slot + 1)
}

/// Why a command on a pad's sound did nothing.
pub fn pad_is_empty(slot: usize) -> String {
    format!("Pad {} is empty. Load a WAV or AIFF first.", slot + 1)
}

pub fn loaded(slot: usize, name: &str, stereo: bool, length: f64) -> String {
    format!(
        "{} loaded, {}, {}.",
        pad_then(slot, name),
        if stereo { "stereo" } else { "mono" },
        seconds(length)
    )
}

pub const NOTHING_LOADED: &str = "Nothing loaded.";
pub const NOTHING_OPENED: &str = "Nothing opened.";
pub const NOT_SAVED: &str = "Not saved.";

/// "Undid the crop of pad 5, Snare.": `name` is the pad's as it is now, `None` where the undo
/// emptied it again.
pub fn undid(edit: SampleEdit, slot: usize, name: Option<&str>) -> String {
    let what = match edit {
        SampleEdit::Crop => "the crop of",
        SampleEdit::Normalize => "the normalizing of",
        SampleEdit::Effect => "the effect on",
        SampleEdit::Clear => "the clearing of",
        SampleEdit::Load => "the loading over",
    };
    match name {
        Some(name) => format!("Undid {what} {}.", pad(slot, name)),
        None => format!(
            "Undid the loading into pad {}. It is empty again.",
            slot + 1
        ),
    }
}

pub const NOTHING_TO_UNDO: &str = "No sample edit to undo.";

/// "Could not crop pad 5, Snare: …".
pub fn could_not(edit: SampleEdit, slot: usize, name: &str, error: &str) -> String {
    let what = match edit {
        SampleEdit::Crop => "crop",
        SampleEdit::Normalize => "normalize",
        SampleEdit::Effect => "apply the effect to",
        SampleEdit::Clear => "clear",
        SampleEdit::Load => "load a sound into",
    };
    format!("Could not {what} {}: {error}", pad(slot, name))
}

/// "snare.wav": a file as it is spoken, without the folder it is in.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub fn pad_saved(slot: usize, name: &str, path: &Path) -> String {
    format!("{} saved as {}.", pad_then(slot, name), file_name(path))
}

pub fn pad_not_saved(slot: usize, name: &str, error: &str) -> String {
    format!("Could not save {}: {error}", pad(slot, name))
}

/// A bank put in the place of the one that was there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewBank<'a> {
    Empty,
    LabKit,
    File(&'a Path),
}

/// "Opened drums.evilkit, 12 pads with a sound. Save bank links it to track 2.": `track` is
/// counted from 0.
pub fn bank_replaced(bank: NewBank<'_>, pads: usize, track: Option<usize>) -> String {
    let what = match bank {
        NewBank::Empty => "New bank, every pad empty.".to_owned(),
        NewBank::LabKit => format!("Lab kit, {}.", pads_with_a_sound(pads)),
        NewBank::File(path) => {
            format!("Opened {}, {}.", file_name(path), pads_with_a_sound(pads))
        }
    };
    match track {
        Some(track) => format!("{what} Save bank links it to track {}.", track + 1),
        None => what,
    }
}

fn pads_with_a_sound(pads: usize) -> String {
    match pads {
        1 => "1 pad with a sound".to_owned(),
        count => format!("{count} pads with a sound"),
    }
}

pub const KEPT_THE_BANK: &str = "Kept the unsaved bank.";

/// The title and the question before a command replaces a bank that is not saved.
pub const UNSAVED_BANK_TITLE: &str = "Unsaved drum bank";
pub const REPLACE_UNSAVED_BANK: &str = "Replace this bank and discard its unsaved changes?";

/// The title of the question about a file read while what it was to replace was edited.
pub const CHANGED_MEANWHILE_TITLE: &str = "Changed meanwhile";

pub fn bank_changed_meanwhile(file: &str) -> String {
    format!("The bank changed while {file} was read. Replace it?")
}

pub fn pad_changed_meanwhile(slot: usize) -> String {
    format!(
        "Pad {} changed while the file was read. Replace it?",
        slot + 1
    )
}

/// The No to that question: the pad is as it was.
pub fn kept_the_pad(slot: usize, name: &str) -> String {
    format!("Kept {}. {NOTHING_LOADED}", pad(slot, name))
}

/// A file whose bank was replaced, or whose track or project was left, before it was read.
pub fn bank_came_too_late(file: &str) -> String {
    format!("{file} was not opened: another bank is shown now.")
}

pub fn sound_came_too_late(file: &str) -> String {
    format!("{file} was not loaded: another bank is shown now.")
}

/// A picked file refused unread by its name: the browser's filter is advice.
pub fn not_a_bank(file: &str) -> String {
    format!("Could not open {file}: it is not a .evilkit file.")
}

pub fn not_a_sound(file: &str) -> String {
    format!("Could not load {file}: it is not a WAV or AIFF file.")
}

pub fn too_many_samples(file: &str, limit: usize) -> String {
    format!(
        "Could not open {file}: it holds more than {} samples, the most a bank may hold here.",
        grouped(limit)
    )
}

pub fn no_room_for(file: &str, room: usize, limit: usize) -> String {
    format!(
        "Could not load {file}: this bank has room for {} samples of the {} it may hold here, and \
         the file has more.",
        grouped(room),
        grouped(limit)
    )
}

pub fn effect_too_long(effect: EffectType, slot: usize, name: &str, limit: usize) -> String {
    format!(
        "Could not apply {} to {}: with its tail the bank would hold more than {} samples, the \
         most it may hold here.",
        effect.label(),
        pad(slot, name),
        grouped(limit)
    )
}

/// The bank of the selected track, while it is read and where it is not loaded.
pub fn loading_the_bank(file: &str) -> String {
    format!("Loading {file}.")
}

pub fn bank_not_loaded(file: &str) -> String {
    format!("{file} is not loaded. Load it to play and edit this track's pads.")
}

pub const LOAD_FILES_FOR_THIS_TRACK: &str = "Load files for this track";

/// A loaded kit that plays in a song and is more than the pads take, or could not be read.
pub fn bank_not_shown(cause: &str) -> String {
    format!("{cause} It still plays in the song.")
}

/// The title and the question before a bank is saved over the kit of other tracks.
pub const KIT_IN_USE_TITLE: &str = "Kit of other tracks";

pub fn also_the_kit_of(file: &str, tracks: &[&str]) -> String {
    let tracks = match tracks {
        [] => String::new(),
        [track] => (*track).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
    format!("{file} is also the kit of {tracks}. Replace it for them too?")
}

pub const NAME_THE_BANK: &str = "Not saved. Change the bank's name to save it under another.";

pub fn not_named_as_a_bank(file: &str) -> String {
    format!("Could not save {file}: a bank's name ends in .evilkit. Save it again.")
}

/// The bank written, its track linked to it: the project names it and does not hold it.
pub fn bank_saved_here(file: &str, edited_since: bool) -> String {
    let mut text = format!("Saved {file}. Load it again with this project next time.");
    if edited_since {
        text.push_str(EDITED_SINCE);
    }
    text
}

const EDITED_SINCE: &str = " The bank was edited since and is still unsaved.";

pub fn bank_saved_track_gone(file: &str) -> String {
    format!("Saved {file}, but its track is gone, so nothing is linked.")
}

pub fn bank_saved_another_sound(file: &str) -> String {
    format!("Saved {file}, but its track has another sound now, so nothing is linked.")
}

pub fn pad_downloading(slot: usize, name: &str, file: &str) -> String {
    format!("Downloading {file}: {}.", pad(slot, name))
}

/// The view was left while a pad's file was being made.
pub const PAD_NOT_MADE: &str = "Left the pads, so the pad was not saved.";

/// The questions before a command that takes an unsaved bank with it.
pub const DISCARD_BANKS_FOR_HISTORY: &str =
    "This undo or redo changes the project's instruments. Discard every unsaved bank?";
pub const DISCARD_BANK_WITH_ITS_TRACK: &str =
    "Delete the track and discard its bank's unsaved changes?";
pub const DISCARD_BANK_FOR_A_SOUND: &str =
    "Change the track's sound and discard its bank's unsaved changes?";

/// What the No to a question about an unsaved bank keeps, for each command that would lose it.
pub const KEPT_NOTHING_UNDONE: &str = "Kept the unsaved bank. Nothing was undone.";
pub const KEPT_NOTHING_REDONE: &str = "Kept the unsaved bank. Nothing was redone.";
pub const KEPT_THE_TRACK: &str = "Kept the unsaved bank and its track.";
pub const KEPT_THE_SOUND: &str = "Kept the unsaved bank. The track's sound is unchanged.";

pub fn bank_not_replaced(error: &str) -> String {
    format!("Could not open the bank: {error}")
}

/// The bank of the track that was selected, which did not load.
pub fn track_bank_not_loaded(error: &str) -> String {
    format!("Could not load the track's drum bank: {error}")
}

/// "Saved drums.evilkit and linked it to track 2."
pub fn bank_saved(path: &Path, track: Option<usize>) -> String {
    match track {
        Some(track) => format!(
            "Saved {} and linked it to track {}.",
            file_name(path),
            track + 1
        ),
        None => format!("Saved {}. No track is linked to it.", file_name(path)),
    }
}

pub fn bank_not_saved(error: &str) -> String {
    format!("Could not save the bank: {error}")
}

pub fn bank_saved_not_linked(path: &Path, error: &str) -> String {
    format!("Saved {}, but could not link it: {error}.", file_name(path))
}

/// "Pad 5, Snare, muted.", "Bus 2 unmuted.": `name` is a pad's.
pub fn mute_changed(at: Place, name: &str, muted: bool) -> String {
    let what = match at {
        Place::Pad(slot) => pad_then(slot, name),
        Place::Bus(_) => place(at),
    };
    format!("{what} {}.", if muted { "muted" } else { "unmuted" })
}

/// Why a looped pad's gate cannot be turned off: nothing else would end it.
pub fn loop_needs_its_gate(slot: usize, name: &str) -> String {
    format!("{} is looped, so its gate stays on.", pad_then(slot, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trim_point_says_its_frames_and_its_time() {
        assert_eq!(trim_value(12_000, 48_000), "12,000 frames, 0.25 seconds");
        assert_eq!(trim_value(1, 48_000), "1 frame, under 0.001 seconds");
        assert_eq!(trim_value(0, 48_000), "0 frames, 0 seconds");
        assert_eq!(
            trim_value(1_234_567, 44_100),
            "1,234,567 frames, 27.995 seconds"
        );
        assert_eq!(trim_help(44_100), "In frames, 44,100 to a second.");
    }

    #[test]
    fn a_pad_says_its_number_its_key_and_what_it_holds() {
        assert_eq!(pad_name(4, "A", Some(("Snare", false))), "Pad 5, A, Snare");
        assert_eq!(
            pad_name(4, "A", Some(("Snare", true))),
            "Pad 5, A, Snare, muted"
        );
        assert_eq!(pad_name(4, "A", Some((" ", false))), "Pad 5, A");
        assert_eq!(pad_name(15, "4", None), "Pad 16, 4, empty");
    }

    #[test]
    fn a_sentence_reads_whether_or_not_the_pad_has_a_name() {
        assert_eq!(
            cropped(4, "Snare", 0.25),
            "Pad 5, Snare, cropped to 0.25 seconds."
        );
        assert_eq!(cropped(4, "", 1.0), "Pad 5 cropped to 1 second.");
        assert_eq!(
            undid(SampleEdit::Clear, 4, Some("Snare")),
            "Undid the clearing of pad 5, Snare."
        );
        assert_eq!(
            undid(SampleEdit::Load, 4, None),
            "Undid the loading into pad 5. It is empty again."
        );
        assert_eq!(
            bank_replaced(NewBank::File(Path::new("/kits/drums.evilkit")), 12, Some(1)),
            "Opened drums.evilkit, 12 pads with a sound. Save bank links it to track 2."
        );
        assert_eq!(mute_changed(Place::Bus(1), "", true), "Bus 2 muted.");
    }
}
