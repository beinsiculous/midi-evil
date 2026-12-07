//! The browser's Load files… through whole frames of the application, run natively against files
//! a test picks and a worker the test harness inspects with: the pick and its refusals, the
//! inspections as one operation and what they refuse, the first file assigned to the track noted
//! at the answer and to no other, the loaded files satisfying references by their last
//! component, lasting across documents, given to renders and never to storage.

use super::files_elsewhere_tests::{command, edit, elsewhere};
use super::front_end_browser_tests::frames_until_rendered;
use super::front_end_tests::*;
use super::test_harness::*;
use super::*;
use crate::files_elsewhere::{FileKind, HeldFile, LOADED_LIMIT_BYTES, LOADED_PICK_LIMIT, Picked};
use crate::instruments::SoundKind;
use evil_project::{Instrument, Track};

/// What the next three frames announce, joined: the browser says an outcome a frame late, with
/// what came before it in the same breath.
fn said(harness: &mut Harness) -> String {
    let mut heard: Vec<String> = Vec::new();
    for _ in 0..3 {
        heard.extend(spoken(harness, vec![]).announcement);
    }
    heard.join(" ")
}

fn patch_named(name: &str, midi_program: Option<u8>) -> Vec<u8> {
    let mut patch = evil_synth::preset("lead").unwrap();
    patch.name = name.to_owned();
    patch.midi_program = midi_program;
    patch.send_gains = [0.25, 0.5];
    patch.to_json_pretty().unwrap().into_bytes()
}

/// A file picked as `number`, holding `bytes`, as the page holds it.
fn picked(number: u64, name: &str, bytes: Vec<u8>) -> HeldFile {
    let file = HeldFile {
        number,
        name: name.to_owned(),
        size: bytes.len() as u64,
    };
    hold_file_in_this_process(number, bytes);
    file
}

/// A project of three notes whose one synth names `reference`, and a second synth track.
fn naming(reference: &str) -> Project {
    let mut project = three_notes();
    project.instruments[0] = Instrument::synth("Lead", reference);
    let second = project
        .add_instrument(Instrument::synth("Second", "bass"))
        .unwrap();
    project
        .add_track(Track {
            name: "Second".to_owned(),
            instrument: second,
            notes: vec![note_at(48, 0, 480)],
            ..Track::default()
        })
        .unwrap();
    project
}

/// The browser's build with its files kept by a script whose inspections the worker's own make.
fn loading(project: Project) -> (Harness, ScriptedFiles) {
    let (harness, files) = elsewhere(project, true);
    files.script().inspects_in_this_process = true;
    (harness, files)
}

/// Load files… pressed, and its chooser answering with `chosen`: everything said after.
fn load(harness: &mut Harness, files: &ScriptedFiles, chosen: Vec<HeldFile>) -> String {
    command(harness, StudioApp::load_sound_files);
    files.answer_pick(Picked::Several(chosen));
    said(harness)
}

fn reference_of(harness: &Harness, track: usize) -> String {
    let instrument = harness.app.project.instrument_for_track(track).unwrap();
    evil_render::instrument_reference(&instrument.source)
        .1
        .to_owned()
}

fn let_go(files: &ScriptedFiles) -> Vec<u64> {
    files
        .script()
        .let_go
        .iter()
        .map(|file| file.number)
        .collect()
}

#[test]
fn a_patch_loaded_satisfies_the_folder_the_project_names_and_the_reference_is_kept() {
    let (mut harness, files) = loading(naming("patches/lead.json"));
    let heard = load(
        &mut harness,
        &files,
        vec![picked(7, "lead.json", patch_named("Lead", Some(5)))],
    );
    assert_eq!(files.script().several_picks, [FileKind::Patch]);
    assert_eq!(
        heard,
        "Loading sound files… Loaded 1 user instrument(s); Previous / Next cycles your library."
    );
    assert_eq!(reference_of(&harness, 0), "patches/lead.json");
    let instrument = harness.app.project.instrument_for_track(0).unwrap();
    assert_eq!(instrument.midi_program, Some(5));
    assert_eq!(instrument.send_gains, [0.25, 0.5]);
    assert!(
        harness.app.patch_lab.is_none(),
        "nothing of the file is drafted"
    );
    let listed: Vec<_> = harness
        .app
        .sound_choices(SoundKind::Synth)
        .into_iter()
        .filter(|sound| sound.user)
        .map(|sound| (sound.name, sound.reference))
        .collect();
    assert_eq!(
        listed,
        [("Lead".to_owned(), "patches/lead.json".to_owned())],
        "the reference and its file are one choice, under the name inside the file"
    );
    assert!(let_go(&files).is_empty(), "the loaded file stays held");
    assert!(harness.app.dirty);
    command(&mut harness, |app| {
        app.undo();
    });
    assert_eq!(
        harness
            .app
            .project
            .instrument_for_track(0)
            .unwrap()
            .midi_program,
        None,
        "the assignment is one undoable edit"
    );
}

#[test]
fn a_track_naming_no_file_of_the_kind_is_given_the_bare_name() {
    let (mut harness, files) = loading(naming("lead"));
    load(
        &mut harness,
        &files,
        vec![picked(7, "lead.json", patch_named("Lead", None))],
    );
    assert_eq!(reference_of(&harness, 0), "lead.json");
    assert_eq!(reference_of(&harness, 1), "bass", "no other instrument");
}

#[test]
fn files_refused_at_the_pick_are_let_go_unread_and_said_in_the_order_picked() {
    let (mut harness, files) = loading(naming("lead"));
    let big = HeldFile {
        number: 2,
        name: "big.json".to_owned(),
        size: LOADED_LIMIT_BYTES + 1,
    };
    let outcome = load(
        &mut harness,
        &files,
        vec![
            picked(1, "lead.txt", patch_named("Text", None)),
            big,
            picked(3, "lead.json", patch_named("Lead", None)),
            picked(4, "lead.json", patch_named("Other", None)),
            picked(5, "text.json", b"not a patch".to_vec()),
        ],
    );
    let inspected: Vec<u64> = files
        .script()
        .inspections
        .iter()
        .map(|(file, _)| file.number)
        .collect();
    assert_eq!(inspected, [3, 5], "only what was not refused is read");
    assert!(
        outcome.starts_with(
            "Loading sound files… Loaded 1 user instrument(s); Previous / Next cycles your library; lead.txt is not \
             a .json file; big.json is larger than the browser loads (64 MiB); lead.json was \
             picked more than once; could not load text.json: "
        ),
        "{outcome}"
    );
    assert!(outcome.ends_with('.'));
    let mut gone = let_go(&files);
    gone.sort_unstable();
    assert_eq!(gone, [1, 2, 4, 5]);
}

#[test]
fn a_pick_with_nothing_to_inspect_starts_nothing_and_one_of_too_many_is_refused_whole() {
    let (mut harness, files) = loading(naming("lead"));
    command(&mut harness, StudioApp::load_sound_files);
    files.answer_pick(Picked::Cancelled);
    assert_eq!(said(&mut harness), "Nothing loaded.");
    let too_many: Vec<HeldFile> = (0..=LOADED_PICK_LIMIT as u64)
        .map(|number| HeldFile {
            number,
            name: format!("{number}.json"),
            size: 10,
        })
        .collect();
    command(&mut harness, StudioApp::load_sound_files);
    files.answer_pick(Picked::Several(too_many));
    assert_eq!(
        said(&mut harness),
        "More than 64 files; load them in smaller groups."
    );
    assert_eq!(let_go(&files).len(), LOADED_PICK_LIMIT + 1);
    let outcome = load(
        &mut harness,
        &files,
        vec![HeldFile {
            number: 99,
            name: "kit.evilkit".to_owned(),
            size: 10,
        }],
    );
    assert_eq!(outcome, "Nothing loaded; kit.evilkit is not a .json file.");
    assert!(files.script().inspections.is_empty(), "no worker began");
    assert!(!harness.app.loading());
}

#[test]
fn the_first_file_goes_to_the_track_noted_at_the_answer_and_to_none_once_anything_was_edited() {
    let (mut harness, files) = elsewhere(naming("lead"), true);
    let lead = picked(7, "lead.json", patch_named("Lead", None));
    command(&mut harness, StudioApp::load_sound_files);
    files.answer_pick(Picked::Several(vec![lead.clone()]));
    harness.run(vec![]);
    assert!(files.inspection_held());
    // Another track selected meanwhile: the noted one is assigned.
    harness.app.select_sound_track(1);
    files.answer_inspection(inspected_in_this_process(
        &lead,
        evil_render::SourceKind::Patch,
    ));
    assert_eq!(
        said(&mut harness),
        "Loaded 1 user instrument(s); Previous / Next cycles your library."
    );
    assert_eq!(reference_of(&harness, 0), "lead.json");
    assert_eq!(reference_of(&harness, 1), "bass");
    // An edit and its undo meanwhile: nothing assigned, the file listed.
    harness.app.select_sound_track(0);
    let other = picked(8, "other.json", patch_named("Other", None));
    command(&mut harness, StudioApp::load_sound_files);
    files.answer_pick(Picked::Several(vec![other.clone()]));
    harness.run(vec![]);
    edit(&mut harness);
    command(&mut harness, |app| {
        app.undo();
    });
    files.answer_inspection(inspected_in_this_process(
        &other,
        evil_render::SourceKind::Patch,
    ));
    assert_eq!(
        said(&mut harness),
        "Loaded 1 user instrument(s) into your library; the track's sound is unchanged."
    );
    assert_eq!(reference_of(&harness, 0), "lead.json");
    assert!(
        harness
            .app
            .loaded_file_satisfying(SoundKind::Synth, "other.json")
            .is_some()
    );
}

#[test]
fn while_inspecting_new_open_save_and_a_second_load_are_refused_and_space_cancels() {
    let (mut harness, files) = elsewhere(naming("lead"), true);
    command(&mut harness, StudioApp::load_sound_files);
    files.answer_pick(Picked::Several(vec![
        picked(7, "lead.json", patch_named("Lead", None)),
        picked(8, "bass.json", patch_named("Bass", None)),
    ]));
    assert_eq!(said(&mut harness), "Loading sound files…");
    assert!(harness.app.loading());
    let refused = "Loading sound files; cancel it or wait for it to finish.";
    for run in [
        StudioApp::new_project as fn(&mut StudioApp),
        StudioApp::open_project,
        StudioApp::load_sound_files,
        StudioApp::save_project,
    ] {
        run(&mut harness.app);
        assert_eq!(said(&mut harness), refused);
    }
    assert!(!files.pick_held(), "no chooser was opened meanwhile");
    focus_roll_in_the_browser(&mut harness);
    harness.key(plain(egui::Key::Space));
    assert_eq!(harness.app.status, "Loading cancelled.");
    assert!(!harness.app.loading());
    assert_eq!(files.script().dropped_inspections, 1, "the worker ended");
    let mut gone = let_go(&files);
    gone.sort_unstable();
    assert_eq!(gone, [7, 8], "every file not yet listed is let go");
    assert!(
        harness
            .app
            .loaded_file_satisfying(SoundKind::Synth, "lead.json")
            .is_none()
    );
}

#[test]
fn a_chooser_left_open_refuses_nothing() {
    let (mut harness, files) = elsewhere(naming("lead"), true);
    command(&mut harness, StudioApp::load_sound_files);
    assert!(files.pick_held());
    assert!(!harness.app.loading(), "a chooser open is no operation");
    command(&mut harness, StudioApp::load_sound_files);
    assert!(files.pick_held(), "a second Load files… opens its own");
    assert_eq!(files.script().dropped_picks, 1, "and drops the first");
    command(&mut harness, StudioApp::save_project);
    assert!(files.save_held(), "Save goes on");
}

#[test]
fn a_later_file_of_one_name_replaces_the_earlier_and_one_file_serving_two_references_is_said() {
    let mut project = naming("patches/lead.json");
    project.instruments[1] = Instrument::synth("Second", "lead.json");
    let (mut harness, files) = loading(project);
    load(
        &mut harness,
        &files,
        vec![picked(7, "lead.json", patch_named("Lead", None))],
    );
    let outcome = load(
        &mut harness,
        &files,
        vec![picked(8, "lead.json", patch_named("Newer", None))],
    );
    assert_eq!(
        outcome,
        "Loading sound files… Loaded 1 user instrument(s); Previous / Next cycles your library; lead.json replaces \
         the one loaded before; lead.json serves both patches/lead.json and lead.json."
    );
    assert_eq!(let_go(&files), [7]);
    assert_eq!(
        harness
            .app
            .loaded_file_satisfying(SoundKind::Synth, "patches/lead.json")
            .map(|loaded| loaded.held.number),
        Some(8)
    );
}

#[test]
fn a_loaded_file_plays_is_checked_against_its_inspection_and_its_entry_survives_a_change() {
    let (mut harness, files) = loading(naming("patches/lead.json"));
    load(
        &mut harness,
        &files,
        vec![picked(7, "lead.json", patch_named("Lead", None))],
    );
    let output = harness.play_on_a_scripted_output();
    focus_roll_in_the_browser(&mut harness);
    harness.run(vec![plain(egui::Key::Space)]);
    let played = frames_until_rendered(&mut harness);
    assert!(
        played.iter().all(|line| !line.starts_with("Could not")),
        "{played:?}"
    );
    assert_eq!(output.plays(), 1);
    harness.run(vec![plain(egui::Key::Space)]);
    // Rewritten at the same length: only the CRC can tell.
    let mut rewritten = patch_named("Lead", None);
    let last = rewritten.len() - 3;
    rewritten[last] = b' ';
    hold_file_in_this_process(7, rewritten);
    harness.run(vec![plain(egui::Key::Space)]);
    assert_eq!(
        frames_until_rendered(&mut harness),
        [
            "Could not render audio: lead.json could not be read, or has changed; load it again \
          with Load files…."
        ]
    );
    assert!(
        harness
            .app
            .loaded_file_satisfying(SoundKind::Synth, "lead.json")
            .is_some(),
        "the entry stays, for the file to be put back"
    );
}

#[test]
fn loaded_files_last_across_documents_and_an_opened_one_is_told() {
    let (mut harness, files) = loading(naming("lead"));
    load(
        &mut harness,
        &files,
        vec![picked(7, "lead.json", patch_named("Lead", None))],
    );
    harness.app.adopt_project(
        naming("../elsewhere/lead.json"),
        None,
        "other.evil",
        super::files::Discard::Discarded,
    );
    assert!(said(&mut harness).ends_with(
        "Opened other.evil, 2 tracks; 1 of its sounds are files loaded earlier this visit."
    ));
    assert!(let_go(&files).is_empty());
}

#[test]
fn forgetting_lets_the_file_go_and_play_then_says_the_missing_file_with_its_remedy() {
    let (mut harness, files) = loading(naming("lead"));
    load(
        &mut harness,
        &files,
        vec![picked(7, "lead.json", patch_named("Lead", None))],
    );
    harness.app.open_sound_library();
    harness.run(vec![]);
    harness.run(vec![]);
    harness.click("Forget library entry");
    assert_eq!(harness.app.status, "Forgot Lead; load it again to use it.");
    assert_eq!(let_go(&files), [7]);
    harness.app.sounds.open = false;
    harness.run(vec![]);
    focus_roll_in_the_browser(&mut harness);
    harness.run(vec![plain(egui::Key::Space)]);
    assert_eq!(
        frames_until_rendered(&mut harness),
        [
            "Could not render audio: could not resolve instrument source lead.json: lead.json is \
          not among the files given; Load files… gives it."
        ]
    );
}

#[test]
fn previous_and_next_reach_each_sound_once_a_turn_past_a_kept_reference() {
    let (mut harness, files) = loading(naming("patches/lead.json"));
    load(
        &mut harness,
        &files,
        vec![
            picked(7, "lead.json", patch_named("Lead", None)),
            picked(8, "bass.json", patch_named("Bass", None)),
        ],
    );
    let choices = harness.app.sound_choices(SoundKind::Synth);
    let count = choices.len();
    let mut reached = Vec::new();
    for _ in 0..count {
        harness.app.cycle_sound(false);
        reached.push(reference_of(&harness, 0));
    }
    let mut distinct = reached.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), reached.len(), "{reached:?}");
    let leads = harness
        .app
        .sound_choices(SoundKind::Synth)
        .iter()
        .filter(|sound| sound.name == "Lead")
        .count();
    assert_eq!(leads, 1, "the library lists the lead once");
}

#[test]
fn next_and_previous_pass_two_project_references_to_one_loaded_file_as_one_sound() {
    let mut project = naming("a/lead.json");
    project.instruments[1] = Instrument::synth("Second", "b/lead.json");
    let (mut harness, files) = loading(project);
    load(
        &mut harness,
        &files,
        vec![
            picked(7, "lead.json", patch_named("Lead", None)),
            picked(8, "bass.json", patch_named("Bass", None)),
        ],
    );
    let leads = harness
        .app
        .sound_choices(SoundKind::Synth)
        .iter()
        .filter(|sound| sound.name == "Lead")
        .count();
    assert_eq!(leads, 1, "the two references and the file are one choice");
    for backwards in [false, true] {
        let count = harness.app.sound_choices(SoundKind::Synth).len();
        let mut reached = vec![reference_of(&harness, 0)];
        for _ in 0..2 * count {
            harness.app.cycle_sound(backwards);
            let now = reference_of(&harness, 0);
            assert_ne!(
                reached.last(),
                Some(&now),
                "{} stayed on {now} after {reached:?}",
                if backwards { "Previous" } else { "Next" }
            );
            reached.push(now);
        }
        assert!(
            reached.iter().any(|reference| reference == "bass.json"),
            "{reached:?}"
        );
        assert!(
            reached
                .iter()
                .any(|reference| reference.ends_with("lead.json")),
            "{reached:?}"
        );
    }
}

#[test]
fn a_file_forgotten_while_a_queued_render_sends_it_is_let_go_only_once_that_render_starts() {
    let (mut harness, files) = loading(naming("patches/lead.json"));
    load(
        &mut harness,
        &files,
        vec![picked(7, "lead.json", patch_named("Lead", None))],
    );
    harness.app.play(crate::platform::Platform::Browser);
    // Stop and Play in one frame: the second waits for the first's cancel.
    harness.app.cancel_active_render();
    harness.app.play(crate::platform::Platform::Browser);
    assert!(harness.app.queued_render.is_some());
    harness.app.forget_the_loaded(SoundKind::Synth, "lead.json");
    assert!(
        !let_go(&files).contains(&7),
        "the file was let go while the queued render waited"
    );
    for _ in 0..3 {
        spoken(&mut harness, vec![]);
        if harness.app.queued_render.is_none() {
            break;
        }
    }
    assert!(
        harness.app.queued_render.is_none(),
        "the queued render never started"
    );
    spoken(&mut harness, vec![]);
    assert!(
        let_go(&files).contains(&7),
        "the file was never let go once the queued render started"
    );
}

#[test]
fn a_file_forgotten_while_a_made_file_waits_for_its_place_is_let_go_once_it_is_not_waited_for() {
    let (mut harness, files) = loading(naming("patches/lead.json"));
    load(
        &mut harness,
        &files,
        vec![picked(7, "lead.json", patch_named("Lead", None))],
    );
    command(&mut harness, StudioApp::render_audio);
    harness.app.forget_the_loaded(SoundKind::Synth, "lead.json");
    spoken(&mut harness, vec![]);
    assert!(
        !let_go(&files).contains(&7),
        "the file was let go while the WAV waited for its place"
    );
    files.answer_save(crate::files_elsewhere::SaveAnswer::Cancelled);
    spoken(&mut harness, vec![]);
    spoken(&mut harness, vec![]);
    assert!(
        let_go(&files).contains(&7),
        "the file was never let go once the WAV ended"
    );
}

#[test]
fn the_browsers_library_is_neither_restored_nor_saved() {
    #[derive(Default)]
    struct Storage(std::collections::HashMap<String, String>);
    impl eframe::Storage for Storage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.into(), value);
        }
        fn flush(&mut self) {}
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
    }
    let mut desktop = crate::instruments::SoundBrowser::restore(None);
    desktop.remember(crate::instruments::Sound {
        name: "Kept".to_owned(),
        reference: "kept.json".to_owned(),
        kind: SoundKind::Synth,
        user: true,
    });
    let mut storage = Storage::default();
    desktop.save(&mut storage);
    assert!(!storage.0.is_empty(), "the desktop's key is present");
    let restored = crate::instruments::SoundBrowser::restore_for(
        crate::platform::Platform::Browser,
        Some(&storage),
    );
    assert!(
        restored
            .choices(&Project::new("Restored"), None, SoundKind::Synth)
            .iter()
            .all(|sound| !sound.user),
        "nothing restored"
    );
    let context = egui::Context::default();
    let mut app = StudioApp::create(&context, Some(&storage), LaunchOptions::default(), None);
    crate::platform::install(&context, crate::platform::Platform::Browser);
    app.sounds.remember(crate::instruments::Sound {
        name: "Loaded".to_owned(),
        reference: "loaded.json".to_owned(),
        kind: SoundKind::Synth,
        user: true,
    });
    let mut written = Storage::default();
    eframe::App::save(&mut app, &mut written);
    assert!(written.0.is_empty(), "nothing written: {:?}", written.0);
}
