//! The browser's New, Open, Save and Save As through whole frames of the application, run natively
//! against files a test plays the page's part for: what each says, what it asks and when, what is
//! written, and when the document is saved — decided at the frame's end by what was written.

use std::time::Duration;

use super::front_end_tests::*;
use super::test_harness::*;
use super::*;
use crate::files_elsewhere::{
    HeldFile, OPEN_LIMIT_BYTES, Picked, ReadAnswer, SaveAnswer, SavePlace, SaveTo, SaveWants,
};

/// The browser's build with its files kept by `files`, which save by writing when `writes`.
pub(super) fn elsewhere(project: Project, writes: bool) -> (Harness, ScriptedFiles) {
    let mut harness = browser(project);
    let files = ScriptedFiles::default();
    files.script().writes = writes;
    harness.app.keep_files_elsewhere(Box::new(files.clone()));
    harness.run(vec![]);
    (harness, files)
}

/// A command run between frames, as a menu item's click runs it inside one, and the frame after.
pub(super) fn command(harness: &mut Harness, run: impl FnOnce(&mut StudioApp)) {
    run(&mut harness.app);
    harness.run(vec![]);
}

pub(super) fn save(harness: &mut Harness) {
    harness.key(press(egui::Key::S, CONTROL));
}

fn save_as(harness: &mut Harness) {
    command(harness, StudioApp::save_project_as);
}

pub(super) fn open(harness: &mut Harness) {
    command(harness, StudioApp::open_project);
}

pub(super) fn new(harness: &mut Harness) {
    command(harness, StudioApp::new_project);
}

/// A note added in the roll: an edit, as a person makes one.
pub(super) fn edit(harness: &mut Harness) {
    if !harness.roll_focused() {
        focus_roll_in_the_browser(harness);
    }
    let before = harness.notes(0).len();
    harness.key(plain(egui::Key::Enter));
    assert_eq!(harness.notes(0).len(), before + 1, "the edit was made");
    assert!(harness.app.dirty);
}

fn undo(harness: &mut Harness) {
    harness.key(press(egui::Key::Z, CONTROL));
}

/// Answers the open question by clicking a button, and runs the frame after.
pub(super) fn answer(harness: &mut Harness, button: &str) {
    assert!(harness.app.question_is_open(), "a question is open");
    harness.click(button);
    harness.run(vec![]);
}

pub(super) fn asking(harness: &Harness) -> Option<super::question::Asking> {
    harness
        .app
        .question
        .as_ref()
        .map(|question| question.asking)
}

fn text_of(project: &Project) -> String {
    project.to_json_pretty().unwrap()
}

/// Picks `text` as `name` for an Open and lets the frame take it.
fn pick(harness: &mut Harness, files: &ScriptedFiles, name: &str, text: &str) {
    files.pick_text(1, name, text);
    harness.run(vec![]);
}

pub(super) fn read(harness: &mut Harness, files: &ScriptedFiles, text: &str) {
    files.answer_read(ReadAnswer::Read(text.as_bytes().to_vec()));
    harness.run(vec![]);
    harness.run(vec![]);
}

/// A first Save by writing, its place chosen as `name` and its write closed as place `place`.
pub(super) fn save_written(harness: &mut Harness, files: &ScriptedFiles, name: &str, place: u64) {
    save(harness);
    files.want(SaveWants::Body {
        name: name.to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(place),
        name: name.to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
}

/// A pointer's click at the centre of the node named `label` in last frame's tree.
fn pointer_click_on(harness: &Harness, label: &str) -> Vec<egui::Event> {
    let bounds = harness.node(label).1.bounds().unwrap();
    let at = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    vec![egui::Event::PointerMoved(at), button(true), button(false)]
}

/// A first Save by downloading, its body given and its download handed over, leaving the
/// question whether it was kept open.
fn save_downloaded(harness: &mut Harness, files: &ScriptedFiles, name: &str) {
    save(harness);
    files.want(SaveWants::Body {
        name: name.to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: name.to_owned(),
        picker_refused: false,
    });
    harness.run(vec![]);
    assert_eq!(
        asking(harness),
        Some(super::question::Asking::WasTheDownloadKept)
    );
}

/// What is announced over this frame and the next, in order: a sentence said at a frame's end is
/// written in the frame after.
pub(super) fn said_over_two_frames(harness: &mut Harness) -> String {
    let first = spoken(harness, vec![]).announcement.unwrap_or_default();
    let second = spoken(harness, vec![]).announcement.unwrap_or_default();
    format!("{first} | {second}")
}

fn other_project() -> Project {
    project_with(&[&[note_at(72, 0, 240)], &[note_at(48, 0, 960)]])
}

#[test]
fn open_edit_save_and_reopen_gives_the_same_text() {
    let fixture = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../coordination/web/probes/fixtures/bach.evil"
    ))
    .unwrap();
    let (mut harness, files) = elsewhere(three_notes(), false);
    open(&mut harness);
    assert_eq!(files.script().picks.len(), 1);
    assert_eq!(
        harness.app.status, "Welcome to MIDI Evil",
        "a pick says nothing"
    );
    pick(&mut harness, &files, "bach.evil", &fixture);
    assert_eq!(harness.app.status, "Opening bach.evil…");
    assert_eq!(files.script().reads[0].1, OPEN_LIMIT_BYTES + 1);
    read(&mut harness, &files, &fixture);
    assert!(harness.app.status.starts_with("Opened bach.evil, "));
    assert_eq!(files.script().let_go.len(), 1, "the read file is let go");
    edit(&mut harness);
    save(&mut harness);
    assert_eq!(
        files.script().saves[0],
        (SaveTo::Ask, "bach.evil".to_owned())
    );
    files.want(SaveWants::Body {
        name: "bach.evil".to_owned(),
    });
    harness.run(vec![]);
    let written = files.script().bodies[0].clone();
    assert_eq!(written, text_of(&harness.app.project));
    files.answer_save(SaveAnswer::Downloaded {
        name: "bach.evil".to_owned(),
        picker_refused: false,
    });
    harness.run(vec![]);
    answer(&mut harness, "Yes");
    harness.run(vec![]);
    assert!(!harness.app.dirty);
    assert_eq!(harness.app.status, "Saved bach.evil.");
    let saved_project = harness.app.project.clone();
    open(&mut harness);
    pick(&mut harness, &files, "bach.evil", &written);
    read(&mut harness, &files, &written);
    assert_eq!(harness.app.project, saved_project);
    assert_eq!(text_of(&harness.app.project), written);
}

#[test]
fn a_save_that_completes_after_a_further_edit_leaves_it_unsaved_under_the_new_name_and_place() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "A.evil", 1);
    assert_eq!(harness.app.status, "Saved A.evil.");
    save_as(&mut harness);
    assert_eq!(files.script().saves[1].0, SaveTo::Ask);
    files.want(SaveWants::Body {
        name: "B.evil".to_owned(),
    });
    harness.run(vec![]);
    assert_eq!(harness.app.status, "Saving B.evil…");
    edit(&mut harness);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(2),
        name: "B.evil".to_owned(),
    });
    harness.run(vec![]);
    let frame = spoken(&mut harness, vec![]);
    assert!(harness.app.dirty && frame.unsaved);
    assert_eq!(
        harness.app.status,
        "Saved B.evil as it was when Save was pressed; later changes are unsaved."
    );
    assert_eq!(files.script().forgotten, vec![SavePlace(1)], "A's place");
    save(&mut harness);
    assert_eq!(
        files.script().saves[2],
        (SaveTo::Kept(SavePlace(2)), "B.evil".to_owned())
    );
}

#[test]
fn an_edit_and_its_undo_before_the_completion_and_an_undo_in_its_frame_leave_it_saved() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    edit(&mut harness);
    undo(&mut harness);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(!harness.app.dirty);
    assert_eq!(harness.app.status, "Saved a.evil.");

    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    edit(&mut harness);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    // The completion is taken at the frame's start; the undo is that frame's key.
    spoken(&mut harness, vec![press(egui::Key::Z, CONTROL)]);
    let frame = spoken(&mut harness, vec![]);
    assert!(!harness.app.dirty && !frame.unsaved);
    assert_eq!(harness.app.status, "Saved a.evil.");
}

#[test]
fn what_is_written_is_the_project_when_save_was_pressed() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    let pressed = harness.app.project.clone();
    save(&mut harness);
    edit(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    assert_eq!(files.script().bodies[0], text_of(&pressed));
    assert_ne!(
        harness.app.project, pressed,
        "the live project keeps the edit"
    );
}

#[test]
fn a_download_answered_no_changes_nothing() {
    for dirty in [true, false] {
        let (mut harness, files) = elsewhere(three_notes(), false);
        if dirty {
            edit(&mut harness);
        }
        save(&mut harness);
        files.want(SaveWants::Body {
            name: "a.evil".to_owned(),
        });
        harness.run(vec![]);
        files.answer_save(SaveAnswer::Downloaded {
            name: "a.evil".to_owned(),
            picker_refused: false,
        });
        harness.run(vec![]);
        assert_eq!(
            asking(&harness),
            Some(super::question::Asking::WasTheDownloadKept)
        );
        assert!(spoken(&mut harness, vec![]).unsaved, "the save is not over");
        answer(&mut harness, "No");
        assert_eq!(harness.app.dirty, dirty);
        assert_eq!(harness.app.status, "a.evil was not marked as saved.");
        assert_eq!(spoken(&mut harness, vec![]).unsaved, dirty);
    }
}

#[test]
fn a_kept_file_changed_since_its_write_is_asked_about() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    edit(&mut harness);
    save(&mut harness);
    assert_eq!(files.script().saves[1].0, SaveTo::Kept(SavePlace(1)));
    files.want(SaveWants::Changed {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::ReplaceChangedFile)
    );
    assert!(
        harness
            .app
            .status
            .contains("a.evil has changed since it was saved here. Replace it?")
    );
    answer(&mut harness, "No");
    assert_eq!(harness.app.status, "Not saved.");
    assert_eq!(files.script().bodies.len(), 1, "nothing written");
    assert!(harness.app.dirty);
    save(&mut harness);
    assert_eq!(
        files.script().saves[2].0,
        SaveTo::Kept(SavePlace(1)),
        "No keeps the place"
    );
    files.want(SaveWants::Changed {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    answer(&mut harness, "Yes");
    assert_eq!(files.script().replaced, 1);
    assert_eq!(files.script().bodies.len(), 2, "Yes writes");
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(!harness.app.dirty);
}

#[test]
fn an_edit_while_an_opened_file_is_read_asks_again_and_no_keeps_the_edit() {
    let text = text_of(&other_project());
    // After a clean check.
    let (mut harness, files) = elsewhere(three_notes(), false);
    open(&mut harness);
    pick(&mut harness, &files, "b.evil", &text);
    assert!(!harness.app.question_is_open(), "nothing was unsaved");
    edit(&mut harness);
    read(&mut harness, &files, &text);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpenAgain)
    );
    let edited = harness.app.project.clone();
    answer(&mut harness, "No");
    assert_eq!(harness.app.project, edited);
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; nothing opened."
    );
    // After a Yes.
    open(&mut harness);
    pick(&mut harness, &files, "b.evil", &text);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpen)
    );
    assert_eq!(
        files.script().reads.len(),
        1,
        "asked before anything is read"
    );
    answer(&mut harness, "Yes");
    assert_eq!(files.script().reads.len(), 2);
    edit(&mut harness);
    read(&mut harness, &files, &text);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpenAgain)
    );
    answer(&mut harness, "Yes");
    assert_eq!(harness.app.project, other_project());
    assert!(
        harness
            .app
            .status
            .starts_with("Discarded the unsaved changes. Opened b.evil, ")
    );
}

/// An Open cannot be adopted through the commands while a save is in flight: a file picked then
/// waits for the save to end. A document is still adopted under a save by every other road to
/// `adopt_project` — the gate's fixtures among them — so the adoption is made directly here.
#[test]
fn a_new_or_an_adopted_document_before_the_completion_is_untouched_and_its_place_forgotten() {
    for replace_by_adopting in [false, true] {
        let (mut harness, files) = elsewhere(three_notes(), true);
        save_written(&mut harness, &files, "a.evil", 1);
        edit(&mut harness);
        save(&mut harness);
        files.want(SaveWants::Body {
            name: "a.evil".to_owned(),
        });
        harness.run(vec![]);
        if replace_by_adopting {
            command(&mut harness, |app| {
                app.adopt_project(other_project(), None, "b.evil", files::Discard::Discarded);
            });
        } else {
            new(&mut harness);
            answer(&mut harness, "Yes");
        }
        assert!(
            harness
                .app
                .status
                .contains("Discarded the unsaved changes.")
        );
        let replaced = harness.app.project.clone();
        assert_eq!(files.script().forgotten, vec![SavePlace(1)]);
        files.answer_save(SaveAnswer::Written {
            place: SavePlace(1),
            name: "a.evil".to_owned(),
        });
        harness.run(vec![]);
        harness.run(vec![]);
        assert_eq!(harness.app.project, replaced, "the live project untouched");
        assert_eq!(
            harness.app.status,
            "Saved a.evil; it is no longer the open project."
        );
        assert!(!harness.app.dirty, "a replaced document starts saved");
        assert_eq!(files.script().abandoned, 0, "the write was not aborted");
        assert_eq!(files.script().dropped_saves, 0);
        assert_eq!(
            files.script().forgotten,
            vec![SavePlace(1), SavePlace(1)],
            "the place the save gave is not kept"
        );
        save(&mut harness);
        assert_eq!(files.script().saves.last().unwrap().0, SaveTo::Ask);
    }
}

#[test]
fn save_during_a_take_ends_the_take_and_writes_it() {
    let midi = crate::midi_input::scripted::ScriptedMidi::new(
        crate::midi_ports::MidiStanding::Granted,
        crate::midi_ports::MidiStanding::Granted,
    );
    midi.set_ports(vec![crate::midi_input::scripted::port("a", "Keys")]);
    let mut harness = browser(project_with(&[&[]]));
    harness.read_midi_from(&midi);
    let files = ScriptedFiles::default();
    files.script().writes = true;
    harness.app.keep_files_elsewhere(Box::new(files.clone()));
    harness.play_on_a_scripted_output();
    harness.run(vec![]);
    super::midi_input_tests::choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    super::front_end_browser_tests::frames_until_rendered(&mut harness);
    super::midi_input_tests::send_note(&midi, "a", 60);
    harness.run(vec![]);
    super::midi_input_tests::release_note(&midi, "a", 60);
    harness.run(vec![]);
    assert!(harness.app.recorder.is_some());
    save(&mut harness);
    assert!(harness.app.recorder.is_none(), "Save ends the take");
    assert_eq!(harness.notes(0).len(), 1, "the take is in the project");
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    let written = Project::from_json(&files.script().bodies[0]).unwrap();
    assert_eq!(written.tracks[0].notes.len(), 1, "and in what is written");
}

#[test]
fn a_take_committed_before_the_completion_leaves_the_document_unsaved() {
    let midi = crate::midi_input::scripted::ScriptedMidi::new(
        crate::midi_ports::MidiStanding::Granted,
        crate::midi_ports::MidiStanding::Granted,
    );
    midi.set_ports(vec![crate::midi_input::scripted::port("a", "Keys")]);
    let mut harness = browser(project_with(&[&[]]));
    harness.read_midi_from(&midi);
    let files = ScriptedFiles::default();
    files.script().writes = true;
    harness.app.keep_files_elsewhere(Box::new(files.clone()));
    harness.play_on_a_scripted_output();
    harness.run(vec![]);
    super::midi_input_tests::choose_by_keys(&mut harness, "Keys");
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    let written = files.script().bodies[0].clone();
    harness.click("Record");
    super::front_end_browser_tests::frames_until_rendered(&mut harness);
    super::midi_input_tests::send_note(&midi, "a", 60);
    harness.run(vec![]);
    super::midi_input_tests::release_note(&midi, "a", 60);
    harness.run(vec![]);
    harness.click("Stop take");
    harness.run(vec![]);
    assert_eq!(harness.notes(0).len(), 1, "the take is committed");
    let live = harness.app.project.clone();
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(harness.app.project, live, "the live project untouched");
    assert_eq!(text_of(&Project::from_json(&written).unwrap()), written);
    assert!(harness.app.dirty, "nothing marked saved");
    assert_eq!(
        harness.app.status,
        "Saved a.evil as it was when Save was pressed; later changes are unsaved."
    );
}

#[test]
fn a_second_save_is_refused_and_a_write_past_its_deadline_is_abandoned() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    save(&mut harness);
    assert_eq!(
        harness.app.status,
        "Still saving a.evil; wait for it to finish."
    );
    save_as(&mut harness);
    assert_eq!(files.script().saves.len(), 2, "neither began");
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "Could not confirm that a.evil was saved: the write did not finish. Save it again, \
         under another name."
    );
    assert_eq!(files.script().abandoned, 1);
    assert!(
        !files.save_held(),
        "the abandoned write is the application's no more"
    );
    assert!(harness.app.dirty);
    assert_eq!(files.script().forgotten, vec![SavePlace(1)]);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    files.settle_abandoned(true);
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "The earlier save of a.evil finished after all; it holds the project as it was then."
    );
    assert!(harness.app.dirty, "nothing is marked saved by it");
    save(&mut harness);
    assert_eq!(files.script().saves[2].0, SaveTo::Ask);
    files.want(SaveWants::SameAsAbandoned {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "a.evil is still being written by an earlier save; choose another name."
    );
}

#[test]
fn a_cancelled_pick_or_save_changes_nothing_and_one_to_a_kept_place_forgets_it() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    open(&mut harness);
    files.answer_pick(Picked::Cancelled);
    harness.run(vec![]);
    assert_eq!(harness.app.status, "Nothing opened.");
    assert!(harness.app.dirty);
    save(&mut harness);
    files.answer_save(SaveAnswer::Cancelled);
    harness.run(vec![]);
    assert_eq!(harness.app.status, "Not saved.");
    assert!(harness.app.dirty);
    save_written(&mut harness, &files, "a.evil", 1);
    for answer in [
        SaveAnswer::Cancelled,
        SaveAnswer::Failed("the disk is full".to_owned()),
    ] {
        edit(&mut harness);
        save(&mut harness);
        assert_eq!(
            files.script().saves.last().unwrap().0,
            SaveTo::Kept(SavePlace(1))
        );
        files.want(SaveWants::Body {
            name: "a.evil".to_owned(),
        });
        harness.run(vec![]);
        let failed = matches!(answer, SaveAnswer::Failed(_));
        files.answer_save(answer);
        harness.run(vec![]);
        if failed {
            assert_eq!(
                harness.app.status,
                "Could not save a.evil: the disk is full."
            );
        }
        assert!(harness.app.dirty);
        assert_eq!(files.script().forgotten, vec![SavePlace(1)]);
        save(&mut harness);
        assert_eq!(
            files.script().saves.last().unwrap().0,
            SaveTo::Ask,
            "it asks"
        );
        files.answer_save(SaveAnswer::Cancelled);
        harness.run(vec![]);
        save_written(&mut harness, &files, "a.evil", 1);
        files.script().forgotten.clear();
    }
}

#[test]
fn each_question_is_answered_by_yes_no_and_escape_with_focus_on_no() {
    for reply in ["Yes", "No", "Escape"] {
        let (mut harness, _files) = elsewhere(three_notes(), false);
        edit(&mut harness);
        let roll = harness.app.roll.widget_id;
        new(&mut harness);
        assert_eq!(
            asking(&harness),
            Some(super::question::Asking::DiscardForNew)
        );
        let frame = spoken(&mut harness, vec![]);
        let no = harness.node("No").0;
        assert_eq!(
            harness.focused().map(|widget| widget.accesskit_id()),
            Some(no),
            "focus opens on No"
        );
        assert!(
            frame.current.starts_with("No, button"),
            "the question's No is what is current, though it is drawn where a menu is: {}",
            frame.current
        );
        assert!(!frame.at_first_stop && !frame.at_last_stop);
        assert!(
            harness
                .nodes()
                .iter()
                .any(|node| node.role() == egui::accesskit::Role::AlertDialog
                    && node.label() == Some("Unsaved changes")
                    && node.description() == Some("Discard unsaved changes?")),
            "the question is named by its title and described by its sentence"
        );
        match reply {
            "Escape" => harness.key(plain(egui::Key::Escape)),
            button => answer(&mut harness, button),
        }
        assert!(!harness.app.question_is_open());
        if reply == "Yes" {
            assert!(
                harness
                    .app
                    .status
                    .starts_with("Discarded the unsaved changes. New project")
            );
            assert!(!harness.app.dirty);
        } else {
            assert_eq!(
                harness.app.status,
                "Kept the unsaved changes; no new project."
            );
            assert!(harness.app.dirty);
            assert_eq!(
                harness.focused(),
                roll,
                "{reply}: focus goes back to the roll"
            );
        }
    }
}

#[test]
fn no_command_runs_while_a_question_is_open() {
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    new(&mut harness);
    let project = harness.app.project.clone();
    undo(&mut harness);
    harness.key(plain(egui::Key::Delete));
    save(&mut harness);
    open(&mut harness);
    new(&mut harness);
    command(&mut harness, StudioApp::save_project_as);
    harness.click("Save project");
    harness.run(vec![]);
    assert_eq!(harness.app.project, project, "no undo, no delete");
    assert!(files.script().saves.is_empty() && files.script().picks.is_empty());
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForNew)
    );
    // Tab stays between the two buttons.
    let no = harness.node("No").0;
    let yes = harness.node("Yes").0;
    harness.run(vec![plain(egui::Key::Tab)]);
    harness.run(vec![]);
    let focused = harness.focused().map(|widget| widget.accesskit_id());
    assert!(focused == Some(yes) || focused == Some(no), "{focused:?}");
    let frame = spoken(&mut harness, vec![]);
    assert!(frame.keys.holds(egui::Key::Escape, egui::Modifiers::NONE));
    assert!(
        !frame.keys.holds(egui::Key::S, CONTROL),
        "Save is not the question's"
    );
    // Space is the focused button's, not the transport's.
    harness.key(plain(egui::Key::Space));
    assert!(harness.app.preview.is_none() && harness.app.render_job.is_none());
    assert!(
        !harness.app.question_is_open(),
        "Space pressed the focused button"
    );
}

#[test]
fn only_one_operation_is_under_way_and_a_file_picked_during_a_save_waits_for_it() {
    let text = text_of(&other_project());
    let (mut harness, files) = elsewhere(three_notes(), false);
    // Save and Save As during an Open's read.
    open(&mut harness);
    pick(&mut harness, &files, "b.evil", &text);
    save(&mut harness);
    assert_eq!(harness.app.status, "Opening b.evil; wait for it to finish.");
    save_as(&mut harness);
    assert!(files.script().saves.is_empty());
    read(&mut harness, &files, &text);
    // A Save begun with a chooser open drops the pick; the work it saves is an edit.
    edit(&mut harness);
    open(&mut harness);
    assert!(files.pick_held());
    save(&mut harness);
    assert!(!files.pick_held(), "the pick was dropped");
    // A file picked while a place is chosen and while the kept-question is open.
    open(&mut harness);
    pick(&mut harness, &files, "c.evil", &text);
    assert!(
        files.script().reads.len() == 1,
        "not read while a place is chosen"
    );
    files.want(SaveWants::Body {
        name: "b.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: "b.evil".to_owned(),
        picker_refused: false,
    });
    harness.run(vec![]);
    assert!(harness.app.question_is_open());
    assert_eq!(
        files.script().reads.len(),
        1,
        "not read while the question is open"
    );
    answer(&mut harness, "Yes");
    assert_eq!(files.script().reads.len(), 2, "read once the save ended");
    assert_eq!(files.script().reads[1].0.name, "c.evil");
    assert!(
        !harness.app.question_is_open(),
        "the work the save made saved is not asked about"
    );
    // A file picked during a write is asked about once the frame has decided that the work is
    // unsaved — an edit made during the write — and after the save is said.
    read(&mut harness, &files, &text);
    files.script().writes = true;
    edit(&mut harness);
    save(&mut harness);
    open(&mut harness);
    edit(&mut harness);
    pick(&mut harness, &files, "d.evil", &text);
    files.want(SaveWants::Body {
        name: "b.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "b.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpen)
    );
    assert!(harness.app.dirty);
}

#[test]
fn a_take_recording_when_yes_is_answered_ends_then() {
    let midi = crate::midi_input::scripted::ScriptedMidi::new(
        crate::midi_ports::MidiStanding::Granted,
        crate::midi_ports::MidiStanding::Granted,
    );
    midi.set_ports(vec![crate::midi_input::scripted::port("a", "Keys")]);
    let mut harness = browser(project_with(&[&[]]));
    harness.read_midi_from(&midi);
    let files = ScriptedFiles::default();
    harness.app.keep_files_elsewhere(Box::new(files.clone()));
    harness.play_on_a_scripted_output();
    harness.run(vec![]);
    super::midi_input_tests::choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    super::front_end_browser_tests::frames_until_rendered(&mut harness);
    assert!(harness.app.recorder.is_some());
    super::midi_input_tests::send_note(&midi, "a", 60);
    harness.run(vec![]);
    super::midi_input_tests::release_note(&midi, "a", 60);
    harness.run(vec![]);
    new(&mut harness);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForNew)
    );
    answer(&mut harness, "Yes");
    assert!(harness.app.recorder.is_none(), "the take ended");
    assert!(
        harness
            .app
            .status
            .starts_with("Discarded the unsaved changes. New project")
    );
}

#[test]
fn a_take_begun_while_an_opened_file_is_read_asks_again() {
    let text = text_of(&other_project());
    let midi = crate::midi_input::scripted::ScriptedMidi::new(
        crate::midi_ports::MidiStanding::Granted,
        crate::midi_ports::MidiStanding::Granted,
    );
    midi.set_ports(vec![crate::midi_input::scripted::port("a", "Keys")]);
    let mut harness = browser(project_with(&[&[]]));
    harness.read_midi_from(&midi);
    let files = ScriptedFiles::default();
    harness.app.keep_files_elsewhere(Box::new(files.clone()));
    harness.play_on_a_scripted_output();
    harness.run(vec![]);
    super::midi_input_tests::choose_by_keys(&mut harness, "Keys");
    open(&mut harness);
    pick(&mut harness, &files, "b.evil", &text);
    harness.click("Record");
    super::front_end_browser_tests::frames_until_rendered(&mut harness);
    assert!(harness.app.recorder.is_some());
    read(&mut harness, &files, &text);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpenAgain)
    );
    answer(&mut harness, "No");
    assert!(harness.app.recorder.is_some(), "No keeps the take");
}

#[test]
fn a_save_to_a_new_file_clears_a_midi_link_and_one_to_a_kept_place_keeps_it() {
    let mut linked = three_notes();
    linked.source_midi = Some("song.mid".to_owned());
    let (mut harness, files) = elsewhere(linked.clone(), true);
    harness.app.source_midi = Some(PathBuf::from("song.mid"));
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    assert!(
        !files.script().bodies[0].contains("song.mid"),
        "not written"
    );
    assert!(
        harness.app.project.source_midi.is_some(),
        "kept until it completes"
    );
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "Saved a.evil. Its MIDI link was not kept in the copy."
    );
    assert!(harness.app.project.source_midi.is_none() && harness.app.source_midi.is_none());
    assert!(!harness.app.dirty);

    // A document whose link survives to a kept place: written, and said.
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    harness.app.project.source_midi = Some("song.mid".to_owned());
    harness.app.source_midi = Some(PathBuf::from("song.mid"));
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    assert!(files.script().bodies[1].contains("song.mid"));
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "Saved a.evil. Its linked MIDI file is not written in the browser yet."
    );
}

#[test]
fn what_is_read_is_judged_before_anything_is_adopted() {
    let text = text_of(&other_project());
    let cases: [(&str, u64, ReadAnswer, String); 5] = [
        (
            "a.evil",
            text.len() as u64,
            ReadAnswer::Read(vec![b' '; OPEN_LIMIT_BYTES as usize + 1]),
            "Could not open a.evil: it is larger than the browser opens (19 MiB).".to_owned(),
        ),
        (
            "a.evil",
            text.len() as u64 - 1,
            ReadAnswer::Read(text.as_bytes().to_vec()),
            "Could not open a.evil: it changed while it was being opened.".to_owned(),
        ),
        (
            "a.evil",
            2,
            ReadAnswer::Read(vec![0xff, 0xfe]),
            "Could not open a.evil: it is not a MIDI Evil project.".to_owned(),
        ),
        (
            "a.evil",
            1,
            ReadAnswer::Read(b"{".to_vec()),
            format!(
                "Could not open a.evil: {}.",
                Project::from_json("{").unwrap_err()
            ),
        ),
        (
            "a.evil",
            text.len() as u64,
            ReadAnswer::Failed("NotReadableError".to_owned()),
            "Could not open a.evil: NotReadableError.".to_owned(),
        ),
    ];
    for (name, size, read_answer, sentence) in cases {
        let (mut harness, files) = elsewhere(three_notes(), false);
        let before = harness.app.project.clone();
        open(&mut harness);
        files.answer_pick(Picked::Picked(HeldFile {
            number: 1,
            name: name.to_owned(),
            size,
        }));
        harness.run(vec![]);
        files.answer_read(read_answer);
        harness.run(vec![]);
        assert_eq!(harness.app.status, sentence);
        assert_eq!(harness.app.project, before);
        assert!(!harness.app.dirty, "a refusal leaves the work as it was");
        assert_eq!(files.script().let_go.len(), 1, "let go");
    }
}

#[test]
fn a_file_over_the_limit_by_its_size_is_refused_before_it_is_read() {
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    open(&mut harness);
    files.answer_pick(Picked::Picked(HeldFile {
        number: 3,
        name: "big.evil".to_owned(),
        size: OPEN_LIMIT_BYTES + 1,
    }));
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "Could not open big.evil: it is larger than the browser opens (19 MiB)."
    );
    assert!(!harness.app.question_is_open(), "nothing is asked");
    assert!(files.script().reads.is_empty());
    assert_eq!(files.script().let_go[0].number, 3);
}

#[test]
fn a_read_that_never_answers_is_said_at_its_deadline() {
    let (mut harness, files) = elsewhere(three_notes(), false);
    open(&mut harness);
    pick(&mut harness, &files, "a.evil", "{}");
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "Could not open a.evil: the browser did not give the file."
    );
    assert!(!files.read_held(), "the read is dropped");
}

#[test]
fn new_ends_an_open_wherever_it_has_got_to() {
    let text = text_of(&other_project());
    let (mut harness, files) = elsewhere(three_notes(), false);
    open(&mut harness);
    pick(&mut harness, &files, "b.evil", &text);
    assert!(files.read_held());
    new(&mut harness);
    assert!(!files.read_held(), "its read ignored");
    assert_eq!(files.script().let_go.len(), 1, "its file let go");
    open(&mut harness);
    new(&mut harness);
    assert!(!files.pick_held(), "its pick dropped");
}

#[test]
fn a_name_the_picker_refused_is_offered_as_untitled_next() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    harness.app.files.document_name_for_tests("con?.rmp");
    save(&mut harness);
    assert_eq!(files.script().saves[0].1, "con_.evil");
    files.answer_save(SaveAnswer::NameRefused);
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "Could not ask where to save con_.evil: the browser refused the name. Save again."
    );
    save(&mut harness);
    assert_eq!(files.script().saves[1].1, "Untitled.evil");
}

#[test]
fn a_picker_that_refused_to_open_is_said_once_with_the_download() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save(&mut harness);
    files.answer_save(SaveAnswer::Downloaded {
        name: "Untitled.evil".to_owned(),
        picker_refused: true,
    });
    let frame = spoken(&mut harness, vec![]);
    let said = everything_said(&mut harness);
    assert!(
        frame
            .announcement
            .iter()
            .chain(std::iter::once(&said))
            .any(|text| text.contains("The browser would not ask where to save")),
        "{said}"
    );
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::WasTheDownloadKept)
    );
}

#[test]
fn a_project_that_will_not_validate_asks_for_no_place() {
    let mut broken = three_notes();
    broken.tracks[0].notes[0].duration_ticks = 0;
    let (mut harness, files) = elsewhere(broken.clone(), true);
    let error = broken.validate().unwrap_err();
    save(&mut harness);
    assert!(files.script().saves.is_empty(), "no picker opened");
    assert_eq!(
        harness.app.status,
        format!("Could not save Untitled.evil: {error}.")
    );
}

#[test]
fn the_desktop_still_asks_through_its_dialogs() {
    let mut harness = Harness::new(three_notes());
    harness.focus_roll();
    harness.key(plain(egui::Key::Enter));
    harness.dialogs.answer(super::test_harness::Answer::No);
    command(&mut harness, StudioApp::new_project);
    let asked = harness.dialogs.take_asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].description.as_deref(),
        Some("Discard unsaved changes?")
    );
    assert!(!harness.app.question_is_open());
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; no new project."
    );
}

#[test]
fn a_project_the_application_was_made_with_is_offered_under_its_name() {
    let mut harness = browser(three_notes());
    harness.app.adopt_project(
        three_notes(),
        None,
        "three-notes.evil",
        super::files::Discard::NothingUnsaved,
    );
    let files = ScriptedFiles::default();
    harness.app.keep_files_elsewhere(Box::new(files.clone()));
    harness.run(vec![]);
    save(&mut harness);
    assert_eq!(
        files.script().saves.last().map(|(_, name)| name.clone()),
        Some("three-notes.evil".to_owned())
    );
}

#[test]
fn the_deadline_waits_while_a_place_is_chosen_or_the_changed_file_question_is_open() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    save(&mut harness);
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(
        harness.app.saving_elsewhere(),
        "a place still being chosen is the person's, not given up on"
    );
    assert_eq!(files.script().abandoned, 0);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Changed {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::ReplaceChangedFile),
        "the question is the person's, not given up on"
    );
    assert_eq!(files.script().abandoned, 0);
    answer(&mut harness, "Yes");
    harness.run(vec![]);
    assert_eq!(
        files.script().abandoned,
        1,
        "the write the Yes began is held to the deadline"
    );
}

#[test]
fn a_look_at_a_kept_place_that_never_answers_is_asked_about_as_a_changed_file() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    edit(&mut harness);
    save(&mut harness);
    assert_eq!(files.script().saves[1].0, SaveTo::Kept(SavePlace(1)));
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::ReplaceChangedFile)
    );
}

#[test]
fn a_second_save_to_a_kept_place_keeps_the_place() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    for count in 1..=2 {
        edit(&mut harness);
        save(&mut harness);
        assert_eq!(files.script().saves[count].0, SaveTo::Kept(SavePlace(1)));
        files.want(SaveWants::Body {
            name: "a.evil".to_owned(),
        });
        harness.run(vec![]);
        files.answer_save(SaveAnswer::Written {
            place: SavePlace(1),
            name: "a.evil".to_owned(),
        });
        harness.run(vec![]);
        harness.run(vec![]);
        assert_eq!(harness.app.status, "Saved a.evil.");
        assert!(files.script().forgotten.is_empty(), "the place is kept");
    }
}

#[test]
fn a_linked_project_keeps_its_link_through_every_save_that_does_not_complete() {
    for ending in ["No", "Cancelled", "Failed", "Abandoned"] {
        let mut linked = three_notes();
        linked.source_midi = Some("song.mid".to_owned());
        let (mut harness, files) = elsewhere(linked, true);
        harness.app.source_midi = Some(PathBuf::from("song.mid"));
        save(&mut harness);
        if ending == "Cancelled" {
            files.answer_save(SaveAnswer::Cancelled);
            harness.run(vec![]);
        } else {
            files.want(SaveWants::Body {
                name: "a.evil".to_owned(),
            });
            harness.run(vec![]);
            match ending {
                "No" => {
                    files.answer_save(SaveAnswer::Downloaded {
                        name: "a.evil".to_owned(),
                        picker_refused: false,
                    });
                    harness.run(vec![]);
                    answer(&mut harness, "No");
                }
                "Failed" => {
                    files.answer_save(SaveAnswer::Failed("the disk is full".to_owned()));
                    harness.run(vec![]);
                }
                _ => {
                    harness.app.files.deadline = Duration::ZERO;
                    harness.run(vec![]);
                }
            }
        }
        assert!(!harness.app.saving_elsewhere(), "{ending}: the save ended");
        assert_eq!(
            harness.app.project.source_midi.as_deref(),
            Some("song.mid"),
            "{ending}"
        );
        assert!(harness.app.source_midi.is_some(), "{ending}");
    }
    // Through a completion with an edit between: cleared, and unsaved by the edit.
    let mut linked = three_notes();
    linked.source_midi = Some("song.mid".to_owned());
    let (mut harness, files) = elsewhere(linked, true);
    harness.app.source_midi = Some(PathBuf::from("song.mid"));
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    edit(&mut harness);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(harness.app.project.source_midi.is_none() && harness.app.source_midi.is_none());
    assert!(harness.app.dirty);
    assert_eq!(
        harness.app.status,
        "Saved a.evil as it was when Save was pressed; later changes are unsaved. Its MIDI link \
         was not kept in the copy."
    );
}

#[test]
fn a_project_that_saves_to_more_than_the_limit_is_saved_and_said_so() {
    let mut project = three_notes();
    // A pattern no part uses: large text, nothing more to draw.
    let notes: Vec<_> = (0..200_000u64)
        .map(|index| note_at(60, index * 10, 10))
        .collect();
    project.patterns.push(evil_project::Pattern {
        length_ticks: 2_000_000,
        notes,
        ..Default::default()
    });
    assert!(text_of(&project).len() as u64 > OPEN_LIMIT_BYTES);
    let (mut harness, files) = elsewhere(project, true);
    save_written(&mut harness, &files, "large.evil", 1);
    assert!(!harness.app.dirty);
    assert_eq!(
        harness.app.status,
        "Saved large.evil. It is larger than the browser opens (19 MiB); open it in the desktop \
         application."
    );
}

#[test]
fn a_pick_replaced_by_a_second_open_is_dropped() {
    let text = text_of(&other_project());
    let (mut harness, files) = elsewhere(three_notes(), false);
    open(&mut harness);
    open(&mut harness);
    assert_eq!(files.script().picks.len(), 2);
    pick(&mut harness, &files, "b.evil", &text);
    assert_eq!(files.script().reads.len(), 1, "one file is read");
    read(&mut harness, &files, &text);
    assert!(harness.app.status.starts_with("Opened b.evil, "));
}

#[test]
fn a_question_a_settlement_opens_takes_no_click_or_key_of_its_own_frame() {
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    let project = harness.app.project.clone();
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: "a.evil".to_owned(),
        picker_refused: false,
    });
    // The settlement is taken at the frame's start; a click on Save project and Space arrive
    // in the same frame. New is an item of the Project menu, which takes a click of its own to
    // open, so Save project is the toolbar's one file command a single click reaches.
    let mut events = pointer_click_on(&harness, "Save project");
    events.push(plain(egui::Key::Space));
    harness.run(events);
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::WasTheDownloadKept),
        "the question is still open"
    );
    assert_eq!(files.script().saves.len(), 1, "no second save");
    assert!(harness.app.preview.is_none(), "nothing plays");
    assert_eq!(harness.app.project, project);
}

#[test]
fn keys_after_the_escape_that_answers_a_question_run_nothing_in_its_frame() {
    // No chord of the browser's opens a question, so a question is either open when a frame's
    // keys begin or opened by a click, after them; the keys that follow an answering Escape are
    // still the question's.
    let (mut harness, _files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    let project = harness.app.project.clone();
    new(&mut harness);
    harness.run(vec![
        plain(egui::Key::Escape),
        press(egui::Key::Z, CONTROL),
        plain(egui::Key::Space),
    ]);
    harness.run(vec![]);
    assert!(!harness.app.question_is_open());
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; no new project."
    );
    assert_eq!(harness.app.project, project, "no undo");
    assert!(harness.app.preview.is_none() && harness.app.render_job.is_none());
}

#[test]
fn a_file_waiting_on_a_save_is_decided_once_new_is_answered_either_way() {
    let text = text_of(&other_project());
    for reply in ["No", "Yes"] {
        let (mut harness, files) = elsewhere(three_notes(), true);
        edit(&mut harness);
        save(&mut harness);
        open(&mut harness);
        pick(&mut harness, &files, "b.evil", &text);
        files.want(SaveWants::Body {
            name: "a.evil".to_owned(),
        });
        harness.run(vec![]);
        // An edit during the write, then the write closes in the frame New is clicked in.
        edit(&mut harness);
        harness.click("Project");
        harness.run(vec![]);
        files.answer_save(SaveAnswer::Written {
            place: SavePlace(1),
            name: "a.evil".to_owned(),
        });
        harness.click("New");
        harness.run(vec![]);
        assert_eq!(
            asking(&harness),
            Some(super::question::Asking::DiscardForNew)
        );
        answer(&mut harness, reply);
        if reply == "No" {
            assert_eq!(
                asking(&harness),
                Some(super::question::Asking::DiscardForOpen),
                "the waiting file is asked about once New is answered"
            );
        } else {
            assert!(!harness.app.question_is_open());
            assert_eq!(
                files.script().let_go.last().map(|file| file.name.as_str()),
                Some("b.evil"),
                "the new project ends the Open: its file let go"
            );
        }
        assert!(files.script().reads.is_empty());
    }
}

#[test]
fn a_file_picked_or_new_asked_for_in_the_frame_a_save_completes_waits_for_its_verdict() {
    let text = text_of(&other_project());
    // A file given in the frame the write closes: read without a question, the work being
    // saved, and only after the save is said.
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    open(&mut harness);
    save(&mut harness);
    assert!(!files.pick_held(), "the Save dropped the pick");
    open(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    files.pick_text(1, "b.evil", &text);
    let said = said_over_two_frames(&mut harness);
    assert!(
        !harness.app.question_is_open(),
        "nothing unsaved is asked about"
    );
    let saved = said.find("Saved a.evil.").expect("the save is said");
    let opening = said.find("Opening b.evil…").expect("the file is read");
    assert!(saved < opening, "the ending is said first: {said}");
    // New asked for in the frame the write closes: no question over saved work, and said after
    // the save.
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.click("Project");
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    let first = spoken_click(&mut harness, "New")
        .announcement
        .unwrap_or_default();
    let said = format!("{first} | {}", said_over_two_frames(&mut harness));
    assert!(!harness.app.question_is_open(), "{said}");
    let saved = said.find("Saved a.evil.").expect("the save is said");
    let made = said.find("New project").expect("the new project is said");
    assert!(saved < made, "{said}");
}

#[test]
fn a_look_that_never_answers_writes_on_yes_and_keeps_the_place_on_no() {
    for reply in ["Yes", "No"] {
        let (mut harness, files) = elsewhere(three_notes(), true);
        save_written(&mut harness, &files, "a.evil", 1);
        edit(&mut harness);
        save(&mut harness);
        harness.app.files.deadline = Duration::ZERO;
        harness.run(vec![]);
        harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
        assert_eq!(
            asking(&harness),
            Some(super::question::Asking::ReplaceChangedFile)
        );
        answer(&mut harness, reply);
        if reply == "Yes" {
            assert_eq!(files.script().replaced, 1);
            assert_eq!(files.script().bodies.len(), 2, "the body is given");
            assert_eq!(harness.app.status, "Saving a.evil…");
        } else {
            assert_eq!(harness.app.status, "Not saved.");
            assert!(!harness.app.saving_elsewhere());
            assert!(files.script().forgotten.is_empty(), "the place is kept");
            save(&mut harness);
            assert_eq!(files.script().saves[2].0, SaveTo::Kept(SavePlace(1)));
        }
    }
}

#[test]
fn an_ending_is_said_before_what_it_lets_begin_and_a_question_last() {
    let text = text_of(&other_project());
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    save(&mut harness);
    open(&mut harness);
    pick(&mut harness, &files, "b.evil", &text);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: "a.evil".to_owned(),
        picker_refused: false,
    });
    harness.run(vec![]);
    let first = spoken_click(&mut harness, "No")
        .announcement
        .unwrap_or_default();
    let said = format!("{first} | {}", said_over_two_frames(&mut harness));
    let ended = said
        .find("a.evil was not marked as saved.")
        .expect("the ending");
    let asked = said
        .find("Unsaved changes. Discard unsaved changes?")
        .expect("the question");
    assert!(ended < asked, "{said}");
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpen)
    );
    assert!(
        harness.app.status.contains("Discard unsaved changes?"),
        "the status shows the question while it is open: {}",
        harness.app.status
    );
}

#[test]
fn an_abandoned_write_settling_while_a_question_is_open_is_said_once_it_closes() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    new(&mut harness);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForNew)
    );
    files.settle_abandoned(false);
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(harness.app.status.contains("Discard unsaved changes?"));
    assert_eq!(
        files.abandoned_unsettled(),
        1,
        "not asked while the question is open"
    );
    answer(&mut harness, "No");
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "The earlier save of a.evil did not finish."
    );
    assert_eq!(files.abandoned_unsettled(), 0);
}

#[test]
fn with_a_window_open_tab_stays_between_the_buttons_and_the_window_takes_no_click() {
    // A question a settlement opens, with a click on a window's button in its own frame: the
    // window is disabled before the question's modal layer can keep the pointer from it.
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    harness.app.show_about = true;
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(harness.enabled("Start composing"));
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: "a.evil".to_owned(),
        picker_refused: false,
    });
    let status = harness.app.status.clone();
    harness.run(pointer_click_on(&harness, "Start composing"));
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::WasTheDownloadKept)
    );
    assert!(
        harness.app.show_about,
        "the window's button was not pressed"
    );
    assert!(
        !harness.app.status.contains("The piano roll is open") && harness.app.status != status,
        "{}",
        harness.app.status
    );
    assert!(
        !harness.enabled("Start composing"),
        "the window is disabled behind the question"
    );
    // Tab and Shift+Tab go between Yes and No, with a window behind them.
    let yes = harness.node("Yes").0;
    let no = harness.node("No").0;
    let focused = |harness: &Harness| harness.focused().map(|widget| widget.accesskit_id());
    assert_eq!(focused(&harness), Some(no));
    for (key, expected) in [
        (plain(egui::Key::Tab), yes),
        (plain(egui::Key::Tab), no),
        (press(egui::Key::Tab, egui::Modifiers::SHIFT), yes),
        (press(egui::Key::Tab, egui::Modifiers::SHIFT), no),
    ] {
        harness.run(vec![key]);
        harness.run(vec![]);
        assert_eq!(focused(&harness), Some(expected));
    }
    harness.run(pointer_click_on(&harness, "Start composing"));
    harness.run(vec![]);
    assert_eq!(focused(&harness), Some(no), "a click behind takes nothing");
    assert!(harness.app.question_is_open() && harness.app.show_about);
}

#[test]
fn the_help_says_how_the_platform_saves_now() {
    let notes = |harness: &mut Harness| {
        harness.run(vec![]);
        harness
            .node("Keyboard notes, one chord a line")
            .1
            .value()
            .unwrap_or_default()
            .to_owned()
    };
    let (mut harness, files) = elsewhere(three_notes(), true);
    harness.app.show_key_help = true;
    harness.run(vec![]);
    let said = notes(&mut harness);
    assert!(
        said.contains("Saving\nSave writes the file you chose\n"),
        "{said}"
    );
    // A picker that refused to open turns the front end to downloads for the visit.
    files.script().writes = false;
    let said = notes(&mut harness);
    assert!(
        said.contains("Saving\nSave downloads the file, and asks whether you kept it\n"),
        "{said}"
    );
    assert!(said.contains("the last save wins"));
}

#[test]
fn a_question_asked_by_anothers_answer_gives_focus_back_where_the_first_would_have() {
    let text = text_of(&other_project());
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    save(&mut harness);
    open(&mut harness);
    pick(&mut harness, &files, "b.evil", &text);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    // Focus on a control that stays drawn and is not the view's main surface.
    let button = harness.node("Save project").0;
    harness.action(button, egui::accesskit::Action::Focus, None);
    harness.run(vec![]);
    assert_eq!(
        harness.focused().map(|widget| widget.accesskit_id()),
        Some(button)
    );
    files.answer_save(SaveAnswer::Downloaded {
        name: "a.evil".to_owned(),
        picker_refused: false,
    });
    harness.run(vec![]);
    answer(&mut harness, "No");
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpen)
    );
    harness.run(vec![]);
    answer(&mut harness, "No");
    harness.run(vec![]);
    assert_eq!(
        harness.focused().map(|widget| widget.accesskit_id()),
        Some(button),
        "focus is back on what had it before the first question"
    );
}

#[test]
fn a_save_of_a_document_no_longer_open_asks_nothing_and_changes_nothing() {
    // A name the picker refused does not change what the open document is offered as.
    let (mut harness, files) = elsewhere(three_notes(), true);
    save(&mut harness);
    harness.app.adopt_project(
        other_project(),
        None,
        "b.evil",
        super::files::Discard::NothingUnsaved,
    );
    harness.run(vec![]);
    files.answer_save(SaveAnswer::NameRefused);
    harness.run(vec![]);
    save(&mut harness);
    assert_eq!(files.script().saves[1].1, "b.evil");
    // A kept file found changed: said, not asked about.
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    edit(&mut harness);
    save(&mut harness);
    new(&mut harness);
    answer(&mut harness, "Yes");
    files.want(SaveWants::Changed {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    assert!(!harness.app.question_is_open());
    assert_eq!(
        harness.app.status,
        "a.evil was not saved: it has changed, and is no longer the open project."
    );
    assert!(!files.save_held() && !harness.app.saving_elsewhere());
    // A download: said, and no question whether it was kept.
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    new(&mut harness);
    answer(&mut harness, "Yes");
    files.answer_save(SaveAnswer::Downloaded {
        name: "a.evil".to_owned(),
        picker_refused: false,
    });
    harness.run(vec![]);
    assert!(!harness.app.question_is_open());
    assert_eq!(
        harness.app.status,
        "Downloaded a.evil; it is no longer the open project."
    );
    assert!(!harness.app.dirty && !harness.app.saving_elsewhere());
}

#[test]
fn an_abandoned_write_that_did_not_land_is_said_so() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    files.settle_abandoned(false);
    harness.run(vec![]);
    assert_eq!(
        harness.app.status,
        "The earlier save of a.evil did not finish."
    );
    assert!(harness.app.dirty);
}

#[test]
fn open_over_unsaved_work_answered_no_reads_nothing() {
    let text = text_of(&other_project());
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    open(&mut harness);
    assert_eq!(
        files.script().picks,
        vec![vec!["evil".to_owned(), "rmp".to_owned()]],
        "the pick is for projects"
    );
    pick(&mut harness, &files, "b.evil", &text);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpen)
    );
    assert!(
        files.script().reads.is_empty(),
        "asked before anything is read"
    );
    answer(&mut harness, "No");
    assert!(files.script().reads.is_empty(), "No reads nothing");
    assert_eq!(files.script().let_go.len(), 1, "and lets the file go");
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; nothing opened."
    );
}

#[test]
fn a_clean_document_being_written_is_work_the_page_must_not_let_go() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    assert!(!spoken(&mut harness, vec![]).unsaved);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    let frame = spoken(&mut harness, vec![]);
    assert!(!harness.app.dirty);
    assert!(frame.unsaved, "a write in flight is unsaved work");
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    assert!(!spoken(&mut harness, vec![]).unsaved);
}

#[test]
fn a_refused_picker_is_said_on_its_save_alone() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save(&mut harness);
    files.answer_save(SaveAnswer::Downloaded {
        name: "Untitled.evil".to_owned(),
        picker_refused: true,
    });
    harness.run(vec![]);
    answer(&mut harness, "No");
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "Untitled.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: "Untitled.evil".to_owned(),
        picker_refused: false,
    });
    let frame = spoken(&mut harness, vec![]);
    let said = frame.announcement.unwrap_or_default();
    assert!(!said.contains("would not ask where to save"), "{said}");
    assert!(said.starts_with("Was the file kept?"), "{said}");
}

#[test]
fn an_edit_and_its_undo_during_a_read_ask_again() {
    let text = text_of(&other_project());
    let (mut harness, files) = elsewhere(three_notes(), false);
    open(&mut harness);
    pick(&mut harness, &files, "b.evil", &text);
    let before = harness.app.project.clone();
    edit(&mut harness);
    undo(&mut harness);
    assert_eq!(harness.app.project, before, "the project is as it was");
    read(&mut harness, &files, &text);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForOpenAgain),
        "the undo history is work the Open was not allowed to discard"
    );
}

#[test]
fn the_question_whether_a_download_was_kept_has_no_deadline() {
    let (mut harness, files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    save_downloaded(&mut harness, &files, "a.evil");
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::WasTheDownloadKept)
    );
    assert_eq!(files.script().abandoned, 0);
    answer(&mut harness, "Yes");
    harness.run(vec![]);
    assert_eq!(harness.app.status, "Saved a.evil.");
    assert!(!harness.app.dirty);
}

#[test]
fn a_second_open_during_a_read_replaces_the_first() {
    let first = text_of(&other_project());
    let second = text_of(&three_notes());
    let (mut harness, files) = elsewhere(project_with(&[&[]]), false);
    open(&mut harness);
    files.pick_text(1, "a.evil", &first);
    harness.run(vec![]);
    assert!(files.read_held());
    open(&mut harness);
    assert!(!files.read_held(), "the first read is dropped");
    assert_eq!(files.script().dropped_reads, 1);
    assert_eq!(files.script().let_go[0].name, "a.evil", "its file let go");
    files.pick_text(2, "b.evil", &second);
    harness.run(vec![]);
    read(&mut harness, &files, &second);
    assert!(harness.app.status.starts_with("Opened b.evil, "));
    assert_eq!(harness.app.project, three_notes());
}

#[test]
fn a_save_as_cancelled_or_failed_keeps_the_place_a_save_would_write() {
    for ending in [
        SaveAnswer::Cancelled,
        SaveAnswer::Failed("no room".to_owned()),
    ] {
        let (mut harness, files) = elsewhere(three_notes(), true);
        save_written(&mut harness, &files, "a.evil", 1);
        save_as(&mut harness);
        assert_eq!(files.script().saves[1].0, SaveTo::Ask);
        files.answer_save(ending);
        harness.run(vec![]);
        assert!(files.script().forgotten.is_empty());
        save(&mut harness);
        assert_eq!(files.script().saves[2].0, SaveTo::Kept(SavePlace(1)));
    }
}

#[test]
fn an_undo_past_the_saved_project_during_a_write_leaves_it_unsaved() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    save(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    undo(&mut harness);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(harness.app.dirty);
    assert_eq!(
        harness.app.status,
        "Saved a.evil as it was when Save was pressed; later changes are unsaved."
    );
}

#[test]
fn a_second_save_while_a_place_is_chosen_is_refused() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save(&mut harness);
    save(&mut harness);
    save_as(&mut harness);
    assert_eq!(files.script().saves.len(), 1);
    assert_eq!(
        harness.app.status,
        "Still saving Untitled.evil; wait for it to finish."
    );
}

#[test]
fn a_tab_in_the_frame_a_question_opens_leaves_focus_on_no() {
    let (mut harness, _files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    harness.click("Project");
    harness.run(vec![]);
    let mut events = vec![plain(egui::Key::Tab)];
    events.extend(pointer_click_on(&harness, "New"));
    harness.run(events);
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::DiscardForNew)
    );
    let no = harness.node("No").0;
    assert_eq!(
        harness.focused().map(|widget| widget.accesskit_id()),
        Some(no),
        "the question opens on No"
    );
}

#[test]
fn focus_on_a_control_the_answer_removed_goes_to_the_views_main_surface() {
    // A later track's control, gone once New's Yes leaves one track.
    let (mut harness, _files) = elsewhere(project_with(&[&[], &[]]), false);
    harness.app.select_view(View::Song);
    harness.run(vec![]);
    harness.app.dirty = true;
    let second_track = harness.node("02   Track 2").0;
    harness.action(second_track, egui::accesskit::Action::Focus, None);
    harness.run(vec![]);
    assert_eq!(
        harness.focused().map(|widget| widget.accesskit_id()),
        Some(second_track)
    );
    new(&mut harness);
    answer(&mut harness, "Yes");
    harness.run(vec![]);
    assert_eq!(harness.app.project.tracks.len(), 1);
    assert!(harness.app.song.widget_id.is_some());
    assert_eq!(
        harness.focused(),
        harness.app.song.widget_id,
        "focus is on the Song view, not on the track that is gone"
    );
    // A menu's item, closed with the menu, and the question answered in the next frame.
    let (mut harness, _files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    harness.click("Project");
    harness.run(vec![]);
    let item = harness.node("New").0;
    harness.action(item, egui::accesskit::Action::Focus, None);
    harness.run(vec![]);
    harness.run(pointer_click_on(&harness, "New"));
    assert!(harness.app.question_is_open());
    harness.run(vec![plain(egui::Key::Escape)]);
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(
        harness.roll_focused(),
        "focus is on the roll, not on the menu's item: {:?}",
        harness.focused()
    );
}

#[test]
fn a_save_as_kept_as_a_download_leaves_no_place_to_write() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    save_as(&mut harness);
    files.answer_save(SaveAnswer::Downloaded {
        name: "b.evil".to_owned(),
        picker_refused: true,
    });
    harness.run(vec![]);
    answer(&mut harness, "Yes");
    assert!(
        harness.app.status.contains("Saved b.evil."),
        "{}",
        harness.app.status
    );
    assert_eq!(files.script().forgotten, vec![SavePlace(1)]);
    save(&mut harness);
    assert_eq!(
        files.script().saves[2],
        (SaveTo::Ask, "b.evil".to_owned()),
        "the next Save does not write a.evil's place"
    );
}

#[test]
fn a_chosen_file_not_known_free_of_an_abandoned_write_by_the_deadline_is_refused() {
    for document_open in [true, false] {
        let (mut harness, files) = elsewhere(three_notes(), true);
        edit(&mut harness);
        save(&mut harness);
        if !document_open {
            new(&mut harness);
            answer(&mut harness, "Yes");
        }
        files.choose("a.evil");
        harness.run(vec![]);
        harness.app.files.deadline = Duration::ZERO;
        harness.run(vec![]);
        harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
        assert!(!harness.app.saving_elsewhere(), "the save ended");
        assert!(!files.save_held());
        let expected = if document_open {
            "a.evil is still being written by an earlier save; choose another name."
        } else {
            "a.evil was not saved: an earlier save is still writing it; it is no longer the open \
             project."
        };
        assert_eq!(harness.app.status, expected);
    }
}

#[test]
fn a_look_at_a_kept_place_that_never_answers_while_an_abandoned_write_is_out_asks_nothing() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save_written(&mut harness, &files, "a.evil", 1);
    // Save As to the kept file itself, whose write never finishes: the place is still kept.
    edit(&mut harness);
    save_as(&mut harness);
    files.want(SaveWants::Body {
        name: "a.evil".to_owned(),
    });
    harness.run(vec![]);
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    assert_eq!(files.script().abandoned, 1);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    edit(&mut harness);
    save(&mut harness);
    assert_eq!(files.script().saves[2].0, SaveTo::Kept(SavePlace(1)));
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    assert_eq!(
        asking(&harness),
        None,
        "no question a Yes could write under"
    );
    assert!(!harness.app.saving_elsewhere() && !files.save_held());
    assert_eq!(
        harness.app.status,
        "a.evil is still being written by an earlier save; choose another name."
    );
    assert!(harness.app.dirty);
}

#[test]
fn the_offer_of_untitled_after_a_refused_name_outlasts_a_cancelled_chooser() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    harness.app.files.document_name_for_tests("con?.rmp");
    save(&mut harness);
    files.answer_save(SaveAnswer::NameRefused);
    harness.run(vec![]);
    for _ in 0..2 {
        save(&mut harness);
        assert_eq!(files.script().saves.last().unwrap().1, "Untitled.evil");
        files.answer_save(SaveAnswer::Cancelled);
        harness.run(vec![]);
    }
}

#[test]
fn the_deadline_does_not_count_while_a_person_chooses_a_place() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    save(&mut harness);
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.run(vec![]);
    assert!(harness.app.saving_elsewhere() && files.save_held());
}

#[test]
fn a_save_that_will_not_validate_keeps_the_chooser_and_the_name_to_offer() {
    let mut broken = three_notes();
    broken.tracks[0].notes[0].duration_ticks = 0;
    let (mut harness, files) = elsewhere(three_notes(), true);
    harness.app.files.document_name_for_tests("con?.rmp");
    save(&mut harness);
    files.answer_save(SaveAnswer::NameRefused);
    harness.run(vec![]);
    open(&mut harness);
    assert!(files.pick_held(), "the chooser is open");
    let good = harness.app.project.clone();
    harness.app.project = broken;
    save(&mut harness);
    assert!(
        harness
            .app
            .status
            .starts_with("Could not save Untitled.evil:")
    );
    assert!(files.pick_held(), "the chooser is still open");
    harness.app.project = good;
    save(&mut harness);
    assert_eq!(files.script().saves[1].1, "Untitled.evil");
}

#[test]
fn new_over_a_take_answered_yes_says_nothing_of_the_take_afterwards() {
    let midi = crate::midi_input::scripted::ScriptedMidi::new(
        crate::midi_ports::MidiStanding::Granted,
        crate::midi_ports::MidiStanding::Granted,
    );
    midi.set_ports(vec![crate::midi_input::scripted::port("a", "Keys")]);
    let mut harness = browser(project_with(&[&[]]));
    harness.read_midi_from(&midi);
    let files = ScriptedFiles::default();
    harness.app.keep_files_elsewhere(Box::new(files.clone()));
    harness.play_on_a_scripted_output();
    harness.run(vec![]);
    super::midi_input_tests::choose_by_keys(&mut harness, "Keys");
    harness.click("Record");
    super::front_end_browser_tests::frames_until_rendered(&mut harness);
    super::midi_input_tests::send_note(&midi, "a", 60);
    harness.run(vec![]);
    super::midi_input_tests::release_note(&midi, "a", 60);
    harness.run(vec![]);
    new(&mut harness);
    answer(&mut harness, "Yes");
    assert!(harness.app.recorder.is_none());
    assert_eq!(harness.app.recording_commit_status, None);
    assert_eq!(harness.app.completed_cancelled_status, None);
}

/// One way a save in flight is made to end.
type EndsTheSave = fn(&ScriptedFiles, &mut Harness);

#[test]
fn every_ending_of_a_save_of_a_document_no_longer_open_says_so_and_advises_nothing() {
    let endings: [(&str, EndsTheSave); 5] = [
        (
            "a.evil was not saved; it is no longer the open project.",
            |files, harness| {
                files.answer_save(SaveAnswer::Cancelled);
                harness.run(vec![]);
            },
        ),
        (
            "Could not save a.evil: no room; it is no longer the open project.",
            |files, harness| {
                files.answer_save(SaveAnswer::Failed("no room".to_owned()));
                harness.run(vec![]);
            },
        ),
        (
            "Could not save a.evil: the browser refused the name; it is no longer the open \
             project.",
            |files, harness| {
                files.answer_save(SaveAnswer::NameRefused);
                harness.run(vec![]);
            },
        ),
        (
            "a.evil was not saved: an earlier save is still writing it; it is no longer the open \
             project.",
            |files, harness| {
                files.want(SaveWants::SameAsAbandoned {
                    name: "a.evil".to_owned(),
                });
                harness.run(vec![]);
            },
        ),
        (
            "Could not confirm that a.evil was saved: the write did not finish; it is no longer \
             the open project.",
            |files, harness| {
                files.want(SaveWants::Body {
                    name: "a.evil".to_owned(),
                });
                harness.run(vec![]);
                harness.app.files.deadline = Duration::ZERO;
                harness.run(vec![]);
            },
        ),
    ];
    for (expected, ending) in endings {
        let (mut harness, files) = elsewhere(three_notes(), true);
        harness.app.files.document_name_for_tests("a.evil");
        edit(&mut harness);
        save(&mut harness);
        new(&mut harness);
        answer(&mut harness, "Yes");
        ending(&files, &mut harness);
        assert_eq!(harness.app.status, expected);
        assert!(!harness.app.saving_elsewhere());
    }
}

#[test]
fn escape_answering_a_question_takes_every_key_of_its_frame() {
    let (mut harness, _files) = elsewhere(three_notes(), false);
    edit(&mut harness);
    new(&mut harness);
    harness.run(vec![plain(egui::Key::Escape), plain(egui::Key::Space)]);
    harness.run(vec![]);
    assert!(!harness.app.question_is_open());
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; no new project."
    );
    assert!(
        harness.app.preview.is_none() && harness.app.render_job.is_none(),
        "nothing plays"
    );
}

#[test]
fn after_a_picker_refusal_the_help_says_a_chosen_file_is_still_written() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    files.script().picker_refused = true;
    harness.app.show_key_help = true;
    harness.run(vec![]);
    harness.run(vec![]);
    let notes = harness
        .node("Keyboard notes, one chord a line")
        .1
        .value()
        .unwrap_or_default()
        .to_owned();
    assert!(
        notes.contains(
            "Saving\nSave writes a file already chosen where it is, and downloads a new one, \
             asking whether you kept it\n"
        ),
        "{notes}"
    );
}
