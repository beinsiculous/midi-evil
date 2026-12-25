//! What the Keyboard view and the keyboard under the Synth view say: the names of their controls,
//! the values of the bend, the pads and the knob, what each command did, and why the keyboard
//! cannot play. A note is never spoken as it is played: the sound is the feedback, and speech
//! would cover it.

use evil_synth::PerformanceDestination;

use super::PITCH_CLASS_NAMES;
use crate::keyboard::KeyboardCommand;

/// What the view's scroll area is named after.
pub const KEYBOARD: &str = "Keyboard";
pub const LETTER_KEYS_PLAY: &str = "Letter keys play notes";
pub const OCTAVE_DOWN: &str = "Octave down";
pub const OCTAVE_UP: &str = "Octave up";
pub const VELOCITY: &str = "Velocity";
pub const SUSTAIN: &str = "Sustain";
pub const ALL_NOTES_OFF: &str = "All notes off";
pub const PITCH_BEND: &str = "Pitch bend";
pub const CENTER_PITCH_BEND: &str = "Center pitch bend";
pub const PERFORMANCE_KNOB: &str = "Performance knob";
pub const CENTER_PERFORMANCE_KNOB: &str = "Center performance knob";

pub const WHEEL_HINT: &str = "Pitch bend · hold and drag to bend; let go to return to center. \
                              A bend set from the keys stays until Center.";
pub const PAD_HINT: &str = "Drag to modulate · double-click centers";
/// The help the piano button holds, which never changes, so focus on it is never spoken over.
pub const PIANO_HELP: &str = "Enter reads what is held again";

/// What a key beside the letters does, for the keyboard notes.
pub fn command_action(command: KeyboardCommand) -> &'static str {
    match command {
        KeyboardCommand::OctaveDown => "an octave down",
        KeyboardCommand::OctaveUp => "an octave up",
        KeyboardCommand::Silence => "stops every note, as All notes off does",
    }
}

/// The keyboard notes' line for the keys that play, from their names.
pub fn letters_play(letters: &[&str]) -> String {
    format!(
        "{}: play a note each while held, black keys included, up from the lowest C shown",
        letters.join(", ")
    )
}

/// The keyboard notes' last line on the keyboard: the switch that takes all its keys away.
pub fn switch_of_the_letters() -> String {
    format!("{LETTER_KEYS_PLAY}: the switch, among the first controls, that turns these keys off")
}

pub const LETTERS_ARE_OFF: &str = "Letter keys are off";

pub const LOWEST_OCTAVE: &str = "Already the lowest octave.";
pub const HIGHEST_OCTAVE: &str = "Already the highest octave.";
pub const SILENCED: &str = "All notes off.";
pub const PITCH_BEND_CENTERED: &str = "Pitch bend centered.";
pub const PERFORMANCE_KNOB_CENTERED: &str = "Performance knob centered.";

/// Why neither keyboard is there with a drum track selected.
pub const SELECT_A_SYNTH: &str = "Select a synth instrument to edit and play it.";
pub const RETRY_INSTRUMENT: &str = "Retry instrument";

/// "Instrument loaded: Lead.": what came of a retry that found the patch.
pub fn instrument_loaded(patch: &str) -> String {
    format!("Instrument loaded: {patch}.")
}

pub fn patch_not_loaded(error: &str) -> String {
    format!("Could not load synth patch: {error}")
}

pub fn audio_not_started(error: &str) -> String {
    format!("Could not start keyboard audio: {error}")
}

pub fn audio_not_updated(error: &str) -> String {
    format!("Could not update keyboard audio: {error}")
}

/// Where an instrument takes a while to come up, for a person who struck a note meanwhile.
pub const SOUND_IS_LOADING: &str = "Keyboard sound is loading.";
pub const SOUND_IS_READY: &str = "Keyboard sound is ready.";
/// A note from a MIDI device is no gesture a browser turns a page's sound on for.
pub const PRESS_ANY_KEY: &str = "Press any key to turn the sound on.";
pub const SAMPLES_TOO_LARGE: &str = "This sound's samples are too large to play from the keyboard \
                                     here. It still plays in the song.";
/// Under the pads, where the view that saves a patch is not shown.
pub const NOT_SAVED_WITH_THE_PROJECT: &str =
    "Pads and knob change what you hear now. They are not saved with the project.";

/// A sound the instrument did not take up, for the reason it gave.
pub fn sound_refused(reason: &str) -> String {
    format!("This sound cannot be played from the keyboard here: {reason}")
}

/// "This sound plays 16 notes at once here."
pub fn notes_at_once(notes: u8) -> String {
    format!("This sound plays {notes} notes at once here.")
}

/// Why the browser's instrument did not come up, or ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveFailure {
    /// The browser made no audio context, for this reason.
    NoContext(String),
    /// It has no audio worklets, which a page served without encryption is not given either.
    NoWorklets,
    /// The browser's audio runs at a rate no sound is made for.
    SampleRate(u32),
    /// The worklet's script, its module or the node did not load, for this reason.
    CouldNotLoad(String),
    DidNotStartInTime,
    AnotherRelease,
    /// It stopped, with the reason when one was given.
    Stopped(Option<String>),
}

impl LiveFailure {
    /// What follows "Could not start keyboard audio: ".
    pub fn reason(&self) -> String {
        match self {
            Self::NoContext(reason) => format!("the browser made no audio context: {reason}"),
            Self::NoWorklets => "this browser gives this page no audio worklet".to_owned(),
            Self::SampleRate(rate) => {
                format!("the browser's audio runs at {rate} hertz, which no sound is made for")
            }
            Self::CouldNotLoad(reason) => format!("the audio worklet did not load: {reason}"),
            Self::DidNotStartInTime => "the audio worklet did not start in time".to_owned(),
            Self::AnotherRelease => {
                "the audio worklet belongs to another release of this page; reload the page"
                    .to_owned()
            }
            Self::Stopped(None) => "the audio worklet stopped unexpectedly".to_owned(),
            Self::Stopped(Some(reason)) => {
                format!("the audio worklet stopped unexpectedly: {reason}")
            }
        }
    }
}

/// "C3", "C sharp 3", "C minus 1": a pitch, short enough to be one of several.
fn note(pitch: u8) -> String {
    let octave = i32::from(pitch) / 12 - 1;
    match PITCH_CLASS_NAMES[usize::from(pitch % 12)] {
        name if octave < 0 => format!("{name} minus {}", -octave),
        name if name.len() == 1 => format!("{name}{octave}"),
        name => format!("{name} {octave}"),
    }
}

/// "C3 to B5": the three octaves the piano shows from `lowest`.
fn range(lowest: u8) -> String {
    format!("{} to {}", note(lowest), note(lowest + 35))
}

/// "C4 to B6."
pub fn octave_changed(lowest: u8) -> String {
    format!("{}.", range(lowest))
}

/// "Piano: C3 to B5. Holding C3, E3, G3. Sustain off."
pub fn piano(lowest: u8, held: impl IntoIterator<Item = u8>, sustain: bool) -> String {
    let held: Vec<_> = held.into_iter().map(note).collect();
    let held = if held.is_empty() {
        "Holding nothing".to_owned()
    } else {
        format!("Holding {}", held.join(", "))
    };
    let sustain = if sustain { "on" } else { "off" };
    format!("Piano: {}. {held}. Sustain {sustain}.", range(lowest))
}

/// A number painted with its sign, "+0.72", as it is said: "plus 0.72"; nothing for zero.
fn signed(painted: &str) -> Option<String> {
    let magnitude = painted.trim_start_matches(['+', '-']);
    if magnitude.parse::<f64>() == Ok(0.0) {
        return None;
    }
    let sign = if painted.starts_with('-') {
        "minus"
    } else {
        "plus"
    };
    Some(format!("{sign} {magnitude}"))
}

/// "plus 1.00 semitones": a bend from −1 to 1 over an instrument's range.
pub fn bend_value(bend: f64, range_semitones: f32) -> String {
    let semitones = format!("{:+.2}", bend * f64::from(range_semitones));
    format!(
        "{} semitones",
        signed(&semitones).unwrap_or_else(|| "0".to_owned())
    )
}

/// "In percent. 100 is plus 2.00 semitones.": the bend's description where its value is heard
/// as a bare number.
pub fn bend_help(range_semitones: f32) -> String {
    format!("In percent. 100 is {}.", bend_value(1.0, range_semitones))
}

/// What a pad's axis or the knob moves.
#[derive(Debug, Clone, PartialEq)]
pub enum Moves {
    Nothing,
    /// It is assigned, and what it is assigned to is not in use, for this reason.
    Inactive {
        destination: PerformanceDestination,
        reason: &'static str,
    },
    Active {
        destination: PerformanceDestination,
        depth: f32,
        /// How many more destinations it moves with this one.
        others: usize,
    },
}

/// "plus 0.72 octaves", or "no change" at the center: the offset a destination is given.
fn offset(destination: &PerformanceDestination, offset: f32) -> String {
    let painted = destination.format_offset(offset);
    let (number, unit) = painted.split_once(' ').unwrap_or((&painted, ""));
    let words = match unit {
        "oct" => " octaves",
        "ct" => " cents",
        "s" => " seconds",
        "Hz" => " hertz",
        "beats" => " beats",
        _ => "",
    };
    signed(number).map_or_else(
        || "no change".to_owned(),
        |number| format!("{number}{words}"),
    )
}

/// "XY 1 X, Filter cutoff", "XY 1 X, Filter cutoff and 2 more", "XY 1 X, unassigned": an axis,
/// with what it moves.
pub fn axis_name(axis: &str, moves: &Moves) -> String {
    match moves {
        Moves::Nothing => format!("{axis}, unassigned"),
        Moves::Inactive { destination, .. } => format!("{axis}, {}", destination.label()),
        Moves::Active {
            destination,
            others: 0,
            ..
        } => format!("{axis}, {}", destination.label()),
        Moves::Active {
            destination,
            others,
            ..
        } => format!("{axis}, {} and {others} more", destination.label()),
    }
}

const NO_ROUTE: &str = "No route of this patch uses it.";

/// "Inactive: enable filter.", "Inactive: LFO uses beats."
fn inactive(reason: &str) -> String {
    // An abbreviation keeps its capitals.
    let abbreviated = reason.chars().take(2).all(char::is_uppercase);
    let split = reason.chars().next().map_or(0, char::len_utf8);
    let (first, rest) = reason.split_at(split);
    if abbreviated {
        format!("Inactive: {reason}.")
    } else {
        format!("Inactive: {}{rest}.", first.to_lowercase())
    }
}

/// "62 percent", "62.5 percent".
fn percent(position: f64) -> String {
    let number = format!("{:.2}", position * 100.0);
    let number = number.trim_end_matches('0').trim_end_matches('.');
    format!("{number} percent")
}

/// "62 percent, plus 0.72 octaves", "62 percent. Inactive: enable filter.": a position from 0 to
/// 1, and the offset it makes.
pub fn position_value(position: f64, moves: &Moves) -> String {
    let percent = percent(position);
    match moves {
        Moves::Nothing => format!("{percent}. {NO_ROUTE}"),
        Moves::Inactive { reason, .. } => format!("{percent}. {}", inactive(reason)),
        Moves::Active {
            destination, depth, ..
        } => format!(
            "{percent}, {}",
            offset(destination, (position as f32 * 2.0 - 1.0) * depth)
        ),
    }
}

/// "In percent. 100 is plus 3.00 octaves.": an axis's description where its value is heard as a
/// bare number. It does not follow the value, so focus on the axis is never spoken over.
pub fn axis_help(moves: &Moves) -> String {
    match moves {
        Moves::Nothing => format!("In percent. {NO_ROUTE}"),
        Moves::Inactive { reason, .. } => format!("In percent. {}", inactive(reason)),
        Moves::Active {
            destination, depth, ..
        } => format!("In percent. 100 is {}.", offset(destination, *depth)),
    }
}

/// The knob's description, which says what it moves as well, since its name does not.
pub fn knob_help(moves: &Moves) -> String {
    let help = axis_help(moves);
    match moves {
        Moves::Nothing => help,
        Moves::Inactive { destination, .. } | Moves::Active { destination, .. } => {
            format!("Moves {}. {help}", destination.label())
        }
    }
}

/// "Center XY 1"
pub fn center_pad(pad: &str) -> String {
    format!("Center {pad}")
}

/// "XY 1 centered."
pub fn pad_centered(pad: &str) -> String {
    format!("{pad} centered.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_piano_says_its_range_what_is_held_and_the_sustain() {
        assert_eq!(
            piano(48, [48, 52, 55], false),
            "Piano: C3 to B5. Holding C3, E3, G3. Sustain off."
        );
        assert_eq!(
            piano(0, [1, 61], true),
            "Piano: C minus 1 to B1. Holding C sharp minus 1, C sharp 4. Sustain on."
        );
        assert_eq!(
            piano(84, [], false),
            "Piano: C6 to B8. Holding nothing. Sustain off."
        );
        assert_eq!(octave_changed(60), "C4 to B6.");
    }

    #[test]
    fn a_bend_is_said_in_the_instruments_semitones() {
        assert_eq!(bend_value(0.5, 2.0), "plus 1.00 semitones");
        assert_eq!(bend_value(-1.0, 12.0), "minus 12.00 semitones");
        assert_eq!(bend_value(0.0, 2.0), "0 semitones");
        assert_eq!(bend_help(2.0), "In percent. 100 is plus 2.00 semitones.");
    }

    #[test]
    fn an_axis_says_what_it_moves_and_by_how_much() {
        let cutoff = Moves::Active {
            destination: PerformanceDestination::FilterCutoff,
            depth: 3.0,
            others: 0,
        };
        assert_eq!(axis_name("XY 1 X", &cutoff), "XY 1 X, Filter cutoff");
        assert_eq!(
            position_value(0.62, &cutoff),
            "62 percent, plus 0.72 octaves"
        );
        assert_eq!(
            position_value(0.25, &cutoff),
            "25 percent, minus 1.50 octaves"
        );
        assert_eq!(position_value(0.5, &cutoff), "50 percent, no change");
        assert_eq!(
            position_value(0.625, &cutoff),
            "62.5 percent, plus 0.75 octaves"
        );
        assert_eq!(axis_help(&cutoff), "In percent. 100 is plus 3.00 octaves.");
        assert_eq!(
            knob_help(&cutoff),
            "Moves Filter cutoff. In percent. 100 is plus 3.00 octaves."
        );
        let rate = Moves::Active {
            destination: PerformanceDestination::LfoRate { lane: 0 },
            depth: -4.0,
            others: 2,
        };
        assert_eq!(
            axis_name("XY 2 Y", &rate),
            "XY 2 Y, LFO 1 rate (Hz) and 2 more"
        );
        assert_eq!(position_value(1.0, &rate), "100 percent, minus 4.00 hertz");
        let resonance = Moves::Active {
            destination: PerformanceDestination::FilterResonance,
            depth: 0.45,
            others: 0,
        };
        assert_eq!(position_value(1.0, &resonance), "100 percent, plus 0.45");
    }

    #[test]
    fn an_axis_that_moves_nothing_says_so_and_why() {
        assert_eq!(axis_name("XY 1 X", &Moves::Nothing), "XY 1 X, unassigned");
        assert_eq!(
            position_value(0.62, &Moves::Nothing),
            "62 percent. No route of this patch uses it."
        );
        assert_eq!(
            axis_help(&Moves::Nothing),
            "In percent. No route of this patch uses it."
        );
        let off = |destination, reason| Moves::Inactive {
            destination,
            reason,
        };
        let filter = off(PerformanceDestination::FilterCutoff, "Enable filter");
        assert_eq!(axis_name("XY 1 X", &filter), "XY 1 X, Filter cutoff");
        assert_eq!(
            position_value(0.62, &filter),
            "62 percent. Inactive: enable filter."
        );
        assert_eq!(axis_help(&filter), "In percent. Inactive: enable filter.");
        assert_eq!(
            axis_help(&off(
                PerformanceDestination::LfoRate { lane: 0 },
                "LFO uses beats"
            )),
            "In percent. Inactive: LFO uses beats."
        );
    }

    #[test]
    fn the_failures_and_the_centers_say_what_happened() {
        assert_eq!(instrument_loaded("Lead"), "Instrument loaded: Lead.");
        assert_eq!(
            patch_not_loaded("no such file"),
            "Could not load synth patch: no such file"
        );
        assert_eq!(
            audio_not_started("no device"),
            "Could not start keyboard audio: no device"
        );
        assert_eq!(
            audio_not_updated("bad cutoff"),
            "Could not update keyboard audio: bad cutoff"
        );
        assert_eq!(center_pad("XY 1"), "Center XY 1");
        assert_eq!(notes_at_once(16), "This sound plays 16 notes at once here.");
        let reason = || "no".to_owned();
        for (failure, words) in [
            (
                LiveFailure::NoContext(reason()),
                "the browser made no audio context: no",
            ),
            (
                LiveFailure::NoWorklets,
                "this browser gives this page no audio worklet",
            ),
            (
                LiveFailure::SampleRate(4000),
                "the browser's audio runs at 4000 hertz, which no sound is made for",
            ),
            (
                LiveFailure::CouldNotLoad(reason()),
                "the audio worklet did not load: no",
            ),
            (
                LiveFailure::DidNotStartInTime,
                "the audio worklet did not start in time",
            ),
            (
                LiveFailure::AnotherRelease,
                "the audio worklet belongs to another release of this page; reload the page",
            ),
            (
                LiveFailure::Stopped(None),
                "the audio worklet stopped unexpectedly",
            ),
            (
                LiveFailure::Stopped(Some(reason())),
                "the audio worklet stopped unexpectedly: no",
            ),
        ] {
            assert_eq!(failure.reason(), words);
        }
        assert_eq!(pad_centered("XY 1"), "XY 1 centered.");
    }
}
