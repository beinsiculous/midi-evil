//! What the Synth view says: the names of its controls, each beginning with what it belongs to;
//! its lists' values in words; what each command did and what is left; and what became of a
//! section resampled into the patch.

use evil_synth::{
    FilterMode, LfoDestination, LfoPhaseSync, LfoWaveform, OscillatorMode, PerformanceDestination,
    PerformanceSource, SampleDirection, VoiceMode, Waveform,
};

use super::mixer::{parameter_value, send_letter};
use super::pads::grouped;
use super::{decimal, pitch_name};
use crate::controls::Unit;
use crate::patch_lab::PatchPage;

/// What the scroll area of the view's controls is named after.
pub const SYNTH_EDITOR: &str = "Synth editor";

/// "Voice and filter page": the toggle button that shows a page.
pub fn page_name(page: PatchPage) -> &'static str {
    match page {
        PatchPage::Voice => "Voice and filter page",
        PatchPage::Samples => "Samples page",
        PatchPage::Modulation => "Modulation page",
        PatchPage::Effects => "Insert effects page",
        PatchPage::Performance => "Performance page",
    }
}

/// "LFO 1, shown": a heading, which says whether what is under it is shown.
pub fn fold(title: &str, shown: bool) -> String {
    let title = title.replace(" · ", ", ");
    format!("{title}, {}", if shown { "shown" } else { "hidden" })
}

/// What a control of the view belongs to, everything counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Patch,
    Voice,
    Oscillator(usize),
    Sync,
    Unison,
    Partial(usize),
    AmplitudeEnvelope,
    Filter,
    FilterEnvelope,
    AuxiliaryEnvelope(usize),
    Lfo(usize),
    Route(usize),
    /// The one sample of an oscillator without key zones.
    Sample {
        oscillator: usize,
    },
    Zone(usize),
}

/// "Osc A", "Osc B", "Auxiliary oscillator 1": an oscillator as its header shows it.
pub fn oscillator(index: usize) -> String {
    match index {
        0 => "Osc A".to_owned(),
        1 => "Osc B".to_owned(),
        _ => format!("Auxiliary oscillator {}", index - 1),
    }
}

/// "oscillator A": the same within a sentence.
fn oscillator_in_a_sentence(index: usize) -> String {
    match index {
        0 => "oscillator A".to_owned(),
        1 => "oscillator B".to_owned(),
        _ => format!("auxiliary oscillator {}", index - 1),
    }
}

/// The same, first in its sentence.
fn oscillator_first(index: usize) -> String {
    match index {
        0 => "Oscillator A".to_owned(),
        1 => "Oscillator B".to_owned(),
        _ => oscillator(index),
    }
}

/// "Osc A", "LFO 3", "Auxiliary envelope 2": what the names of an owner's controls begin with.
pub fn owner_name(owner: Owner) -> String {
    match owner {
        Owner::Patch => "Patch".to_owned(),
        Owner::Voice => "Voice".to_owned(),
        Owner::Oscillator(index) => oscillator(index),
        Owner::Sync => "Oscillator sync".to_owned(),
        Owner::Unison => "Unison".to_owned(),
        Owner::Partial(index) => format!("Partial {}", index + 1),
        Owner::AmplitudeEnvelope => "Amplitude envelope".to_owned(),
        Owner::Filter => "Filter".to_owned(),
        Owner::FilterEnvelope => "Filter envelope".to_owned(),
        Owner::AuxiliaryEnvelope(index) => format!("Auxiliary envelope {}", index + 1),
        Owner::Lfo(index) => format!("LFO {}", index + 1),
        Owner::Route(index) => format!("Route {}", index + 1),
        Owner::Sample { oscillator: index } => format!("{} sample", oscillator(index)),
        Owner::Zone(index) => format!("Zone {}", index + 1),
    }
}

/// "Osc A level", "LFO 3, rate": a control of `owner`. A number is set off by a comma, or the
/// word after it would be heard as part of it.
pub fn control_name(owner: Owner, control: &str) -> String {
    let owner = owner_name(owner);
    if owner.ends_with(|last: char| last.is_ascii_digit()) {
        format!("{owner}, {control}")
    } else {
        format!("{owner} {control}")
    }
}

/// "send A level": how much of the patch goes to a send, once assigned.
pub fn send_level(bus: usize) -> String {
    format!("send {} level", send_letter(bus))
}

/// "Remove route 4", "Remove Osc B".
pub fn remove(owner: Owner) -> String {
    format!("Remove {}", within_a_sentence(owner))
}

/// An owner's name with a sentence before it: "route 4", but "LFO 2" and "Osc B" as they are.
fn within_a_sentence(owner: Owner) -> String {
    let name = owner_name(owner);
    match owner {
        Owner::Lfo(_) | Owner::Oscillator(_) | Owner::Sample { .. } => name,
        _ => {
            let mut letters = name.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_lowercase().chain(letters).collect()
            })
        }
    }
}

pub const ADD_OSCILLATOR: &str = "Add oscillator";
pub const ADD_PARTIAL: &str = "Add partial";
pub const ADD_LFO: &str = "Add LFO";
pub const ADD_ROUTE: &str = "Add route";
pub const ADD_KEY_ZONE: &str = "Add key zone";
pub const CENTER_CONTROLLERS: &str = "Center all controllers";
pub const RESAMPLE_SECTION: &str = "Resample section into Osc A";
pub const RESAMPLE_HELP: &str = "Renders the song with its saved instruments, not this draft, from \
     the transport's start to its loop end, and puts it into Osc A. A sample holds 30 seconds.";
pub const RECORD_MICROPHONE: &str = "Record microphone into Osc A";
pub const STOP_MICROPHONE: &str = "Stop and keep the microphone recording";

/// "4 kinds of thing": a count with its noun, "No LFOs" for none.
fn counted(count: usize, one: &str, many: &str) -> String {
    match count {
        0 => format!("No {many}"),
        1 => format!("1 {one}"),
        _ => format!("{count} {many}"),
    }
}

/// What the owner is one of, as a count says it.
fn kind_words(owner: Owner) -> (&'static str, &'static str) {
    match owner {
        Owner::Oscillator(_) => ("oscillator", "oscillators"),
        Owner::Partial(_) => ("partial", "partials"),
        Owner::Lfo(_) => ("LFO", "LFOs"),
        Owner::Route(_) => ("route", "routes"),
        _ => ("zone", "zones"),
    }
}

/// "Added LFO 2. 2 LFOs."
pub fn added(owner: Owner, count: usize) -> String {
    let (one, many) = kind_words(owner);
    format!(
        "Added {}. {}.",
        within_a_sentence(owner),
        counted(count, one, many)
    )
}

/// "Removed LFO 2. 1 LFO left."
pub fn removed(owner: Owner, left: usize) -> String {
    let (one, many) = kind_words(owner);
    format!(
        "Removed {}. {} left.",
        within_a_sentence(owner),
        counted(left, one, many)
    )
}

/// "Removed LFO 2. 1 LFO left. 2 routes to it went with it."
pub fn lfo_removed(index: usize, left: usize, routes: usize) -> String {
    let sentence = removed(Owner::Lfo(index), left);
    if routes == 0 {
        return sentence;
    }
    format!(
        "{sentence} {} to it went with it.",
        counted(routes, "route", "routes")
    )
}

pub const CONTROLLERS_CENTERED: &str = "All controllers centered.";

pub fn voice_mode(mode: VoiceMode) -> &'static str {
    match mode {
        VoiceMode::Poly => "Poly",
        VoiceMode::Mono => "Mono",
        VoiceMode::Legato => "Legato",
    }
}

pub fn oscillator_mode(mode: OscillatorMode) -> &'static str {
    match mode {
        OscillatorMode::Mix => "Mix",
        OscillatorMode::Sync => "Sync",
        OscillatorMode::Ring => "Ring 1",
        OscillatorMode::Ring2 => "Ring 2, Osc B at a fixed pitch",
    }
}

pub fn waveform(waveform: Waveform) -> &'static str {
    match waveform {
        Waveform::SquareNaive => "Square, not band-limited",
        Waveform::Pulse10 => "Pulse 10 percent",
        Waveform::Pulse20 => "Pulse 20 percent",
        Waveform::Pulse30 => "Pulse 30 percent",
        Waveform::Pulse40 => "Pulse 40 percent",
        Waveform::Pulse60 => "Pulse 60 percent",
        Waveform::Pulse70 => "Pulse 70 percent",
        Waveform::Pulse80 => "Pulse 80 percent",
        Waveform::Pulse90 => "Pulse 90 percent",
        Waveform::Sine2 => "Sine, 2 times",
        Waveform::Sine3 => "Sine, 3 times",
        Waveform::Sine4 => "Sine, 4 times",
        Waveform::Sine5 => "Sine, 5 times",
        Waveform::Sine6 => "Sine, 6 times",
        Waveform::Sine7 => "Sine, 7 times",
        Waveform::Sine8 => "Sine, 8 times",
        Waveform::SawFundamental => "Saw and fundamental",
        Waveform::TriangleFundamental => "Triangle and fundamental",
        Waveform::SawTriangle => "Saw and triangle",
        Waveform::SquareTriangle => "Square and triangle",
        // The rest are named in words where they are made.
        _ => waveform.label(),
    }
}

pub fn filter_mode(mode: FilterMode) -> &'static str {
    match mode {
        FilterMode::LowPass => "Low-pass",
        FilterMode::BandPass => "Band-pass",
        FilterMode::HighPass => "High-pass",
    }
}

/// "24 decibels an octave": a filter's slope from its stages.
pub fn filter_slope(stages: u8) -> String {
    format!("{} decibels an octave", u32::from(stages) * 6)
}

pub fn lfo_waveform(waveform: LfoWaveform) -> &'static str {
    match waveform {
        LfoWaveform::Sine => "Sine",
        LfoWaveform::SawDown => "Saw down",
        LfoWaveform::SawUp => "Saw up",
        LfoWaveform::Triangle => "Triangle",
        LfoWaveform::Square => "Square",
        LfoWaveform::RandomStep => "Random step",
        LfoWaveform::RandomRamp => "Random ramp",
    }
}

pub fn lfo_destination(destination: LfoDestination) -> &'static str {
    match destination {
        LfoDestination::Pitch => "Pitch",
        LfoDestination::PulseWidth => "Pulse width",
        LfoDestination::SyncRatio => "Sync ratio",
        LfoDestination::FilterCutoff => "Filter cutoff",
        LfoDestination::FilterResonance => "Filter resonance",
        LfoDestination::OscillatorMix => "Oscillator A and B mix",
        LfoDestination::Amplitude => "Amplitude",
        LfoDestination::LfoRate => "Another LFO's rate",
    }
}

pub fn lfo_phase_sync(sync: LfoPhaseSync) -> &'static str {
    match sync {
        LfoPhaseSync::Off => "Off, it runs free",
        LfoPhaseSync::Key => "Key, each note starts it",
        LfoPhaseSync::Beat => "Beat, it follows the song",
    }
}

/// "LFO 2": an LFO another one, or an envelope, moves.
pub fn target_lfo(target: Option<usize>) -> String {
    target.map_or_else(
        || "None chosen".to_owned(),
        |index| owner_name(Owner::Lfo(index)),
    )
}

pub fn sample_direction(direction: SampleDirection) -> &'static str {
    match direction {
        SampleDirection::Forward => "Forward",
        SampleDirection::ForwardReverse => "Forward and reverse",
        SampleDirection::ReverseForward => "Reverse and forward",
    }
}

pub fn controller(source: PerformanceSource) -> &'static str {
    match source {
        PerformanceSource::Xy1X => "XY 1 X",
        PerformanceSource::Xy1Y => "XY 1 Y",
        PerformanceSource::Xy2X => "XY 2 X",
        PerformanceSource::Xy2Y => "XY 2 Y",
        PerformanceSource::Knob => "Knob",
    }
}

/// What a route moves, by the name its own control is heard by.
pub fn route_destination(destination: PerformanceDestination) -> String {
    use PerformanceDestination as Destination;
    let lfo = |lane: usize, words: &str| control_name(Owner::Lfo(lane), words);
    let words = match destination {
        Destination::OscAAmplitude => "Osc A level",
        Destination::OscBAmplitude => "Osc B level",
        Destination::OscDetune => "Oscillator detune",
        Destination::OscPulseWidth => "Oscillator pulse width",
        Destination::OscSyncRatio => "Oscillator sync ratio",
        Destination::AmpAttack => "Amplitude envelope attack",
        Destination::AmpDecay => "Amplitude envelope decay",
        Destination::AmpSustain => "Amplitude envelope sustain",
        Destination::AmpRelease => "Amplitude envelope release",
        Destination::FilterCutoff => "Filter cutoff",
        Destination::FilterResonance => "Filter resonance",
        Destination::FilterEnvelopeAmount => "Filter envelope amount",
        Destination::FilterEnvelopeAttack => "Filter envelope attack",
        Destination::FilterEnvelopeDecay => "Filter envelope decay",
        Destination::FilterEnvelopeRelease => "Filter envelope release",
        Destination::LfoRate { lane } => return lfo(lane, "rate"),
        Destination::LfoBeatsPerCycle { lane } => return lfo(lane, "beats in a cycle"),
        Destination::LfoDepth { lane } => return lfo(lane, "depth"),
        Destination::WaveshaperDrive => "Waveshaper drive",
        Destination::WaveshaperContour => "Waveshaper contour",
        Destination::WaveshaperLevel => "Waveshaper level",
        Destination::DelayTimeSeconds => "Delay time",
        Destination::DelayBeatsPerCycle => "Delay beats in a cycle",
        Destination::DelayFeedback => "Delay feedback",
        Destination::DelayMix => "Delay wet mix",
        Destination::Send1 => return format!("Send {}", send_letter(0)),
        Destination::Send2 => return format!("Send {}", send_letter(1)),
    };
    words.to_owned()
}

/// What a route's depth counts. A depth of one whole level is a hundred percent.
pub fn route_depth_unit(destination: PerformanceDestination) -> Unit {
    use PerformanceDestination as Destination;
    match destination {
        Destination::FilterCutoff | Destination::FilterEnvelopeAmount => Unit::Octaves,
        Destination::OscDetune => Unit::Cents,
        Destination::AmpAttack
        | Destination::AmpDecay
        | Destination::AmpRelease
        | Destination::FilterEnvelopeAttack
        | Destination::FilterEnvelopeDecay
        | Destination::FilterEnvelopeRelease
        | Destination::DelayTimeSeconds => Unit::Seconds,
        Destination::LfoRate { .. } => Unit::Hertz,
        Destination::LfoBeatsPerCycle { .. } | Destination::DelayBeatsPerCycle => Unit::Beats,
        Destination::OscAAmplitude
        | Destination::OscBAmplitude
        | Destination::OscPulseWidth
        | Destination::AmpSustain
        | Destination::FilterResonance
        | Destination::LfoDepth { .. }
        | Destination::WaveshaperLevel
        | Destination::DelayFeedback
        | Destination::DelayMix
        | Destination::Send1
        | Destination::Send2 => Unit::Percent,
        Destination::OscSyncRatio
        | Destination::WaveshaperDrive
        | Destination::WaveshaperContour => Unit::None,
    }
}

/// "Filter cutoff, inactive: Enable filter": a destination that nothing takes yet, and why.
pub fn inactive(destination: &str, reason: &str) -> String {
    format!("{destination}, inactive: {reason}")
}

/// "Inactive: Enable filter.": what a route's list is described by while its depth moves nothing.
pub fn inactive_help(reason: &str) -> String {
    format!("Inactive: {reason}.")
}

/// "48, C 3": a key of the piano.
pub fn key_value(key: u8) -> String {
    format!("{key}, {}", pitch_name(key))
}

/// A key's description on the desktop, where a screen reader is given its value as a bare number.
pub const KEY_HELP: &str = "As a MIDI key: 60 is middle C.";

pub fn load_sample(index: usize, replaces: bool) -> String {
    if replaces {
        format!("Replace the sample of {}", oscillator(index))
    } else {
        format!("Load a sample into {}", oscillator(index))
    }
}

pub fn load_zone(zone: usize) -> String {
    format!("Load a sample into zone {}", zone + 1)
}

/// "Slice Osc A sample across keys", "Slice zone 2 across its keys".
pub fn slice(owner: Owner) -> String {
    match owner {
        Owner::Zone(_) => format!("Slice {} across its keys", within_a_sentence(owner)),
        _ => format!("Slice {} across keys", within_a_sentence(owner)),
    }
}

/// "Zone 2, play the whole source".
pub fn play_the_whole_source(owner: Owner) -> String {
    format!("{}, play the whole source", owner_name(owner))
}

pub fn loop_all_that_plays(owner: Owner) -> String {
    format!("{}, loop all it plays", owner_name(owner))
}

/// "Zone 2 plays its whole source."
pub fn plays_the_whole_source(owner: Owner) -> String {
    format!("{} plays its whole source.", owner_name(owner))
}

pub fn loops_all_that_plays(owner: Owner) -> String {
    format!("{} loops all it plays.", owner_name(owner))
}

/// "Loaded Kick into oscillator A. Save & assign to keep it."
pub fn sample_loaded(name: &str, index: usize, which: WhichDraft<'_>) -> String {
    let place = oscillator_in_a_sentence(index);
    format!(
        "Loaded {name} into {place}{}. {SAVE_TO_KEEP}",
        which.whose()
    )
}

/// `zone` is where the zone is now.
pub fn zone_loaded(name: &str, zone: usize, which: WhichDraft<'_>) -> String {
    format!(
        "Loaded {name} into zone {}{}. {SAVE_TO_KEEP}",
        zone + 1,
        which.whose()
    )
}

const SAVE_TO_KEEP: &str = "Save & assign to keep it.";

pub const NOTHING_LOADED: &str = "Nothing loaded.";

#[cfg(not(target_arch = "wasm32"))]
pub fn sample_not_loaded(index: usize, error: &str) -> String {
    format!(
        "Could not load a sample into {}: {error}",
        oscillator_in_a_sentence(index)
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zone_not_loaded(zone: usize, error: &str) -> String {
    format!("Could not load a sample into zone {}: {error}", zone + 1)
}

pub const SPLIT_INTO_TWO_ZONES: &str =
    "Split the keyboard into zones 1 and 2, with the same sample in both.";

/// "Split zone 2. Zone 3 takes its upper keys. 4 zones.": `zone` is the one split.
pub fn zone_split(zone: usize, count: usize) -> String {
    format!(
        "Split zone {}. Zone {} takes its upper keys. {}.",
        zone + 1,
        zone + 2,
        counted(count, "zone", "zones")
    )
}

/// "Sliced Osc A sample into 12 zones.", "Sliced zone 2 into 4 zones. 6 zones in all."
pub fn sliced(owner: Owner, slices: usize, count: usize) -> String {
    let sentence = format!(
        "Sliced {} into {}.",
        within_a_sentence(owner),
        counted(slices, "zone", "zones")
    );
    if slices == count {
        sentence
    } else {
        format!("{sentence} {} in all.", counted(count, "zone", "zones"))
    }
}

/// "12 slices need 12 keys, and there are 4."
pub fn too_few_keys(slices: usize, keys: usize) -> String {
    format!("{slices} slices need {slices} keys, and there are {keys}.")
}

pub fn not_sliced(error: &str) -> String {
    format!("Could not slice the sample: {error}")
}

/// What the waveform's picture shows of a sample.
pub struct SampleReading<'a> {
    pub name: &'a str,
    pub frames: usize,
    pub sample_rate: u32,
    pub stereo: bool,
    /// The largest level and the frame it is first reached in; `None` for silence.
    pub loudest: Option<(f32, usize)>,
    pub playing: std::ops::Range<usize>,
    /// The part that loops and the way it is played, where it does.
    pub looping: Option<(std::ops::Range<usize>, SampleDirection)>,
}

/// "About this sample", or "Zone 2, about this sample": the button beside the picture.
pub fn about_button(owner: Owner) -> String {
    match owner {
        Owner::Zone(_) => control_name(owner, "about this sample"),
        _ => "About this sample".to_owned(),
    }
}

/// "Kick, 0.42 seconds, stereo, 48,000 hertz, peak minus 3 decibels, loudest at 0.02 seconds,
/// playing 0 to 0.42, loop off."
pub fn about_sample(sample: &SampleReading<'_>) -> String {
    let at = |frame: usize| hundredths(frame as f64 / f64::from(sample.sample_rate));
    let channels = if sample.stereo { "stereo" } else { "mono" };
    let loudest = match sample.loudest {
        None => "silent".to_owned(),
        Some((level, frame)) => format!(
            "peak {}, loudest at {}",
            peak(level),
            parameter_value(&at(frame), Unit::Seconds)
        ),
    };
    let looping = match &sample.looping {
        None => "loop off".to_owned(),
        Some((range, direction)) => {
            let way = match direction {
                SampleDirection::Forward => "",
                SampleDirection::ForwardReverse => ", forward and reverse",
                SampleDirection::ReverseForward => ", reverse and forward",
            };
            format!("loop {} to {}{way}", at(range.start), at(range.end))
        }
    };
    format!(
        "{}, {}, {channels}, {} hertz, {loudest}, playing {} to {}, {looping}.",
        sample.name,
        parameter_value(&at(sample.frames), Unit::Seconds),
        grouped(usize::try_from(sample.sample_rate).unwrap_or(usize::MAX)),
        at(sample.playing.start),
        at(sample.playing.end),
    )
}

/// "minus 3 decibels".
fn peak(level: f32) -> String {
    let level = format!("{:.1}", 20.0 * f64::from(level).log10());
    let level = level.trim_end_matches('0').trim_end_matches('.');
    match level {
        "0" | "-0" => "0 decibels".to_owned(),
        _ => match level.strip_prefix('-') {
            Some("1") => "minus 1 decibel".to_owned(),
            Some(below) => format!("minus {below} decibels"),
            None => format!("plus {level} decibels"),
        },
    }
}

/// A time as a person reads it: 0.42, 4.2, 42; and one too short for that in full.
fn hundredths(length: f64) -> String {
    let text = format!("{length:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "0" && length > 0.0 {
        decimal(length)
    } else {
        text.to_owned()
    }
}

/// What the patch in hand is reset to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Baseline {
    New,
    Opened,
    Duplicated,
    Saved,
}

impl Baseline {
    fn words(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Opened => "opened",
            Self::Duplicated => "duplicated",
            Self::Saved => "saved",
        }
    }
}

pub const COMPARING: &str = "Comparing with the opened patch. Your edits are kept aside.";
pub const STOPPED_COMPARING: &str = "Stopped comparing. Your edits are back.";
pub const UNDO_RESET: &str = "Undo reset";
pub const PATCH_MENU: &str = "Patch menu";

/// "Reset Lead to how it was opened. Undo reset takes that back."
pub fn reset(name: &str, baseline: Baseline) -> String {
    match baseline {
        Baseline::New => {
            format!("Reset {name} to a new patch. Undo reset takes that back.")
        }
        _ => format!(
            "Reset {name} to how it was {}. Undo reset takes that back.",
            baseline.words()
        ),
    }
}

/// "Lead is as it was opened, so there is nothing to reset."
pub fn nothing_to_reset(name: &str, baseline: Baseline) -> String {
    match baseline {
        Baseline::New => format!("{name} is still new, so there is nothing to reset."),
        _ => format!(
            "{name} is as it was {}, so there is nothing to reset.",
            baseline.words()
        ),
    }
}

pub fn reset_undone(edited_since: bool) -> &'static str {
    if edited_since {
        "Undid the reset. Your edits are back, and what you changed since the reset is gone."
    } else {
        "Undid the reset. Your edits are back."
    }
}

pub fn new_patch(track: &str) -> String {
    format!("New patch. Save & assign gives it to {track}.")
}

/// "Opened Lead as a draft. Save & assign gives it to Bass."
pub fn patch_opened(name: &str, track: &str) -> String {
    format!("Opened {name} as a draft. Save & assign gives it to {track}.")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn patch_not_opened(error: &str) -> String {
    format!("Could not open the patch: {error}")
}

pub fn duplicated(file: &str, track: &str) -> String {
    format!("Duplicated as {file}. Save & assign gives it to {track}.")
}

pub const KEPT_THE_DRAFT: &str = "Kept the unsaved draft.";
pub const NOTHING_OPENED: &str = "Nothing opened.";
pub const NOT_SAVED: &str = "Not saved.";
pub const ITS_TRACK_IS_GONE: &str = "Not saved: the patch's track is gone.";

#[cfg(not(target_arch = "wasm32"))]
pub fn saved(file: &str, track: &str) -> String {
    format!("Saved {file} and assigned it to {track}.")
}

pub fn not_saved(error: &str) -> String {
    format!("Could not save the patch: {error}")
}

pub const MICROPHONE_RECORDING: &str =
    "Recording the microphone. Stop and keep the microphone recording puts it into oscillator A.";
pub const MICROPHONE_KEPT: &str =
    "Kept the microphone recording in oscillator A. Save & assign to keep it.";

pub fn microphone_failed(error: &str) -> String {
    format!("Could not record the microphone: {error}")
}

pub const RESAMPLING: &str = "Resampling the section.";
pub const NOTHING_SOUNDS: &str = "Nothing sounds from here.";
pub const RESAMPLED_DRAFT_IS_GONE: &str =
    "The section was resampled for a draft that is gone, so it was not used.";
pub const EARLIER_SECTION_NOT_USED: &str =
    "The section resampled before was not used: another is asked for now.";
pub const CHANGED_MEANWHILE_TITLE: &str = "Changed meanwhile";
pub const OSCILLATOR_A_CHANGED: &str =
    "Oscillator A changed while the section rendered. Replace its sample?";
pub const KEPT_OSCILLATOR_A: &str = "Kept oscillator A as it is. The section was not used.";

/// "The section is 42 seconds long. A sample holds 30. Set a loop end to take less." A length
/// is rounded up, or one a frame too long would be said to fit.
pub fn section_too_long(length: f64, most: u32) -> String {
    let length = hundredths((length * 100.0 - 1e-6).ceil() / 100.0);
    format!(
        "The section is {length} seconds long. A sample holds {most}. Set a loop end to take less."
    )
}

/// Which draft a sound went into, where it was not the one on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhichDraft<'a> {
    /// The one on screen.
    Shown,
    /// The edits kept aside while the one on screen is compared.
    KeptAside,
    /// One kept for this track, which is not the one shown.
    Parked { track: &'a str },
}

impl WhichDraft<'_> {
    /// What follows the place a sound went into.
    fn whose(self) -> String {
        match self {
            Self::Shown => String::new(),
            Self::KeptAside => " of your edits, kept aside while you compare".to_owned(),
            Self::Parked { track } => format!(" of {track}"),
        }
    }
}

/// "Resampled 4.2 seconds into oscillator A. Save & assign to keep it."
pub fn resampled(length: f64, which: WhichDraft<'_>) -> String {
    let length = parameter_value(&hundredths(length), Unit::Seconds);
    let whose = which.whose();
    format!("Resampled {length} into oscillator A{whose}. {SAVE_TO_KEEP}")
}

pub fn not_resampled(error: &str) -> String {
    format!("Could not keep the resampled section: {error}")
}

/// The page's first line. `records` is whether the microphone can be recorded here.
pub fn how_audio_comes_in(records: bool) -> &'static str {
    if records {
        "Load WAV / AIFF, record the microphone, or resample the song section into Osc A."
    } else {
        "Load WAV / AIFF, or resample the song section into Osc A."
    }
}

pub const SECTION: &str = "The section";

/// A sound that would take a draft past what one may hold where it is played: `with` bytes, of
/// `most`. `sound` is its file's name, or [`SECTION`].
pub fn no_room_for(sound: &str, with: usize, most: usize) -> String {
    format!(
        "{sound} was not used: with it this draft would hold {} of samples, and a draft here holds \
         {} at the most.",
        mebibytes(with as u64),
        mebibytes(most as u64)
    )
}

/// "46.4 MiB": rounded up, so that what is over a limit never reads as the limit.
fn mebibytes(bytes: u64) -> String {
    let tenths = bytes.saturating_mul(10).div_ceil(1_048_576);
    if tenths.is_multiple_of(10) {
        format!("{} MiB", tenths / 10)
    } else {
        format!("{}.{} MiB", tenths / 10, tenths % 10)
    }
}

/// A picked file refused unread by its name: the browser's filter is advice.
pub fn not_a_patch(file: &str) -> String {
    format!("Could not open {file}: it is not a .json file.")
}

pub fn patch_holds_too_much(file: &str, most: usize) -> String {
    format!(
        "Could not open {file}: it holds more than {} of samples, the most a draft holds here.",
        mebibytes(most as u64)
    )
}

/// A patch of before its samples were written as text, past what those numbers may take here.
pub fn numbers_too_large(file: &str, most: u64) -> String {
    format!(
        "Could not open {file}: its samples are written in the older, longer form, which the \
         browser opens up to {}. Save it again on the desktop to open it here.",
        mebibytes(most)
    )
}

/// What a file was read for is no longer there.
pub fn patch_came_too_late(file: &str) -> String {
    format!("{file} was not opened: the draft it was to replace is gone.")
}

pub fn sample_came_too_late(file: &str) -> String {
    format!("{file} was not loaded: the draft it was for is gone.")
}

/// "Zone 2 is gone, so its file was not used.": `zone` is where it was when its file was asked for.
pub fn zone_is_gone(zone: usize) -> String {
    format!("Zone {} is gone, so its file was not used.", zone + 1)
}

pub fn oscillator_is_gone(index: usize) -> String {
    format!(
        "{} is gone, so its file was not used.",
        oscillator_first(index)
    )
}

/// The question over a draft edited while the file that was to replace it was read.
pub fn draft_changed_meanwhile(file: &str) -> String {
    format!("The draft changed while {file} was read. Replace it?")
}

pub fn oscillator_changed_meanwhile(index: usize) -> String {
    format!(
        "{} changed while its file was read. Replace its sample?",
        oscillator_first(index)
    )
}

pub fn zone_changed_meanwhile(zone: usize) -> String {
    format!(
        "Zone {} changed while its file was read. Replace its sample?",
        zone + 1
    )
}

/// The No to those questions.
pub fn kept_the_draft(file: &str) -> String {
    format!("Kept the draft as it is. {file} was not opened.")
}

pub fn kept_the_oscillator(index: usize) -> String {
    let place = oscillator_in_a_sentence(index);
    format!("Kept {place} as it is. {NOTHING_LOADED}")
}

pub fn kept_the_zone(zone: usize) -> String {
    format!("Kept zone {} as it is. {NOTHING_LOADED}", zone + 1)
}

/// A patch opened over a draft kept for another track than the one shown.
pub fn patch_opened_for(name: &str, track: &str) -> String {
    format!("Opened {name} as the draft of {track}. Save & assign gives it to {track}.")
}

/// A file this page could not open again is not written: `size` and `most` are in bytes.
pub fn too_large_to_open_again(file: &str, size: usize, most: u64) -> String {
    format!(
        "Did not save {file}: it would take {}, and the browser opens a patch of {} at the most.",
        mebibytes(size as u64),
        mebibytes(most)
    )
}

pub fn not_named_as_a_patch(file: &str) -> String {
    format!("Could not save {file}: a patch's name ends in .json. Save it again.")
}

/// The title and the question before a patch is saved over the sound of other tracks.
pub const SOUND_IN_USE_TITLE: &str = "Sound of other tracks";

pub fn also_the_sound_of(file: &str, tracks: &[&str]) -> String {
    let tracks = super::pads::listed(tracks);
    format!("{file} is also the sound of {tracks}. Replace it for them too?")
}

pub const DUPLICATE_THE_PATCH: &str =
    "Not saved. Duplicate the patch to save it under another name.";

/// The patch written and its track given it, where the file stays a file: the project names it.
pub fn saved_here(file: &str, track: &str, edited_since: bool) -> String {
    let mut text = format!(
        "Saved {file} and assigned it to {track}. The project names the sound and does not hold \
         it: load it again with the project next time."
    );
    if edited_since {
        text.push_str(EDITED_SINCE);
    }
    text
}

const EDITED_SINCE: &str = " The draft has changed since and is still unsaved.";

pub fn saved_track_gone(file: &str) -> String {
    format!("Saved {file}, but its track is gone, so it was not assigned.")
}

pub fn saved_another_sound(file: &str) -> String {
    format!("Saved {file}, but its track has another sound now, so it was not assigned.")
}

pub fn saved_not_checked(file: &str, cause: &str) -> String {
    format!("Saved {file}, but it could not be checked, so it was not assigned: {cause}.")
}
