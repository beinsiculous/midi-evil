//! Every command the workstation has, written by hand from what it offered before its screen was
//! rearranged. A command may move, and its words here move with it; none may go missing.

use std::collections::BTreeSet;

use eframe::egui::accesskit::Action;

use super::song_tests::song_harness;
use super::test_harness::*;
use super::*;

/// What has to be so for a command to be shown at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum When {
    Always,
    /// A part of the song is chosen.
    PartChosen,
    /// Notes are selected in the roll, and notes were copied.
    NotesCopied,
    /// The chosen track plays a drum kit.
    DrumTrack,
    /// The song came from a MIDI file.
    FromMidi,
    /// The chosen track's instrument has three inserts.
    ThreeInserts,
    /// The patch has two of everything a patch can have two of, a sample over two zones included.
    FullPatch,
    /// A take is being recorded.
    Recording,
    /// A control change is automated, with two points.
    ControlLane,
}

const ALWAYS: [(View, &[&str]); 5] = [
    (
        View::Song,
        &[
            // The song and its files.
            "New",
            "Open…",
            "Import MIDI…",
            "Recover rhythm from WAV…",
            "Project name",
            "Save",
            "Save as…",
            "Keyboard notes…",
            "About MIDI Evil",
            // Exports.
            "Export MIDI…",
            "Render WAV…",
            "Render section WAV…",
            "Track stems…",
            "Arrangement parts…",
            // Playing and recording.
            "Play",
            "Record",
            "Tempo in beats per minute",
            "Meter, beats per bar over 4",
            "Start bar",
            "Loop end bar",
            "Repeat section",
            "Quantize recording to 1/16",
            "MIDI input port",
            "Refresh MIDI inputs",
            "Undo",
            "Redo",
            // The track and its sound.
            "+ Add track",
            "Synth track",
            "Drum track",
            "Track name",
            "Duplicate track",
            "Move up",
            "Move down",
            "Delete track",
            "Gain",
            "Pan",
            "Mute track",
            "Previous sound",
            "Next sound",
            "Load files…",
            // The arrangement.
            "+ Pattern part",
            "Duplicate loop",
            "Unique timeline",
        ],
    ),
    (
        View::Notes,
        &[
            "Zoom",
            "Quantize",
            "−12",
            "−1",
            "+1",
            "+12",
            "Clean overlaps",
            "Copy",
            "Select all",
            "Add to selection",
            "Mark",
            "Earlier",
            "Later",
            "Shorter",
            "Longer",
            "Add",
            "Delete",
            "Automation lane kind",
            "Previous point",
            "Next point",
            "Point earlier",
            "Point later",
            "Add point",
            "Delete point",
        ],
    ),
    (
        View::Mixer,
        &[
            "Track 1 mute",
            "Track 1 pan",
            "Track 1 gain",
            "Track 1 send A",
            "Track 1 send B",
            "Track 1, channel 1, show inserts",
            "Add insert",
            "Master gain",
            "Sample rate",
            "Send A effect",
            "Send A return",
            "Send B effect",
            "Send B return",
        ],
    ),
    (
        View::Synth,
        &[
            "New",
            "Duplicate",
            "Load patch…",
            "Reset",
            "Undo reset",
            "Compare",
            "Save & assign…",
            "Voice and filter page",
            "Samples page",
            "Modulation page",
            "Insert effects page",
            "Performance page",
            "Patch name",
            "Patch gain",
            "Add oscillator",
            "Load a sample into Osc A",
            "Resample section into Osc A",
            "Record microphone into Osc A",
            "Add LFO",
            "Add route",
            "Center all controllers",
        ],
    ),
    (
        View::Keyboard,
        &[
            "Letter keys play notes",
            "Octave down",
            "Octave up",
            "Velocity",
            "Sustain",
            "All notes off",
            "Pitch bend",
            "Center pitch bend",
            "XY 1 X, Filter cutoff",
            "XY 1 Y, Filter resonance",
            "XY 2 X, Delay time (seconds)",
            "XY 2 Y, Delay mix",
            "Center XY 1",
            "Center XY 2",
            "Performance knob",
            "Center performance knob",
        ],
    ),
];

const PART: &[&str] = &[
    "Part start in ticks",
    "Pattern name",
    "Part length in ticks",
    "Loop part",
    "Duplicate shared",
    "Make unique",
    "Merge to timeline",
    "Delete part",
];

const INSERTS: &[&str] = &[
    "Insert 1, Bitcrush, bits",
    "Insert 1, Bitcrush, downsample",
    "Insert 1, Bitcrush, wet mix",
    "Insert 2, Delay, beat sync",
    "Insert 2, Delay, delay time",
    "Insert 2, Delay, feedback",
    "Insert 2, Delay, mode",
    "Insert 2, Delay, wet mix",
    "Insert 1, Bitcrush, shown",
    "Move insert 2, Delay, earlier",
    "Move insert 2, Delay, later",
    "Remove insert 2, Delay",
    "Add insert",
];

const FULL_PATCH: &[&str] = &[
    "Voice mode",
    "Voice count is limited",
    "Voice glide",
    "Voice velocity response",
    "Voice velocity to filter cutoff",
    "Voice accent from velocity",
    "Voice accent gain",
    "Voice accent to filter cutoff",
    "Osc A/B mode",
    "Osc A waveform",
    "Osc A level",
    "Osc A detune",
    "Osc A start frequency",
    "Osc A end frequency",
    "Auxiliary oscillator 1, waveform",
    "Oscillator sync ratio",
    "Oscillator sync low cut",
    "Oscillator sync Osc A master sounds",
    "Oscillator sync modulation counts in octaves",
    "Partial 1, ratio",
    "Partial 1, level",
    "Partial 1, decay",
    "Partial 1, gain per octave",
    "Remove partial 1",
    "Partials ring out after the note is let go",
    "Amplitude envelope attack",
    "Amplitude envelope decay",
    "Amplitude envelope sustain",
    "Amplitude envelope release",
    "Amplitude envelope inverted",
    "Filter mode",
    "Filter slope",
    "Filter cutoff",
    "Filter resonance",
    "Filter key tracking",
    "Filter key tracking amount",
    "Filter envelope amount",
    "Filter envelope of its own",
    "Filter envelope attack",
    "LFO 2, waveform",
    "LFO 2, rate",
    "LFO 2, destination",
    "LFO 2, target LFO",
    "LFO 2, fade-in",
    "LFO 2, phase sync",
    "LFO 2, tempo sync",
    "Auxiliary envelope 1, target LFO",
    "Auxiliary envelope 1, attack",
    "Auxiliary envelope 1, pitch depth",
    "Route 1, destination",
    "Route 1, depth",
    "Delay",
    "Delay beat sync",
    "Delay time",
    "Delay feedback",
    "Delay wet mix",
    "Patch duration",
    "Patch sample rate",
    "Patch noise seed",
    "Patch bend range",
    "Patch gain per octave",
    "Patch follows the keys' pitch",
    "Patch has a General MIDI program",
    "Patch General MIDI program",
    "Patch send A level",
    "Patch send B level",
    "XY 1 X",
    "XY 1 Y",
    "Knob",
    "Remove Auxiliary oscillator 2",
    "Add partial",
    "Filter",
    "Unison",
    "Load a sample into zone 1",
    "Slice zone 1 across its keys",
    "Zone 1, play the whole source",
    "Zone 1, loop all it plays",
    "Zone 1, direction",
    "Remove zone 1",
    "Add key zone",
    "Remove LFO 2",
    "Auxiliary envelope 1",
    "Remove route 1",
    "Route 1, source",
    "Waveshaper",
    "Delay mode",
];

const LIBRARY: &[&str] = &[
    "Search sounds or file paths",
    "All sounds",
    "Factory",
    "User loaded",
];

const COPIED: &[&str] = &[
    "Paste",
    "Pitch",
    "Velocity",
    "Start in ticks",
    "Length in ticks",
];

const PADS: &[&str] = &[
    "Pad 1, gain",
    "Pad 1, pan",
    "Pad 1, tuning",
    "Pad 1, attack",
    "Pad 1, decay",
    "Pad 1, sustain",
    "Pad 1, trim start",
    "Pad 1, trim end",
    "Pad 1, loop",
    "Pad 1, direction",
    "Pad 1, timed gate",
    "Pad 1, choke group",
    "Pad 1, filter",
    "Pad 1, send to bus 1",
    "Pad 1 effect, bits",
    "Pad 1 effect, downsample",
    "Pad 1 effect, wet mix",
    "Bus 1, gain",
    "Bus 1, pan",
    "Bus 1, filter",
    "Letter keys play pads",
    "Play page",
    "Edit pad page",
    "Output page",
    "Silence all",
    "Bank name",
    "Open bank",
    "Save bank",
    "New bank",
    "Lab kit",
    "Repeat held pads",
    "Auto beat rate",
    "Bank gain",
    "Load WAV/AIFF",
    "Save WAV",
    "Crop to trim",
    "Normalize",
    "Undo sample edit",
    "Sample effect",
    "Apply effect to sample",
    "Clear pad",
    "Pad 1, name",
    "Pad 1, mute",
    "Bus 1, mute",
];

const CONTROL_LANE: &[&str] = &[
    "Controller number",
    "Point tick",
    "Point value",
    "Ramp to next",
    "Ramp grid",
];

/// What opens more of a view, by how the name it is pressed by begins: menus, pages and panels.
const OPENERS: &[&str] = &[
    "Workstation",
    "View: ",
    "Page",
    "XY & bend",
    "Bank and controls",
    "Bank",
    "Keys",
    "Part",
    "LFO 2, hidden",
    "Sound: ",
    "Track: ",
    "More",
    "+ Add track",
    "Insert effects page",
    "Modal partials (2), hidden",
    "Project",
    "Track actions",
    "Automation",
    "Patch",
    "Transpose",
    "Edit",
    "Note",
    "Samples page",
    "Modulation page",
    "Performance page",
    "Preset and output, hidden",
    "Edit pad page",
    "Output page",
];

/// The second homes that went when each command was given one.
const GONE: &[&str] = &[
    "Export",
    "Standard MIDI…",
    "Stereo WAV…",
    "Section WAV…",
    "+ Track",
    "+KIT",
    "Add a synth track",
    "Add a Maxwell drum-kit track",
    "Track whose sound is shown",
    "Browse sounds…",
    "Open Evil Synth",
    "Edit / save synth patch",
    "Delete note",
    "Open Pads",
    "Samples",
    "Modulation",
    "Mixer & FX",
    "Arranger",
];

/// The names shown that can be pressed or moved, without the chord a menu's line ends with.
fn shown(harness: &Harness, seen: &mut BTreeSet<String>) {
    for node in harness.nodes() {
        if !node.supports_action(Action::Click) && !node.supports_action(Action::Focus) {
            continue;
        }
        // egui's slider is named by the words beside it.
        let beside = node.labelled_by().first().and_then(|label| {
            let update = harness.output.platform_output.accesskit_update.as_ref()?;
            let (_, label) = update.nodes.iter().find(|(id, _)| id == label)?;
            label.label().or(label.value()).map(str::to_owned)
        });
        if let Some(name) = node.label().map(str::to_owned).or(beside) {
            let words = name.split("   ").next().unwrap_or_default().trim_end();
            seen.insert(words.to_owned());
        }
    }
}

/// The name shown that begins so, or that is it where it does not end in a space.
fn named_like(seen: &BTreeSet<String>, opener: &str) -> Option<String> {
    let begins = opener.ends_with(' ');
    seen.iter()
        .find(|name| *name == opener || (begins && name.starts_with(opener)))
        .cloned()
}

fn settle(harness: &mut Harness) {
    for _ in 0..3 {
        harness.run(vec![]);
    }
}

/// Everything this view shows, with each of its menus, pages and panels opened in turn, and what
/// opens from those. Each is opened in a workstation of its own, so that none is hidden by the one
/// before it.
fn everything_on(when: When, view: View, size: (f32, f32)) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut opened = BTreeSet::new();
    let mut ways: Vec<Vec<String>> = vec![vec![]];
    while let Some(way) = ways.pop() {
        let mut harness = harness_when(when, view, size);
        for name in &way {
            let node = harness.node(name).0;
            harness.action(node, Action::Click, None);
            settle(&mut harness);
        }
        let mut here = BTreeSet::new();
        shown(&harness, &mut here);
        for opener in OPENERS {
            if let Some(name) = named_like(&here, opener)
                && opened.insert(name.clone())
            {
                let mut further = way.clone();
                further.push(name);
                ways.push(further);
            }
        }
        seen.append(&mut here);
    }
    seen
}

fn harness_when(when: When, view: View, (width, height): (f32, f32)) -> Harness {
    let mut harness = match when {
        When::Always => Harness::new(project_with(&[&[note_at(60, 0, 480)], &[]])),
        When::PartChosen => {
            let mut harness = song_harness();
            harness.focus_song();
            harness.key(plain(egui::Key::ArrowRight));
            harness
        }
        When::NotesCopied => {
            let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
            harness.focus_roll();
            harness.key(plain(egui::Key::ArrowRight));
            let copy = harness.node("Copy").0;
            harness.action(copy, Action::Click, None);
            harness
        }
        When::FromMidi => {
            let mut harness = Harness::new(project_with(&[&[]]));
            harness.app.source_midi = Some("song.mid".into());
            harness
        }
        When::ThreeInserts => Harness::new(super::mixer_tests::three_inserts()),
        When::FullPatch => super::synth_tests::shown_with(super::synth_tests::two_of_everything()),
        When::Recording => {
            let mut harness = Harness::new(project_with(&[&[]]));
            begin_a_take(&mut harness, std::time::Duration::ZERO);
            harness
        }
        When::ControlLane => {
            let mut project = project_with(&[&[note_at(60, 0, 480)]]);
            project.tracks[0].controllers = [(0, 10), (960, 90)]
                .map(|(tick, value)| evil_project::ControllerEvent {
                    tick,
                    controller: 1,
                    value,
                })
                .to_vec();
            let mut harness = Harness::new(project);
            harness.app.show_automation = true;
            harness
                .app
                .automation
                .choose(crate::lane::LaneKind::Controller { number: 1 });
            harness.app.select_view(View::Notes);
            settle(&mut harness);
            harness.click("Next point");
            harness
        }
        When::DrumTrack => {
            let mut harness = Harness::new(Project::new("Pads"));
            harness.app.add_drum_track();
            harness
        }
    };
    harness.width = width;
    harness.height = height;
    harness.app.select_view(view);
    settle(&mut harness);
    harness
}

/// A wide window, the smallest a desktop has, and phones upright and on their sides, as much of
/// each as the page leaves the editor.
const SIZES: [(f32, f32); 7] = [
    (1_440.0, 900.0),
    (900.0, 600.0),
    (390.0, 572.0),
    (320.0, 476.0),
    (664.0, 298.0),
    (568.0, 228.0),
    // Low as a phone on its side is, and wider than any.
    (1_200.0, 400.0),
];

/// Every one of these is offered in this view, at every size.
fn all_are_offered(when: When, view: View, names: &[&str]) {
    for size in SIZES {
        let seen = everything_on(when, view, size);
        let lost: Vec<_> = names.iter().filter(|name| !seen.contains(**name)).collect();
        assert!(lost.is_empty(), "{view:?}, {when:?}, {size:?}: {lost:#?}");
    }
}

#[test]
fn no_view_has_a_second_home_for_a_command() {
    for (view, _) in View::ALL {
        for size in SIZES {
            let when = if view == View::Pads {
                When::DrumTrack
            } else {
                When::Always
            };
            let seen = everything_on(when, view, size);
            let back: Vec<_> = GONE.iter().filter(|name| seen.contains(**name)).collect();
            assert!(back.is_empty(), "{view:?}, {size:?}: {back:?}");
            for rack_only in ["Gain", "Pan", "Mute track"] {
                assert_eq!(
                    seen.contains(rack_only),
                    view != View::Mixer,
                    "{rack_only} in {view:?}: in the Mixer the strip has it"
                );
            }
        }
    }
}

fn always(view: View) {
    let (_, names) = ALWAYS
        .into_iter()
        .find(|(shown, _)| *shown == view)
        .unwrap();
    all_are_offered(When::Always, view, names);
}

#[test]
fn no_command_of_the_song_or_the_files_is_lost() {
    always(View::Song);
    all_are_offered(When::Always, View::Song, LIBRARY);
}

#[test]
fn no_command_of_a_part_is_lost() {
    all_are_offered(When::PartChosen, View::Song, PART);
}

#[test]
fn no_command_that_waits_for_a_file_or_a_take_is_lost() {
    all_are_offered(When::FromMidi, View::Song, &["Relink MIDI…"]);
    all_are_offered(When::Recording, View::Song, &["Stop take", "Stop"]);
}

#[test]
fn no_command_of_the_piano_roll_is_lost() {
    always(View::Notes);
    all_are_offered(When::NotesCopied, View::Notes, COPIED);
    all_are_offered(When::ControlLane, View::Notes, CONTROL_LANE);
}

#[test]
fn no_command_of_the_mixer_is_lost() {
    always(View::Mixer);
    all_are_offered(When::ThreeInserts, View::Mixer, INSERTS);
}

#[test]
fn no_command_of_the_synth_is_lost() {
    always(View::Synth);
}

#[test]
fn no_command_of_a_full_patch_is_lost() {
    all_are_offered(When::FullPatch, View::Synth, FULL_PATCH);
}

#[test]
fn no_command_of_the_keyboard_is_lost() {
    always(View::Keyboard);
}

#[test]
fn no_command_of_the_pads_is_lost() {
    all_are_offered(When::DrumTrack, View::Pads, PADS);
}
