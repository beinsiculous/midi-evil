//! What the Mixer view and the house parameter controls say: a value in its unit's words, the
//! names that tell where each control is, the sentences the view's commands are heard by, and
//! the levels a strip reads on demand. A control's place is said in full wherever the view could
//! hold two of its kind, so no two controls of the view share a name.

use evil_synth::DelayMode;

use crate::controls::{ParameterKey, Unit};
use crate::effect_ui::EffectType;

/// "62 percent", "−3.5 decibels", "1 second": a value as the readout beside it shows the
/// number, in its unit's words. A negative number takes the minus sign a screen reader says.
pub fn parameter_value(number: &str, unit: Unit) -> String {
    let number = match number.strip_prefix('-') {
        Some(magnitude) => format!("\u{2212}{magnitude}"),
        None => number.to_owned(),
    };
    let one = number.trim_start_matches('\u{2212}') == "1";
    let words = match unit {
        Unit::None => return number,
        Unit::Percent => "percent",
        Unit::Decibels if one => "decibel",
        Unit::Decibels => "decibels",
        Unit::Seconds if one => "second",
        Unit::Seconds => "seconds",
        Unit::Hertz => "hertz",
        Unit::Cents if one => "cent",
        Unit::Cents => "cents",
        Unit::Semitones if one => "semitone",
        Unit::Semitones => "semitones",
        Unit::Octaves if one => "octave",
        Unit::Octaves => "octaves",
        Unit::Beats if one => "beat",
        Unit::Beats => "beats",
    };
    format!("{number} {words}")
}

/// The unit as the readout's suffix shows it: "dB", "%".
pub fn unit_symbol(unit: Unit) -> &'static str {
    match unit {
        Unit::None => "",
        Unit::Percent => "%",
        Unit::Decibels => "dB",
        Unit::Seconds => "s",
        Unit::Hertz => "Hz",
        Unit::Cents => "ct",
        Unit::Semitones => "st",
        Unit::Octaves => "oct",
        Unit::Beats => "beats",
    }
}

/// "Lead gain, value": the typed readout beside a dial or a fader.
pub fn readout_name(control: &str) -> String {
    format!("{control}, value")
}

/// What a control counts in, "In octaves.": its description on the desktop, where a screen
/// reader is given its value as a bare number.
pub fn counted_in(unit: Unit) -> String {
    parameter_value("2", unit)
        .split_once(' ')
        .map_or_else(String::new, |(_, words)| format!("In {words}."))
}

/// A dial's hover text: what it is and how a pointer moves it.
pub fn dial_hint(name: &str) -> String {
    format!("{name} · drag up/right; Shift for fine adjustment. Click the value to type.")
}

/// A fader's hover text: what it is and how a pointer moves it.
pub fn fader_hint(name: &str) -> String {
    format!(
        "{name} · click or drag along the rail to set the level there. Click the value to type."
    )
}

/// What a key does to a focused dial or fader, for the key help.
pub fn parameter_key_action(key: ParameterKey) -> &'static str {
    match key {
        ParameterKey::StepUp => "a step up",
        ParameterKey::StepDown => "a step down",
        ParameterKey::TenStepsUp => "ten steps up",
        ParameterKey::TenStepsDown => "ten steps down",
        ParameterKey::Lowest => "the lowest value",
        ParameterKey::Highest => "the highest value",
    }
}

/// "A" or "B": a project send as the screen shows it and every name says it.
pub fn send_letter(bus: usize) -> &'static str {
    if bus == 0 { "A" } else { "B" }
}

/// Where an effect's controls are drawn, which their names say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectPlace {
    /// A channel insert, its slot counted from 0.
    Insert { slot: usize, effect: EffectType },
    /// A project send's effect.
    Send { bus: usize, effect: EffectType },
    /// The Pads view's sample effect for the selected pad, counted from 0.
    Pad { pad: usize },
    /// The Synth view's own waveshaper and delay, which it names under their own headings.
    Patch,
}

impl EffectPlace {
    /// "Insert 2, Delay", "Send A, Reverb", "Pad 3 effect"; nothing for the Synth view's own.
    fn words(self) -> Option<String> {
        match self {
            Self::Insert { slot, effect } => Some(insert_place(slot, effect)),
            Self::Send { bus, effect } => {
                Some(format!("Send {}, {}", send_letter(bus), effect.label()))
            }
            Self::Pad { pad } => Some(format!("Pad {} effect", pad + 1)),
            Self::Patch => None,
        }
    }

    /// "Insert 2", "Send A", "Pad 3": the place without its effect, for a list's menu.
    fn short_words(self) -> Option<String> {
        match self {
            Self::Insert { slot, .. } => Some(format!("Insert {}", slot + 1)),
            Self::Send { bus, .. } => Some(format!("Send {}", send_letter(bus))),
            Self::Pad { pad } => Some(format!("Pad {}", pad + 1)),
            Self::Patch => None,
        }
    }
}

/// One control of an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectControl {
    Bits,
    Downsample,
    WetMix,
    LowGain,
    MidGain,
    HighGain,
    Threshold,
    Ratio,
    MakeupGain,
    CompressorAttack,
    CompressorRelease,
    ModulationRate,
    ModulationDepth,
    ModulationDelay,
    Feedback,
    RoomSize,
    Damping,
    Drive,
    Contour,
    Level,
    DelayCycle,
    DelayTime,
    RightTimeRatio,
    BeatSync,
    DelayMode,
}

fn effect_control_words(control: EffectControl) -> &'static str {
    match control {
        EffectControl::Bits => "bits",
        EffectControl::Downsample => "downsample",
        EffectControl::WetMix => "wet mix",
        EffectControl::LowGain => "low gain",
        EffectControl::MidGain => "mid gain",
        EffectControl::HighGain => "high gain",
        EffectControl::Threshold => "threshold",
        EffectControl::Ratio => "ratio",
        EffectControl::MakeupGain => "makeup gain",
        EffectControl::CompressorAttack => "compressor attack",
        EffectControl::CompressorRelease => "compressor release",
        EffectControl::ModulationRate => "modulation rate",
        EffectControl::ModulationDepth => "modulation depth",
        EffectControl::ModulationDelay => "modulation delay",
        EffectControl::Feedback => "feedback",
        EffectControl::RoomSize => "room size",
        EffectControl::Damping => "damping",
        EffectControl::Drive => "drive",
        EffectControl::Contour => "contour",
        EffectControl::Level => "level",
        EffectControl::DelayCycle => "delay cycle",
        EffectControl::DelayTime => "delay time",
        EffectControl::RightTimeRatio => "right time ratio",
        EffectControl::BeatSync => "beat sync",
        EffectControl::DelayMode => "delay mode",
    }
}

/// "Insert 2, Delay, wet mix", "Send A, Reverb, room size", "Pad 3 effect, wet mix"; in the Synth
/// view, under the effect's own heading, "Wet mix". An insert's or a send's delay mode list is
/// its "mode", since its place already says Delay.
pub fn effect_control_name(place: EffectPlace, control: EffectControl) -> String {
    let words = match (place, control) {
        (EffectPlace::Insert { .. } | EffectPlace::Send { .. }, EffectControl::DelayMode) => "mode",
        _ => effect_control_words(control),
    };
    match place.words() {
        Some(place) => format!("{place}, {words}"),
        None => capitalised(words),
    }
}

/// "Insert 2 delay modes": the list a delay's mode list opens.
pub fn delay_modes_menu(place: EffectPlace) -> String {
    match place.short_words() {
        Some(place) => format!("{place} delay modes"),
        None => "Delay modes".to_owned(),
    }
}

/// A delay's mode, as its list offers it.
pub fn delay_mode_name(mode: DelayMode) -> &'static str {
    match mode {
        DelayMode::Mono => "Mono / dual mono",
        DelayMode::StereoCross => "Stereo cross",
        DelayMode::PingPong => "Ping-pong",
    }
}

/// The caption shown beside a delay's mode list.
pub const DELAY_MODE_CAPTION: &str = "Delay mode";

fn capitalised(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// How a channel strip's controls name their channel: by the track's name, and by its channel's
/// number too where the name alone could mean another control of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channel<'a> {
    pub name: &'a str,
    /// Counted from 1, as the strip shows it.
    pub number: usize,
    pub says_its_number: bool,
}

/// Names the view gives controls of its own, which a track of the same name would be heard as.
fn the_view_uses(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    matches!(name.as_str(), "master" | "output" | "send a" | "send b")
        || name
            .strip_prefix("insert ")
            .is_some_and(|number| number.parse::<usize>().is_ok())
}

/// The channels of these tracks, in order: each says its number where another track shares its
/// name, as a screen reader hears it, or where its name is one the view uses for itself. The
/// stored names are never changed.
pub fn channels<'a>(names: &[&'a str]) -> Vec<Channel<'a>> {
    let heard = |name: &str| name.trim().to_lowercase();
    names
        .iter()
        .enumerate()
        .map(|(index, name)| Channel {
            name,
            number: index + 1,
            says_its_number: the_view_uses(name)
                || names
                    .iter()
                    .filter(|other| heard(other) == heard(name))
                    .count()
                    > 1,
        })
        .collect()
}

/// One of a strip's own controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripControl {
    Pan,
    Send(usize),
    Gain,
    Mute,
    Levels,
}

/// "Lead pan", "Lead send A", or, where the channel must say its number, "Lead, channel 2, gain".
pub fn strip_control_name(channel: Channel<'_>, control: StripControl) -> String {
    let words = match control {
        StripControl::Pan => "pan".to_owned(),
        StripControl::Send(bus) => format!("send {}", send_letter(bus)),
        StripControl::Gain => "gain".to_owned(),
        StripControl::Mute => "mute".to_owned(),
        StripControl::Levels => "levels".to_owned(),
    };
    if channel.says_its_number {
        format!("{}, channel {}, {words}", channel.name, channel.number)
    } else {
        format!("{} {words}", channel.name)
    }
}

/// "Lead, channel 1, show inserts": the strip's name button, which selects the channel whose
/// inserts the view shows.
pub fn channel_button_name(channel: Channel<'_>) -> String {
    format!("{}, channel {}, show inserts", channel.name, channel.number)
}

pub const MASTER_GAIN: &str = "Master gain";
pub const SAMPLE_RATE: &str = "Sample rate";
pub const SAMPLE_RATES: &str = "Sample rates";
pub const OUTPUT_LEVELS: &str = "Output levels";
pub const ADD_INSERT: &str = "Add insert";
pub const INSERT_EFFECTS: &str = "Insert effects";
/// What the view's two scroll areas are named after.
pub const MIXER: &str = "Mixer";
pub const MIXER_CHANNELS: &str = "Mixer channels";
/// A send's effect list's item for no effect.
pub const NO_EFFECT: &str = "None";

/// "48000 Hz": a sample rate as its list offers it.
pub fn sample_rate_item(rate: u32) -> String {
    format!("{rate} Hz")
}

/// "+ Add insert (2/4)": what the Add insert list shows.
pub fn add_insert_shown(count: usize, limit: usize) -> String {
    format!("+ Add insert ({count}/{limit})")
}

/// "Send A effect", the send's effect list.
pub fn send_effect_list(bus: usize) -> String {
    format!("Send {} effect", send_letter(bus))
}

/// "Send A effects", the list a send's effect list opens.
pub fn send_effects_menu(bus: usize) -> String {
    format!("Send {} effects", send_letter(bus))
}

/// "Send A return", a send's return gain.
pub fn send_return(bus: usize) -> String {
    format!("Send {} return", send_letter(bus))
}

/// "Insert 2, Delay".
pub fn insert_place(slot: usize, effect: EffectType) -> String {
    format!("Insert {}, {}", slot + 1, effect.label())
}

/// "Move insert 2, Delay, earlier" or "… later".
pub fn move_insert(slot: usize, effect: EffectType, later: bool) -> String {
    format!(
        "Move insert {}, {}, {}",
        slot + 1,
        effect.label(),
        if later { "later" } else { "earlier" }
    )
}

/// "Remove insert 2, Delay".
pub fn remove_insert(slot: usize, effect: EffectType) -> String {
    format!("Remove insert {}, {}", slot + 1, effect.label())
}

/// "Insert 2, Delay, shown" or "…, hidden": a fold's heading, which says whether what it folds
/// is shown, since a screen reader is told nothing else of it.
pub fn insert_fold(slot: usize, effect: EffectType, shown: bool) -> String {
    format!("{}, {}", insert_place(slot, effect), shown_or_hidden(shown))
}

/// "Send A, Reverb, shown", "Send B, no effect, hidden".
pub fn send_fold(bus: usize, effect: Option<EffectType>, shown: bool) -> String {
    format!(
        "Send {}, {}, {}",
        send_letter(bus),
        effect.map_or("no effect", EffectType::label),
        shown_or_hidden(shown)
    )
}

fn shown_or_hidden(shown: bool) -> &'static str {
    if shown { "shown" } else { "hidden" }
}

/// "Lead muted." / "Lead unmuted.": a mute switch toggled, in the side panel or the Mixer.
pub fn mute_changed(track: &str, muted: bool) -> String {
    format!("{track} {}.", if muted { "muted" } else { "unmuted" })
}

/// "Lead, channel 1 of 6. 2 inserts.": a channel chosen in the Mixer.
pub fn channel_chosen(track: &str, number: usize, count: usize, inserts: usize) -> String {
    format!(
        "{track}, channel {number} of {count}. {}.",
        inserts_counted(inserts)
    )
}

fn inserts_counted(inserts: usize) -> String {
    match inserts {
        0 => "No inserts".to_owned(),
        1 => "1 insert".to_owned(),
        count => format!("{count} inserts"),
    }
}

/// "Added Delay as insert 3 of 4."
pub fn insert_added(effect: EffectType, slot: usize, count: usize) -> String {
    format!(
        "Added {} as insert {} of {count}.",
        effect.label(),
        slot + 1
    )
}

/// "Delay is now insert 1 of 3."
pub fn insert_moved(effect: EffectType, slot: usize, count: usize) -> String {
    format!("{} is now insert {} of {count}.", effect.label(), slot + 1)
}

/// Said after a removal whose insert the channel's automation addresses: the points stay where
/// they are and drive nothing.
pub const ITS_AUTOMATION_DRIVES_NOTHING: &str = "Its automation stays and drives nothing.";

/// "Removed insert 2, Delay. 2 inserts left."
pub fn insert_removed(slot: usize, effect: EffectType, left: usize, automated: bool) -> String {
    let sentence = format!(
        "Removed insert {}, {}. {} left.",
        slot + 1,
        effect.label(),
        inserts_counted(left)
    );
    if automated {
        format!("{sentence} {ITS_AUTOMATION_DRIVES_NOTHING}")
    } else {
        sentence
    }
}

/// "Send A effect: Reverb." / "Send A has no effect."
pub fn send_effect_chosen(bus: usize, effect: Option<EffectType>) -> String {
    match effect {
        Some(effect) => format!("Send {} effect: {}.", send_letter(bus), effect.label()),
        None => format!("Send {} has no effect.", send_letter(bus)),
    }
}

/// "Sample rate 48000 hertz."
pub fn sample_rate_chosen(rate: u32) -> String {
    format!("Sample rate {rate} hertz.")
}

/// What a channel's or the output's levels button reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading {
    /// Nothing has played since the project was opened.
    NothingPlayed,
    /// The tracks were added, removed or reordered since the last render, which measured them
    /// as they were.
    TracksChanged,
    /// The peaks, left and right, as linear levels, and the clipped frames of the last render
    /// they belong to.
    Peaks {
        peaks: [f32; 2],
        clipped_frames: usize,
    },
}

/// "Peak −6.2 decibels. No clipping in the last render.", "Peak −0.1 decibels left, +0.3 right.
/// Clipped, 412 frames in the last render.", "Nothing played yet."
pub fn levels_reading(reading: Reading) -> String {
    let (peaks, clipped_frames) = match reading {
        Reading::NothingPlayed => return "Nothing played yet.".to_owned(),
        Reading::TracksChanged => return "Nothing rendered since the tracks changed.".to_owned(),
        Reading::Peaks {
            peaks,
            clipped_frames,
        } => (peaks, clipped_frames),
    };
    let [left, right] = peaks.map(decibels);
    let peak = if left == right {
        format!("Peak {left}.")
    } else {
        format!("Peak {left} left, {} right.", decibels_number(peaks[1]))
    };
    let clipping = match clipped_frames {
        0 => "No clipping in the last render.".to_owned(),
        1 => "Clipped, 1 frame in the last render.".to_owned(),
        frames => format!("Clipped, {frames} frames in the last render."),
    };
    format!("{peak} {clipping}")
}

/// "Lead levels: Peak −6.2 decibels. No clipping in the last render.": the levels button's name, which carries the
/// reading it was last read with.
pub fn levels_name(button: &str, reading: Reading) -> String {
    format!("{button}: {}", levels_reading(reading))
}

/// The help a levels button holds, which never changes, so focus on it is never spoken over.
pub const LEVELS_HELP: &str = "Enter reads the levels again";

/// What a strip shows where a meter would say the last render clipped, so colour is never all
/// that says it.
pub fn clip_word(clipped: bool) -> &'static str {
    if clipped { "CLIP" } else { "OK" }
}

/// "−6.2 decibels", "minus infinity decibels" for silence.
fn decibels(level: f32) -> String {
    format!("{} decibels", decibels_number(level))
}

/// "−6.2", "+0.3", "0", "minus infinity".
fn decibels_number(level: f32) -> String {
    if !level.is_finite() || level <= 0.000_001 {
        return "minus infinity".to_owned();
    }
    let value = 20.0 * level.log10();
    let text = format!("{value:.1}");
    match text.as_str() {
        "0.0" | "-0.0" => "0".to_owned(),
        _ if value > 0.0 => format!("+{text}"),
        _ => text.replacen('-', "\u{2212}", 1),
    }
}

#[cfg(test)]
mod tests;
