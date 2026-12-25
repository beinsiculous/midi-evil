//! Every control on a shown surface — the Song and Notes views, the toolbar and the side panel —
//! has a name, and every disabled button there says why.

use eframe::egui::accesskit;

use super::test_harness::*;
use super::*;

fn focusable_nodes_without_a_name(harness: &Harness) -> Vec<String> {
    harness
        .nodes()
        .into_iter()
        .filter(|node| {
            node.supports_action(accesskit::Action::Focus)
                || node.role() == accesskit::Role::ScrollBar
        })
        // A slider's value box is named by the slider's caption through a relation.
        .filter(|node| node.label().is_none_or(str::is_empty) && node.labelled_by().is_empty())
        .map(|node| format!("{:?} with value {:?}", node.role(), node.value()))
        .collect()
}

/// Disabled buttons with the description each carries.
fn disabled_buttons(harness: &Harness) -> Vec<(String, Option<String>)> {
    harness
        .nodes()
        .into_iter()
        .filter(|node| node.role() == accesskit::Role::Button && node.is_disabled())
        .map(|node| {
            (
                node.label().unwrap_or_default().to_owned(),
                node.description().map(str::to_owned),
            )
        })
        .collect()
}

fn description(harness: &Harness, label: &str) -> Option<String> {
    harness.node(label).1.description().map(str::to_owned)
}

/// A project with a shared pattern part, so the Song view shows its part inspector.
fn project_with_a_part() -> Project {
    let mut project = project_with(&[&[note_at(60, 0, 480)], &[note_at(64, 0, 480)]]);
    let pattern = project
        .add_pattern(evil_project::Pattern {
            name: "Riff".into(),
            length_ticks: 1_920,
            ..evil_project::Pattern::default()
        })
        .unwrap();
    project
        .add_part(
            0,
            evil_project::Part {
                pattern,
                start_tick: 0,
                length_ticks: 1_920,
            },
        )
        .unwrap();
    project
}

#[test]
fn every_focusable_control_on_the_shown_surfaces_is_named() {
    let mut harness = Harness::new(project_with_a_part());
    harness.app.select_view(View::Song);
    harness.app.roll.select_part(0, Some(0));
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        harness
            .node("Side panel width, dragged with a pointer")
            .1
            .role(),
        accesskit::Role::Splitter
    );
    assert_eq!(
        focusable_nodes_without_a_name(&harness),
        Vec::<String>::new(),
        "Song"
    );
    harness.app.select_view(View::Notes);
    harness.app.roll.select_part(0, None);
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        focusable_nodes_without_a_name(&harness),
        Vec::<String>::new(),
        "Notes"
    );
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![]);
    assert!(harness.node("Velocity").1.numeric_value().is_some());
    assert_eq!(
        focusable_nodes_without_a_name(&harness),
        Vec::<String>::new(),
        "Notes, with the note inspector"
    );
    assert_eq!(
        harness
            .node_of(egui::accesskit_root_id())
            .and_then(|root| root.label().map(str::to_owned)),
        Some(crate::accessibility::WINDOW_TITLE.to_owned())
    );
}

#[test]
fn every_disabled_button_on_the_shown_surfaces_says_why_and_loses_it_when_enabled() {
    let mut harness = Harness::new(project_with_a_part());
    harness.app.select_view(View::Song);
    harness.app.roll.select_part(0, Some(0));
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        description(&harness, "Undo").as_deref(),
        Some("Nothing to undo.")
    );
    assert_eq!(
        description(&harness, "Redo").as_deref(),
        Some("Nothing to redo.")
    );
    harness.click("Record");
    harness.run(vec![]);
    assert!(harness.app.recorder.is_some());
    let disabled = disabled_buttons(&harness);
    for label in [
        "+ Pattern part",
        "Duplicate loop",
        "Duplicate shared",
        "Make unique",
        "Merge to timeline",
        "Delete part",
        "Add a synth track",
        "Add a Maxwell drum-kit track",
        "Track actions",
        "Previous sound",
        "Next sound",
        "Load files…",
    ] {
        assert!(
            disabled
                .iter()
                .any(|(name, reason)| name == label
                    && reason.as_deref() == Some("Not while recording.")),
            "{label} while recording: {disabled:?}"
        );
    }
    harness.click("Stop take");
    harness.run(vec![]);
    for label in [
        "+ Pattern part",
        "Delete part",
        "Track actions",
        "Next sound",
    ] {
        assert_ne!(
            description(&harness, label).as_deref(),
            Some("Not while recording."),
            "{label} once the take stops"
        );
    }
    harness.app.select_view(View::Notes);
    harness.app.roll.select_part(0, None);
    harness.run(vec![]);
    for label in ["Earlier", "Later", "Shorter", "Longer", "Delete"] {
        assert_eq!(
            description(&harness, label).as_deref(),
            Some("Select a note first."),
            "{label} without a cursor"
        );
    }
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![press(egui::Key::ArrowRight, CONTROL)]);
    harness.run(vec![]);
    for label in ["Earlier", "Delete", "Undo"] {
        // An enabled button may still describe itself, by its tooltip; only the refusal must go.
        assert!(
            !matches!(
                description(&harness, label).as_deref(),
                Some("Select a note first." | "Nothing to undo.")
            ),
            "{label} once it can act"
        );
    }
    for track in (0..harness.app.project.tracks.len()).rev() {
        harness.app.project.remove_track(track).unwrap();
    }
    harness.run(vec![]);
    for label in ["SYNTH", "KEYBOARD"] {
        assert_eq!(
            description(&harness, label).as_deref(),
            Some("Add a track first.")
        );
    }
    assert!(
        disabled_buttons(&harness)
            .iter()
            .all(|(_, reason)| reason.as_deref().is_some_and(|reason| !reason.is_empty())),
        "{:?}",
        disabled_buttons(&harness)
    );
}

#[test]
fn alt_arrows_announce_the_sound_a_track_now_has_and_where_it_is_in_the_list() {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
    let named = |harness: &Harness| {
        harness
            .nodes()
            .into_iter()
            .filter_map(|node| node.label().map(str::to_owned))
            .find(|label| label.starts_with("Sound: "))
            .unwrap_or_default()
    };
    let before = named(&harness);
    assert!(
        before.contains(" of ") && before.contains("synth sounds"),
        "{before}"
    );
    harness.run(vec![press(egui::Key::ArrowRight, egui::Modifiers::ALT)]);
    let announced = harness.announcements();
    assert_eq!(announced.len(), 1, "{announced:?}");
    assert!(announced[0].contains(" of ") && announced[0].contains("synth sounds"));
    harness.run(vec![]);
    assert!(
        named(&harness).contains(&announced[0]),
        "the bar says what was announced"
    );
    assert_ne!(named(&harness), before);
}

#[test]
fn every_open_menu_and_window_on_the_shown_surfaces_is_named_too() {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
    harness.app.select_view(View::Song);
    harness.run(vec![]);
    harness.click("Project");
    harness.run(vec![]);
    harness.node("Project menu");
    assert_eq!(
        focusable_nodes_without_a_name(&harness),
        Vec::<String>::new(),
        "the Project menu open"
    );
    harness.run(vec![plain(egui::Key::Escape)]);
    harness.app.sounds.open = true;
    harness.app.show_key_help = true;
    harness.app.recovery.open = true;
    harness.app.show_about = true;
    harness.run(vec![]);
    harness.run(vec![]);
    harness.node("Dr. Maxwell's studio");
    for title in ["Sound library", "Keyboard notes", "Recover rhythm from WAV"] {
        harness.node(&format!(
            "{title}, title bar, dragged with a pointer to move it"
        ));
    }
    assert_eq!(
        focusable_nodes_without_a_name(&harness),
        Vec::<String>::new(),
        "the windows open"
    );
}

/// The names of the combo boxes drawn, failing on any that has none.
fn combo_box_names(harness: &Harness, surface: &str) -> Vec<String> {
    harness
        .nodes()
        .into_iter()
        .filter(|node| node.role() == accesskit::Role::ComboBox)
        .map(|node| {
            node.label()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| panic!("{surface}: no name on {:?}", node.value()))
                .to_owned()
        })
        .collect()
}

fn assert_combo_boxes(harness: &Harness, surface: &str, expected: &[&str]) {
    let names = combo_box_names(harness, surface);
    for name in expected {
        assert!(
            names.iter().any(|drawn| drawn == name),
            "{surface}: {name:?} is not among {names:?}"
        );
    }
}

fn settle(harness: &mut Harness) {
    harness.run(vec![]);
    harness.run(vec![]);
}

#[test]
fn every_combo_box_of_the_mixer_and_its_effects_is_named() {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
    harness.app.project.send_buses[0].effect =
        Some(crate::effect_ui::EffectType::Delay.default_effect());
    harness.app.select_view(View::Mixer);
    settle(&mut harness);
    assert_combo_boxes(
        &harness,
        "Mixer",
        &[
            "Sample rate",
            "Add insert",
            "Send A effect",
            "Send B effect",
            "Send A, Delay, mode",
        ],
    );
    harness.click("Add insert");
    harness.run(vec![]);
    assert_eq!(
        harness.node("Insert effects").1.role(),
        accesskit::Role::Menu
    );
}

#[test]
fn every_combo_box_of_the_pads_pages_is_named() {
    let mut project = project_with(&[&[note_at(60, 0, 480)]]);
    let instrument = project
        .add_instrument(Instrument::drum_kit("Drums", "maxwell"))
        .unwrap();
    project.tracks[0].instrument = instrument;
    let mut harness = Harness::new(project);
    harness.app.select_view(View::Pads);
    settle(&mut harness);
    harness.click("Edit pad page");
    settle(&mut harness);
    harness.click("Pad 1, filter");
    settle(&mut harness);
    assert_combo_boxes(
        &harness,
        "Pads, EDIT PAD",
        &[
            "Pad 1, direction",
            "Pad 1, choke group",
            "Pad 1, filter mode",
            "Pad 1, filter slope",
            "Sample effect",
        ],
    );
}

#[test]
fn every_combo_box_of_the_patch_labs_pages_is_named() {
    use patch_lab::PatchPage;

    let directory = tempfile::tempdir().unwrap();
    let recording = directory.path().join("sample.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&recording, spec).unwrap();
    for frame in 0..4_800_i16 {
        writer.write_sample(frame).unwrap();
    }
    writer.finalize().unwrap();

    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
    harness.app.select_view(View::Synth);
    settle(&mut harness);
    let patch = &mut harness.app.patch_lab.as_mut().unwrap().patch;
    patch.oscillators[0].sample = Some(evil_synth::SampleOscillator::read(&recording).unwrap());
    patch.oscillators[0].waveform = evil_synth::Waveform::Sample;
    patch.filter.get_or_insert_default();
    while patch.lfo_count() < 2 {
        patch.add_lfo();
    }
    patch.lfo_mut(0).unwrap().destination = evil_synth::LfoDestination::LfoRate;

    for (page, headers, expected) in [
        (
            PatchPage::Voice,
            &[][..],
            &[
                "Voice mode",
                "Osc A/B mode",
                "Osc A waveform",
                "Filter mode",
            ][..],
        ),
        (PatchPage::Samples, &[], &["Osc A sample direction"]),
        (
            PatchPage::Modulation,
            &["LFO 1, hidden", "LFO 2, hidden"],
            &[
                "LFO 1, destination",
                "LFO 1, waveform",
                "LFO 1, phase sync",
                "LFO 1, target LFO",
                "LFO 2, destination",
            ],
        ),
        (
            PatchPage::Performance,
            &["Add route"],
            &["Route 1, source", "Route 1, destination"],
        ),
        (PatchPage::Effects, &[], &[]),
    ] {
        harness.app.patch_lab.as_mut().unwrap().page = page;
        settle(&mut harness);
        for header in headers {
            harness.click(header);
            settle(&mut harness);
        }
        assert_combo_boxes(&harness, &format!("Patch Lab, {expected:?}"), expected);
    }
}
