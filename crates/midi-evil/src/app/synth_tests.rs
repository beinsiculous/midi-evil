//! The Synth view through whole application frames: the names and the words of every page, which
//! stops stay while a control is unavailable, what each command says and where the focus goes,
//! what comparing refuses, and what Reset gives back.

use eframe::egui::accesskit::{self, Action};
use evil_synth::{
    AuxEnvelope, Delay, Filter, LfoDestination, ModalPartial, Oscillator, Patch, SampleOscillator,
    SampleZone, Waveform, Waveshaper,
};

use super::resampling::{a_note_begins_before, last_synth_note_ends};
use super::test_harness::*;
use super::*;
use crate::patch_lab::PatchPage;
use egui::Key;

/// The view over a patch.
pub(super) fn shown_with(patch: Patch) -> Harness {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
    harness.app.select_view(View::Synth);
    settle(&mut harness);
    harness.app.patch_lab = Some(PatchLab::new(patch, "lead.json".into(), 0));
    settle(&mut harness);
    harness
}

fn settle(harness: &mut Harness) {
    for _ in 0..3 {
        harness.run(vec![]);
    }
}

fn lab(harness: &mut Harness) -> &mut PatchLab {
    harness.app.patch_lab.as_mut().unwrap()
}

fn turn_to(harness: &mut Harness, page: PatchPage) {
    harness.click(crate::speech::synth::page_name(page));
    settle(harness);
}

/// Half a second of a click that is loudest at its tenth frame.
fn kick() -> SampleOscillator {
    let mut frames = vec![0.0; 4_000];
    frames[10] = 0.5;
    frames[400] = -0.25;
    let mut sample = SampleOscillator::new(frames, 8_000);
    sample.name = "Kick".into();
    sample
}

/// Two of everything a patch can have two of, each with all its controls out.
pub(super) fn two_of_everything() -> Patch {
    let mut patch = Patch {
        name: "Everything".into(),
        polyphony: Some(8),
        unison: Some(Default::default()),
        modal_partials: vec![ModalPartial::default(); 2],
        filter: Some(Filter {
            key_tracking: true,
            ..Filter::default()
        }),
        filter_envelope: Some(Default::default()),
        aux_envelope: Some(AuxEnvelope::default()),
        aux_envelope_2: Some(AuxEnvelope::default()),
        waveshaper: Some(Waveshaper::default()),
        delay: Some(Delay::default()),
        midi_program: Some(1),
        ..Patch::default()
    };
    patch.oscillator_mode = evil_synth::OscillatorMode::Sync;
    patch.sync = Some(Default::default());
    patch.oscillators = vec![Oscillator::default(); 4];
    patch.oscillators[1] = Oscillator {
        waveform: Waveform::Sample,
        sample_zones: [(0, 59), (60, 127)]
            .map(|(low_key, high_key)| SampleZone {
                identity: Default::default(),
                low_key,
                high_key,
                sample: kick(),
            })
            .to_vec(),
        ..Oscillator::default()
    };
    while patch.lfo_count() < 3 {
        patch.add_lfo();
    }
    patch.lfo_mut(1).unwrap().destination = LfoDestination::LfoRate;
    patch.lfo_mut(1).unwrap().target_lfo = Some(0);
    patch.lfo_mut(2).unwrap().destination = LfoDestination::Amplitude;
    patch.lfo_mut(2).unwrap().beats_per_cycle = Some(1.0);
    let routes = &mut patch.performance_mut_or_insert_legacy().routes;
    let route = evil_synth::PerformanceRoute {
        source: evil_synth::PerformanceSource::Knob,
        destination: evil_synth::PerformanceDestination::FilterCutoff,
        depth: 1.0,
    };
    routes.clear();
    routes.extend([route.clone(), route]);
    patch
}

fn focused_name(harness: &Harness) -> String {
    harness
        .focused()
        .and_then(|widget| harness.node_of(widget))
        .and_then(|node| node.label().map(str::to_owned))
        .unwrap_or_default()
}

fn focus(harness: &mut Harness, name: &str) {
    let node = harness.node(name).0;
    harness.action(node, Action::Focus, None);
    harness.run(vec![]);
    assert_eq!(focused_name(harness), name);
}

/// Opens the Patch menu for one of its commands, where it is not open.
fn show_the_command(harness: &mut Harness, name: &str) {
    let in_the_menu = ["New", "Load patch…", "Duplicate", "Reset", "Undo reset"];
    let shown = |harness: &Harness| {
        let nodes = harness.nodes();
        nodes.iter().any(|node| node.label() == Some(name))
    };
    if in_the_menu.contains(&name) && !shown(harness) {
        harness.click("Patch");
        settle(harness);
        assert!(shown(harness), "{name} is in the menu");
    }
}

/// Focuses a button and presses it with Enter; gives what was said, then and in the frames after.
fn press_the_button(harness: &mut Harness, name: &str) -> Vec<String> {
    show_the_command(harness, name);
    focus(harness, name);
    harness.run(vec![plain(Key::Enter)]);
    let mut said = harness.announcements();
    for _ in 0..4 {
        harness.run(vec![]);
        for sentence in harness.announcements() {
            if said.last() != Some(&sentence) {
                said.push(sentence);
            }
        }
    }
    said
}

fn says(harness: &mut Harness, button: &str, sentence: &str) {
    assert_eq!(press_the_button(harness, button), [sentence], "{button}");
    assert_eq!(harness.app.status, sentence, "{button}, shown");
}

/// The stops within the editor.
fn stops(harness: &Harness) -> Vec<accesskit::Node> {
    let tree: std::collections::HashMap<accesskit::NodeId, accesskit::Node> = harness
        .output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter().cloned())
        .collect();
    let mut waiting = vec![harness.node("Editor").0];
    let mut stops = Vec::new();
    while let Some(id) = waiting.pop() {
        let node = &tree[&id];
        if node.supports_action(Action::Focus) {
            stops.push(node.clone());
        }
        waiting.extend(node.children().iter().copied());
    }
    stops
}

fn open_every_fold(harness: &mut Harness) {
    let hidden: Vec<String> = stops(harness)
        .iter()
        .filter_map(|node| node.label())
        .filter(|name| name.ends_with(", hidden"))
        .map(str::to_owned)
        .collect();
    for fold in hidden {
        harness.click(&fold);
        settle(harness);
    }
}

#[test]
fn every_stop_of_every_page_has_a_name_of_its_own_that_no_other_stop_has() {
    let mut harness = shown_with(two_of_everything());
    let mut all = Vec::new();
    for page in PatchPage::ALL {
        turn_to(&mut harness, page);
        open_every_fold(&mut harness);
        let mut names: Vec<String> = stops(&harness)
            .iter()
            .map(|node| node.label().unwrap_or_default().to_owned())
            .collect();
        names.sort();
        assert!(!names.iter().any(String::is_empty), "{page:?}: {names:?}");
        for pair in names.windows(2) {
            assert_ne!(pair[0].to_lowercase(), pair[1].to_lowercase(), "{page:?}");
        }
        all.extend(names);
    }
    for name in [
        "Osc A level",
        "Auxiliary oscillator 2, level",
        "Auxiliary envelope 2, amplitude depth",
        "Auxiliary envelope 2, attack",
        "LFO 3, rate",
        "Zone 2, loop start",
        "Zone 2, lowest key",
        "Partial 2, decay",
        "Route 2, depth",
        "Remove route 2",
        "Waveshaper drive",
        "Delay wet mix",
        "Filter envelope attack",
        "Patch name",
    ] {
        assert!(all.iter().any(|found| found == name), "{name}: {all:?}");
    }
}

/// A value as the code spells it: "SawDown", "LowPass", "Xy1X".
fn is_spelled_as_code(value: &str) -> bool {
    value.split_whitespace().any(|word| {
        let letters: Vec<char> = word.chars().collect();
        letters
            .windows(2)
            .any(|pair| pair[0].is_lowercase() && pair[1].is_uppercase())
    })
}

#[test]
fn every_value_is_said_in_words_and_with_its_unit() {
    assert!(is_spelled_as_code("SawDown"));
    let mut patch = two_of_everything();
    patch.lfo_mut(0).unwrap().waveform = evil_synth::LfoWaveform::SawDown;
    patch.oscillators[0].waveform = Waveform::SawFundamental;
    let mut harness = shown_with(patch);
    let mut values = std::collections::BTreeMap::new();
    for page in PatchPage::ALL {
        turn_to(&mut harness, page);
        open_every_fold(&mut harness);
        for node in stops(&harness) {
            let name = node.label().unwrap_or_default().to_owned();
            let value = node.value().unwrap_or_default().to_owned();
            assert!(!is_spelled_as_code(&value), "{name}: {value}");
            values.insert(name, value);
        }
    }
    for (name, value) in [
        ("LFO 1, waveform", "Saw down"),
        ("LFO 2, destination", "Another LFO's rate"),
        ("LFO 2, target LFO", "LFO 1"),
        ("Osc A waveform", "Saw and fundamental"),
        ("Osc A level", "100 percent"),
        ("Filter mode", "Low-pass"),
        ("Zone 2, lowest key", "60, C 4"),
        ("Zone 2, playback end", "4,000 frames, 0.5 seconds"),
        ("Zone 2, direction", "Forward"),
        ("Route 1, source", "Knob"),
        ("Route 1, destination", "Filter cutoff"),
        ("Route 1, depth", "1 octave"),
        ("LFO 3, beats in a cycle", "1 beat"),
    ] {
        assert_eq!(values.get(name).map(String::as_str), Some(value), "{name}");
    }
}

/// Every word a list of this view can show.
#[test]
fn no_word_of_any_list_is_the_codes_own_spelling() {
    use crate::speech::synth as speech;
    let mut words: Vec<String> = Vec::new();
    words.extend(
        Waveform::BASIC
            .into_iter()
            .chain([Waveform::SquareNaive, Waveform::Sample])
            .map(|waveform| speech::waveform(waveform).to_owned()),
    );
    words.extend(
        evil_synth::PerformanceSource::ALL
            .iter()
            .map(|source| speech::controller(*source).to_owned()),
    );
    words.extend(
        evil_synth::PerformanceDestination::all_for_patch(&two_of_everything())
            .into_iter()
            .map(speech::route_destination),
    );
    let mut unlike = words.clone();
    unlike.sort();
    unlike.dedup();
    assert_eq!(unlike.len(), words.len(), "two are said alike: {words:?}");
    for word in words {
        assert!(!is_spelled_as_code(&word), "{word}");
    }
}

#[test]
fn every_typed_field_reached_by_tab_is_in_sight_and_takes_the_digit_typed_next() {
    for (page, expected) in [
        (
            PatchPage::Voice,
            &["Osc A level, value", "Partial 2, decay, value"][..],
        ),
        (PatchPage::Samples, &["Zone 2, loop start, value"]),
        (
            PatchPage::Modulation,
            &[
                "Auxiliary envelope 2, sustain, value",
                "LFO 3, fade-in, value",
            ],
        ),
        (PatchPage::Effects, &["Delay wet mix, value"]),
        (PatchPage::Performance, &["Route 2, depth, value"]),
    ] {
        let mut harness = shown_with(two_of_everything());
        turn_to(&mut harness, page);
        open_every_fold(&mut harness);
        focus(&mut harness, crate::speech::synth::page_name(page));
        let mut fields = std::collections::BTreeSet::new();
        for _ in 0..260 {
            harness.run(vec![plain(Key::Tab)]);
            let name = focused_name(&harness);
            if !name.ends_with(", value") {
                harness.run(vec![]);
                continue;
            }
            harness.run(vec![plain(Key::Num1), egui::Event::Text("1".into())]);
            assert!(
                harness.context.text_edit_focused(),
                "{name} is not open for typing"
            );
            settle(&mut harness);
            let field = harness
                .context
                .read_response(harness.focused().unwrap())
                .unwrap();
            assert!(
                field.interact_rect.height() >= field.rect.height() - 0.5,
                "{name} is out of sight"
            );
            fields.insert(name);
        }
        for name in expected {
            assert!(fields.contains(*name), "{name}: {fields:?}");
        }
    }
}

fn asks_for_the_focus(control: accesskit::NodeId) -> egui::Event {
    egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
        action: Action::Focus,
        target_tree: accesskit::TreeId::ROOT,
        target_node: control,
        data: None,
    })
}

#[test]
fn a_letter_typed_into_a_field_of_the_patch_plays_no_note() {
    let mut harness = shown_with(two_of_everything());
    let letters = harness.node("Letter keys play notes").1;
    assert_eq!(letters.toggled(), Some(accesskit::Toggled::True));
    // Anywhere else it plays.
    focus(&mut harness, "Osc A level");
    harness.run_holding(vec![plain(Key::A)]);
    assert!(!harness.app.keyboard.is_still());
    harness.run_holding(vec![release(Key::A)]);
    harness.run(vec![]);
    assert!(harness.app.keyboard.is_still());
    // The frame the field takes the focus in is the one the letter comes in.
    harness.click("Preset and output, hidden");
    settle(&mut harness);
    let field = harness.node("Patch name").0;
    harness.run_holding(vec![
        asks_for_the_focus(field),
        plain(Key::A),
        egui::Event::Text("a".into()),
    ]);
    harness.run_holding(vec![]);
    assert!(lab(&mut harness).patch.name.contains('a'));
    assert!(
        harness.app.keyboard.is_still(),
        "the letter typed was played"
    );
    // A value is a field only once it is drawn with the focus, after the keyboard.
    harness.run(vec![release(Key::A)]);
    focus(&mut harness, "Compare");
    let field = harness.node("Osc A level, value").0;
    harness.run_holding(vec![asks_for_the_focus(field), plain(Key::S)]);
    assert_eq!(focused_name(&harness), "Osc A level, value");
    assert!(harness.app.keyboard.is_still());
}

#[test]
fn a_control_that_is_unavailable_stays_a_stop_and_says_why() {
    let mut patch = two_of_everything();
    patch.oscillators = vec![Oscillator::default()];
    patch.oscillator_mode = evil_synth::OscillatorMode::Mix;
    patch.sync = None;
    while patch.lfo_count() < 8 {
        patch.add_lfo();
    }
    patch.modal_partials = vec![ModalPartial::default(); 16];
    let route = patch.performance.as_ref().unwrap().routes[0].clone();
    patch.performance.as_mut().unwrap().routes = vec![route; 12];
    let mut harness = shown_with(patch);
    for (page, name, reason) in [
        (
            PatchPage::Voice,
            "Remove Osc A",
            "A patch needs one oscillator.",
        ),
        (
            PatchPage::Voice,
            "Add partial",
            "All 16 partials are in use.",
        ),
        (
            PatchPage::Modulation,
            "Add LFO",
            "All eight LFOs are in use.",
        ),
        (
            PatchPage::Modulation,
            "LFO 3, rate",
            "Not while it follows the beat.",
        ),
        (
            PatchPage::Performance,
            "Add route",
            "All 12 routes are in use.",
        ),
        (PatchPage::Voice, "Undo reset", "No reset to undo."),
    ] {
        turn_to(&mut harness, page);
        open_every_fold(&mut harness);
        show_the_command(&mut harness, name);
        let node = harness.node(name).1;
        assert!(node.is_disabled(), "{name}");
        assert_eq!(node.description(), Some(reason), "{name}");
        let before = lab(&mut harness).patch.clone();
        focus(&mut harness, name);
        let key = if name.ends_with("rate") {
            Key::ArrowUp
        } else {
            Key::Enter
        };
        harness.run(vec![plain(key)]);
        assert_eq!(harness.announcements(), [reason], "{name}");
        assert_eq!(harness.app.status, reason, "{name}, shown");
        assert_eq!(focused_name(&harness), name);
        assert_eq!(lab(&mut harness).patch, before, "{name}");
    }
}

#[test]
fn adding_goes_to_what_was_added_and_removing_to_the_next_the_last_and_then_add() {
    let mut patch = two_of_everything();
    patch.modal_partials.push(ModalPartial::default());
    let mut harness = shown_with(patch);
    for (page, thing, many, add, first_control) in [
        (
            PatchPage::Voice,
            "partial",
            "partials",
            "Add partial",
            "ratio",
        ),
        (
            PatchPage::Modulation,
            "LFO",
            "LFOs",
            "Add LFO",
            "destination",
        ),
        (
            PatchPage::Performance,
            "route",
            "routes",
            "Add route",
            "source",
        ),
    ] {
        turn_to(&mut harness, page);
        open_every_fold(&mut harness);
        if thing == "route" {
            says(&mut harness, add, "Added route 3. 3 routes.");
        }
        let mut owner = thing.to_owned();
        owner[..1].make_ascii_uppercase();
        let left = |sentence: &str| format!("Removed {thing} {sentence}");
        // The middle one, the last, then the only one.
        let gone = if thing == "LFO" {
            // The third moves nothing, so no route goes with the second.
            left(&format!("2. 2 {many} left."))
        } else {
            left(&format!("2. 2 {many} left."))
        };
        says(&mut harness, &format!("Remove {thing} 2"), &gone);
        assert_eq!(focused_name(&harness), format!("Remove {thing} 2"));
        says(
            &mut harness,
            &format!("Remove {thing} 2"),
            &left(&format!("2. 1 {thing} left.")),
        );
        assert_eq!(focused_name(&harness), format!("Remove {thing} 1"));
        says(
            &mut harness,
            &format!("Remove {thing} 1"),
            &left(&format!("1. No {many} left.")),
        );
        assert_eq!(focused_name(&harness), add);
        says(&mut harness, add, &format!("Added {thing} 1. 1 {thing}."));
        assert_eq!(
            focused_name(&harness),
            format!("{owner} 1, {first_control}")
        );
    }
}

#[test]
fn adding_and_removing_an_oscillator_says_which_and_keeps_a_focus() {
    let mut harness = shown_with(Patch::default());
    let count = lab(&mut harness).patch.oscillators.len();
    assert_eq!(count, 1);
    says(
        &mut harness,
        "Add oscillator",
        "Added Osc B. 2 oscillators.",
    );
    assert_eq!(focused_name(&harness), "Osc B waveform");
    says(
        &mut harness,
        "Remove Osc B",
        "Removed Osc B. 1 oscillator left.",
    );
    assert_eq!(focused_name(&harness), "Remove Osc A");
}

#[test]
fn removing_an_lfo_says_which_routes_went_with_it() {
    let mut patch = two_of_everything();
    for route in &mut patch.performance.as_mut().unwrap().routes {
        route.destination = evil_synth::PerformanceDestination::LfoRate { lane: 2 };
    }
    let mut harness = shown_with(patch);
    turn_to(&mut harness, PatchPage::Modulation);
    open_every_fold(&mut harness);
    says(
        &mut harness,
        "Remove LFO 3",
        "Removed LFO 3. 2 LFOs left. 2 routes to it went with it.",
    );
    assert!(
        lab(&mut harness)
            .patch
            .performance
            .as_ref()
            .unwrap()
            .routes
            .is_empty()
    );
}

#[test]
fn zones_are_split_sliced_and_removed_aloud_with_the_focus_on_what_was_made() {
    let mut patch = Patch::default();
    patch.oscillators[0].waveform = Waveform::Sample;
    patch.oscillators[0].sample = Some(kick());
    let mut harness = shown_with(patch);
    turn_to(&mut harness, PatchPage::Samples);
    says(
        &mut harness,
        "Add key zone",
        "Split the keyboard into zones 1 and 2, with the same sample in both.",
    );
    assert_eq!(focused_name(&harness), "Zone 1, lowest key");
    says(
        &mut harness,
        "Add key zone",
        "Split zone 2. Zone 3 takes its upper keys. 3 zones.",
    );
    assert_eq!(focused_name(&harness), "Zone 3, lowest key");
    says(
        &mut harness,
        "Slice zone 2 across its keys",
        "Sliced zone 2 into 4 zones. 6 zones in all.",
    );
    assert_eq!(focused_name(&harness), "Zone 2, lowest key");
    says(
        &mut harness,
        "Remove zone 6",
        "Removed zone 6. 5 zones left.",
    );
    assert_eq!(focused_name(&harness), "Remove zone 5");
    for left in (1..5).rev() {
        press_the_button(&mut harness, "Remove zone 1");
        assert_eq!(
            lab(&mut harness).patch.oscillators[0].sample_zones.len(),
            left
        );
    }
    says(&mut harness, "Remove zone 1", "A sample needs one zone.");
}

#[test]
fn about_this_sample_reads_what_the_picture_shows() {
    let mut patch = Patch::default();
    patch.oscillators[0].waveform = Waveform::Sample;
    patch.oscillators[0].sample = Some(kick());
    let mut harness = shown_with(patch);
    turn_to(&mut harness, PatchPage::Samples);
    let reading = "Kick, 0.5 seconds, mono, 8,000 hertz, peak minus 6 decibels, \
                   loudest at 0.001 seconds, playing 0 to 0.5, loop off.";
    let button = format!("About this sample: {reading}");
    says(&mut harness, &button, reading);
    let sample = lab(&mut harness).patch.oscillators[0]
        .sample
        .as_mut()
        .unwrap();
    sample.loop_enabled = true;
    sample.playback_start_frame = 800;
    sample.loop_start_frame = 1_600;
    sample.loop_end_frame = Some(2_400);
    sample.right_samples = Some(vec![1.0; 4_000].into());
    settle(&mut harness);
    let reading = "Kick, 0.5 seconds, stereo, 8,000 hertz, peak 0 decibels, \
                   loudest at 0 seconds, playing 0.1 to 0.5, loop 0.2 to 0.3.";
    let button = format!("About this sample: {reading}");
    // It is read while comparing too: it changes nothing.
    let names: Vec<_> = stops(&harness)
        .iter()
        .filter_map(|node| node.label().map(str::to_owned))
        .collect();
    assert!(names.contains(&button), "{names:?}");
    says(&mut harness, &button, reading);
}

#[test]
fn comparing_changes_nothing_and_says_how_to_stop() {
    let mut harness = shown_with(two_of_everything());
    lab(&mut harness).patch.gain = 0.123;
    settle(&mut harness);
    says(
        &mut harness,
        "Compare",
        "Comparing with the opened patch. Your edits are kept aside.",
    );
    let (compared, edited) = (
        lab(&mut harness).patch.clone(),
        lab(&mut harness).edited_patch().clone(),
    );
    assert_ne!(compared, edited);
    let refusal = "Stop comparing to edit.";
    let keyboard = [
        "Letter keys play notes",
        "Octave down",
        "Octave up",
        "Velocity",
        "Velocity, value",
        "Sustain",
        "All notes off",
        "Piano: C3 to B5. Holding nothing. Sustain off.",
    ]
    .map(str::to_owned);
    for page in PatchPage::ALL {
        turn_to(&mut harness, page);
        open_every_fold(&mut harness);
        let mut refused = 0;
        for node in stops(&harness) {
            let name = node.label().unwrap_or_default().to_owned();
            // What only shows or reads answers still, and the keyboard plays.
            let answers = [", shown", ", hidden", " page"]
                .iter()
                .any(|end| name.ends_with(end))
                || name.to_lowercase().contains("about this sample")
                || keyboard.contains(&name)
                || ["Patch", "Compare", "Save & assign…"].contains(&name.as_str());
            assert!(
                answers || node.description() == Some(refusal),
                "{page:?}, {name}: {:?}",
                node.description()
            );
            // The page's own controls, the first of each kind.
            if node.description() != Some(refusal) || name.ends_with(", value") {
                continue;
            }
            harness.announcements();
            let id = harness.node(&name).0;
            if node.supports_action(Action::Increment) || node.supports_action(Action::Decrement) {
                let up = node.supports_action(Action::Increment);
                let step = if up {
                    Action::Increment
                } else {
                    Action::Decrement
                };
                harness.action(id, step, None);
                assert_eq!(harness.announcements(), [refusal], "{name}");
                refused += 1;
            } else if node.role() == accesskit::Role::Button
                || node.role() == accesskit::Role::CheckBox
            {
                harness.action(id, Action::Click, None);
                assert_eq!(harness.announcements(), [refusal], "{name}");
                refused += 1;
            }
            assert_eq!(lab(&mut harness).patch, compared, "{name}");
            assert_eq!(*lab(&mut harness).edited_patch(), edited, "{name}");
        }
        assert!(refused > 3, "{page:?}: {refused}");
    }
    for command in ["New", "Load patch…", "Duplicate", "Reset", "Undo reset"] {
        says(&mut harness, command, refusal);
        assert_eq!(lab(&mut harness).patch, compared, "{command}");
    }
    assert_eq!(harness.dialogs.take_asked(), []);
    says(
        &mut harness,
        "Compare",
        "Stopped comparing. Your edits are back.",
    );
    assert_eq!(lab(&mut harness).patch, edited);
}

#[test]
fn a_list_open_while_comparing_can_be_read_and_chooses_nothing() {
    let mut harness = shown_with(two_of_everything());
    says(
        &mut harness,
        "Compare",
        "Comparing with the opened patch. Your edits are kept aside.",
    );
    let before = lab(&mut harness).patch.clone();
    harness.click("Osc A waveform");
    settle(&mut harness);
    harness.click("Triangle");
    assert_eq!(harness.announcements(), ["Stop comparing to edit."]);
    settle(&mut harness);
    assert_eq!(lab(&mut harness).patch, before);
}

#[test]
fn reset_says_what_it_restored_and_is_taken_back_once() {
    let mut harness = shown_with(two_of_everything());
    says(
        &mut harness,
        "Reset",
        "Everything is as it was opened, so there is nothing to reset.",
    );
    lab(&mut harness).patch.gain = 0.123;
    settle(&mut harness);
    says(
        &mut harness,
        "Reset",
        "Reset Everything to how it was opened. Undo reset takes that back.",
    );
    assert!(!lab(&mut harness).has_unsaved_changes());
    // One that has nothing to reset takes nothing from the one before it.
    press_the_button(&mut harness, "Reset");
    says(
        &mut harness,
        "Undo reset",
        "Undid the reset. Your edits are back.",
    );
    assert_eq!(lab(&mut harness).patch.gain, 0.123);
    assert_eq!(focused_name(&harness), "Patch");
    says(&mut harness, "Undo reset", "No reset to undo.");

    press_the_button(&mut harness, "Reset");
    lab(&mut harness).patch.gain = 0.5;
    settle(&mut harness);
    says(
        &mut harness,
        "Undo reset",
        "Undid the reset. Your edits are back, and what you changed since the reset is gone.",
    );
    assert_eq!(lab(&mut harness).patch.gain, 0.123);
}

#[test]
fn a_patch_that_syncs_without_saying_how_is_as_it_was_until_its_sync_controls_are_shown() {
    use crate::speech::synth::{Owner, control_name};
    let mut patch = two_of_everything();
    patch.oscillator_mode = evil_synth::OscillatorMode::Sync;
    patch.sync = None;
    let to_the_ratio = evil_synth::PerformanceDestination::OscSyncRatio;
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
    harness.app.select_view(View::Keyboard);
    settle(&mut harness);
    harness.app.patch_lab = Some(PatchLab::new(patch.clone(), "lead.json".into(), 0));
    settle(&mut harness);
    assert_eq!(
        lab(&mut harness).patch,
        patch,
        "the Keyboard plays it as saved"
    );

    harness.app.select_view(View::Synth);
    settle(&mut harness);
    harness.node(&control_name(Owner::Sync, "ratio"));
    assert_eq!(
        to_the_ratio.inactive_reason(&lab(&mut harness).patch),
        None,
        "a route to the ratio shown plays"
    );
    assert!(lab(&mut harness).has_unsaved_changes(), "and it is an edit");
    // Compared with, the opened patch is left as it is.
    press_the_button(&mut harness, "Compare");
    settle(&mut harness);
    assert_eq!(lab(&mut harness).patch, patch);
}

#[test]
fn sync_master_sounds_switch_zeroes_and_restores_osc_a_without_touching_idle_patches() {
    let mut patch = two_of_everything();
    patch.oscillators[0].amplitude = 0.72;
    let mut harness = shown_with(patch.clone());
    assert_eq!(lab(&mut harness).patch.oscillators[0].amplitude, 0.72);
    harness.click("Oscillator sync Osc A master sounds");
    settle(&mut harness);
    assert_eq!(lab(&mut harness).patch.oscillators[0].amplitude, 0.0);
    harness.click("Oscillator sync Osc A master sounds");
    settle(&mut harness);
    assert_eq!(lab(&mut harness).patch.oscillators[0].amplitude, 0.5);
}

#[test]
fn a_reset_is_taken_back_after_another_track_was_shown() {
    let mut harness = two_bars_of_song(2);
    let opened = lab(&mut harness).patch.gain;
    lab(&mut harness).patch.gain = 0.123;
    settle(&mut harness);
    press_the_button(&mut harness, "Reset");
    for track in [1, 0] {
        assert!(harness.app.select_sound_track(track));
        settle(&mut harness);
        assert!(!harness.app.has_synth_drafts(), "nothing is unsaved");
    }
    assert_eq!(lab(&mut harness).patch.gain, opened);
    says(
        &mut harness,
        "Undo reset",
        "Undid the reset. Your edits are back.",
    );
    assert_eq!(lab(&mut harness).patch.gain, 0.123);
}

#[test]
fn new_and_duplicate_say_what_they_made_and_the_focus_is_on_their_menu() {
    let mut harness = shown_with(two_of_everything());
    let track = harness.app.project.tracks[0].name.clone();
    says(
        &mut harness,
        "Duplicate",
        &format!("Duplicated as lead-copy.json. Save & assign gives it to {track}."),
    );
    let number = lab(&mut harness).number();
    harness.dialogs.answer(Answer::No);
    says(&mut harness, "New", "Kept the unsaved draft.");
    assert_eq!(lab(&mut harness).number(), number, "it is the same draft");
    harness.dialogs.answer(Answer::Yes);
    says(
        &mut harness,
        "New",
        &format!("New patch. Save & assign gives it to {track}."),
    );
    assert_ne!(lab(&mut harness).number(), number, "another draft");
    assert_eq!(focused_name(&harness), "Patch");
    let name = lab(&mut harness).patch.name.clone();
    says(
        &mut harness,
        "Reset",
        &format!("{name} is still new, so there is nothing to reset."),
    );
}

#[test]
fn the_region_chord_lands_on_the_page_shown_which_says_it_is() {
    let mut harness = shown_with(two_of_everything());
    turn_to(&mut harness, PatchPage::Modulation);
    focus(&mut harness, "Project");
    let mut chords = 0;
    while focused_name(&harness) != "Modulation page" {
        harness.key(plain(Key::F6));
        chords += 1;
        assert!(chords < 6, "F6 never reaches the page");
    }
    let toggled = |name: &str| harness.node(name).1.toggled();
    assert_eq!(toggled("Modulation page"), Some(accesskit::Toggled::True));
    assert_eq!(toggled("Samples page"), Some(accesskit::Toggled::False));
}

#[test]
fn a_heading_says_whether_it_shows_what_is_under_it() {
    let mut harness = shown_with(two_of_everything());
    turn_to(&mut harness, PatchPage::Modulation);
    focus(&mut harness, "LFO 1, hidden");
    assert_eq!(harness.node("LFO 1, hidden").1.is_expanded(), Some(false));
    harness.run(vec![plain(Key::Enter)]);
    harness.run(vec![]);
    assert_eq!(focused_name(&harness), "LFO 1, shown");
    assert_eq!(harness.node("LFO 1, shown").1.is_expanded(), Some(true));
}

/// A song at the lowest sample rate, whose one note lasts a beat, a half of a second.
fn a_short_song(tracks: usize) -> Project {
    let note = [note_at(60, 0, 480)];
    let mut project = project_with(&vec![&note[..]; tracks]);
    project.sample_rate = 8_000;
    project.ticks_per_quarter = 480;
    for (index, track) in project.tracks.iter_mut().enumerate() {
        track.name = ["Lead", "Bass"][index].into();
    }
    project
}

fn synth_over(project: Project) -> Harness {
    let mut harness = Harness::new(project);
    harness.app.select_view(View::Synth);
    settle(&mut harness);
    turn_to(&mut harness, PatchPage::Samples);
    harness
}

fn loop_to(harness: &mut Harness, end_tick: u64) {
    harness.app.transport.end_tick = end_tick;
    harness.app.transport.repeat = true;
}

/// A section to resample up to a loop end, the soonest the toolbar allows: four seconds of it.
fn two_bars_of_song(tracks: usize) -> Harness {
    let mut harness = synth_over(a_short_song(tracks));
    loop_to(&mut harness, 3_840);
    harness
}

fn press_resample(harness: &mut Harness) -> Vec<String> {
    press_the_button(harness, "Resample section into Osc A")
}

/// Asks for the section, and holds its answer back from the application until `finish`.
fn begin_resampling(harness: &mut Harness) {
    focus(harness, "Resample section into Osc A");
    harness.run(vec![plain(Key::Enter)]);
    assert_eq!(harness.announcements(), ["Resampling the section."]);
    assert_eq!(harness.app.status, "Resampling the section.");
}

/// Runs frames until no section renders, and gives what was said in them.
fn finish_resampling(harness: &mut Harness) -> Vec<String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut said = Vec::new();
    while harness.app.render_job.is_some() {
        assert!(std::time::Instant::now() < deadline, "it never ends");
        harness.run(vec![]);
        said.extend(harness.announcements());
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    said
}

/// Asks for a section, does `meanwhile` before its answer is taken, and gives what was said of
/// it. The answer is taken only in a frame, and `meanwhile` runs none of its own but through a
/// held render.
fn resampled_after(harness: &mut Harness, meanwhile: impl FnOnce(&mut Harness)) -> Vec<String> {
    begin_resampling(harness);
    let job = harness.app.render_job.take();
    assert!(job.is_some());
    meanwhile(harness);
    harness.announcements();
    harness.app.render_job = job;
    finish_resampling(harness)
}

const RESAMPLED: &str = "Resampled 4 seconds into oscillator A. Save & assign to keep it.";
const GONE: &str = "The section was resampled for a draft that is gone, so it was not used.";

fn oscillator_a(harness: &mut Harness) -> Oscillator {
    lab(harness).edited_patch().oscillators[0].clone()
}

fn holds_the_section(oscillator: &Oscillator) -> bool {
    oscillator.waveform == Waveform::Sample
        && oscillator.sample_zones.is_empty()
        && oscillator.sample.as_ref().is_some_and(|sample| {
            sample.name == "Project section" && sample.samples.len() == 32_000
        })
}

#[test]
fn a_section_is_resampled_into_oscillator_a_and_said() {
    let mut harness = two_bars_of_song(1);
    let help = harness.node("Resample section into Osc A").1;
    assert!(
        help.description()
            .unwrap()
            .contains("saved instruments, not this draft")
    );
    assert_eq!(resampled_after(&mut harness, |_| ()), [RESAMPLED]);
    assert_eq!(harness.app.status, RESAMPLED);
    assert!(holds_the_section(&oscillator_a(&mut harness)));
    assert_eq!(harness.dialogs.take_asked(), []);
}

#[test]
fn a_section_for_a_draft_edited_elsewhere_is_taken_and_leaves_the_edit() {
    let mut harness = two_bars_of_song(1);
    let said = resampled_after(&mut harness, |harness| {
        lab(harness).patch.filter = Some(Filter {
            cutoff_hz: 321.0,
            ..Filter::default()
        });
        lab(harness).patch.oscillators[0].amplitude = 0.25;
        settle(harness);
    });
    assert_eq!(said, [RESAMPLED]);
    assert_eq!(harness.dialogs.take_asked(), []);
    let patch = lab(&mut harness).patch.clone();
    assert_eq!(patch.filter.unwrap().cutoff_hz, 321.0);
    assert_eq!(patch.oscillators[0].amplitude, 0.25);
    assert!(holds_the_section(&patch.oscillators[0]));
}

#[test]
fn a_section_for_an_oscillator_a_loaded_sliced_looped_or_reset_meanwhile_asks_first() {
    type Change = fn(&mut PatchLab);
    let changes: [(&str, Change); 4] = [
        ("loaded", |lab| lab.record_into_oscillator_a(kick())),
        ("sliced", |lab| {
            let oscillator = &mut lab.patch.oscillators[0];
            let sample = oscillator.sample.take().unwrap();
            oscillator.sample_zones = vec![SampleZone {
                identity: Default::default(),
                low_key: 0,
                high_key: 127,
                sample,
            }];
        }),
        ("looped", |lab| {
            lab.patch.oscillators[0]
                .sample
                .as_mut()
                .unwrap()
                .loop_enabled = true;
        }),
        ("reset", |lab| assert!(lab.reset())),
    ];
    let question = Asked::confirm(
        "Changed meanwhile",
        "Oscillator A changed while the section rendered. Replace its sample?",
    );
    for (what, change) in changes {
        for replaces in [false, true] {
            let mut harness = two_bars_of_song(1);
            let mut held = kick();
            held.name = "Held".into();
            lab(&mut harness).record_into_oscillator_a(held);
            settle(&mut harness);
            harness
                .dialogs
                .answer(if replaces { Answer::Yes } else { Answer::No });
            let mut before = None;
            let said = resampled_after(&mut harness, |harness| {
                change(lab(harness));
                settle(harness);
                before = Some(oscillator_a(harness));
            });
            assert_eq!(
                harness.dialogs.take_asked(),
                std::slice::from_ref(&question),
                "{what}"
            );
            let after = oscillator_a(&mut harness);
            if replaces {
                assert_eq!(said, [RESAMPLED], "{what}");
                assert!(holds_the_section(&after), "{what}");
            } else {
                assert_eq!(
                    said,
                    ["Kept oscillator A as it is. The section was not used."],
                    "{what}"
                );
                assert_eq!(Some(after), before, "{what}");
            }
        }
    }
}

#[test]
fn a_section_is_refused_with_the_buttons_reason_once_another_oscillator_samples() {
    let reason = "Another oscillator uses samples. Change its waveform first.";
    let samples_too = |harness: &mut Harness| {
        lab(harness).patch.oscillators.push(Oscillator {
            waveform: Waveform::Sample,
            sample: Some(kick()),
            ..Oscillator::default()
        });
        settle(harness);
    };
    let mut harness = two_bars_of_song(1);
    let before = oscillator_a(&mut harness);
    assert_eq!(resampled_after(&mut harness, samples_too), [reason]);
    assert_eq!(oscillator_a(&mut harness), before);
    assert_eq!(press_resample(&mut harness), [reason]);
    assert!(harness.app.render_job.is_none());
}

#[test]
fn a_section_for_a_draft_that_is_gone_is_dropped_and_said() {
    type Replace = fn(&mut Harness);
    let replaced: [(&str, Replace); 3] = [
        ("a new one", |harness| {
            show_the_command(harness, "New");
            harness.click("New");
            settle(harness);
        }),
        ("another over the same track", |harness| {
            harness.app.patch_lab = Some(PatchLab::draft(Patch::default(), "lead.json".into(), 0));
            settle(harness);
        }),
        ("discarded and opened again", |harness| {
            harness.app.clear_all_sound_drafts();
            settle(harness);
        }),
    ];
    for (what, replace) in replaced {
        let mut harness = two_bars_of_song(1);
        let before = lab(&mut harness).number();
        assert_eq!(resampled_after(&mut harness, replace), [GONE], "{what}");
        assert_ne!(lab(&mut harness).number(), before, "{what}");
        assert!(!holds_the_section(&oscillator_a(&mut harness)), "{what}");
    }
}

#[test]
fn a_section_waited_for_across_an_undo_and_a_redo_finds_its_draft_or_says_it_is_gone() {
    // An undo of notes leaves the drafts alone; one that changes the instruments discards them.
    for (changes_the_instruments, expected) in [(false, RESAMPLED), (true, GONE)] {
        let mut harness = two_bars_of_song(1);
        let said = resampled_after(&mut harness, |harness| {
            let (project, selection) =
                (harness.app.project.clone(), harness.app.editor_selection());
            harness.app.history.record(project, selection, None);
            if changes_the_instruments {
                harness.app.project.instruments[0].source = InstrumentSource::Synth {
                    patch: "bass".into(),
                };
            } else {
                harness.app.project.tracks[0]
                    .notes
                    .push(note_at(64, 0, 480));
            }
            harness.app.undo();
            settle(harness);
            harness.app.redo();
            settle(harness);
        });
        assert_eq!(said, [expected], "{changes_the_instruments}");
        let held = holds_the_section(&oscillator_a(&mut harness));
        assert_eq!(held, !changes_the_instruments);
    }
}

#[test]
fn a_section_that_ends_while_comparing_goes_to_the_edits_kept_aside() {
    let mut harness = two_bars_of_song(1);
    let said = resampled_after(&mut harness, |harness| {
        harness.click("Compare");
        settle(harness);
    });
    assert_eq!(
        said,
        [
            "Resampled 4 seconds into oscillator A of your edits, kept aside while you compare. \
          Save & assign to keep it."
        ]
    );
    let shown = lab(&mut harness).patch.clone();
    assert!(!holds_the_section(&shown.oscillators[0]), "compared with");
    assert!(holds_the_section(&oscillator_a(&mut harness)));
    harness.click("Compare");
    assert!(holds_the_section(&lab(&mut harness).patch.oscillators[0]));
}

#[test]
fn a_section_for_a_clean_draft_left_meanwhile_is_kept_for_its_track_and_names_it() {
    let mut harness = two_bars_of_song(2);
    let number = lab(&mut harness).number();
    assert!(!lab(&mut harness).has_unsaved_changes());
    let said = resampled_after(&mut harness, |harness| {
        assert!(harness.app.select_sound_track(1));
        settle(harness);
        assert_ne!(lab(harness).number(), number);
        assert!(!harness.app.has_sound_drafts(), "nothing in it can be lost");
    });
    assert_eq!(
        said,
        ["Resampled 4 seconds into oscillator A of Lead. Save & assign to keep it."]
    );
    assert!(harness.app.has_sound_drafts(), "it can be lost now");
    assert!(!holds_the_section(&oscillator_a(&mut harness)));
    assert!(harness.app.select_sound_track(0));
    settle(&mut harness);
    assert_eq!(lab(&mut harness).number(), number);
    assert!(holds_the_section(&oscillator_a(&mut harness)));
}

#[test]
fn a_section_for_a_draft_whose_track_was_deleted_is_dropped_and_said() {
    let mut harness = two_bars_of_song(2);
    let said = resampled_after(&mut harness, |harness| {
        harness.app.remove_selected_track();
        settle(harness);
    });
    assert_eq!(said, [GONE]);

    // Deleted by a redo, which leaves the drafts of the instruments a song keeps as they are.
    let mut harness = two_bars_of_song(2);
    let (project, selection) = (harness.app.project.clone(), harness.app.editor_selection());
    harness.app.history.record(project, selection, None);
    harness.app.project.remove_track(0).unwrap();
    harness.app.undo();
    settle(&mut harness);
    assert!(harness.app.select_sound_track(0));
    settle(&mut harness);
    turn_to(&mut harness, PatchPage::Samples);
    let number = lab(&mut harness).number();
    let said = resampled_after(&mut harness, |harness| {
        assert!(harness.app.select_sound_track(1));
        settle(harness);
        harness.app.redo();
        settle(harness);
        assert_eq!(harness.app.project.tracks.len(), 1);
        let kept = harness.app.drafts.instrument_of_a_parked_synth(number);
        assert!(kept.is_some(), "its draft is still kept");
    });
    assert_eq!(said, [GONE]);
}

#[test]
fn a_clean_draft_left_and_returned_to_is_the_one_its_section_finds() {
    let mut harness = two_bars_of_song(2);
    let said = resampled_after(&mut harness, |harness| {
        for track in [1, 0] {
            assert!(harness.app.select_sound_track(track));
            settle(harness);
        }
    });
    assert_eq!(said, [RESAMPLED]);
    assert!(holds_the_section(&oscillator_a(&mut harness)));
}

#[test]
fn a_clean_draft_is_kept_no_longer_than_its_section_is_awaited() {
    let mut harness = two_bars_of_song(2);
    begin_resampling(&mut harness);
    assert!(harness.app.select_sound_track(1));
    assert!(!harness.app.drafts.keeps_no_synth());
    harness.app.cancel_active_render();
    settle(&mut harness);
    assert!(harness.app.drafts.keeps_no_synth());
    finish_resampling(&mut harness);
}

#[test]
fn a_loop_end_thirty_seconds_on_is_taken_and_a_frame_more_is_refused_before_rendering() {
    let mut project = a_short_song(1);
    // A tick is a frame.
    project.ticks_per_quarter = 4_000;
    let mut harness = synth_over(project);
    loop_to(&mut harness, 240_001);
    assert_eq!(
        press_resample(&mut harness),
        ["The section is 30.01 seconds long. A sample holds 30. Set a loop end to take less."]
    );
    assert!(harness.app.render_job.is_none(), "nothing renders");
    loop_to(&mut harness, 240_000);
    assert_eq!(
        resampled_after(&mut harness, |_| ()),
        ["Resampled 30 seconds into oscillator A. Save & assign to keep it."]
    );
}

#[test]
fn a_song_without_a_loop_end_is_judged_by_its_last_note_and_then_by_its_tails() {
    let mut project = a_short_song(1);
    project.ticks_per_quarter = 4_000;
    project.tracks[0].notes = vec![note_at(60, 0, 100), note_at(60, 239_900, 101)];
    let mut harness = synth_over(project);
    assert_eq!(
        press_resample(&mut harness),
        ["The section is 30.01 seconds long. A sample holds 30. Set a loop end to take less."]
    );
    assert!(harness.app.render_job.is_none(), "nothing renders");
    // Its last note ends in time, and rings past it.
    harness.app.project.tracks[0].notes[1].duration_ticks = 100;
    let before = oscillator_a(&mut harness);
    let said = resampled_after(&mut harness, |_| ());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("The section is 30.")
            && said[0].ends_with(" seconds long. A sample holds 30. Set a loop end to take less."),
        "{said:?}"
    );
    assert_eq!(oscillator_a(&mut harness), before);
}

#[test]
fn no_drum_note_makes_the_section_long() {
    let kit = || evil_project::Instrument::drum_kit("Drums", "maxwell");
    for note in [
        // Forty seconds as it is drawn, on a pad that rings for less than one.
        note_at(36, 0, 38_400),
        // Forty seconds on, for a pad that no kit has.
        note_at(120, 38_400, 480),
    ] {
        let mut project = a_short_song(2);
        project.tracks[1].instrument = project.add_instrument(kit()).unwrap();
        project.tracks[1].notes = vec![note];
        let mut harness = synth_over(project);
        let said = resampled_after(&mut harness, |_| ());
        assert!(
            said.len() == 1 && said[0].starts_with("Resampled "),
            "{said:?}"
        );
    }
}

#[test]
fn the_last_note_of_repeated_patterns_is_the_one_a_render_lays_out() {
    use evil_project::{Part, Pattern};
    let mut project = a_short_song(2);
    // The second note begins after the repeat that its part cuts short.
    let pattern = project
        .add_pattern(Pattern {
            length_ticks: 1_000,
            notes: vec![note_at(60, 0, 100), note_at(62, 700, 900)],
            ..Pattern::default()
        })
        .unwrap();
    project.tracks[1].parts = [(500, 2_600), (6_000, 1_000), (9_000, 1_701)]
        .map(|(start_tick, length_ticks)| Part {
            pattern,
            start_tick,
            length_ticks,
        })
        .to_vec();
    // The last part is cut at every length, across two repeats and into a third.
    for length_ticks in 1..=2_300 {
        project.tracks[1].parts[2].length_ticks = length_ticks;
        let song = project.to_performance().unwrap();
        let laid_out = song
            .tracks
            .iter()
            .flat_map(|track| &track.notes)
            .map(|note| note.start_tick + note.duration_ticks)
            .max();
        assert_eq!(last_synth_note_ends(&project), laid_out, "{length_ticks}");
    }
}

#[test]
fn a_note_begins_before_a_tick_as_a_render_lays_them_out() {
    use evil_project::{Part, Pattern};
    let mut project = a_short_song(2);
    project.tracks[0].notes = vec![note_at(60, 900, 10)];
    project.tracks[1].notes.clear();
    let pattern = project
        .add_pattern(Pattern {
            length_ticks: 1_000,
            notes: vec![note_at(62, 700, 10), note_at(62, 300, 10)],
            ..Pattern::default()
        })
        .unwrap();
    let part = |start_tick, length_ticks| Part {
        pattern,
        start_tick,
        length_ticks,
    };
    // The first part ends before its first note, so the second's is the first to sound.
    project.tracks[1].parts = vec![part(100, 300), part(500, 400)];
    for (muted, first) in [
        ([false, false], 800),
        ([false, true], 900),
        ([true, false], 800),
    ] {
        for (track, muted) in project.tracks.iter_mut().zip(muted) {
            track.muted = muted;
        }
        assert!(!a_note_begins_before(&project, Some(first)));
        assert!(a_note_begins_before(&project, Some(first + 1)));
        assert!(a_note_begins_before(&project, None));
    }
    project.tracks[0].muted = true;
    project.tracks[1].muted = true;
    assert!(!a_note_begins_before(&project, None));
}

#[test]
fn a_song_of_millions_of_notes_is_judged_without_laying_them_out() {
    use evil_project::{Part, Pattern};
    let mut project = a_short_song(1);
    let pattern = project
        .add_pattern(Pattern {
            length_ticks: 1,
            notes: vec![note_at(60, 0, 1)],
            ..Pattern::default()
        })
        .unwrap();
    // More than a song may be laid out to, so laying it out gives no answer.
    project.tracks[0].parts = vec![Part {
        pattern,
        start_tick: 0,
        length_ticks: 100_000_000,
    }];
    assert!(project.to_performance().is_err());
    assert_eq!(last_synth_note_ends(&project), Some(100_000_000));
}

#[test]
fn many_parts_of_one_large_pattern_are_judged_by_one_look_at_it() {
    use evil_project::{Part, Pattern};
    let mut project = a_short_song(1);
    let pattern = project
        .add_pattern(Pattern {
            length_ticks: 50_000,
            notes: (0..50_000).map(|tick| note_at(60, tick, 10)).collect(),
            ..Pattern::default()
        })
        .unwrap();
    project.tracks[0].parts = (1..=50_000)
        .map(|index| Part {
            pattern,
            start_tick: index * 50_000,
            length_ticks: 50_000,
        })
        .collect();
    // A look at every note for every part is two and a half thousand million of them.
    let began = std::time::Instant::now();
    assert!(!a_note_begins_before(&project, Some(0)));
    assert!(a_note_begins_before(&project, Some(480)));
    assert_eq!(
        last_synth_note_ends(&project),
        Some(50_000 * 50_000 + 49_999 + 10)
    );
    assert!(began.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn a_song_with_nothing_to_sound_is_refused_and_nothing_is_ended() {
    let mut harness = two_bars_of_song(1);
    harness.app.project.tracks[0].muted = true;
    assert_eq!(press_resample(&mut harness), ["Nothing sounds from here."]);
    assert!(harness.app.render_job.is_none());
    // Its first note begins where the section ends.
    harness.app.project.tracks[0].muted = false;
    harness.app.project.tracks[0].notes = vec![note_at(60, 3_840, 480)];
    assert_eq!(press_resample(&mut harness), ["Nothing sounds from here."]);
    assert!(harness.app.render_job.is_none());
}

#[test]
fn a_section_after_the_last_note_is_taken_for_what_still_rings_in_it_and_refused_for_silence() {
    // The note ends in the first quarter second, and the section begins right after it.
    let mut harness = two_bars_of_song(1);
    harness.app.transport.start_tick = 481;
    for repeat in [true, false] {
        harness.app.transport.repeat = repeat;
        let said = resampled_after(&mut harness, |_| ());
        assert!(
            said.len() == 1 && said[0].starts_with("Resampled "),
            "{said:?}"
        );
        let sample = oscillator_a(&mut harness).sample.unwrap();
        assert!(sample.samples.iter().any(|value| value.abs() > 0.001));
    }

    let before = oscillator_a(&mut harness);
    harness.app.transport.end_tick = 96_000;
    harness.app.transport.start_tick = 86_400;
    for repeat in [true, false] {
        harness.app.transport.repeat = repeat;
        let said = resampled_after(&mut harness, |_| ());
        assert_eq!(said, ["Nothing sounds from here."]);
        assert_eq!(oscillator_a(&mut harness), before);
    }
}

/// Holds a letter that sounds, then asks for `dialog` in a frame whose input, as a real dialog
/// leaves it, still has the letter down; the letter comes up only in the frame after.
fn a_letter_let_go_under_a_dialog_stays_silent(
    harness: &mut Harness,
    dialog: impl FnOnce(&mut Harness),
) {
    harness.run_holding(vec![plain(Key::A)]);
    assert!(!harness.app.keyboard.is_still(), "the letter sounds");
    dialog(harness);
    assert_eq!(harness.dialogs.take_asked().len(), 1);
    assert!(harness.app.keyboard.is_still(), "it was struck again");
    harness.run_holding(vec![release(Key::A)]);
    assert!(harness.app.keyboard.is_still());
    harness.run_holding(vec![plain(Key::A)]);
    assert!(!harness.app.keyboard.is_still(), "a new strike sounds");
}

#[test]
fn a_letter_let_go_under_the_save_dialog_is_not_struck_again() {
    let mut harness = shown_with(two_of_everything());
    focus(&mut harness, "Save & assign…");
    a_letter_let_go_under_a_dialog_stays_silent(&mut harness, |harness| {
        harness.dialogs.answer(Answer::Nothing);
        harness.run_holding(vec![plain(Key::Enter)]);
    });
}

#[test]
fn a_letter_let_go_under_the_question_of_a_section_is_not_struck_again() {
    let mut harness = two_bars_of_song(1);
    begin_resampling(&mut harness);
    lab(&mut harness).patch.oscillators[0].waveform = Waveform::Sine;
    let job = harness.app.render_job.take();
    a_letter_let_go_under_a_dialog_stays_silent(&mut harness, |harness| {
        harness.dialogs.answer(Answer::No);
        harness.app.render_job = job;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while harness.app.render_job.is_some() {
            assert!(std::time::Instant::now() < deadline, "it never ends");
            harness.run_holding(vec![]);
        }
    });
}

#[test]
fn a_section_too_long_leaves_a_take_going_on_and_a_take_that_makes_it_so_is_kept() {
    let mut project = a_short_song(1);
    project.ticks_per_quarter = 4_000;
    let mut harness = synth_over(project);
    let take = |harness: &mut Harness, struck_at: u64| {
        let mut recorder = crate::recording::Recorder::new(
            crate::recording::RecordingTarget::Track(0),
            0,
            500_000,
            None,
        );
        recorder.hit(64, 100, struck_at, &harness.app.project);
        harness.app.recorder = Some(recorder);
        harness.app.recording_started_at =
            Some(web_time::Instant::now() - std::time::Duration::from_secs(60));
    };
    loop_to(&mut harness, 240_001);
    take(&mut harness, 0);
    press_resample(&mut harness);
    assert!(harness.app.recorder.is_some(), "it goes on");

    harness.app.transport.repeat = false;
    let notes = harness.app.project.tracks[0].notes.len();
    take(&mut harness, 400_000);
    let mut lab = harness.app.patch_lab.take().unwrap();
    harness.app.resample_section(&mut lab);
    harness.app.patch_lab = Some(lab);
    assert!(harness.app.recorder.is_none());
    assert_eq!(harness.app.project.tracks[0].notes.len(), notes + 1);
    assert!(harness.app.render_job.is_none(), "nothing renders");
    assert!(
        harness.app.status.starts_with("The section is "),
        "{}",
        harness.app.status
    );
}

#[test]
fn a_letter_struck_in_the_frame_a_sections_question_opens_is_not_heard_till_it_is_let_go() {
    let mut harness = two_bars_of_song(1);
    begin_resampling(&mut harness);
    lab(&mut harness).patch.oscillators[0].waveform = Waveform::Sine;
    harness.dialogs.answer(Answer::No);
    // Whichever frame the render ends in has a new strike of its own.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while harness.app.render_job.is_some() {
        assert!(std::time::Instant::now() < deadline, "it never ends");
        harness.run_holding(vec![release(Key::A), plain(Key::A)]);
    }
    assert_eq!(harness.dialogs.take_asked().len(), 1);
    assert!(
        harness.app.keyboard.is_still(),
        "it came up under the question"
    );
    harness.run_holding(vec![release(Key::A)]);
    harness.run_holding(vec![plain(Key::A)]);
    assert!(!harness.app.keyboard.is_still(), "a new strike sounds");
}

#[test]
fn a_note_struck_in_the_frame_a_section_is_asked_for_is_in_the_take_it_ends() {
    let mut harness = two_bars_of_song(1);
    let notes = harness.app.project.tracks[0].notes.len();
    harness.app.recorder = Some(crate::recording::Recorder::new(
        crate::recording::RecordingTarget::Track(0),
        0,
        480,
        None,
    ));
    harness.app.recording_started_at = Some(web_time::Instant::now());
    focus(&mut harness, "Resample section into Osc A");
    harness.run_holding(vec![plain(Key::A), plain(Key::Enter)]);
    assert!(harness.app.recorder.is_none(), "the take is ended");
    assert_eq!(harness.app.project.tracks[0].notes.len(), notes + 1);
    assert!(harness.app.render_job.is_some());
    finish_resampling(&mut harness);
}

/// Tabs on from `first` until `last` has the focus, and finds every stop on the way whole in its
/// scroll area.
fn every_stop_tabbed_to_is_in_sight(harness: &mut Harness, first: &str, last: &str) {
    focus(harness, first);
    settle(harness);
    for _ in 0..80 {
        let focused = harness.focused().unwrap();
        let name = focused_name(harness);
        let stop = harness.context.read_response(focused).unwrap();
        assert!(
            stop.interact_rect.height() >= stop.rect.height() - 0.5,
            "{name} is out of sight: {:?} of {:?}",
            stop.interact_rect,
            stop.rect
        );
        if name == last {
            return;
        }
        harness.run(vec![plain(Key::Tab)]);
        settle(harness);
    }
    panic!("Tab never reaches {last}");
}

#[test]
fn the_synths_editor_follows_the_focus() {
    let mut harness = shown_with(two_of_everything());
    open_every_fold(&mut harness);
    every_stop_tabbed_to_is_in_sight(&mut harness, "Osc A waveform", "Osc B level");
}

#[test]
fn the_track_rack_follows_the_focus() {
    let note = [note_at(60, 0, 480)];
    let mut harness = Harness::new(project_with(&vec![&note[..]; 40]));
    settle(&mut harness);
    every_stop_tabbed_to_is_in_sight(&mut harness, "01   Track 1", "40   Track 40");
}

#[test]
fn the_sound_librarys_list_follows_the_focus() {
    let mut harness = shown_with(Patch::default());
    for index in 0..30 {
        harness.app.sounds.remember(crate::instruments::Sound {
            name: format!("Kept {index}"),
            ..crate::instruments::Sound::file(
                Path::new(&format!("/sounds/kept-{index}.json")),
                crate::instruments::SoundKind::Synth,
            )
        });
    }
    harness.app.open_sound_library();
    settle(&mut harness);
    every_stop_tabbed_to_is_in_sight(&mut harness, "Kept 0   ·   USER", "Kept 20   ·   USER");
}

#[test]
fn the_native_gates_synth_rows_are_answered_as_they_expect() {
    let on_the_fixture = || {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../coordination/web/probes/fixtures/three-notes.evil"
        );
        let mut harness = Harness::new(Project::load(path).unwrap());
        harness.app.select_view(View::Synth);
        settle(&mut harness);
        harness
    };
    let tab_to = |harness: &mut Harness, names: &[&str]| {
        for name in names {
            harness.run(vec![plain(Key::Tab)]);
            harness.run(vec![]);
            assert_eq!(focused_name(harness), *name);
        }
    };
    let mut harness = on_the_fixture();
    focus(&mut harness, "Compare");
    tab_to(
        &mut harness,
        &[
            "Save & assign…",
            "Voice and filter page",
            "Samples page",
            "Modulation page",
            "Insert effects page",
            "Performance page",
            "Preset and output, hidden",
            "Voice mode",
        ],
    );
    focus(&mut harness, "Osc A, shown");
    harness.run(vec![plain(Key::Enter)]);
    settle(&mut harness);
    assert_eq!(focused_name(&harness), "Osc A, hidden");
    let value = |harness: &Harness, name: &str| harness.node(name).1.numeric_value();
    assert_eq!(value(&harness, "Osc B level"), Some(20.0));
    says(
        &mut harness,
        "Reset",
        "Lead is as it was opened, so there is nothing to reset.",
    );
    focus(&mut harness, "Osc B level");
    harness.run(vec![plain(Key::ArrowUp)]);
    assert_eq!(value(&harness, "Osc B level"), Some(21.0));
    says(
        &mut harness,
        "Compare",
        "Comparing with the opened patch. Your edits are kept aside.",
    );
    assert_eq!(value(&harness, "Osc B level"), Some(20.0));
    says(&mut harness, "Add oscillator", "Stop comparing to edit.");
    says(
        &mut harness,
        "Compare",
        "Stopped comparing. Your edits are back.",
    );
    says(
        &mut harness,
        "Reset",
        "Reset Lead to how it was opened. Undo reset takes that back.",
    );
    assert_eq!(value(&harness, "Osc B level"), Some(20.0));
    says(
        &mut harness,
        "Undo reset",
        "Undid the reset. Your edits are back.",
    );
    assert_eq!(value(&harness, "Osc B level"), Some(21.0));
    says(&mut harness, "Undo reset", "No reset to undo.");

    let mut harness = on_the_fixture();
    turn_to(&mut harness, PatchPage::Modulation);
    says(&mut harness, "Add LFO", "Added LFO 1. 1 LFO.");
    assert_eq!(focused_name(&harness), "LFO 1, destination");
    says(&mut harness, "Add LFO", "Added LFO 2. 2 LFOs.");
    says(&mut harness, "Remove LFO 1", "Removed LFO 1. 1 LFO left.");
    assert_eq!(focused_name(&harness), "Remove LFO 1");
    says(&mut harness, "Remove LFO 1", "Removed LFO 1. No LFOs left.");
    assert_eq!(focused_name(&harness), "Add LFO");
    turn_to(&mut harness, PatchPage::Performance);
    says(
        &mut harness,
        "Remove route 4",
        "Removed route 4. 3 routes left.",
    );
    assert_eq!(focused_name(&harness), "Remove route 3");

    let mut harness = on_the_fixture();
    turn_to(&mut harness, PatchPage::Samples);
    begin_resampling(&mut harness);
    let said = finish_resampling(&mut harness);
    assert_eq!(
        said,
        ["Resampled 1.37 seconds into oscillator A. Save & assign to keep it."]
    );
    settle(&mut harness);
    let reading = "Project section, 1.37 seconds, stereo, 44,100 hertz, \
                   peak minus 12.8 decibels, loudest at 0.07 seconds, playing 0 to 1.37, loop off.";
    says(
        &mut harness,
        &format!("About this sample: {reading}"),
        reading,
    );
    says(
        &mut harness,
        "Add key zone",
        "Split the keyboard into zones 1 and 2, with the same sample in both.",
    );

    let mut harness = on_the_fixture();
    says(
        &mut harness,
        "Remove Osc B",
        "Removed Osc B. 1 oscillator left.",
    );
    assert_eq!(focused_name(&harness), "Remove Osc A");
    says(
        &mut harness,
        "Remove Osc A",
        "A patch needs one oscillator.",
    );
    turn_to(&mut harness, PatchPage::Samples);
    let set = |harness: &mut Harness, name: &str, value: f64| {
        let node = harness.node(name).0;
        let value = accesskit::ActionData::NumericValue(value);
        harness.action(node, Action::SetValue, Some(value));
        settle(harness);
    };
    set(&mut harness, "Loop end bar", 17.0);
    harness.click("Repeat section");
    let resample = "Resample section into Osc A";
    says(
        &mut harness,
        resample,
        "The section is 34 seconds long. A sample holds 30. Set a loop end to take less.",
    );
    harness.click("Repeat section");
    set(&mut harness, "Start bar", 9.0);
    assert_eq!(
        resampled_after(&mut harness, |_| ()),
        ["Nothing sounds from here."]
    );
}
