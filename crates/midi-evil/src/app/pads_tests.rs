//! The Pads view through whole application frames: the cursor and what it says, what the letters
//! and Enter play, the names every control is heard by, what each command says and where the
//! focus stays, and what the one-step undo gives back.

use eframe::egui::accesskit::{self, Action};
use evil_beats::{DrumBus, DrumFilter, DrumKit};

use super::test_harness::*;
use super::*;
use crate::beats::tests::clicks;
use crate::effect_ui::EffectType;
use egui::Key;

const SIXTEENTH: usize = 6_000;
const PAGES: [&str; 3] = ["Play page", "Edit pad page", "Output page"];

fn a_drum_track() -> Project {
    let mut project = project_with(&[&[note_at(36, 0, 480)]]);
    let instrument = project
        .add_instrument(Instrument::drum_kit("Drums", "maxwell"))
        .unwrap();
    project.tracks[0].instrument = instrument;
    project
}

/// The view over the built-in kit.
fn shown() -> Harness {
    let mut harness = Harness::new(a_drum_track());
    harness.app.select_view(View::Pads);
    harness.run(vec![]);
    harness.run(vec![]);
    harness
}

fn shown_with(kit: DrumKit) -> Harness {
    let mut harness = shown();
    *harness.app.beats.kit() = kit;
    harness.run(vec![]);
    harness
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
}

fn focus_the_pads(harness: &mut Harness) {
    let pads = harness.app.beats.widget_id.unwrap();
    harness.action(pads.accesskit_id(), Action::Focus, None);
    harness.run(vec![]);
}

/// Focuses a button and presses it with Enter, and gives what was said.
fn press_the_button(harness: &mut Harness, name: &str) -> Vec<String> {
    focus(harness, name);
    harness.run(vec![plain(Key::Enter)]);
    harness.announcements()
}

/// The names of the stops in the view, in no order.
fn stops(harness: &Harness) -> Vec<String> {
    let tree: std::collections::HashMap<accesskit::NodeId, accesskit::Node> = harness
        .output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter().cloned())
        .collect();
    let mut waiting = vec![harness.node("Editor").0];
    let mut names = Vec::new();
    while let Some(id) = waiting.pop() {
        let node = &tree[&id];
        if node.supports_action(Action::Focus) {
            assert!(!node.is_disabled(), "a disabled control is no stop");
            names.push(node.label().unwrap_or_default().to_owned());
        }
        waiting.extend(node.children().iter().copied());
    }
    names
}

#[test]
fn every_stop_has_a_name_of_its_own_on_every_page_with_a_full_kit_and_an_empty_one() {
    let filter = Some(DrumFilter::default());
    let mut full = clicks();
    for pad in full.pads.iter_mut().flatten() {
        pad.voice.filter = filter;
        pad.gate_seconds = Some(0.5);
    }
    let mut empty = DrumKit::empty("Empty");
    for kit in [&mut full, &mut empty] {
        for bus in &mut kit.buses {
            *bus = DrumBus {
                filter,
                ..DrumBus::default()
            };
        }
    }
    for (kit, is_full) in [(full, true), (empty, false)] {
        let mut harness = shown_with(kit);
        for page in PAGES {
            harness.click(page);
            harness.run(vec![]);
            for effect in EffectType::ALL {
                if page == "Edit pad page" {
                    harness.app.beats.choose_effect(effect);
                    harness.run(vec![]);
                }
                let mut names = stops(&harness);
                names.sort();
                for pair in names.windows(2) {
                    assert_ne!(
                        pair[0].to_lowercase(),
                        pair[1].to_lowercase(),
                        "{page}, full: {is_full}, {effect:?}"
                    );
                }
                assert!(!names.iter().any(String::is_empty), "{page}: {names:?}");
                assert!(names.iter().any(|name| name == "Letter keys play pads"));
                assert_eq!(
                    names.iter().any(|name| name == "Pad 1, A, empty")
                        || names.iter().any(|name| name == "Pad 1, Z, empty"),
                    !is_full
                );
            }
        }
        let output = stops(&harness);
        for name in [
            "Bus 2, filter cutoff",
            "Bus 3, filter slope",
            "Bus 1, mute",
            "Bank gain",
        ] {
            assert!(output.iter().any(|stop| stop == name), "{name}: {output:?}");
        }
        assert_eq!(
            output.iter().any(|stop| stop == "Pad 1, send to bus 3"),
            is_full
        );
    }
}

#[test]
fn the_region_chord_lands_on_the_pads_and_the_arrows_choose_one_and_strike_nothing() {
    let mut kit = clicks();
    kit.pads[5].as_mut().unwrap().muted = true;
    kit.pads[8] = None;
    let mut harness = shown_with(kit);
    while harness.focused() != harness.app.beats.widget_id {
        harness.run(vec![plain(Key::F6)]);
        assert!(harness.time < 10.0, "F6 never reaches the pads");
    }
    harness.run(vec![]);
    assert_eq!(focused_name(&harness), "Pad 1, Z, Click 1");
    let described = harness
        .node_of(harness.focused().unwrap())
        .and_then(|node| node.description().map(str::to_owned))
        .unwrap();
    assert!(
        described.starts_with("Left pad to the left, Right pad to the right, "),
        "{described}"
    );
    assert!(
        described.ends_with(
            "F6 and Shift+F6 move between the toolbar and the editor; Tab leaves the pads."
        ),
        "{described}"
    );
    for (key, name) in [
        (Key::ArrowUp, "Pad 5, A, Click 5"),
        (Key::ArrowRight, "Pad 6, S, Click 6, muted"),
        (Key::End, "Pad 8, F, Click 8"),
        (Key::Home, "Pad 5, A, Click 5"),
        (Key::ArrowUp, "Pad 9, Q, empty"),
        (Key::ArrowDown, "Pad 5, A, Click 5"),
    ] {
        harness.key(plain(key));
        assert_eq!(focused_name(&harness), name, "{key:?}");
        assert_eq!(harness.app.status, name);
        assert!(!harness.app.beats.is_sounding(), "{key:?} struck a pad");
    }
    harness.click("Edit pad page");
    harness.run(vec![]);
    harness.node("Pad 5, tuning");
}

#[test]
fn a_move_past_the_edge_says_where_the_cursor_is_stopped() {
    let mut harness = shown_with(clicks());
    focus_the_pads(&mut harness);
    for (key, said) in [
        (Key::ArrowLeft, "First pad of the row."),
        (Key::Home, "First pad of the row."),
        (Key::ArrowDown, "Bottom row."),
    ] {
        harness.run(vec![plain(key)]);
        assert_eq!(harness.announcements(), [said]);
        harness.run(vec![]);
        assert_eq!(focused_name(&harness), "Pad 1, Z, Click 1");
    }
}

#[test]
fn enter_held_strikes_once_and_with_the_auto_beat_repeats_until_let_go() {
    let mut harness = shown_with(clicks());
    focus_the_pads(&mut harness);
    harness.run_holding(vec![plain(Key::Enter)]);
    assert_eq!(harness.app.beats.onsets(SIXTEENTH), 1);
    for _ in 0..3 {
        harness.run_holding(vec![repeat(Key::Enter)]);
        assert_eq!(
            harness.app.beats.onsets(SIXTEENTH),
            0,
            "a key repeat struck"
        );
    }
    harness.run(vec![release(Key::Enter)]);

    harness.click("Repeat held pads");
    focus_the_pads(&mut harness);
    harness.run_holding(vec![plain(Key::Enter)]);
    // The cursor moves on, and the pad it left is still the one held.
    harness.run_holding(vec![plain(Key::ArrowRight)]);
    assert_eq!(harness.app.beats.onsets(SIXTEENTH * 2 + 1), 3);
    harness.run(vec![release(Key::Enter)]);
    assert_eq!(harness.app.beats.onsets(SIXTEENTH * 3), 0);
}

#[test]
fn enter_is_let_go_when_the_focus_leaves_the_pads() {
    let mut harness = shown_with(clicks());
    harness.click("Repeat held pads");
    focus_the_pads(&mut harness);
    harness.run_holding(vec![plain(Key::Enter)]);
    assert_eq!(harness.app.beats.onsets(SIXTEENTH + 1), 2);
    harness.run_holding(vec![plain(Key::Tab)]);
    harness.run_holding(vec![]);
    assert_ne!(harness.focused(), harness.app.beats.widget_id);
    assert_eq!(harness.app.beats.onsets(SIXTEENTH * 3), 0);
}

#[test]
fn a_strike_chooses_its_pad_and_is_not_spoken() {
    let mut harness = shown_with(clicks());
    focus_the_pads(&mut harness);
    for event in [plain(Key::D), plain(Key::Num4)] {
        harness.run(vec![event]);
        assert!(harness.announcements().is_empty());
        harness.run(vec![]);
        assert!(harness.announcements().is_empty());
        assert_eq!(focused_name(&harness), "Pad 1, Z, Click 1");
    }
    assert_eq!(harness.app.beats.chosen(), 15);
    harness.key(plain(Key::Enter));
    assert_eq!(
        harness.app.beats.chosen(),
        0,
        "Enter plays the pad the name says"
    );
    harness.key(plain(Key::D));
    harness.key(plain(Key::ArrowRight));
    assert_eq!(focused_name(&harness), "Pad 2, X, Click 2");
    assert_eq!(harness.app.beats.chosen(), 1);
    // Away from the pads, the cursor waits on the pad chosen last.
    focus(&mut harness, "Velocity");
    harness.key(plain(Key::A));
    focus_the_pads(&mut harness);
    assert_eq!(focused_name(&harness), "Pad 5, A, Click 5");
}

#[test]
fn the_letters_play_from_any_control_and_only_while_their_switch_is_on() {
    let mut harness = shown_with(clicks());
    assert!(
        stops(&harness).contains(&"Letter keys play pads".to_owned()),
        "the switch is in the view"
    );
    focus(&mut harness, "Open bank");
    harness.run(vec![plain(Key::Z)]);
    assert_eq!(harness.app.beats.onsets(10), 1);
    harness.run(vec![press(Key::Z, egui::Modifiers::SHIFT)]);
    assert_eq!(harness.app.beats.onsets(10), 0, "a chord is not a letter");
    harness.click("Letter keys play pads");
    harness.run(vec![plain(Key::Z), plain(Key::Num1)]);
    assert_eq!(harness.app.beats.onsets(10), 0);
    focus_the_pads(&mut harness);
    harness.run(vec![plain(Key::Enter)]);
    assert_eq!(harness.app.beats.onsets(10), 1, "Enter is not a letter");

    harness.app.select_view(View::Mixer);
    harness.run(vec![]);
    harness.app.select_view(View::Pads);
    harness.run(vec![]);
    let switch = harness.node("Letter keys play pads").1;
    assert_eq!(
        switch.toggled(),
        Some(accesskit::Toggled::False),
        "kept for the visit"
    );
    assert!(
        harness.app.keyboard.letters_play(),
        "the Keyboard's switch is its own"
    );
}

#[test]
fn the_first_stop_of_the_view_is_the_letters_switch() {
    let mut harness = shown_with(clicks());
    focus(&mut harness, "Play page");
    harness.run(vec![press(Key::Tab, egui::Modifiers::SHIFT)]);
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(focused_name(&harness), "Letter keys play pads");
    harness.run(vec![press(Key::Tab, egui::Modifiers::SHIFT)]);
    harness.run(vec![]);
    harness.run(vec![]);
    let region = crate::regions::region_of(&harness.context, harness.focused().unwrap());
    assert_ne!(region, Some(crate::regions::Region::Editor));
}

#[test]
fn a_letter_typed_into_a_field_is_the_fields() {
    let mut harness = shown_with(clicks());
    focus(&mut harness, "Bank name");
    harness.run(vec![plain(Key::Z), egui::Event::Text("z".into())]);
    assert_eq!(harness.app.beats.onsets(10), 0);
    assert!(harness.app.beats.kit().name.contains('z'));
}

#[test]
fn every_typed_field_reached_by_tab_is_in_sight_and_takes_the_digit_typed_next() {
    let filter = Some(DrumFilter::default());
    let mut kit = clicks();
    let pad = kit.pads[0].as_mut().unwrap();
    pad.voice.filter = filter;
    pad.gate_seconds = Some(0.5);
    kit.buses[2].filter = filter;
    for (page, expected) in [
        ("Play page", &["Velocity, value", "Bank gain, value"][..]),
        (
            "Edit pad page",
            &[
                "Pad 1, trim start, value",
                "Pad 1, release, value",
                "Pad 1, filter cutoff, value",
                "Pad 1 effect, wet mix, value",
            ],
        ),
        (
            "Output page",
            &["Pad 1, send to bus 3, value", "Bus 3, filter cutoff, value"],
        ),
    ] {
        let mut harness = shown_with(kit.clone());
        harness.click(page);
        focus(&mut harness, "Silence all");
        let mut fields = std::collections::BTreeSet::new();
        for _ in 0..90 {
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
            assert!(
                !harness.app.beats.is_sounding(),
                "a digit typed into {name} struck a pad"
            );
            for _ in 0..30 {
                harness.run(vec![]);
            }
            let field = harness
                .context
                .read_response(harness.focused().unwrap())
                .unwrap();
            assert!(
                field.interact_rect.height() >= field.rect.height() - 1.0,
                "{name} is out of sight: {:?} of {:?}",
                field.interact_rect,
                field.rect
            );
            fields.insert(name);
        }
        for name in expected {
            assert!(fields.contains(*name), "{name} is not among {fields:?}");
        }
    }
}

#[test]
fn a_page_button_says_it_is_shown_and_keeps_the_focus() {
    let mut harness = shown();
    for shown in PAGES {
        press_the_button(&mut harness, shown);
        harness.run(vec![]);
        assert_eq!(focused_name(&harness), shown);
        for page in PAGES {
            assert_eq!(
                harness.node(page).1.toggled(),
                Some(if page == shown {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                }),
                "{page} while {shown}"
            );
        }
    }
}

fn number(harness: &Harness, name: &str) -> f64 {
    harness.node(name).1.numeric_value().unwrap()
}

#[test]
fn a_trim_point_says_its_time_and_a_start_past_the_end_takes_the_end_with_it() {
    let mut kit = clicks();
    kit.pads[0].as_mut().unwrap().voice.samples = vec![0.5; 24_000].into();
    let mut harness = shown_with(kit);
    harness.click("Edit pad page");
    harness.run(vec![]);
    focus(&mut harness, "Pad 1, trim end");
    let end = harness.node("Pad 1, trim end").1;
    assert_eq!(end.value(), Some("24,000 frames, 0.5 seconds"));
    assert_eq!(end.description(), Some("In frames, 48,000 to a second."));
    harness.key(plain(Key::ArrowDown));
    assert_eq!(number(&harness, "Pad 1, trim end"), 23_952.0);
    focus(&mut harness, "Pad 1, trim start");
    harness.key(plain(Key::End));
    assert_eq!(number(&harness, "Pad 1, trim start"), 23_999.0);
    assert_eq!(number(&harness, "Pad 1, trim end"), 24_000.0);
    focus(&mut harness, "Pad 1, trim end");
    harness.key(plain(Key::Home));
    assert_eq!(
        number(&harness, "Pad 1, trim end"),
        24_000.0,
        "never at or before the start"
    );
    assert_eq!(
        harness.app.beats.kit().pads[0]
            .as_ref()
            .unwrap()
            .voice
            .playback_range(),
        23_999..24_000
    );
}

#[test]
fn a_logarithmic_control_steps_by_a_twentieth_of_its_way_and_reaches_zero() {
    let mut kit = clicks();
    let pad = kit.pads[0].as_mut().unwrap();
    pad.voice.filter = Some(DrumFilter {
        cutoff_hz: 1_000.0,
        ..DrumFilter::default()
    });
    pad.voice.envelope.attack_seconds = 0.0;
    let mut harness = shown_with(kit);
    harness.click("Edit pad page");
    harness.run(vec![]);
    focus(&mut harness, "Pad 1, filter cutoff");
    harness.key(plain(Key::ArrowUp));
    assert_eq!(number(&harness, "Pad 1, filter cutoff"), 1_775.0);
    harness.key(plain(Key::ArrowDown));
    assert_eq!(number(&harness, "Pad 1, filter cutoff"), 1_000.0);
    let mut before = 1_000.0;
    for _ in 0..20 {
        harness.key(plain(Key::ArrowDown));
        let cutoff = number(&harness, "Pad 1, filter cutoff");
        assert!(cutoff < before || cutoff == 1.0, "stuck at {cutoff}");
        before = cutoff;
    }
    assert_eq!(before, 1.0);
    harness.key(plain(Key::End));
    assert_eq!(
        harness.node("Pad 1, filter cutoff").1.value(),
        Some("96000 hertz")
    );
    focus(&mut harness, "Pad 1, attack");
    harness.key(plain(Key::ArrowUp));
    assert_eq!(
        harness.node("Pad 1, attack").1.value(),
        Some("0.002 seconds")
    );
    harness.key(plain(Key::PageDown));
    assert_eq!(harness.node("Pad 1, attack").1.value(), Some("0 seconds"));
}

#[test]
fn a_controls_value_says_its_unit() {
    let mut harness = shown_with(clicks());
    harness.click("Edit pad page");
    harness.run(vec![]);
    for (name, value) in [
        ("Pad 1, tuning", "0 semitones"),
        ("Pad 1, sustain", "100 percent"),
        ("Pad 1, release", "0 seconds"),
    ] {
        if name.ends_with("release") {
            harness.click("Pad 1, timed gate");
            harness.run(vec![]);
        }
        assert_eq!(harness.node(name).1.value(), Some(value), "{name}");
    }
    harness.click("Output page");
    harness.run(vec![]);
    for (name, value) in [
        ("Pad 1, send to bus 1", "0 percent"),
        ("Bank gain", "80 percent"),
    ] {
        assert_eq!(harness.node(name).1.value(), Some(value), "{name}");
    }
}

#[test]
fn another_pad_chosen_under_a_control_leaves_the_focus_on_it() {
    let mut harness = shown_with(clicks());
    harness.click("Edit pad page");
    harness.run(vec![]);
    focus(&mut harness, "Pad 1, tuning");
    harness.key(plain(Key::A));
    assert_eq!(focused_name(&harness), "Pad 5, tuning");
    // Not while its value is being stepped, or it would go on stepping another pad's.
    harness.run_holding(vec![plain(Key::ArrowUp)]);
    harness.run_holding(vec![plain(Key::Z)]);
    assert_eq!(harness.app.beats.chosen(), 4);
}

#[test]
fn each_command_says_what_it_did_and_keeps_the_focus() {
    let mut kit = clicks();
    let pad = kit.pads[0].as_mut().unwrap();
    pad.voice.name = "Snare".to_owned();
    pad.voice.samples = vec![0.5; 24_000].into();
    pad.voice.playback_end_frame = Some(12_000);
    let mut harness = shown_with(kit);
    harness.click("Edit pad page");
    harness.app.beats.choose_effect(EffectType::Bitcrush);
    harness.run(vec![]);
    for (button, said) in [
        ("Undo sample edit", "No sample edit to undo."),
        ("Crop to trim", "Pad 1, Snare, cropped to 0.25 seconds."),
        ("Undo sample edit", "Undid the crop of pad 1, Snare."),
        ("Crop to trim", "Pad 1, Snare, cropped to 0.25 seconds."),
        (
            "Crop to trim",
            "Pad 1, Snare, is not trimmed, so there is nothing to crop.",
        ),
        ("Normalize", "Pad 1, Snare, normalized."),
        ("Normalize", "Pad 1, Snare, is already normalized."),
        ("Clear pad", "Pad 1, Snare, cleared."),
        ("Clear pad", "Pad 1 is already empty."),
        ("Crop to trim", "Pad 1 is empty. Load a WAV or AIFF first."),
        ("Normalize", "Pad 1 is empty. Load a WAV or AIFF first."),
        (
            "Apply effect to sample",
            "Pad 1 is empty. Load a WAV or AIFF first.",
        ),
        ("Save WAV", "Pad 1 is empty. Load a WAV or AIFF first."),
        ("Undo sample edit", "Undid the clearing of pad 1, Snare."),
    ] {
        assert_eq!(press_the_button(&mut harness, button), [said], "{button}");
        assert_eq!(harness.app.status, said, "said and shown");
        harness.run(vec![]);
        assert_eq!(focused_name(&harness), button);
    }
    harness.app.beats.kit().pads[0]
        .as_mut()
        .unwrap()
        .voice
        .samples = vec![0.0; 10].into();
    harness.run(vec![]);
    assert_eq!(
        press_the_button(&mut harness, "Normalize"),
        ["Pad 1, Snare, is silent, so there is nothing to normalize."]
    );
    assert_eq!(
        press_the_button(&mut harness, "Silence all"),
        ["All pads silenced."]
    );
    harness.click("Output page");
    harness.run(vec![]);
    for (switch, said) in [
        ("Pad 1, mute", "Pad 1, Snare, muted."),
        ("Pad 1, mute", "Pad 1, Snare, unmuted."),
        ("Bus 2, mute", "Bus 2 muted."),
    ] {
        assert_eq!(press_the_button(&mut harness, switch), [said]);
    }
}

#[test]
fn an_effect_says_what_it_was_applied_to_or_that_it_changes_nothing() {
    let mut harness = shown();
    harness.click("Edit pad page");
    harness.app.beats.choose_effect(EffectType::Bitcrush);
    let name = harness.app.beats.kit().pads[0]
        .as_ref()
        .unwrap()
        .voice
        .name
        .clone();
    harness.run(vec![]);
    focus(&mut harness, "Pad 1 effect, wet mix");
    harness.key(plain(Key::End));
    assert_eq!(
        press_the_button(&mut harness, "Apply effect to sample"),
        [format!("Bitcrush applied to pad 1, {name}.")]
    );
    assert_eq!(
        press_the_button(&mut harness, "Undo sample edit"),
        [format!("Undid the effect on pad 1, {name}.")]
    );
    focus(&mut harness, "Pad 1 effect, wet mix");
    harness.key(plain(Key::Home));
    assert_eq!(
        press_the_button(&mut harness, "Apply effect to sample"),
        [format!(
            "Bitcrush as it is set changes nothing on pad 1, {name}."
        )]
    );
}

#[test]
fn an_undo_after_a_clear_gives_the_pad_back_whole_and_keeps_another_pads_change() {
    let mut kit = clicks();
    let pad = kit.pads[4].as_mut().unwrap();
    pad.muted = true;
    pad.pan = -0.5;
    pad.choke_group = 2;
    pad.bus_sends = [0.1, 0.2, 0.3];
    pad.voice.gain = 0.25;
    pad.voice.filter = Some(DrumFilter::default());
    let before = kit.pads[4].clone();
    let mut harness = shown_with(kit);
    harness.click("Edit pad page");
    focus_the_pads(&mut harness);
    harness.key(plain(Key::ArrowUp));
    press_the_button(&mut harness, "Clear pad");
    assert!(harness.app.beats.kit().pads[4].is_none());
    // Another pad is changed before the undo.
    focus_the_pads(&mut harness);
    harness.key(plain(Key::ArrowRight));
    focus(&mut harness, "Pad 6, gain");
    harness.key(plain(Key::Home));
    assert_eq!(
        press_the_button(&mut harness, "Undo sample edit"),
        ["Undid the clearing of pad 5, Click 5."]
    );
    assert_eq!(harness.app.beats.kit().pads[4], before);
    let other = harness.app.beats.kit().pads[5].as_ref().unwrap();
    assert_eq!(other.voice.gain, 0.0, "the other pad keeps its change");
    assert_eq!(
        harness.app.beats.chosen(),
        4,
        "the pad it gave back is chosen"
    );
    assert_eq!(
        press_the_button(&mut harness, "Undo sample edit"),
        ["No sample edit to undo."]
    );
}

/// A tenth of a second of sound in a file.
fn a_sound_file(directory: &Path) -> PathBuf {
    let path = directory.join("clap.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for _ in 0..4_800 {
        writer.write_sample(9_000_i16).unwrap();
    }
    writer.finalize().unwrap();
    path
}

#[test]
fn an_undo_after_a_load_gives_the_pad_back_whole_or_empties_it_again() {
    let directory = tempfile::tempdir().unwrap();
    let sound = a_sound_file(directory.path());
    let mut kit = clicks();
    let pad = kit.pads[0].as_mut().unwrap();
    pad.pan = 0.5;
    pad.voice.tuning_semitones = 3.0;
    kit.pads[1] = None;
    let before = kit.pads.clone();
    let mut harness = shown_with(kit);
    harness.click("Edit pad page");
    harness.run(vec![]);
    harness.dialogs.answer(Answer::Nothing);
    assert_eq!(
        press_the_button(&mut harness, "Load WAV/AIFF"),
        ["Nothing loaded."]
    );
    harness.dialogs.answer(Answer::Paths(vec![sound.clone()]));
    assert_eq!(
        press_the_button(&mut harness, "Load WAV/AIFF"),
        ["Pad 1, clap, loaded, mono, 0.1 seconds."]
    );
    assert_eq!(
        press_the_button(&mut harness, "Undo sample edit"),
        ["Undid the loading over pad 1, Click 1."]
    );
    assert_eq!(harness.app.beats.kit().pads, before);

    focus_the_pads(&mut harness);
    harness.key(plain(Key::ArrowRight));
    harness.dialogs.answer(Answer::Paths(vec![sound]));
    press_the_button(&mut harness, "Load WAV/AIFF");
    assert_eq!(
        press_the_button(&mut harness, "Undo sample edit"),
        ["Undid the loading into pad 2. It is empty again."]
    );
    assert_eq!(harness.app.beats.kit().pads, before);
    let unreadable = directory.path().join("clap.txt");
    std::fs::write(&unreadable, "no sound").unwrap();
    harness.dialogs.answer(Answer::Paths(vec![unreadable]));
    let said = press_the_button(&mut harness, "Load WAV/AIFF").join(" ");
    assert!(
        said.starts_with("Could not load a sound into pad 2: "),
        "{said}"
    );
}

#[test]
fn an_undo_of_a_crop_keeps_a_gain_changed_since() {
    let mut kit = clicks();
    let voice = &mut kit.pads[0].as_mut().unwrap().voice;
    voice.samples = vec![0.5; 4_800].into();
    voice.playback_start_frame = 2_400;
    let mut harness = shown_with(kit);
    harness.click("Edit pad page");
    harness.run(vec![]);
    press_the_button(&mut harness, "Crop to trim");
    focus(&mut harness, "Pad 1, gain");
    harness.key(plain(Key::Home));
    press_the_button(&mut harness, "Undo sample edit");
    let voice = &harness.app.beats.kit().pads[0].as_ref().unwrap().voice;
    assert_eq!(voice.samples.len(), 4_800);
    assert_eq!(voice.playback_range(), 2_400..4_800);
    assert_eq!(voice.gain, 0.0);
}

#[test]
fn escape_silences_from_any_control_and_leaves_the_focus_there() {
    let mut harness = shown_with(clicks());
    focus(&mut harness, "Open bank");
    harness.run(vec![plain(Key::Escape)]);
    assert!(harness.announcements().is_empty(), "nothing had sounded");
    harness.run_holding(vec![plain(Key::Z)]);
    harness.run(vec![plain(Key::Escape)]);
    assert_eq!(harness.announcements(), ["All pads silenced."]);
    harness.run(vec![]);
    assert_eq!(focused_name(&harness), "Open bank");
    assert_eq!(harness.app.beats.onsets(10), 0);
}

#[test]
fn the_auto_beats_rate_is_one_list() {
    let mut harness = shown_with(clicks());
    focus(&mut harness, "Auto beat rate");
    let list = harness.node("Auto beat rate").1;
    assert_eq!(list.role(), accesskit::Role::ComboBox);
    harness.click("Auto beat rate");
    harness.run(vec![]);
    harness.click("1/32");
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(focused_name(&harness), "Auto beat rate");
    harness.click("Repeat held pads");
    harness.run_holding(vec![plain(Key::Z)]);
    assert_eq!(harness.app.beats.onsets(SIXTEENTH + 1), 3);
}

#[test]
fn the_banks_commands_say_what_they_did() {
    let directory = tempfile::tempdir().unwrap();
    let bank = directory.path().join("drums.evilkit");
    let mut harness = shown();
    harness.dialogs.answer(Answer::Nothing);
    assert_eq!(press_the_button(&mut harness, "Save bank"), ["Not saved."]);
    harness.dialogs.answer(Answer::Nothing);
    assert_eq!(
        press_the_button(&mut harness, "Open bank"),
        ["Nothing opened."]
    );
    harness.dialogs.answer(Answer::Paths(vec![bank.clone()]));
    assert_eq!(
        press_the_button(&mut harness, "Save bank"),
        ["Saved drums.evilkit and linked it to track 1."]
    );
    assert_eq!(
        press_the_button(&mut harness, "New bank"),
        ["New bank, every pad empty. Save bank links it to track 1."]
    );
    assert_eq!(
        press_the_button(&mut harness, "Lab kit"),
        ["Lab kit, 16 pads with a sound. Save bank links it to track 1."]
    );
    harness.dialogs.answer(Answer::Paths(vec![bank]));
    assert_eq!(
        press_the_button(&mut harness, "Open bank"),
        ["Opened drums.evilkit, 16 pads with a sound. Save bank links it to track 1."]
    );
    focus(&mut harness, "Bank gain");
    harness.key(plain(Key::Home));
    harness.dialogs.answer(Answer::No);
    assert_eq!(
        press_the_button(&mut harness, "New bank"),
        ["Kept the unsaved bank."]
    );
}

#[test]
fn save_bank_keeps_its_button_and_says_why_it_cannot_save() {
    let mut harness = shown();
    harness.app.render_job = Some(RenderJob::cancelled_for_test());
    let queued = harness
        .app
        .accept_render(PendingRender::Wav(PathBuf::from("queued.wav")));
    harness.app.queued_render = Some(queued);
    focus(&mut harness, "Save bank");
    assert_eq!(
        press_the_button(&mut harness, "Save bank"),
        ["Wait for render instrument resolution before saving a bank"]
    );
    assert_eq!(focused_name(&harness), "Save bank");
}

#[test]
fn the_native_gates_pads_fixture_answers_as_its_rows_expect() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../coordination/web/probes/fixtures/pads.evil"
    );
    let on_the_fixture = || {
        let mut harness = Harness::new(Project::load(path).unwrap());
        harness.app.select_view(View::Pads);
        harness.run(vec![]);
        harness.run(vec![]);
        harness
    };
    let mut harness = on_the_fixture();
    focus(&mut harness, "Letter keys play pads");
    for name in [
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
        "Velocity",
        "Velocity, value",
        "Bank gain",
        "Bank gain, value",
        "Pad 1, Z, Reactor Kick",
    ] {
        harness.key(plain(Key::Tab));
        assert_eq!(focused_name(&harness), name);
    }
    for (key, name) in [
        (Key::ArrowUp, "Pad 5, A, Low Tom"),
        (Key::ArrowRight, "Pad 6, S, Mid Tom"),
        (Key::End, "Pad 8, F, Clap Trap"),
        (Key::Home, "Pad 5, A, Low Tom"),
        (Key::ArrowDown, "Pad 1, Z, Reactor Kick"),
        (Key::ArrowRight, "Pad 2, X, Lab Snare"),
        (Key::ArrowLeft, "Pad 1, Z, Reactor Kick"),
    ] {
        harness.key(plain(key));
        assert_eq!(focused_name(&harness), name);
    }
    harness.click("Edit pad page");
    harness.run(vec![]);
    focus(&mut harness, "Pad 1, trim end");
    assert_eq!(number(&harness, "Pad 1, trim end"), 19_200.0);
    harness.key(plain(Key::PageDown));
    assert_eq!(number(&harness, "Pad 1, trim end"), 18_720.0);
    for (button, said) in [
        (
            "Crop to trim",
            "Pad 1, Reactor Kick, cropped to 0.39 seconds.",
        ),
        ("Clear pad", "Pad 1, Reactor Kick, cleared."),
        (
            "Undo sample edit",
            "Undid the clearing of pad 1, Reactor Kick.",
        ),
    ] {
        assert_eq!(press_the_button(&mut harness, button), [said]);
    }
    assert_eq!(
        press_the_button(&mut on_the_fixture(), "New bank"),
        ["New bank, every pad empty. Save bank links it to track 1."]
    );
}

#[test]
fn what_is_typed_into_a_field_strikes_no_pad_in_the_frame_that_ends_the_typing() {
    for (page, field) in [
        ("Play page", "Bank name"),
        ("Edit pad page", "Pad 1, tuning, value"),
    ] {
        for ending in [Key::Enter, Key::Escape] {
            for (typed, text) in [(Key::Z, "z"), (Key::Num1, "1")] {
                let mut harness = shown_with(clicks());
                harness.click(page);
                harness
                    .app
                    .toggle_recording(crate::platform::Platform::Desktop);
                let node = harness.node(field).0;
                harness.action(node, Action::Focus, None);
                assert!(harness.context.text_edit_focused(), "{field}");
                harness.run_holding(vec![
                    plain(typed),
                    egui::Event::Text(text.into()),
                    plain(ending),
                ]);
                assert!(!harness.context.text_edit_focused(), "{ending:?} ends it");
                harness.run_holding(vec![]);
                let case = format!("{text} and {ending:?} in {field}");
                assert_eq!(harness.app.beats.onsets(10), 0, "{case}");
                assert_eq!(
                    harness.app.recorder.as_ref().unwrap().pending_events(),
                    0,
                    "{case}, in the take"
                );
                harness.run(vec![release(typed), release(ending)]);
                harness.run(vec![plain(typed)]);
                assert_eq!(harness.app.beats.onsets(10), 1, "{case}, then a letter");
            }
        }
    }
}

#[test]
fn what_is_typed_in_the_frame_a_field_takes_the_focus_strikes_no_pad() {
    let mut harness = shown_with(clicks());
    let node = harness.node("Bank name").0;
    harness.run(vec![
        egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
            action: Action::Focus,
            target_tree: accesskit::TreeId::ROOT,
            target_node: node,
            data: None,
        }),
        plain(Key::Z),
        egui::Event::Text("z".into()),
    ]);
    assert!(harness.context.text_edit_focused());
    assert_eq!(harness.app.beats.onsets(10), 0);
}

/// A value clicked is made a field only as it is next drawn, which may be the frame that ends
/// the typing too.
#[test]
fn a_value_clicked_typed_in_and_left_by_the_next_frame_strikes_no_pad() {
    let mut harness = shown_with(clicks());
    harness.click("Edit pad page");
    harness.run(vec![]);
    harness.click("Pad 1, tuning, value");
    harness.run(vec![
        plain(Key::Num1),
        egui::Event::Text("1".into()),
        plain(Key::Enter),
    ]);
    assert_eq!(
        harness.app.beats.kit().pads[0]
            .as_ref()
            .unwrap()
            .voice
            .tuning_semitones,
        1.0
    );
    assert_eq!(harness.app.beats.onsets(10), 0);
}
