//! The browser's build through whole frames of the application, run natively: it binds no chord
//! a browser keeps and names none, its unavailable controls stay reachable and say why, a field
//! whose edit ended keeps its place without an open edit, and Play renders only what the page
//! can bear and says when the sound is not heard.

use super::front_end_tests::*;
use super::test_harness::*;
use super::*;

#[test]
fn in_the_browser_a_chord_with_an_extra_modifier_does_nothing() {
    let mut harness = browser(three_notes());
    focus_roll_in_the_browser(&mut harness);
    let control_shift = egui::Modifiers {
        shift: true,
        ..CONTROL
    };
    let control_alt = egui::Modifiers {
        alt: true,
        ..CONTROL
    };
    for (key, modifiers) in [
        (egui::Key::S, control_shift),
        (egui::Key::O, control_alt),
        (egui::Key::N, control_shift),
        (egui::Key::Space, egui::Modifiers::SHIFT),
    ] {
        let frame = spoken(&mut harness, vec![press(key, modifiers)]);
        assert_eq!(frame.happened.outcome, None, "{key:?} with {modifiers:?}");
        assert!(harness.dialogs.take_asked().is_empty());
        assert!(!harness.transport_started_then_stopped());
    }
}

#[test]
fn the_browser_build_shows_and_says_no_chord_a_browser_keeps() {
    const KEPT_BY_A_BROWSER: [&str; 10] = [
        "F6",
        "Alt+Left",
        "Alt+Right",
        "Ctrl+N",
        "Ctrl+O",
        "Control+N",
        "Control+O",
        "Alt and Left",
        "Control and N",
        "Control and O",
    ];
    let mut harness = browser(three_notes());
    focus_roll_in_the_browser(&mut harness);
    let mut said = everything_said(&mut harness);
    harness.click("Project");
    said.push_str(&everything_said(&mut harness));
    harness.app.show_key_help = true;
    harness.app.select_view(View::Song);
    said.push_str(&everything_said(&mut harness));
    said.push_str(&everything_said(&mut harness));
    assert!(said.contains("Keyboard notes"), "the window was open");
    assert!(said.contains("Open…"), "the menu was open");
    for chord in KEPT_BY_A_BROWSER {
        assert!(!said.contains(chord), "{chord:?} is shown or said");
    }
    assert!(said.contains("Alt+Page Down"), "the region chord is named");
}

#[test]
fn the_browser_build_binds_no_chord_a_browser_keeps_and_moves_regions_on_alt_page_down() {
    let mut harness = browser(three_notes());
    focus_roll_in_the_browser(&mut harness);
    spoken(&mut harness, vec![plain(egui::Key::ArrowRight)]);
    let project = harness.app.project.clone();
    let alt = egui::Modifiers::ALT;
    for (key, modifiers) in [
        (egui::Key::N, CONTROL),
        (egui::Key::O, CONTROL),
        (egui::Key::ArrowLeft, alt),
        (egui::Key::ArrowRight, alt),
        (egui::Key::F6, egui::Modifiers::NONE),
    ] {
        let frame = spoken(&mut harness, vec![press(key, modifiers)]);
        assert_eq!(frame.announcement, None, "{key:?} said something");
        assert!(harness.roll_focused(), "{key:?} moved focus");
        assert_eq!(harness.app.project, project, "{key:?} changed the project");
        assert!(harness.dialogs.take_asked().is_empty());
        assert!(
            !frame.keys.holds(key, modifiers),
            "{key:?} is the browser's"
        );
    }
    spoken(&mut harness, vec![press(egui::Key::PageDown, alt)]);
    assert!(!harness.roll_focused(), "Alt+Page Down leaves the roll");
    spoken(&mut harness, vec![press(egui::Key::PageUp, alt)]);
    assert!(harness.roll_focused(), "Alt+Page Up comes back");
}

#[test]
fn in_the_browser_play_is_a_stop_that_plays_and_undo_says_why_it_does_nothing() {
    let mut harness = browser(three_notes());
    let mut reached = Vec::new();
    for _ in 0..12 {
        let frame = spoken(&mut harness, vec![plain(egui::Key::Tab)]);
        if let Some(control) = frame.focused {
            reached.push((control.name.clone(), frame.current.clone()));
        }
    }
    let play = reached
        .iter()
        .find(|(name, _)| name == "PLAY")
        .expect("Play is a Tab stop");
    assert!(!play.1.contains("unavailable"), "{}", play.1);
    spoken_click(&mut harness, "PLAY");
    assert!(harness.transport_started_then_stopped(), "the click plays");
    spoken(&mut harness, vec![plain(egui::Key::Escape)]);
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    assert!(harness.transport_started_then_stopped(), "Space plays");
    let project = harness.app.project.clone();
    let undo = spoken_click(&mut harness, "Undo");
    assert_eq!(undo.happened.outcome.as_deref(), Some("Nothing to undo."));
    assert_eq!(harness.app.project, project);
}

#[test]
fn in_the_browser_play_answers_a_second_finger() {
    use crate::fingers::{FingerPhase, feed};
    let mut harness = browser(three_notes());
    harness.run(vec![]);
    let bounds = harness.node("PLAY").1.bounds().unwrap();
    let play = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    let fingers = feed(&harness.context);
    fingers.finger(1, FingerPhase::Pressed, egui::pos2(600.0, 500.0));
    fingers.finger(2, FingerPhase::Pressed, play);
    fingers.finger(2, FingerPhase::Lifted, play);
    harness.run(vec![]);
    assert!(harness.transport_started_then_stopped());
}

#[test]
fn in_the_browser_b_moves_where_playback_starts() {
    let mut harness = browser(three_notes());
    harness.app.select_view(View::Song);
    harness.run(vec![]);
    for _ in 0..3 {
        if harness.focused() == harness.app.song.widget_id {
            break;
        }
        harness.run(vec![press(egui::Key::PageDown, egui::Modifiers::ALT)]);
    }
    assert_eq!(
        harness.focused(),
        harness.app.song.widget_id,
        "the arranger"
    );
    let pattern = harness
        .app
        .project
        .add_pattern(evil_project::Pattern::default())
        .unwrap();
    harness.app.project.tracks[0]
        .parts
        .push(evil_project::Part {
            pattern,
            start_tick: 2 * 1_920,
            length_ticks: 1_920,
        });
    spoken(&mut harness, vec![plain(egui::Key::ArrowRight)]);
    let frame = spoken(&mut harness, vec![plain(egui::Key::B)]);
    assert_eq!(
        frame.happened.outcome.as_deref(),
        Some("Playback starts at bar 3.")
    );
    assert_eq!(harness.app.transport.start_tick, 2 * 1_920);
}

#[test]
fn in_the_browser_record_is_reached_available_and_starts_a_take() {
    let mut harness = browser(three_notes());
    harness.play_on_a_scripted_output();
    let mut record = None;
    for _ in 0..12 {
        let frame = spoken(&mut harness, vec![plain(egui::Key::Tab)]);
        if frame
            .focused
            .as_ref()
            .is_some_and(|control| control.name == "Record")
        {
            record = Some(frame.current);
            break;
        }
    }
    let record = record.expect("Record is a Tab stop");
    assert!(!record.contains("unavailable"), "{record}");
    let pressed = spoken(&mut harness, vec![plain(egui::Key::Enter)]);
    assert_eq!(
        pressed.happened.outcome.as_deref(),
        Some("Rendering; the take begins when the song does.")
    );
    assert!(harness.app.recorder.is_some());
    let said = frames_until_rendered(&mut harness);
    assert_eq!(
        said,
        ["Recording the unique timeline with the independent recording clock."]
    );
    assert!(harness.app.recorder.is_some());
    harness.app.stop_preview();
}

/// Frames until the render a key or a click started has finished, and every announcement they
/// made.
pub(super) fn frames_until_rendered(harness: &mut Harness) -> Vec<String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut said = Vec::new();
    while harness.app.render_job.is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "the render never finished"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        said.extend(spoken(harness, vec![]).announcement);
    }
    said.extend(spoken(harness, vec![]).announcement);
    said
}

/// A project of `tracks` tracks of one-beat notes at 120 beats a minute, `beats` long: each
/// track is a track-minute for every 120 beats.
pub(super) fn lines(tracks: usize, beats: u64) -> Project {
    let notes: Vec<_> = (0..beats)
        .map(|beat| note_at(60, beat * 480, 480))
        .collect();
    let mut project = project_with(&vec![notes.as_slice(); tracks]);
    project.sample_rate = 48_000;
    project
}

/// Eight tracks of seven minutes: a little more than the browser's worker is estimated to hold.
pub(super) fn over_the_limit() -> Project {
    lines(8, 7 * 120)
}

#[test]
fn in_the_browser_a_preview_over_the_limit_is_refused_aloud_and_nothing_renders() {
    let mut harness = browser(over_the_limit());
    let output = harness.play_on_a_scripted_output();
    let frame = spoken(&mut harness, vec![plain(egui::Key::Space)]);
    assert_eq!(
        frame.happened.outcome.as_deref(),
        Some("Too much to play in the browser build yet.")
    );
    assert!(harness.app.render_job.is_none() && harness.app.preview.is_none());
    assert_eq!(output.plays(), 0);
    harness.app.transport.repeat = true;
    harness.app.transport.set_bars(1, 3, 1_920);
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    frames_until_rendered(&mut harness);
    assert_eq!(output.plays(), 1, "its first bars play");
    harness.app.stop_preview();

    // The limit itself plays: Space begins its render, through workers a test plays the page's
    // part for, so nothing of it is rendered here.
    let at_the_limit = lines(8, 6 * 120);
    let (mut harness, workers, _output) = super::render_elsewhere_tests::elsewhere(at_the_limit);
    let frame = spoken(&mut harness, vec![plain(egui::Key::Space)]);
    assert_eq!(
        frame.happened.outcome.as_deref(),
        Some("Rendering in the background…")
    );
    assert_eq!(workers.count(), 1, "the limit itself plays");
    let request = workers.worker(0).borrow().request.clone();
    assert_eq!(
        Project::from_json(&request.project_text).unwrap(),
        harness.app.project
    );
    harness.app.stop_preview();
}

#[test]
fn on_the_desktop_no_preview_is_too_much() {
    let mut harness = Harness::new(over_the_limit());
    harness.play_on_a_scripted_output();
    harness.focus_roll();
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    assert!(harness.transport_started_then_stopped());
}

#[test]
fn in_the_browser_a_preview_whose_device_never_runs_is_stopped_after_three_seconds_and_says_so() {
    let mut harness = browser(three_notes());
    let output = harness.play_on_a_scripted_output();
    output.set_device_running(false);
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    frames_until_rendered(&mut harness);
    assert!(harness.app.preview.is_some(), "{}", harness.app.status);
    let mut said = Vec::new();
    let started = harness.time;
    while harness.app.preview.is_some() {
        assert!(
            harness.time - started < 3.5,
            "still playing after three seconds"
        );
        said.extend(spoken(&mut harness, vec![]).announcement);
    }
    // The clock is a sum of tenths, which is not exact: half a frame short of the last one.
    assert!(harness.time - started >= 2.85, "stopped too soon");
    assert_eq!(
        said,
        ["The browser is not playing the sound; press Play again."]
    );
    assert!(harness.app.render_job.is_none());
    output.set_device_running(true);
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    frames_until_rendered(&mut harness);
    assert_eq!(output.plays(), 2, "the next Play plays");
    for _ in 0..40 {
        spoken(&mut harness, vec![]);
    }
    assert!(
        harness.app.preview.is_some(),
        "a running device keeps playing"
    );
}

#[test]
fn a_preview_whose_device_stops_in_its_middle_is_stopped_three_seconds_later() {
    let mut harness = browser(three_notes());
    let output = harness.play_on_a_scripted_output();
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    frames_until_rendered(&mut harness);
    for _ in 0..20 {
        spoken(&mut harness, vec![]);
    }
    assert!(harness.app.preview.is_some());
    output.set_device_running(false);
    for _ in 0..25 {
        spoken(&mut harness, vec![]);
    }
    assert!(
        harness.app.preview.is_some(),
        "stopped before three seconds"
    );
    output.set_device_running(true);
    for _ in 0..25 {
        spoken(&mut harness, vec![]);
    }
    assert!(
        harness.app.preview.is_some(),
        "a device running again restarts the count"
    );
    output.set_device_running(false);
    let mut said = Vec::new();
    for _ in 0..35 {
        said.extend(spoken(&mut harness, vec![]).announcement);
    }
    assert!(harness.app.preview.is_none());
    assert_eq!(
        said,
        ["The browser is not playing the sound; press Play again."]
    );
}

#[test]
fn a_device_that_cannot_be_opened_is_reported_and_nothing_plays_on_either_build() {
    for in_the_browser in [false, true] {
        let mut harness = if in_the_browser {
            browser(three_notes())
        } else {
            Harness::new(three_notes())
        };
        let output = harness.play_on_a_scripted_output();
        output.refuse_with(Some("no audio device"));
        if !in_the_browser {
            harness.focus_roll();
        }
        spoken(&mut harness, vec![plain(egui::Key::Space)]);
        let said = frames_until_rendered(&mut harness);
        assert_eq!(
            said,
            ["Could not start audio preview: no audio device"],
            "browser {in_the_browser}"
        );
        assert!(harness.app.preview.is_none() && harness.app.render_job.is_none());
        assert!(!harness.transport_started_then_stopped());
    }
}

#[test]
fn in_the_browser_a_sound_named_by_a_path_is_reported_and_the_transport_stops() {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Track 1", "patches/lead.json");
    let mut harness = browser(project);
    let output = harness.play_on_a_scripted_output();
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    let said = frames_until_rendered(&mut harness);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Could not render audio: "), "{said:?}");
    assert_eq!(output.plays(), 0);
    assert!(!harness.transport_started_then_stopped());
}

/// A project whose first track plays the patch file `patch` and whose second plays the kit file
/// `kit`, both named relative to the project, as a saved project names them.
fn naming_a_patch_and_a_kit(patch: &str, kit: &str) -> Project {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Track 1", patch);
    let drums = project
        .add_instrument(Instrument::drum_kit("Drums", kit))
        .unwrap();
    project
        .add_track(Track {
            name: "Drums".to_owned(),
            instrument: drums,
            notes: vec![note_at(evil_project::DEFAULT_DRUM_BASE_NOTE, 0, 480)],
            ..Track::default()
        })
        .unwrap();
    project
}

fn file_bytes(kind: evil_render::SourceKind) -> Vec<u8> {
    match kind {
        evil_render::SourceKind::Patch => evil_synth::preset("lead")
            .unwrap()
            .to_json_pretty()
            .unwrap()
            .into_bytes(),
        evil_render::SourceKind::Kit => {
            let mut kit = evil_beats::DrumKit::empty("Given");
            kit.pads[0] = Some(evil_beats::KitPad::new(evil_beats::DrumPad::new(
                vec![0.5, -0.5, 0.25, -0.25],
                48_000,
            )));
            kit.to_json().unwrap().into_bytes()
        }
    }
}

#[test]
fn in_the_browser_the_files_a_project_names_are_found_among_the_files_given_and_play() {
    let project = naming_a_patch_and_a_kit("patches/lead.json", "kits/drums.evilkit");
    let mut harness = browser(project.clone());
    let required = evil_render::required_sources(&project);
    assert_eq!(
        required,
        vec![
            (
                evil_render::SourceKind::Patch,
                "patches/lead.json".to_owned()
            ),
            (
                evil_render::SourceKind::Kit,
                "kits/drums.evilkit".to_owned()
            ),
        ]
    );
    for (number, (kind, reference)) in (1..).zip(&required) {
        give_loaded_in_this_process(
            &mut harness.app,
            number,
            *kind,
            crate::app::files_elsewhere::last_component(reference),
            file_bytes(*kind),
        );
    }
    for instrument in &project.instruments {
        let sound =
            crate::instruments::Sound::from_source(&instrument.source, harness.app.sound_base());
        let (_, reference) = evil_render::instrument_reference(&instrument.source);
        assert_eq!(
            sound.reference, reference,
            "the reference the project wrote"
        );
        assert!(
            harness
                .app
                .loaded_file_satisfying(sound.kind, reference)
                .is_some(),
            "{reference}"
        );
    }
    let output = harness.play_on_a_scripted_output();
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    let said = frames_until_rendered(&mut harness);
    assert!(
        said.iter().all(|line| !line.starts_with("Could not")),
        "{said:?}"
    );
    assert_eq!(
        output.plays(),
        1,
        "both sounds resolved and the preview plays"
    );
}

#[test]
fn in_the_browser_a_sound_not_among_the_files_given_is_named_and_nothing_plays() {
    let project = naming_a_patch_and_a_kit("patches/lead.json", "kits/drums.evilkit");
    let mut harness = browser(project.clone());
    give_loaded_in_this_process(
        &mut harness.app,
        1,
        evil_render::SourceKind::Kit,
        "drums.evilkit",
        file_bytes(evil_render::SourceKind::Kit),
    );
    let sound = crate::instruments::Sound::from_source(
        &project.instruments[0].source,
        harness.app.sound_base(),
    );
    assert_eq!(
        sound
            .load(harness.app.instrument_sources().as_ref())
            .err()
            .as_deref(),
        Some("patches/lead.json is not among the files given")
    );
    let output = harness.play_on_a_scripted_output();
    spoken(&mut harness, vec![plain(egui::Key::Space)]);
    let said = frames_until_rendered(&mut harness);
    assert_eq!(
        said,
        vec![
            "Could not render audio: could not resolve instrument source patches/lead.json: \
             patches/lead.json is not among the files given; Load files… gives it."
                .to_owned()
        ]
    );
    assert_eq!(output.plays(), 0);
}

/// Save and Open in the browser go through its files, never its dialogs; files that choose
/// nothing answer at the next frame, which says so.
#[test]
fn in_the_browser_save_and_open_choose_nothing_and_say_so() {
    let mut harness = browser(three_notes());
    spoken(&mut harness, vec![press(egui::Key::S, CONTROL)]);
    let saved = spoken(&mut harness, vec![]);
    assert_eq!(saved.happened.outcome.as_deref(), Some("Not saved."));
    harness.click("Project");
    spoken(&mut harness, vec![]);
    spoken_click(&mut harness, "Open…");
    let opened = spoken(&mut harness, vec![]);
    assert_eq!(opened.happened.outcome.as_deref(), Some("Nothing opened."));
    assert!(
        harness.dialogs.take_asked().is_empty(),
        "no dialog was asked"
    );
}

#[test]
fn in_the_browser_a_control_refused_while_recording_is_reached_and_says_why() {
    let mut harness = browser(three_notes());
    harness.app.recorder = Some(crate::recording::Recorder::new(
        crate::recording::RecordingTarget::Track(0),
        0,
        1_920,
        None,
    ));
    let mut reached = None;
    for _ in 0..80 {
        let frame = spoken(&mut harness, vec![plain(egui::Key::Tab)]);
        if frame
            .focused
            .as_ref()
            .is_some_and(|control| control.name == "Add a synth track")
        {
            reached = Some(frame.current);
            break;
        }
    }
    let current = reached.expect("Tab reaches the track rack's + while recording");
    assert!(
        current.ends_with("unavailable. Not while recording."),
        "{current}"
    );
    let tracks = harness.app.project.tracks.len();
    let pressed = spoken(&mut harness, vec![plain(egui::Key::Enter)]);
    assert_eq!(
        pressed.happened.outcome.as_deref(),
        Some("Not while recording.")
    );
    assert_eq!(harness.app.project.tracks.len(), tracks);
    harness.app.recorder = None;
}

#[test]
fn in_the_browser_a_field_left_by_enter_or_escape_is_not_being_edited_and_tab_moves_on() {
    for ending in [egui::Key::Enter, egui::Key::Escape] {
        let mut harness = browser(three_notes());
        let tempo = harness.node("Tempo in beats per minute").0;
        harness.action(tempo, eframe::egui::accesskit::Action::Focus, None);
        spoken(&mut harness, vec![]);
        let ended = spoken(&mut harness, vec![plain(ending)]);
        spoken(&mut harness, vec![]);
        let before = harness.app.project.tempo_bpm;
        let typed = spoken(&mut harness, vec![egui::Event::Text("5".to_owned())]);
        spoken(&mut harness, vec![]);
        assert_eq!(
            harness.app.project.tempo_bpm, before,
            "{ending:?}: a digit edited it"
        );
        let kept = typed.focused.expect("the field keeps its place");
        assert_eq!(kept.name, "Tempo in beats per minute");
        assert!(!kept.is_text_entry, "{ending:?}: still an open edit");
        assert!(ended.focused.is_some_and(|control| !control.is_text_entry));
        let moved = spoken(&mut harness, vec![plain(egui::Key::Tab)]);
        let next = spoken(&mut harness, vec![]);
        let name = next.focused.or(moved.focused).map(|control| control.name);
        assert!(
            name.as_deref()
                .is_some_and(|name| name.starts_with("Meter")),
            "{ending:?}: Tab went to {name:?}"
        );
        assert_eq!(harness.app.project.tempo_bpm, before);
    }
}

#[test]
fn in_the_browser_tab_from_a_kept_project_name_reaches_the_tempo_box_and_shift_tab_the_readout() {
    for (shift, wanted) in [(false, "Tempo in beats per minute"), (true, "Transport,")] {
        let mut harness = browser(three_notes());
        let name = harness.node("Project name").0;
        harness.action(name, eframe::egui::accesskit::Action::Focus, None);
        spoken(&mut harness, vec![]);
        spoken(&mut harness, vec![plain(egui::Key::Enter)]);
        spoken(&mut harness, vec![]);
        let modifiers = if shift {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        };
        spoken(&mut harness, vec![press(egui::Key::Tab, modifiers)]);
        let reached = spoken(&mut harness, vec![])
            .focused
            .map(|control| control.name);
        assert!(
            reached
                .as_deref()
                .is_some_and(|name| name.starts_with(wanted)),
            "shift {shift}: reached {reached:?}"
        );
    }
}

#[test]
fn in_the_browser_a_text_that_can_only_be_read_keeps_its_selection_chords() {
    let mut harness = browser(three_notes());
    harness.app.show_about = false;
    harness.app.show_key_help = true;
    spoken(&mut harness, vec![]);
    let mut on_the_notes = None;
    for _ in 0..80 {
        let frame = spoken(&mut harness, vec![plain(egui::Key::Tab)]);
        if frame
            .focused
            .as_ref()
            .is_some_and(|control| control.holds_selectable_text && !control.is_text_entry)
        {
            on_the_notes = Some(frame);
            break;
        }
    }
    let frame = on_the_notes.expect("Tab reaches the keyboard notes' text");
    assert!(
        frame.keys.holds(egui::Key::A, CONTROL),
        "select all is the text's, not the browser's"
    );
    assert!(
        !frame.keys.holds(egui::Key::O, CONTROL),
        "and the browser keeps what it kept"
    );
}
