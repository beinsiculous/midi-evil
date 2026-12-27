//! The browser's Recover rhythm from WAV through whole frames of the application, run natively
//! against files and a worker a test plays the page's part for: the recording's pick and its
//! refusals, the draft as the one operation under way and what it refuses and lets through, the
//! draft adopted unsaved through the discard question, and the window drawn from what the
//! application holds.

use super::files_elsewhere_tests::{
    answer, asking, command, edit, elsewhere, new, open, read, save,
};
use super::front_end_tests::*;
use super::test_harness::*;
use super::*;
use crate::files_elsewhere::{HeldFile, Picked, RECOVER_LIMIT_BYTES};

const PULSE: &[u8] = include_bytes!("../../../../wasm-tests/fixtures/pulse.wav");
const PULSE_DRAFT: &str = include_str!("../../../../wasm-tests/fixtures/expected/pulse-draft.json");

/// What the next frame announces.
fn said(harness: &mut Harness) -> String {
    spoken(harness, vec![]).announcement.unwrap_or_default()
}

/// Whether last frame's tree shows `text`, as a control's name or a label's text.
fn shows(harness: &Harness, text: &str) -> bool {
    harness
        .nodes()
        .iter()
        .any(|node| node.label() == Some(text) || node.value() == Some(text))
}

/// The browser's build with its files kept by `files` and its drafts made by `maker`, the window
/// open.
fn recovering(project: Project) -> (Harness, ScriptedFiles, ScriptedMaker) {
    let (mut harness, files) = elsewhere(project, true);
    let maker = ScriptedMaker::default();
    harness.app.render_elsewhere = Box::new(maker.clone());
    open_the_window(&mut harness);
    (harness, files, maker)
}

fn open_the_window(harness: &mut Harness) {
    harness.app.recovery.open = true;
    harness.run(vec![]);
    harness.run(vec![]);
}

fn held(number: u64, name: &str, size: u64) -> HeldFile {
    HeldFile {
        number,
        name: name.to_owned(),
        size,
    }
}

/// Choose WAV… pressed, and the chooser answering with `file`.
fn choose(harness: &mut Harness, files: &ScriptedFiles, file: HeldFile) {
    harness.click("Choose WAV…");
    files.answer_pick(Picked::Picked(file));
    harness.run(vec![]);
}

/// Detect tempo automatically switched off, so the draft is made at the window's 120.
fn tempo_given(harness: &mut Harness) {
    harness.click("Detect tempo automatically");
    harness.run(vec![]);
}

fn create(harness: &mut Harness) {
    harness.click("Create draft");
    harness.run(vec![]);
}

/// A draft's project: one track of `notes` notes, named as a recording's draft is.
fn drafted_project(name: &str, notes: usize) -> Project {
    let mut project = project_with(&[&(0..notes as u64)
        .map(|beat| note_at(60, beat * 480, 120))
        .collect::<Vec<_>>()]);
    project.name = format!("{name} recovery");
    project
}

/// The recording picked, drafted by the scripted worker and the draft read.
fn drafted(harness: &mut Harness, files: &ScriptedFiles, maker: &ScriptedMaker) {
    choose(harness, files, held(9, "take.wav", 1_000));
    create(harness);
    maker.drafted(&drafted_project("take", 4), 4, 96.0, 16);
    harness.run(vec![]);
}

#[test]
fn pulse_is_drafted_by_the_workers_own_work_and_adopted_unsaved_as_the_expected_draft() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    open_the_window(&mut harness);
    assert!(harness.enabled("Choose WAV…"));
    assert!(!harness.enabled("Create draft"), "nothing to draft yet");
    hold_recording_in_this_process(31, PULSE.to_vec());
    harness.click("Choose WAV…");
    assert_eq!(files.script().picks, vec![vec!["wav"]]);
    files.answer_pick(Picked::Picked(held(31, "pulse.wav", PULSE.len() as u64)));
    assert_eq!(said(&mut harness), "Chose pulse.wav.");
    harness.run(vec![]);
    assert!(shows(&harness, "pulse.wav"));
    tempo_given(&mut harness);
    harness.click("Create draft");
    assert_eq!(
        harness.app.status,
        "Analyzing the audio and creating the draft…"
    );
    assert!(harness.app.drafting());
    let cancel = harness.node("Cancel the work").1;
    let does = cancel.description().unwrap_or_default();
    assert!(does.starts_with("Cancel what is being made"), "{does}");
    let mut heard = Vec::new();
    for _ in 0..200 {
        if !harness.app.drafting() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        heard.push(said(&mut harness));
    }
    heard.push(said(&mut harness));
    assert!(
        heard.contains(
            &"Draft created: 5 notes at 120.0 beats per minute; Open recovered draft opens it."
                .to_owned()
        ),
        "{heard:?}"
    );
    assert!(shows(&harness, "5 notes · 120.0 BPM · 1/16 grid"));
    assert!(files.script().let_go.is_empty(), "the recording stays held");
    assert!(
        files.script().reads.is_empty(),
        "the recording is never read here"
    );
    assert!(!harness.app.dirty);
    harness.click("Open recovered draft");
    assert_eq!(
        harness.app.status, "Opened pulse recovery, 1 track.",
        "nothing was unsaved, so nothing was asked"
    );
    assert!(harness.app.dirty, "the draft is a document never saved");
    assert!(
        spoken(&mut harness, vec![]).unsaved,
        "the page asks before it is left"
    );
    let expected: serde_json::Value = serde_json::from_str(PULSE_DRAFT).unwrap();
    let adopted: serde_json::Value =
        serde_json::from_str(&harness.app.project.to_json_pretty().unwrap()).unwrap();
    assert_eq!(adopted, expected["project"]);
    assert!(harness.app.project_path.is_none());
    // A Save offers the draft's own name, and asks where it goes: it has no kept place.
    save(&mut harness);
    assert_eq!(
        files.script().saves[0],
        (
            crate::files_elsewhere::SaveTo::Ask,
            "pulse recovery.evil".to_owned()
        )
    );
}

#[test]
fn a_recording_refused_by_its_name_or_its_size_is_let_go_and_leaves_what_was_chosen_before() {
    let (mut harness, files, maker) = recovering(three_notes());
    drafted(&mut harness, &files, &maker);
    assert!(shows(&harness, "4 notes · 96.0 BPM · 1/16 grid"));
    choose(&mut harness, &files, held(10, "take.mp3", 1_000));
    assert_eq!(
        harness.app.status,
        "Could not recover a rhythm from take.mp3: it is not a .wav file."
    );
    choose(
        &mut harness,
        &files,
        held(11, "long.wav", RECOVER_LIMIT_BYTES + 1),
    );
    assert_eq!(
        harness.app.status,
        "Could not recover a rhythm from long.wav: it is larger than the browser recovers from \
         (64 MiB)."
    );
    let let_go: Vec<u64> = files
        .script()
        .let_go
        .iter()
        .map(|file| file.number)
        .collect();
    assert_eq!(let_go, [10, 11], "each refused pick is let go, and only it");
    assert!(shows(&harness, "take.wav"));
    assert!(shows(&harness, "4 notes · 96.0 BPM · 1/16 grid"));
    harness.click("Open recovered draft");
    assert_eq!(harness.app.status, "Opened take recovery, 1 track.");
    // The limit itself, and a name of capitals, are accepted; and replace what was before.
    choose(
        &mut harness,
        &files,
        held(12, "TAKE.WAV", RECOVER_LIMIT_BYTES),
    );
    assert_eq!(harness.app.status, "Chose TAKE.WAV.");
    assert_eq!(
        files.script().let_go.last().map(|file| file.number),
        Some(9)
    );
    assert!(
        harness
            .nodes()
            .iter()
            .all(|node| node.label() != Some("Open recovered draft")),
        "the draft of the recording before is gone"
    );
    // A cancelled chooser says so where the browser tells of it.
    harness.click("Choose WAV…");
    files.answer_pick(Picked::Cancelled);
    assert_eq!(said(&mut harness), "Nothing chosen.");
    assert!(shows(&harness, "TAKE.WAV"));
}

#[test]
fn a_recording_chosen_over_unsaved_work_asks_nothing_and_replaces_nothing() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    open_the_window(&mut harness);
    let project = harness.app.project.clone();
    choose(&mut harness, &files, held(9, "take.wav", 1_000));
    assert_eq!(harness.app.status, "Chose take.wav.");
    assert!(asking(&harness).is_none());
    assert_eq!(harness.app.project, project);
    assert!(harness.app.dirty);
}

#[test]
fn a_chooser_that_answers_once_the_window_has_closed_is_let_go_unread() {
    let (mut harness, files, _maker) = recovering(three_notes());
    harness.click("Choose WAV…");
    harness.run(vec![]);
    harness.app.recovery.open = false;
    harness.run(vec![]);
    files.answer_pick(Picked::Picked(held(9, "take.wav", 1_000)));
    harness.run(vec![]);
    assert_eq!(
        files.script().let_go.last().map(|file| file.number),
        Some(9)
    );
    open_the_window(&mut harness);
    assert!(!harness.enabled("Create draft"));
}

/// The numbers of the files let go so far.
fn let_go(files: &ScriptedFiles) -> Vec<u64> {
    files
        .script()
        .let_go
        .iter()
        .map(|file| file.number)
        .collect()
}

#[test]
fn a_recording_picked_during_an_open_is_chosen_at_once_and_outlives_the_document_it_replaces() {
    let (mut harness, files, _maker) = recovering(three_notes());
    open(&mut harness);
    let text = three_notes().to_json_pretty().unwrap();
    files.pick_text(5, "song.evil", &text);
    harness.run(vec![]);
    assert_eq!(files.script().reads.len(), 1, "the Open is reading");
    choose(&mut harness, &files, held(9, "take.wav", 1_000));
    assert_eq!(
        harness.app.status, "Chose take.wav.",
        "a recording waits for no document's operation"
    );
    read(&mut harness, &files, &text);
    assert!(harness.app.status.starts_with("Opened song.evil, "));
    assert!(
        !let_go(&files).contains(&9),
        "the recording is no document's"
    );
    assert!(shows(&harness, "take.wav"));
    assert!(harness.enabled("Create draft"));
}

#[test]
fn a_recording_picked_during_a_save_is_let_go_by_closing_the_window_before_the_save_ends() {
    let (mut harness, files, _maker) = recovering(three_notes());
    save(&mut harness);
    choose(&mut harness, &files, held(9, "take.wav", 1_000));
    assert_eq!(harness.app.status, "Chose take.wav.");
    harness.click("Close window");
    harness.run(vec![]);
    assert_eq!(let_go(&files), [9]);
    open_the_window(&mut harness);
    files.answer_save(crate::files_elsewhere::SaveAnswer::Cancelled);
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(
        !shows(&harness, "take.wav"),
        "the window reopened holds nothing"
    );
    assert!(!harness.enabled("Create draft"));
    assert_eq!(let_go(&files), [9], "let go once, and never accepted again");
}

#[test]
fn while_the_draft_is_made_its_settings_are_disabled_and_the_file_commands_and_record_refused() {
    let (mut harness, files, maker) = recovering(three_notes());
    choose(&mut harness, &files, held(9, "take.wav", 1_000));
    tempo_given(&mut harness);
    harness.click("Create draft");
    assert_eq!(
        harness.app.status,
        "Analyzing the audio and creating the draft…"
    );
    harness.run(vec![]);
    assert_eq!(
        maker.script().drafts,
        vec![(held(9, "take.wav", 1_000), Some(120.0), 16)]
    );
    for control in [
        "Choose WAV…",
        "Detect tempo automatically",
        "Draft tempo in beats per minute",
        "Quantize grid",
    ] {
        assert!(!harness.enabled(control), "{control} is disabled");
    }
    assert!(harness.enabled("Cancel"));
    assert!(
        !spoken(&mut harness, vec![]).unsaved,
        "a draft being made asks nothing of leaving"
    );
    let still = "Creating the draft; cancel it or wait for it to finish.";
    save(&mut harness);
    assert_eq!(harness.app.status, still);
    command(&mut harness, StudioApp::save_project_as);
    assert_eq!(harness.app.status, still);
    command(&mut harness, StudioApp::export_midi);
    assert_eq!(harness.app.status, still);
    command(&mut harness, StudioApp::render_audio);
    assert_eq!(harness.app.status, still);
    command(&mut harness, |app| {
        app.toggle_recording(crate::platform::Platform::Browser);
    });
    assert_eq!(harness.app.status, still);
    assert!(harness.app.recorder.is_none());
    assert!(files.script().saves.is_empty());
    assert_eq!(maker.script().renders, 0);
    maker.drafted(&drafted_project("take", 3), 3, 120.0, 16);
    assert_eq!(
        said(&mut harness),
        "Draft created: 3 notes at 120.0 beats per minute; Open recovered draft opens it."
    );
    harness.run(vec![]);
    assert!(harness.enabled("Choose WAV…"));
    assert!(harness.enabled("Quantize grid"));
}

#[test]
fn the_windows_cancel_plays_button_space_and_closing_the_window_each_end_the_draft() {
    let (mut harness, files, maker) = recovering(three_notes());
    choose(&mut harness, &files, held(9, "take.wav", 1_000));
    create(&mut harness);
    harness.click("Cancel");
    assert_eq!(harness.app.status, "Draft cancelled.");
    assert_eq!(maker.script().drafts_cancelled, 1);
    assert!(!harness.app.drafting());
    harness.run(vec![]);
    create(&mut harness);
    harness.click("Cancel the work");
    assert_eq!(harness.app.status, "Draft cancelled.");
    assert_eq!(maker.script().drafts_cancelled, 2);
    create(&mut harness);
    harness.key(plain(egui::Key::Space));
    assert_eq!(harness.app.status, "Draft cancelled.");
    assert_eq!(maker.script().drafts_cancelled, 3);
    assert_eq!(
        maker.script().renders,
        0,
        "Space cancelled and played nothing"
    );
    // Play works after.
    harness.key(plain(egui::Key::Space));
    assert_eq!(maker.script().renders, 1);
    harness.key(plain(egui::Key::Space));
    harness.run(vec![]);
    create(&mut harness);
    assert!(harness.app.drafting());
    harness.app.recovery.open = false;
    // Closing is the window's own: its close button, pressed.
    harness.app.recovery.open = true;
    harness.click("Close window");
    assert_eq!(harness.app.status, "Draft cancelled.");
    assert_eq!(maker.script().drafts_cancelled, 4);
    assert_eq!(
        files.script().let_go.last().map(|file| file.number),
        Some(9)
    );
    open_the_window(&mut harness);
    assert!(!harness.enabled("Create draft"), "the recording was let go");
}

#[test]
fn a_draft_is_refused_during_a_save_a_render_and_a_take() {
    let (mut harness, files, maker) = recovering(three_notes());
    choose(&mut harness, &files, held(9, "take.wav", 1_000));
    save(&mut harness);
    create(&mut harness);
    assert_eq!(
        harness.app.status,
        "Still saving Untitled.evil; wait for it to finish."
    );
    assert!(maker.script().drafts.is_empty());
    files.answer_save(crate::files_elsewhere::SaveAnswer::Cancelled);
    harness.run(vec![]);
    harness.key(plain(egui::Key::Space));
    assert_eq!(maker.script().renders, 1);
    create(&mut harness);
    assert_eq!(harness.app.status, "Rendering; stop it first.");
    harness.key(plain(egui::Key::Space));
    harness.run(vec![]);
    command(&mut harness, |app| {
        app.toggle_recording(crate::platform::Platform::Browser);
    });
    assert!(harness.app.recorder.is_some());
    create(&mut harness);
    assert_eq!(harness.app.status, "Recording; stop the take first.");
    assert!(maker.script().drafts.is_empty());
}

#[test]
fn new_during_a_draft_lets_it_finish_and_a_project_picked_by_open_waits_for_it() {
    let (mut harness, files, maker) = recovering(three_notes());
    choose(&mut harness, &files, held(9, "take.wav", 1_000));
    create(&mut harness);
    new(&mut harness);
    assert_eq!(harness.app.status, "New project, 1 track.");
    assert!(harness.app.drafting(), "the draft belongs to no document");
    open(&mut harness);
    let text = three_notes().to_json_pretty().unwrap();
    files.pick_text(5, "song.evil", &text);
    harness.run(vec![]);
    assert!(files.script().reads.is_empty(), "the picked project waits");
    maker.drafted(&drafted_project("take", 3), 3, 120.0, 16);
    harness.run(vec![]);
    assert_eq!(
        files.script().reads.len(),
        1,
        "read once the draft has ended"
    );
    read(&mut harness, &files, &text);
    assert!(harness.app.status.starts_with("Opened song.evil, "));
    assert!(shows(&harness, "3 notes · 120.0 BPM · 1/16 grid"));
}

#[test]
fn adopting_asks_over_unsaved_work_and_a_draft_answered_meanwhile_is_said_after_the_question() {
    let (mut harness, files, maker) = recovering(three_notes());
    drafted(&mut harness, &files, &maker);
    // The window is closed by its flag alone, as no press closes it, while the roll is edited.
    harness.app.recovery.open = false;
    edit(&mut harness);
    open_the_window(&mut harness);
    let edited = harness.app.project.clone();
    harness.click("Open recovered draft");
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForDraft)
    );
    assert!(
        !harness.enabled("Choose WAV…"),
        "the window is behind the question"
    );
    answer(&mut harness, "No");
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; nothing opened."
    );
    assert_eq!(harness.app.project, edited);
    // A second draft answers while the question is open: said once it has closed.
    create(&mut harness);
    assert!(
        !shows(&harness, "Open recovered draft"),
        "no draft to open while one is made"
    );
    harness.click("Cancel");
    create(&mut harness);
    maker.drafted(&drafted_project("take", 4), 4, 96.0, 16);
    harness.run(vec![]);
    harness.click("Open recovered draft");
    harness.run(vec![]);
    assert!(asking(&harness).is_some());
    answer(&mut harness, "Yes");
    assert_eq!(
        harness.app.status,
        "Discarded the unsaved changes. Opened take recovery, 1 track."
    );
    assert!(harness.app.dirty);
    // The window keeps its report, and a second press adopts again, through the question.
    harness.click("Open recovered draft");
    harness.run(vec![]);
    assert!(asking(&harness).is_some());
    answer(&mut harness, "No");
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; nothing opened."
    );
    // A draft that answers while a question is open is said once the question has closed: New
    // asks over the unsaved draft while another is made.
    create(&mut harness);
    new(&mut harness);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForNew)
    );
    maker.drafted(&drafted_project("later", 2), 2, 120.0, 16);
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(
        harness.app.drafting(),
        "nothing is read while the question is open"
    );
    assert_eq!(
        harness.app.status,
        "Unsaved changes. Discard unsaved changes?"
    );
    answer(&mut harness, "No");
    assert_eq!(
        harness.app.status,
        "Draft created: 2 notes at 120.0 beats per minute; Open recovered draft opens it.",
        "said in the frame after the question's answer"
    );
    assert_eq!(harness.app.project.name, "take recovery");
}

/// Tab until the control named `label` has focus.
fn tab_to(harness: &mut Harness, label: &str) -> egui::accesskit::NodeId {
    for _ in 0..200 {
        let target = harness.node(label).0;
        if harness.focused().map(|widget| widget.accesskit_id()) == Some(target) {
            return target;
        }
        harness.key(plain(egui::Key::Tab));
    }
    panic!("Tab never reached {label:?}");
}

#[test]
fn no_to_adopting_gives_focus_back_to_open_recovered_draft() {
    let (mut harness, files, maker) = recovering(three_notes());
    drafted(&mut harness, &files, &maker);
    harness.app.recovery.open = false;
    edit(&mut harness);
    open_the_window(&mut harness);
    let open_draft = tab_to(&mut harness, "Open recovered draft");
    harness.key(plain(egui::Key::Enter));
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForDraft)
    );
    let no = harness.node("No").0;
    assert_eq!(
        harness.focused().map(|widget| widget.accesskit_id()),
        Some(no),
        "the question's No has focus"
    );
    harness.key(plain(egui::Key::Enter));
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; nothing opened."
    );
    assert_eq!(
        harness.focused().map(|widget| widget.accesskit_id()),
        Some(open_draft),
        "focus is back where it was when the question opened, not on the roll"
    );
}

#[test]
fn adopting_is_refused_during_a_take_and_during_a_save_in_their_sentences() {
    let (mut harness, files, maker) = recovering(three_notes());
    drafted(&mut harness, &files, &maker);
    save(&mut harness);
    harness.click("Open recovered draft");
    assert_eq!(
        harness.app.status,
        "Still saving Untitled.evil; wait for it to finish."
    );
    files.answer_save(crate::files_elsewhere::SaveAnswer::Cancelled);
    harness.run(vec![]);
    command(&mut harness, |app| {
        app.toggle_recording(crate::platform::Platform::Browser);
    });
    harness.click("Open recovered draft");
    assert_eq!(harness.app.status, "Recording; stop the take first.");
    assert_ne!(harness.app.project.name, "take recovery");
}

#[test]
fn a_draft_that_fails_leaves_none_to_open_in_its_causes_words() {
    let (mut harness, files, maker) = recovering(three_notes());
    drafted(&mut harness, &files, &maker);
    create(&mut harness);
    maker.draft_fails("no onsets were detected");
    assert_eq!(
        said(&mut harness),
        "Could not create the draft: no onsets were detected"
    );
    assert!(
        harness
            .nodes()
            .iter()
            .all(|node| node.label() != Some("Open recovered draft"))
    );
    assert!(harness.enabled("Create draft"), "the recording stays");
}

#[test]
fn a_draft_begun_while_a_sound_plays_stops_it_and_a_recording_no_longer_held_has_changed() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    harness.play_on_a_scripted_output();
    harness.key(plain(egui::Key::Space));
    super::front_end_browser_tests::frames_until_rendered(&mut harness);
    assert!(harness.app.preview.is_some(), "the sound plays");
    open_the_window(&mut harness);
    choose(&mut harness, &files, held(77, "gone.wav", 1_000));
    create(&mut harness);
    assert!(
        harness.app.preview.is_none(),
        "the sound was stopped and let go"
    );
    assert_eq!(
        harness.app.status,
        "Could not create the draft: gone.wav has changed or cannot be read; choose it again."
    );
}

#[test]
fn the_window_is_not_movable_in_the_browser_and_its_controls_are_named() {
    let (mut harness, files, maker) = recovering(three_notes());
    drafted(&mut harness, &files, &maker);
    for label in [
        "Choose WAV…",
        "Detect tempo automatically",
        "Draft tempo in beats per minute",
        "Quantize grid",
        "Create draft",
        "Open recovered draft",
    ] {
        harness.node(label);
    }
    assert!(
        !shows(
            &harness,
            "Recover rhythm from WAV, title bar, dragged with a pointer to move it"
        ),
        "no window moves in the browser"
    );
}
