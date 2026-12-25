//! The Pads view's files where files are kept elsewhere, through whole frames against files a test
//! gives: a bank opened and saved, a sound loaded into a pad and a pad saved, the bank of a track
//! whose kit is a loaded file, and every question about a bank that is not saved.

use evil_beats::DrumKit;

use super::files_elsewhere_tests::{asking, elsewhere};
use super::front_end_tests::{spoken, spoken_click};
use super::question::Asking;
use super::test_harness::*;
use super::*;
use crate::beats::BankCommand;
use crate::beats::cursor::PadCommand;
use crate::beats::tests::clicks;
use crate::files_elsewhere::{
    BANK_LIMIT_BYTES, BANK_SAMPLE_LIMIT, FileKind, HeldFile, Picked, ReadAnswer, SaveAnswer,
    SavePlace, SaveWants,
};
use crate::instruments::Sound;
use egui::Key;

/// Two drum tracks of an instrument each, the first given `kit`, and a synth track.
fn drums(kit: &str) -> Project {
    let mut project = project_with(&[
        &[note_at(36, 0, 480)],
        &[note_at(36, 0, 480)],
        &[note_at(60, 0, 480)],
    ]);
    for (track, name, kit) in [(0, "Drums", kit), (1, "Perc", "maxwell")] {
        let instrument = project
            .add_instrument(Instrument::drum_kit(name, kit))
            .unwrap();
        project.tracks[track].instrument = instrument;
        project.tracks[track].name = name.to_owned();
    }
    project
}

fn shown(kit: &str) -> (Harness, ScriptedFiles) {
    let (mut harness, files) = elsewhere(drums(kit), true);
    files.script().inspects_in_this_process = true;
    harness.app.select_view(View::Pads);
    harness.run(vec![]);
    harness.run(vec![]);
    (harness, files)
}

thread_local! {
    /// What each frame of this test announced, until `said` takes it.
    static HEARD: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A frame, what it announces kept for `said`.
pub(super) fn frame(harness: &mut Harness) {
    let announced = spoken(harness, vec![]).announcement;
    HEARD.with(|heard| heard.borrow_mut().extend(announced));
}

/// Everything announced since it was last asked, and in three frames more.
pub(super) fn said(harness: &mut Harness) -> String {
    for _ in 0..3 {
        frame(harness);
    }
    HEARD.with(std::cell::RefCell::take).join(" ")
}

pub(super) fn command(harness: &mut Harness, run: impl FnOnce(&mut StudioApp)) {
    run(&mut harness.app);
    frame(harness);
}

pub(super) fn click(harness: &mut Harness, label: &str) {
    let clicked = spoken_click(harness, label).announcement;
    HEARD.with(|heard| heard.borrow_mut().extend(clicked));
}

pub(super) fn answer(harness: &mut Harness, button: &str) {
    assert!(harness.app.question_is_open(), "a question is open");
    click(harness, button);
    frame(harness);
}

fn ask_for(harness: &mut Harness, what: BankCommand) {
    command(harness, |app| app.bank_command(what));
}

fn choose_pad(harness: &mut Harness, slot: usize) {
    command(harness, |app| {
        let moves = [
            (PadCommand::RowStart, 1),
            (PadCommand::Down, 3),
            (PadCommand::Up, slot / 4),
            (PadCommand::Right, slot % 4),
        ];
        for (command, times) in moves {
            for _ in 0..times {
                app.beats.cursor_key(command, &mut app.announcer);
            }
        }
        assert_eq!(app.beats.chosen_pad().0, slot);
    });
}

/// An edit of a pad, as a person makes one.
fn clear_pad(harness: &mut Harness, slot: usize) {
    choose_pad(harness, slot);
    if !has(harness, "Clear pad") {
        click(harness, "Edit pad page");
        frame(harness);
    }
    click(harness, "Clear pad");
    frame(harness);
    assert!(harness.app.beats.pad_in(slot).is_none());
    assert!(harness.app.beats.has_unsaved_changes());
}

fn has(harness: &Harness, label: &str) -> bool {
    harness
        .output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter())
        .any(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
}

fn named(name: &str) -> DrumKit {
    DrumKit {
        name: name.to_owned(),
        ..clicks()
    }
}

fn bytes_of(kit: &DrumKit) -> Vec<u8> {
    kit.to_json().unwrap().into_bytes()
}

pub(super) fn held(number: u64, name: &str, bytes: &[u8]) -> HeldFile {
    hold_file_in_this_process(number, bytes.to_vec());
    HeldFile {
        number,
        name: name.to_owned(),
        size: bytes.len() as u64,
    }
}

/// The chooser answers with a file, whose read is then held.
pub(super) fn pick(harness: &mut Harness, files: &ScriptedFiles, name: &str, bytes: &[u8]) {
    files.answer_pick(Picked::Picked(held(1, name, bytes)));
    frame(harness);
}

pub(super) fn read(harness: &mut Harness, files: &ScriptedFiles, bytes: Vec<u8>) {
    files.answer_read(ReadAnswer::Read(bytes));
    frame(harness);
}

/// `name` loaded for the visit, as Load files loads it.
fn load(harness: &mut Harness, files: &ScriptedFiles, number: u64, name: &str, kit: &DrumKit) {
    command(harness, StudioApp::load_sound_files);
    files.answer_pick(Picked::Several(vec![held(number, name, &bytes_of(kit))]));
    frame(harness);
}

fn kit_of(harness: &Harness, track: usize) -> String {
    let instrument = harness.app.project.instrument_for_track(track).unwrap();
    evil_render::instrument_reference(&instrument.source)
        .1
        .to_owned()
}

/// A place chosen as `name` for the save that is held, which wants its body.
pub(super) fn place(harness: &mut Harness, files: &ScriptedFiles, name: &str) {
    files.choose(name);
    frame(harness);
    if files.save_held() {
        files.want(SaveWants::Body {
            name: name.to_owned(),
        });
        frame(harness);
    }
}

pub(super) fn written(harness: &mut Harness, files: &ScriptedFiles, name: &str) {
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(9),
        name: name.to_owned(),
    });
    frame(harness);
    frame(harness);
}

pub(super) fn wav(frames: usize) -> Vec<u8> {
    let mut made = evil_synth::WavInPieces::new(false, 48_000, frames).unwrap();
    made.push(&vec![0.25; frames]);
    made.finish()
}

#[test]
fn a_bank_is_opened_through_the_page_read_once_and_its_file_let_go() {
    let (mut harness, files) = shown("maxwell");
    ask_for(&mut harness, BankCommand::Open);
    assert_eq!(files.script().picks, [vec!["evilkit".to_owned()]]);
    let bytes = bytes_of(&named("Mine"));
    pick(&mut harness, &files, "mine.evilkit", &bytes);
    assert_eq!(files.script().reads[0].1, bytes.len() as u64 + 1);
    said(&mut harness);
    read(&mut harness, &files, bytes);
    assert_eq!(harness.app.beats.kit().name, "Mine");
    assert_eq!(
        said(&mut harness),
        "Opened mine.evilkit, 16 pads with a sound. Save bank links it to track 1."
    );
    assert!(!harness.app.beats.has_unsaved_changes());
    assert_eq!(files.script().let_go.len(), 1);
    assert!(harness.app.files.operation_ended());
}

#[test]
fn a_bank_over_either_limit_is_refused_with_its_figure() {
    let (mut harness, files) = shown("maxwell");
    ask_for(&mut harness, BankCommand::Open);
    files.answer_pick(Picked::Picked(HeldFile {
        number: 1,
        name: "big.evilkit".to_owned(),
        size: BANK_LIMIT_BYTES + 1,
    }));
    let heard = said(&mut harness);
    assert!(
        heard.contains("big.evilkit") && heard.contains("48 MiB"),
        "{heard}"
    );
    assert!(files.script().reads.is_empty(), "refused unread");
    assert_eq!(files.script().let_go.len(), 1);

    // Two channels of half the limit and a frame: over it only if both are counted.
    let mut kit = named("Long");
    let pad = kit.pads[0].as_mut().unwrap();
    pad.voice.samples = vec![0.0; BANK_SAMPLE_LIMIT / 2 + 1].into();
    pad.voice.right_samples = Some(vec![0.0; BANK_SAMPLE_LIMIT / 2 + 1].into());
    let bytes = bytes_of(&kit);
    ask_for(&mut harness, BankCommand::Open);
    pick(&mut harness, &files, "long.evilkit", &bytes);
    said(&mut harness);
    read(&mut harness, &files, bytes);
    assert_eq!(
        said(&mut harness),
        "Could not open long.evilkit: it holds more than 2,880,000 samples, the most a bank may \
         hold here."
    );
    assert_ne!(harness.app.beats.kit().name, "Long");
}

#[test]
fn a_late_file_for_a_replaced_bank_changes_nothing_and_says_so() {
    for what in [BankCommand::Open, BankCommand::LoadPad] {
        let (mut harness, files) = shown("maxwell");
        ask_for(&mut harness, what);
        let (name, bytes) = if what == BankCommand::Open {
            ("mine.evilkit", bytes_of(&named("Mine")))
        } else {
            ("hat.wav", wav(100))
        };
        pick(&mut harness, &files, name, &bytes);
        ask_for(&mut harness, BankCommand::New);
        said(&mut harness);
        read(&mut harness, &files, bytes);
        let verb = if what == BankCommand::Open {
            "opened"
        } else {
            "loaded"
        };
        assert_eq!(
            said(&mut harness),
            format!("{name} was not {verb}: another bank is shown now.")
        );
        assert_eq!(harness.app.beats.kit().name, "Untitled Kit");
        assert!(harness.app.beats.kit().pads.iter().all(Option::is_none));
        assert!(!harness.app.question_is_open());
    }
}

#[test]
fn another_track_of_another_bank_is_another_place() {
    let (mut harness, files) = shown("maxwell");
    ask_for(&mut harness, BankCommand::LoadPad);
    let bytes = wav(100);
    pick(&mut harness, &files, "hat.wav", &bytes);
    command(&mut harness, |app| {
        app.select_sound_track(1);
    });
    let before = harness.app.beats.kit().clone();
    said(&mut harness);
    read(&mut harness, &files, bytes);
    assert_eq!(
        said(&mut harness),
        "hat.wav was not loaded: another bank is shown now."
    );
    assert_eq!(*harness.app.beats.kit(), before);
}

#[test]
fn a_pad_edited_while_its_file_was_read_is_asked_about_and_another_pads_edit_is_not() {
    for (edited, reply) in [(4, "No"), (4, "Yes"), (7, "")] {
        let (mut harness, files) = shown("maxwell");
        choose_pad(&mut harness, 4);
        ask_for(&mut harness, BankCommand::LoadPad);
        let bytes = wav(100);
        pick(&mut harness, &files, "hat.wav", &bytes);
        clear_pad(&mut harness, edited);
        read(&mut harness, &files, bytes);
        if reply.is_empty() {
            assert!(!harness.app.question_is_open());
        } else {
            assert_eq!(asking(&harness), Some(Asking::ReplaceWhatChanged));
            assert!(
                said(&mut harness).contains("Pad 5 changed while the file was read. Replace it?")
            );
            answer(&mut harness, reply);
        }
        let heard = said(&mut harness);
        if reply == "No" {
            assert!(harness.app.beats.pad_in(4).is_none());
            assert!(heard.contains("Kept pad 5. Nothing loaded."), "{heard}");
        } else {
            assert_eq!(harness.app.beats.pad_in(4).unwrap().voice.name, "hat");
        }
        assert!(harness.app.files.operation_ended());
    }
}

#[test]
fn a_bank_edited_while_another_was_read_is_asked_about() {
    for reply in ["No", "Yes"] {
        let (mut harness, files) = shown("maxwell");
        ask_for(&mut harness, BankCommand::Open);
        let bytes = bytes_of(&named("Mine"));
        pick(&mut harness, &files, "mine.evilkit", &bytes);
        clear_pad(&mut harness, 2);
        read(&mut harness, &files, bytes);
        assert_eq!(asking(&harness), Some(Asking::ReplaceWhatChanged));
        let heard = said(&mut harness);
        assert!(
            heard.contains("The bank changed while mine.evilkit was read. Replace it?"),
            "{heard}"
        );
        answer(&mut harness, reply);
        assert_eq!(harness.app.beats.kit().name == "Mine", reply == "Yes");
        assert_eq!(harness.app.beats.has_unsaved_changes(), reply == "No");
    }
}

#[test]
fn each_command_that_loses_an_unsaved_bank_asks_first_and_no_says_what_was_kept() {
    type Run = fn(&mut StudioApp);
    let library_kit = |app: &mut StudioApp| {
        let choices = app.sound_choices(crate::instruments::SoundKind::Kit);
        let current = app.selected_sound().unwrap();
        let other = choices
            .into_iter()
            .find(|sound| !sound.same_source(&current))
            .unwrap();
        app.assign_the_sound_chosen(other);
    };
    let commands: [(Run, &str); 7] = [
        (
            |app| app.bank_command(BankCommand::New),
            "Kept the unsaved bank.",
        ),
        (
            |app| app.bank_command(BankCommand::LabKit),
            "Kept the unsaved bank.",
        ),
        (
            |app| app.bank_command(BankCommand::Open),
            "Kept the unsaved bank.",
        ),
        (
            StudioApp::undo,
            "Kept the unsaved bank. Nothing was undone.",
        ),
        (
            StudioApp::remove_selected_track,
            "Kept the unsaved bank and its track.",
        ),
        (
            |app| app.cycle_sound(false),
            "Kept the unsaved bank. The track's sound is unchanged.",
        ),
        (
            library_kit,
            "Kept the unsaved bank. The track's sound is unchanged.",
        ),
    ];
    for (place, (run, kept)) in commands.into_iter().enumerate() {
        for reply in ["No", "Escape", "Yes"] {
            let (mut harness, files) = shown("maxwell");
            load(&mut harness, &files, 5, "loaded.evilkit", &named("Loaded"));
            frame(&mut harness);
            read(&mut harness, &files, bytes_of(&named("Loaded")));
            harness.app.sounds.collection = crate::instruments::Collection::All;
            clear_pad(&mut harness, 3);
            let edited = harness.app.beats.kit().clone();
            let project = harness.app.project.clone();
            said(&mut harness);
            command(&mut harness, run);
            assert_eq!(asking(&harness), Some(Asking::LoseADraft), "{place}");
            assert_eq!(
                *harness.app.beats.kit(),
                edited,
                "{place}: nothing before the answer"
            );
            assert!(files.script().picks.len() == 1, "{place}: no chooser yet");
            said(&mut harness);
            if reply == "Escape" {
                let announced = spoken(&mut harness, vec![plain(Key::Escape)]).announcement;
                HEARD.with(|heard| heard.borrow_mut().extend(announced));
            } else {
                answer(&mut harness, reply);
            }
            if reply == "Yes" {
                assert!(!harness.app.question_is_open(), "{place}: asked once");
                let opens = place == 2;
                assert_eq!(files.script().picks.len() == 2, opens, "{place}");
                assert_eq!(*harness.app.beats.kit() != edited, !opens, "{place}");
            } else {
                let heard = said(&mut harness);
                assert!(heard.starts_with(kept), "{place}, {reply}: {heard}");
                assert_eq!(*harness.app.beats.kit(), edited, "{place}");
                assert_eq!(harness.app.project, project, "{place}");
                assert!(harness.app.beats.has_unsaved_changes());
            }
        }
    }
}

#[test]
fn a_saved_bank_is_the_loaded_file_of_its_name_and_the_kit_of_its_track() {
    let (mut harness, files) = shown("maxwell");
    clear_pad(&mut harness, 0);
    said(&mut harness);
    harness.key(press(Key::S, CONTROL));
    assert_eq!(files.script().save_kinds, [FileKind::Kit]);
    place(&mut harness, &files, "drums.evilkit");
    let (file, bytes) = files.script().held.last().unwrap().clone();
    assert_eq!(files.script().held_bodies, std::slice::from_ref(&file));
    let saved = DrumKit::from_json(std::str::from_utf8(&bytes).unwrap()).unwrap();
    assert_eq!(saved, *harness.app.beats.kit());
    said(&mut harness);
    written(&mut harness, &files, "drums.evilkit");
    assert_eq!(
        said(&mut harness),
        "Saved drums.evilkit. Load it again with this project next time."
    );
    assert_eq!(kit_of(&harness, 0), "drums.evilkit");
    assert_eq!(kit_of(&harness, 1), "maxwell");
    assert!(harness.app.dirty);
    assert!(!harness.app.beats.has_unsaved_changes());
    let loaded = harness
        .app
        .loaded_file_satisfying(crate::instruments::SoundKind::Kit, "drums.evilkit")
        .unwrap();
    assert_eq!(loaded.held.number, file.number);
    assert!(!files.script().let_go.contains(&file), "it stays loaded");
    assert!(!files.read_held(), "what is shown is not read again");
}

#[test]
fn a_save_that_ends_after_an_edit_leaves_the_bank_unsaved() {
    let (mut harness, files) = shown("maxwell");
    clear_pad(&mut harness, 0);
    ask_for(&mut harness, BankCommand::Save);
    place(&mut harness, &files, "drums.evilkit");
    clear_pad(&mut harness, 1);
    said(&mut harness);
    written(&mut harness, &files, "drums.evilkit");
    assert_eq!(
        said(&mut harness),
        "Saved drums.evilkit. Load it again with this project next time. The bank was edited \
         since and is still unsaved."
    );
    assert!(harness.app.beats.has_unsaved_changes());
    assert!(harness.app.beats.pad_in(1).is_none(), "the edit stands");
    let (_, bytes) = files.script().held.last().unwrap().clone();
    let saved = DrumKit::from_json(std::str::from_utf8(&bytes).unwrap()).unwrap();
    assert!(saved.pads[1].is_some(), "the file is the bank as it was");
}

#[test]
fn a_bank_saved_is_linked_to_the_track_it_was_begun_for_or_to_none() {
    for gone in [false, true] {
        let (mut harness, files) = shown("maxwell");
        clear_pad(&mut harness, 0);
        ask_for(&mut harness, BankCommand::Save);
        place(&mut harness, &files, "drums.evilkit");
        if gone {
            command(&mut harness, StudioApp::remove_selected_track);
            answer(&mut harness, "Yes");
        } else {
            command(&mut harness, |app| {
                app.select_sound_track(1);
            });
        }
        said(&mut harness);
        written(&mut harness, &files, "drums.evilkit");
        let heard = said(&mut harness);
        if gone {
            assert_eq!(
                heard,
                "Saved drums.evilkit, but its track is gone, so nothing is linked."
            );
            assert_eq!(kit_of(&harness, 0), "maxwell");
        } else {
            assert_eq!(kit_of(&harness, 0), "drums.evilkit");
            assert_eq!(kit_of(&harness, 1), "maxwell");
            assert!(
                !harness.app.has_sound_drafts(),
                "the bank kept for the first track is all in its file"
            );
        }
    }
}

#[test]
fn a_name_that_is_other_tracks_kit_is_asked_about_and_no_goes_back_to_the_name() {
    for reply in ["No", "Yes"] {
        let (mut harness, files) = shown("maxwell");
        let own = harness.app.project.tracks[1].instrument;
        harness.app.project.instruments[own].source = InstrumentSource::DrumKit {
            kit: "kits/drums.evilkit".into(),
            base_note: 36,
        };
        let mut fills = harness.app.project.tracks[1].clone();
        fills.name = "Fills".into();
        harness.app.project.add_track(fills).unwrap();
        clear_pad(&mut harness, 0);
        ask_for(&mut harness, BankCommand::Save);
        place(&mut harness, &files, "drums.evilkit");
        assert_eq!(asking(&harness), Some(Asking::ReplaceTheSoundOfOthers));
        assert!(
            files.script().held_bodies.is_empty(),
            "nothing is written yet"
        );
        let heard = said(&mut harness);
        assert!(
            heard.contains(
                "drums.evilkit is also the kit of Perc and Fills. Replace it for them too?"
            ),
            "{heard}"
        );
        answer(&mut harness, reply);
        frame(&mut harness);
        if reply == "No" {
            assert!(!files.save_held());
            assert_eq!(files.script().held_bodies.len(), 0);
            let focused = harness.focused().and_then(|widget| harness.node_of(widget));
            assert_eq!(focused.unwrap().label(), Some("Bank name"));
            assert!(harness.app.beats.has_unsaved_changes());
        } else {
            written(&mut harness, &files, "drums.evilkit");
            assert_eq!(kit_of(&harness, 1), "kits/drums.evilkit");
            assert_eq!(kit_of(&harness, 0), "drums.evilkit");
        }
    }
}

#[test]
fn a_downloaded_bank_is_saved_only_if_it_was_kept() {
    for reply in ["No", "Yes"] {
        let (mut harness, files) = shown("maxwell");
        clear_pad(&mut harness, 0);
        ask_for(&mut harness, BankCommand::Save);
        files.want(SaveWants::Body {
            name: "Kit.evilkit".into(),
        });
        frame(&mut harness);
        files.answer_save(SaveAnswer::Downloaded {
            name: "Kit.evilkit".into(),
            picker_refused: false,
        });
        frame(&mut harness);
        assert_eq!(asking(&harness), Some(Asking::WasTheDownloadKept));
        answer(&mut harness, reply);
        frame(&mut harness);
        let kept = reply == "Yes";
        assert_eq!(kit_of(&harness, 0) == "Kit.evilkit", kept);
        assert_eq!(harness.app.beats.has_unsaved_changes(), !kept);
        assert!(harness.app.files.operation_ended());
    }
}

#[test]
fn a_bank_saved_under_a_name_no_bank_is_loaded_by_is_refused_unwritten() {
    let (mut harness, files) = shown("maxwell");
    ask_for(&mut harness, BankCommand::Save);
    place(&mut harness, &files, "drums.txt");
    assert_eq!(
        said(&mut harness),
        "Could not save drums.txt: a bank's name ends in .evilkit. Save it again."
    );
    assert!(files.script().held.is_empty());
}

#[test]
fn a_pads_wav_is_rendered_a_piece_a_frame_and_is_the_whole_strike() {
    let (mut harness, files) = shown("maxwell");
    // Four octaves down, sixteen times as long: more than one frame's piece.
    let pad = harness.app.beats.kit().pads[0].as_mut().unwrap();
    pad.voice.samples = vec![0.5; 100_000].into();
    pad.voice.right_samples = None;
    pad.voice.tuning_semitones = -48.0;
    let pad = pad.clone();
    choose_pad(&mut harness, 0);
    ask_for(&mut harness, BankCommand::SavePad);
    assert!(
        harness
            .app
            .transport_refused_by_an_operation(true)
            .is_none(),
        "Record goes on while its place is chosen"
    );
    place(&mut harness, &files, "strike.wav");
    assert!(files.script().held.is_empty(), "one frame did not make it");
    said(&mut harness);
    command(&mut harness, StudioApp::open_project);
    ask_for(&mut harness, BankCommand::LoadPad);
    let heard = said(&mut harness);
    assert!(heard.contains("Still saving strike.wav"), "{heard}");
    for _ in 0..2_000 {
        if !files.script().held.is_empty() {
            break;
        }
        frame(&mut harness);
    }
    let (_, bytes) = files.script().held.last().unwrap().clone();
    assert_eq!(bytes, evil_beats::StrikeWav::new(&pad).unwrap().finish());
    said(&mut harness);
    written(&mut harness, &files, "strike.wav");
    assert!(said(&mut harness).ends_with("saved as strike.wav."));
    assert_eq!(files.script().let_go.len(), 1, "and its bytes let go");
}

#[test]
fn leaving_the_view_drops_a_pads_wav() {
    let (mut harness, files) = shown("maxwell");
    choose_pad(&mut harness, 0);
    ask_for(&mut harness, BankCommand::SavePad);
    command(&mut harness, |app| {
        app.select_view(View::Song);
    });
    place(&mut harness, &files, "strike.wav");
    frame(&mut harness);
    let heard = said(&mut harness);
    assert!(
        heard.contains("Left the pads, so the pad was not saved."),
        "{heard}"
    );
    assert!(files.script().held.is_empty());
    assert!(!files.save_held());
}

#[test]
fn a_track_whose_kit_is_not_loaded_shows_no_bank_until_it_is() {
    let (mut harness, files) = shown("kits/drums.evilkit");
    let absent = "drums.evilkit is not loaded. Load it to play and edit this track's pads.";
    assert_eq!(harness.app.beats.why_none(), Some(absent));
    assert!(has(&harness, absent));
    assert!(!has(&harness, "Save bank"), "no bank is shown");
    assert!(!harness.app.beats.letters_play());
    harness.key(press(Key::S, CONTROL));
    assert!(!files.save_held(), "and none is saved");
    assert!(has(&harness, "Load files for this track"));

    let kit = named("Loaded");
    load(&mut harness, &files, 7, "drums.evilkit", &kit);
    frame(&mut harness);
    assert_eq!(harness.app.beats.why_none(), Some("Loading drums.evilkit."));
    read(&mut harness, &files, bytes_of(&kit));
    assert_eq!(harness.app.beats.why_none(), None);
    assert_eq!(harness.app.beats.kit().name, "Loaded");
    assert_eq!(kit_of(&harness, 0), "kits/drums.evilkit", "still named so");
    assert!(!harness.app.beats.has_unsaved_changes());
}

#[test]
fn a_reading_let_go_for_another_track_puts_nothing_there() {
    let (mut harness, files) = shown("drums.evilkit");
    command(&mut harness, |app| {
        app.select_sound_track(1);
    });
    clear_pad(&mut harness, 0);
    let unsaved = harness.app.beats.kit().clone();
    command(&mut harness, |app| {
        app.select_sound_track(0);
    });
    let kit = named("Loaded");
    load(&mut harness, &files, 7, "drums.evilkit", &kit);
    frame(&mut harness);
    assert!(files.read_held());
    command(&mut harness, |app| {
        app.select_sound_track(1);
    });
    assert!(!files.read_held(), "its reading is dropped");
    frame(&mut harness);
    assert_eq!(*harness.app.beats.kit(), unsaved);
}

#[test]
fn a_bank_begun_where_none_is_loaded_is_linked_when_it_is_saved() {
    let (mut harness, files) = shown("drums.evilkit");
    click(&mut harness, "New bank");
    frame(&mut harness);
    assert_eq!(harness.app.beats.why_none(), None);
    assert_eq!(harness.app.beats.kit().name, "Untitled Kit");
    assert_eq!(
        kit_of(&harness, 0),
        "drums.evilkit",
        "nothing is linked yet"
    );
    ask_for(&mut harness, BankCommand::Save);
    place(&mut harness, &files, "new.evilkit");
    written(&mut harness, &files, "new.evilkit");
    assert_eq!(kit_of(&harness, 0), "new.evilkit");
}

#[test]
fn a_loaded_kit_past_the_limit_is_not_shown_and_still_plays() {
    let (mut harness, files) = shown("drums.evilkit");
    let mut kit = named("Long");
    kit.pads[0].as_mut().unwrap().voice.samples = vec![0.0; BANK_SAMPLE_LIMIT + 1].into();
    load(&mut harness, &files, 7, "drums.evilkit", &kit);
    frame(&mut harness);
    read(&mut harness, &files, bytes_of(&kit));
    let why = harness.app.beats.why_none().unwrap();
    assert!(
        why.contains("2,880,000 samples") && why.ends_with("It still plays in the song."),
        "{why}"
    );
}

#[test]
fn an_open_allowed_over_a_bank_asks_again_once_the_bank_was_edited() {
    for edited in [false, true] {
        let (mut harness, files) = shown("maxwell");
        clear_pad(&mut harness, 0);
        command(&mut harness, StudioApp::open_project);
        let text = Project::new("Other").to_json_pretty().unwrap();
        pick(&mut harness, &files, "other.evil", text.as_bytes());
        answer(&mut harness, "Yes");
        if edited {
            clear_pad(&mut harness, 1);
        }
        read(&mut harness, &files, text.into_bytes());
        assert_eq!(
            asking(&harness),
            edited.then_some(Asking::DiscardForOpenAgain)
        );
    }
}

#[test]
fn loading_files_never_replaces_an_unsaved_bank() {
    let (mut harness, files) = shown("maxwell");
    clear_pad(&mut harness, 0);
    let unsaved = harness.app.beats.kit().clone();
    said(&mut harness);
    load(&mut harness, &files, 7, "drums.evilkit", &named("Loaded"));
    let heard = said(&mut harness);
    assert!(
        heard.contains("The track keeps its unsaved bank."),
        "{heard}"
    );
    assert_eq!(*harness.app.beats.kit(), unsaved);
    assert_eq!(kit_of(&harness, 0), "maxwell");
}

#[test]
fn a_sound_is_refused_past_what_the_bank_may_still_take() {
    let (mut harness, files) = shown("maxwell");
    let kit = harness.app.beats.kit();
    *kit = DrumKit::empty("Nearly full");
    kit.pads[1] = clicks().pads[1].take();
    kit.pads[1].as_mut().unwrap().voice.samples = vec![0.0; BANK_SAMPLE_LIMIT - 10].into();
    choose_pad(&mut harness, 0);
    for (frames, taken) in [(11, false), (10, true)] {
        ask_for(&mut harness, BankCommand::LoadPad);
        let bytes = wav(frames);
        pick(&mut harness, &files, "hat.wav", &bytes);
        said(&mut harness);
        read(&mut harness, &files, bytes);
        let heard = said(&mut harness);
        assert_eq!(harness.app.beats.pad_in(0).is_some(), taken, "{heard}");
        if !taken {
            assert_eq!(
                heard,
                "Could not load hat.wav: this bank has room for 10 samples of the 2,880,000 it \
                 may hold here, and the file has more."
            );
        }
    }
}

#[test]
fn an_effect_whose_tail_is_past_the_banks_limit_is_refused() {
    let (mut harness, _files) = shown("maxwell");
    let kit = harness.app.beats.kit();
    *kit = DrumKit::empty("Full");
    kit.pads[0] = clicks().pads[0].take();
    kit.pads[0].as_mut().unwrap().voice.samples = vec![0.1; BANK_SAMPLE_LIMIT].into();
    let before = kit.clone();
    harness
        .app
        .beats
        .choose_effect(crate::effect_ui::EffectType::Reverb);
    choose_pad(&mut harness, 0);
    click(&mut harness, "Edit pad page");
    frame(&mut harness);
    said(&mut harness);
    click(&mut harness, "Apply effect to sample");
    let heard = said(&mut harness);
    assert!(heard.contains("more than 2,880,000 samples"), "{heard}");
    assert!(*harness.app.beats.kit() == before);
    assert!(!harness.app.beats.has_unsaved_changes());
}

#[test]
fn the_pads_and_the_projects_files_refuse_each_other_in_one_slot() {
    let (mut harness, files) = shown("maxwell");
    ask_for(&mut harness, BankCommand::Open);
    let bytes = bytes_of(&named("Mine"));
    pick(&mut harness, &files, "mine.evilkit", &bytes);
    said(&mut harness);
    command(&mut harness, StudioApp::save_project_as);
    assert_eq!(files.script().saves.len(), 0);
    let heard = said(&mut harness);
    assert!(
        heard.contains("Opening mine.evilkit; wait for it to finish."),
        "{heard}"
    );
    read(&mut harness, &files, bytes);
    command(&mut harness, StudioApp::save_project_as);
    said(&mut harness);
    ask_for(&mut harness, BankCommand::Open);
    assert!(!files.pick_held());
    assert!(!said(&mut harness).is_empty());
}

#[test]
fn a_read_that_never_answers_ends_at_the_deadline() {
    let (mut harness, files) = shown("maxwell");
    ask_for(&mut harness, BankCommand::Open);
    pick(
        &mut harness,
        &files,
        "mine.evilkit",
        &bytes_of(&named("Mine")),
    );
    harness.app.files.deadline = std::time::Duration::ZERO;
    said(&mut harness);
    assert!(harness.app.files.operation_ended());
    assert_eq!(files.script().let_go.len(), 1);
}

const ANOTHER_SOUND: &str =
    "Saved drums.evilkit, but its track has another sound now, so nothing is linked.";
const TRACK_GONE: &str = "Saved drums.evilkit, but its track is gone, so nothing is linked.";

/// The first track's bank edited, and its save as drums.evilkit left with its write unanswered.
fn a_save_under_way(harness: &mut Harness, files: &ScriptedFiles) {
    clear_pad(harness, 0);
    ask_for(harness, BankCommand::Save);
    place(harness, files, "drums.evilkit");
    assert!(harness.app.making_a_file_elsewhere());
    said(harness);
}

/// An edit recorded for undo, as each is that is made while a frame is drawn.
fn in_a_frame(harness: &mut Harness, edit: impl FnOnce(&mut StudioApp)) {
    command(harness, |app| {
        app.begin_project_frame();
        edit(app);
        app.record_pending_edit();
    });
}

/// A click of a command that would lose the unsaved bank, and Yes.
fn click_and_lose_the_bank(harness: &mut Harness, label: &str) {
    click(harness, label);
    answer(harness, "Yes");
}

#[test]
fn a_kit_chosen_while_a_bank_is_written_stays() {
    let (mut harness, files) = shown("maxwell");
    a_save_under_way(&mut harness, &files);
    click_and_lose_the_bank(&mut harness, "Next sound");
    let chosen = kit_of(&harness, 0);
    assert_ne!(chosen, "maxwell");
    said(&mut harness);
    let (bound, bank) = (harness.app.beats_binding.clone(), harness.app.beats.state());
    harness.app.dirty = false;
    written(&mut harness, &files, "drums.evilkit");
    assert_eq!(kit_of(&harness, 0), chosen);
    assert_eq!(said(&mut harness), ANOTHER_SOUND);
    assert!(!harness.app.dirty);
    assert_eq!(harness.app.beats_binding, bound);
    assert_eq!(harness.app.beats.state(), bank);
}

#[test]
fn an_undo_of_the_kit_while_a_bank_is_written_stays_and_a_redo_brings_the_link_back() {
    for redone in [false, true] {
        let (mut harness, files) = shown("maxwell");
        click(&mut harness, "Next sound");
        frame(&mut harness);
        let chosen = kit_of(&harness, 0);
        a_save_under_way(&mut harness, &files);
        command(&mut harness, StudioApp::undo);
        answer(&mut harness, "Yes");
        assert_eq!(kit_of(&harness, 0), "maxwell");
        if redone {
            command(&mut harness, StudioApp::redo);
            assert_eq!(kit_of(&harness, 0), chosen);
        }
        said(&mut harness);
        written(&mut harness, &files, "drums.evilkit");
        if redone {
            assert_eq!(kit_of(&harness, 0), "drums.evilkit");
        } else {
            assert_eq!(kit_of(&harness, 0), "maxwell");
            assert_eq!(said(&mut harness), ANOTHER_SOUND);
        }
    }
}

#[test]
fn a_bank_is_not_linked_to_an_instrument_that_took_its_own_ones_number() {
    for (then, linked) in [("nothing", false), ("another", false), ("redo", true)] {
        let (mut harness, files) = shown("maxwell");
        in_a_frame(&mut harness, StudioApp::add_drum_track);
        frame(&mut harness);
        assert_eq!(harness.app.project.tracks.len(), 4);
        a_save_under_way(&mut harness, &files);
        command(&mut harness, StudioApp::undo);
        answer(&mut harness, "Yes");
        assert_eq!(harness.app.project.tracks.len(), 3);
        match then {
            "another" => {
                in_a_frame(&mut harness, StudioApp::add_drum_track);
                frame(&mut harness);
            }
            "redo" => command(&mut harness, StudioApp::redo),
            _ => {}
        }
        said(&mut harness);
        written(&mut harness, &files, "drums.evilkit");
        let heard = said(&mut harness);
        if linked {
            assert_eq!(kit_of(&harness, 3), "drums.evilkit");
        } else {
            assert_eq!(heard, TRACK_GONE, "{then}");
            for track in 0..harness.app.project.tracks.len() {
                assert_ne!(kit_of(&harness, track), "drums.evilkit", "{then}");
            }
        }
    }
}

#[test]
fn a_second_bank_saved_for_a_track_is_linked_after_the_first() {
    let (mut harness, files) = shown("maxwell");
    a_save_under_way(&mut harness, &files);
    written(&mut harness, &files, "drums.evilkit");
    assert_eq!(kit_of(&harness, 0), "drums.evilkit");
    clear_pad(&mut harness, 1);
    ask_for(&mut harness, BankCommand::Save);
    place(&mut harness, &files, "more.evilkit");
    said(&mut harness);
    written(&mut harness, &files, "more.evilkit");
    assert_eq!(kit_of(&harness, 0), "more.evilkit");
    assert_eq!(
        said(&mut harness),
        "Saved more.evilkit. Load it again with this project next time."
    );
}

#[test]
fn a_bank_saved_over_an_undo_that_leaves_its_kit_is_linked_and_read_back() {
    let (mut harness, files) = shown("maxwell");
    let own = harness.app.project.tracks[0].instrument;
    in_a_frame(&mut harness, |app| {
        app.project.instruments[own].gain = 0.5;
    });
    a_save_under_way(&mut harness, &files);
    command(&mut harness, StudioApp::undo);
    answer(&mut harness, "Yes");
    frame(&mut harness);
    assert!(
        harness.app.beats.pad_in(0).is_some(),
        "the track's own kit is shown again"
    );
    written(&mut harness, &files, "drums.evilkit");
    assert_eq!(kit_of(&harness, 0), "drums.evilkit");
    frame(&mut harness);
    assert!(!harness.app.beats.has_unsaved_changes());
    assert!(
        harness.app.kit_loaded.is_reading(),
        "the file linked is read, and not taken to be the kit shown"
    );
}

#[test]
fn a_sound_read_for_a_bank_whose_track_has_another_kit_since_is_dropped() {
    let (mut harness, files) = shown("maxwell");
    load(&mut harness, &files, 5, "mine.evilkit", &named("Mine"));
    command(&mut harness, |app| {
        app.select_sound_track(1);
    });
    load(&mut harness, &files, 6, "other.evilkit", &named("Other"));
    let sound = harness.app.selected_sound().unwrap();
    frame(&mut harness);
    ask_for(&mut harness, BankCommand::LoadPad);
    command(&mut harness, |app| {
        app.select_view(View::Song);
    });
    command(&mut harness, |app| {
        let mine = Sound {
            reference: "mine.evilkit".to_owned(),
            ..sound
        };
        assert!(app.assign_loaded_file(1, &mine));
    });
    let pads = harness.app.beats.kit().clone();
    said(&mut harness);
    let bytes = wav(8);
    files.answer_pick(Picked::Picked(held(9, "hat.wav", &bytes)));
    frame(&mut harness);
    assert_eq!(harness.app.beats.kit(), &pads);
    assert!(
        said(&mut harness).contains("hat.wav was not loaded: another bank is shown now."),
        "the sound was for the kit the track had"
    );
}

/// A bank of the built-in kit is being written as drums.evilkit when the kit loaded before under
/// that name is chosen for its track.
fn the_name_being_saved_chosen_meanwhile() -> (Harness, ScriptedFiles) {
    let (mut harness, files) = shown("maxwell");
    load(
        &mut harness,
        &files,
        5,
        "drums.evilkit",
        &named("As it was"),
    );
    let sound = harness.app.selected_sound().unwrap();
    let own = harness.app.project.tracks[0].instrument;
    in_a_frame(&mut harness, |app| {
        app.project.instruments[own].source = InstrumentSource::DrumKit {
            kit: "maxwell".into(),
            base_note: 36,
        };
    });
    frame(&mut harness);
    a_save_under_way(&mut harness, &files);
    command(&mut harness, |app| {
        let loaded = Sound {
            reference: "drums.evilkit".to_owned(),
            ..sound
        };
        assert!(app.assign_loaded_file(0, &loaded));
    });
    (harness, files)
}

#[test]
fn a_kit_chosen_meanwhile_under_the_name_saved_is_the_saved_bank() {
    let (mut harness, files) = the_name_being_saved_chosen_meanwhile();
    said(&mut harness);
    harness.app.dirty = false;
    written(&mut harness, &files, "drums.evilkit");
    assert_eq!(kit_of(&harness, 0), "drums.evilkit");
    assert!(!harness.app.dirty);
    let heard = said(&mut harness);
    assert!(
        heard.starts_with("Saved drums.evilkit. Load it again with this project next time."),
        "{heard}"
    );
    assert!(
        harness.app.kit_loaded.is_reading(),
        "the file just saved is read in the place of the one loaded before"
    );
}

#[test]
fn a_bank_begun_after_the_name_being_saved_was_chosen_stays() {
    let (mut harness, files) = the_name_being_saved_chosen_meanwhile();
    frame(&mut harness);
    ask_for(&mut harness, BankCommand::New);
    if harness.app.question_is_open() {
        answer(&mut harness, "Yes");
    }
    assert!(!harness.app.beats.has_unsaved_changes());
    let begun = harness.app.beats.bank();
    harness.app.dirty = false;
    written(&mut harness, &files, "drums.evilkit");
    frame(&mut harness);
    assert_eq!(kit_of(&harness, 0), "drums.evilkit");
    assert!(!harness.app.dirty);
    assert!(!harness.app.kit_loaded.is_reading());
    assert_eq!(harness.app.beats.bank(), begun);
}

fn go_to(harness: &mut Harness, view: View) {
    command(harness, |app| {
        app.select_view(view);
    });
}

/// The bytes written for `drums.evilkit`, given to the reading the view then begins.
fn read_the_file_written(harness: &mut Harness, files: &ScriptedFiles, bytes: &[u8]) {
    assert!(
        harness.app.kit_loaded.is_reading(),
        "the file linked is read"
    );
    read(harness, files, bytes.to_vec());
    frame(harness);
}

#[test]
fn a_bank_begun_by_hand_and_discarded_gives_way_to_the_file_saved_of_it() {
    for edited_late in [true, false] {
        let (mut harness, files) = shown("maxwell");
        let own = harness.app.project.tracks[0].instrument;
        in_a_frame(&mut harness, |app| {
            app.project.instruments[own].gain = 0.5;
        });
        ask_for(&mut harness, BankCommand::LabKit);
        a_save_under_way(&mut harness, &files);
        let bytes = bytes_of(&harness.app.beats.bank());
        if edited_late {
            clear_pad(&mut harness, 1);
        }
        go_to(&mut harness, View::Song);
        command(&mut harness, StudioApp::undo);
        answer(&mut harness, "Yes");
        written(&mut harness, &files, "drums.evilkit");
        assert_eq!(kit_of(&harness, 0), "drums.evilkit");
        go_to(&mut harness, View::Pads);
        read_the_file_written(&mut harness, &files, &bytes);
        assert!(harness.app.beats.pad_in(0).is_none());
        assert!(
            harness.app.beats.pad_in(1).is_some(),
            "the edit discarded is not in the file, nor in the view"
        );
        assert!(!harness.app.beats.has_unsaved_changes());
        assert!(!harness.app.has_sound_drafts());
    }
}

#[test]
fn a_clean_bank_left_for_another_track_gives_way_to_the_file_saved_meanwhile() {
    let (mut harness, files) = shown("maxwell");
    a_save_under_way(&mut harness, &files);
    let bytes = bytes_of(&harness.app.beats.bank());
    ask_for(&mut harness, BankCommand::New);
    answer(&mut harness, "Yes");
    go_to(&mut harness, View::Song);
    for track in [1, 0] {
        command(&mut harness, |app| {
            app.roll.select_track(track);
            app.sync_sound_drafts();
        });
    }
    assert!(
        harness.app.view() == View::Song,
        "the pads were not drawn since"
    );
    written(&mut harness, &files, "drums.evilkit");
    go_to(&mut harness, View::Pads);
    read_the_file_written(&mut harness, &files, &bytes);
    assert!(harness.app.beats.pad_in(1).is_some());
}

#[test]
fn a_bank_begun_by_hand_while_another_is_written_stays() {
    for command_given in [BankCommand::New, BankCommand::LabKit] {
        let (mut harness, files) = shown("maxwell");
        a_save_under_way(&mut harness, &files);
        ask_for(&mut harness, command_given);
        answer(&mut harness, "Yes");
        let begun = harness.app.beats.bank();
        go_to(&mut harness, View::Song);
        written(&mut harness, &files, "drums.evilkit");
        assert_eq!(kit_of(&harness, 0), "drums.evilkit");
        go_to(&mut harness, View::Pads);
        frame(&mut harness);
        assert!(!harness.app.kit_loaded.is_reading());
        assert_eq!(harness.app.beats.bank(), begun);
    }
}

#[test]
fn an_unsaved_bank_come_back_to_stays_though_its_own_save_is_not_linked() {
    let (mut harness, files) = shown("maxwell");
    a_save_under_way(&mut harness, &files);
    ask_for(&mut harness, BankCommand::LabKit);
    answer(&mut harness, "Yes");
    clear_pad(&mut harness, 1);
    for track in [1, 0] {
        command(&mut harness, |app| {
            app.select_sound_track(track);
        });
    }
    let kept = harness.app.beats.bank();
    assert!(harness.app.beats.has_unsaved_changes());
    written(&mut harness, &files, "drums.evilkit");
    assert_eq!(harness.app.beats.bank(), kept);
    assert!(harness.app.beats.has_unsaved_changes());

    files.script().inspects_in_this_process = false;
    ask_for(&mut harness, BankCommand::Save);
    place(&mut harness, &files, "more.evilkit");
    written(&mut harness, &files, "more.evilkit");
    files.answer_inspection(Err("the worker ended".to_owned()));
    frame(&mut harness);
    frame(&mut harness);
    assert!(!harness.app.beats.has_unsaved_changes());
    assert_eq!(kit_of(&harness, 0), "drums.evilkit");
    assert!(!harness.app.kit_loaded.is_reading());
    assert_eq!(harness.app.beats.bank(), kept);
}

#[test]
fn a_letter_struck_under_a_question_strikes_no_pad_then_or_later() {
    let (mut harness, _files) = shown("maxwell");
    clear_pad(&mut harness, 0);
    assert!(harness.app.beats.letters_play());
    assert!(!harness.app.beats.was_played());
    ask_for(&mut harness, BankCommand::New);
    assert!(harness.app.question_is_open());
    harness.run_holding(vec![plain(Key::X)]);
    assert!(!harness.app.beats.was_played(), "it was struck");
    answer(&mut harness, "No");
    harness.run_holding(vec![]);
    assert!(!harness.app.beats.was_played(), "it was struck later");
    harness.run_holding(vec![release(Key::X)]);
    harness.run_holding(vec![plain(Key::X)]);
    assert!(harness.app.beats.was_played(), "a new strike sounds");
}
