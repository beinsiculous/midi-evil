//! The browser's Import MIDI, Export MIDI, Render WAV and Render section WAV through whole frames
//! of the application, run natively against files and a worker a test plays the page's part for:
//! what each says at each stage and ending, what each refuses and lets through, and that a made
//! file never touches the document.

use std::time::Duration;

use super::files_elsewhere_tests::{
    answer, asking, command, edit, elsewhere, new, open, read, said_over_two_frames, save,
    save_written,
};
use super::front_end_tests::*;
use super::test_harness::*;
use super::*;
use crate::files_elsewhere::{
    FileKind, HeldFile, IMPORT_LIMIT_BYTES, IMPORT_TRACK_LIMIT, Picked, ReadAnswer, SaveAnswer,
    SavePlace, SaveTo, SaveWants, SavesBy, midi_has_more_tracks_than,
};
use crate::render_elsewhere::FileMade;

const BACH_MIDI: &[u8] =
    include_bytes!("../../../../examples/public-domain/bach-invention-02/bach-invention-02.mid");
const BACH_PROJECT: &str = include_str!("../../../../coordination/web/probes/fixtures/bach.evil");
const BACH_EXPORT: &[u8] =
    include_bytes!("../../../../wasm-tests/fixtures/expected/bach-export.mid");

/// What the next frame announces.
fn said(harness: &mut Harness) -> String {
    spoken(harness, vec![]).announcement.unwrap_or_default()
}

fn pick_file(harness: &mut Harness, files: &ScriptedFiles, name: &str, size: usize) {
    files.answer_pick(Picked::Picked(HeldFile {
        number: 7,
        name: name.to_owned(),
        size: size as u64,
    }));
    harness.run(vec![]);
}

fn import(harness: &mut Harness) {
    command(harness, StudioApp::import_midi);
}

/// The browser's build with its files kept by `files` and its files made by `maker`.
fn making(project: Project, writes: bool) -> (Harness, ScriptedFiles, ScriptedMaker) {
    let (mut harness, files) = elsewhere(project, writes);
    let maker = ScriptedMaker::default();
    harness.app.render_elsewhere = Box::new(maker.clone());
    (harness, files, maker)
}

fn export(harness: &mut Harness) {
    command(harness, StudioApp::export_midi);
}

fn render_wav(harness: &mut Harness) {
    command(harness, StudioApp::render_audio);
}

/// A file's place chosen as `name` and wanted the body: the worker is asked for it.
fn chosen(harness: &mut Harness, files: &ScriptedFiles, name: &str) {
    files.choose(name);
    harness.run(vec![]);
    files.want(SaveWants::Body {
        name: name.to_owned(),
    });
}

#[test]
fn an_import_picks_a_midi_file_reads_it_and_adopts_it_unsaved_and_linked_by_its_name() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    let document = harness.app.document;
    import(&mut harness);
    assert_eq!(files.script().picks, vec![vec!["mid", "midi"]]);
    pick_file(
        &mut harness,
        &files,
        "bach-invention-02.mid",
        BACH_MIDI.len(),
    );
    assert_eq!(harness.app.status, "Importing bach-invention-02.mid…");
    assert_eq!(files.script().reads[0].1, IMPORT_LIMIT_BYTES + 1);
    files.answer_read(ReadAnswer::Read(BACH_MIDI.to_vec()));
    let sentence = said(&mut harness);
    assert!(
        sentence.starts_with("Imported bach-invention-02.mid, 2 tracks, 634 notes"),
        "{sentence}"
    );
    assert!(harness.app.dirty, "an import is unsaved");
    assert_ne!(harness.app.document, document);
    assert_eq!(harness.app.project.name, "bach-invention-02");
    assert_eq!(
        harness.app.project.source_midi.as_deref(),
        Some("bach-invention-02.mid")
    );
    assert!(harness.app.imported_track_indices.is_some());
    assert!(harness.app.project_path.is_none(), "no place is kept");
    assert_eq!(files.script().let_go.len(), 1, "the picked file is let go");
    assert!(
        spoken(&mut harness, vec![]).unsaved,
        "the page asks before it is left"
    );
    // The first Save asks for a place, offers the stem, and drops the link it cannot keep.
    save(&mut harness);
    assert_eq!(
        files.script().saves[0],
        (SaveTo::Ask, "bach-invention-02.evil".to_owned())
    );
    files.want(SaveWants::Body {
        name: "bach-invention-02.evil".to_owned(),
    });
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "bach-invention-02.evil".to_owned(),
    });
    harness.run(vec![]);
    let sentence = said(&mut harness);
    assert_eq!(
        sentence,
        "Saved bach-invention-02.evil. Its MIDI link was not kept in the copy."
    );
    assert!(files.script().bodies[0].contains("\"source_midi\": null"));
}

/// A Standard MIDI File of `tracks` tracks, a note each.
fn midi_of_tracks(tracks: usize) -> Vec<u8> {
    midi_declaring(tracks as u16, tracks)
}

/// One note in a track chunk, ended.
const ONE_NOTE: [u8; 12] = [
    0x00, 0x90, 0x3c, 0x64, 0x78, 0x80, 0x3c, 0x00, 0x00, 0xff, 0x2f, 0x00,
];

/// A Standard MIDI File whose header declares `declared` tracks and which holds `tracks` of one
/// note each.
fn midi_declaring(declared: u16, tracks: usize) -> Vec<u8> {
    let mut bytes = b"MThd\0\0\0\x06\0\x01".to_vec();
    bytes.extend_from_slice(&declared.to_be_bytes());
    bytes.extend_from_slice(&480_u16.to_be_bytes());
    for _ in 0..tracks {
        bytes.extend_from_slice(&chunk(b"MTrk", &ONE_NOTE));
    }
    bytes
}

fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut bytes = id.to_vec();
    bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
    bytes.extend_from_slice(data);
    bytes
}

/// `midi` inside a RIFF file's `RMID` form, as its `data` chunk, after a chunk the form names
/// for something else; RIFF's lengths are little-endian and an odd chunk is padded.
fn riff_wrapped(midi: &[u8]) -> Vec<u8> {
    let mut form = b"RMID".to_vec();
    form.extend_from_slice(b"INFO");
    form.extend_from_slice(&3_u32.to_le_bytes());
    form.extend_from_slice(b"abc\0");
    form.extend_from_slice(b"data");
    form.extend_from_slice(&(midi.len() as u32).to_le_bytes());
    form.extend_from_slice(midi);
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&(form.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&form);
    bytes
}

#[test]
fn an_import_of_more_tracks_than_the_limit_is_refused_unimported_and_the_limit_imports() {
    for (tracks, refused) in [(IMPORT_TRACK_LIMIT, false), (IMPORT_TRACK_LIMIT + 1, true)] {
        let (mut harness, files) = elsewhere(three_notes(), true);
        let document = harness.app.document;
        let bytes = midi_of_tracks(tracks.into());
        import(&mut harness);
        pick_file(&mut harness, &files, "many.mid", bytes.len());
        files.answer_read(ReadAnswer::Read(bytes));
        let sentence = said(&mut harness);
        if refused {
            assert_eq!(
                sentence,
                "Could not import many.mid: it has more tracks than the browser imports (512)."
            );
            assert_eq!(harness.app.document, document, "the document is untouched");
            assert!(!harness.app.dirty);
        } else {
            assert!(
                sentence.starts_with("Imported many.mid, 512 tracks,"),
                "{sentence}"
            );
        }
        assert_eq!(files.script().let_go.len(), 1, "the picked file is let go");
    }
}

/// The importer reads every track chunk whatever the header declares, and a MIDI file inside
/// a RIFF wrapper, so those are what the limit counts.
#[test]
fn an_import_counts_the_track_chunks_the_importer_reads_not_the_count_the_header_declares() {
    let limit = usize::from(IMPORT_TRACK_LIMIT);
    let understated = midi_declaring(1, limit + 1);
    let wrapped = riff_wrapped(&midi_of_tracks(limit + 1));
    for bytes in [&understated, &wrapped] {
        assert_eq!(
            evil_imports::import_midi(bytes).unwrap().tracks.len(),
            limit + 1,
            "the importer reads every chunk"
        );
        let (mut harness, files) = elsewhere(three_notes(), true);
        let document = harness.app.document;
        import(&mut harness);
        pick_file(&mut harness, &files, "many.mid", bytes.len());
        files.answer_read(ReadAnswer::Read(bytes.clone()));
        assert_eq!(
            said(&mut harness),
            "Could not import many.mid: it has more tracks than the browser imports (512)."
        );
        assert_eq!(harness.app.document, document, "the document is untouched");
    }
    assert!(!midi_has_more_tracks_than(
        &riff_wrapped(&midi_of_tracks(limit)),
        limit
    ));
    assert!(!midi_has_more_tracks_than(
        &midi_declaring(9999, limit),
        limit
    ));
}

#[test]
fn the_track_walk_reads_only_chunk_headers_and_leaves_what_is_malformed_to_the_importer() {
    // A chunk past the limit that runs past the end is read to the end, as the importer reads it.
    let mut truncated = midi_of_tracks(2);
    truncated.extend_from_slice(b"MTrk\0\0\x10\0");
    truncated.extend_from_slice(&ONE_NOTE);
    assert!(midi_has_more_tracks_than(&truncated, 2));
    // A chunk header cut short is no chunk.
    let mut cut = midi_of_tracks(2);
    cut.extend_from_slice(b"MTrk\0\0");
    assert!(!midi_has_more_tracks_than(&cut, 2));
    // A length near four gibibytes is skipped by, never read.
    let mut huge = midi_of_tracks(0);
    huge.extend_from_slice(b"MTrk\xff\xff\xff\xff");
    huge.extend_from_slice(&ONE_NOTE);
    assert!(midi_has_more_tracks_than(&huge, 0));
    assert!(!midi_has_more_tracks_than(&huge, 1));
    // Chunks the importer does not know are passed over, before the header and after it.
    let mut unknown = chunk(b"XFIH", &[0; 3]);
    unknown.extend_from_slice(&midi_of_tracks(1));
    unknown.extend_from_slice(&chunk(b"XFIH", &[0; 9]));
    unknown.extend_from_slice(&chunk(b"MTrk", &ONE_NOTE));
    assert!(midi_has_more_tracks_than(&unknown, 1));
    assert!(!midi_has_more_tracks_than(&unknown, 2));
    // Not a MIDI file, or a RIFF file without one: the importer's to refuse.
    assert!(!midi_has_more_tracks_than(b"not a MIDI file at all", 0));
    assert!(!midi_has_more_tracks_than(b"RIFF\x04\0\0\0WAVE", 0));
    assert!(!midi_has_more_tracks_than(b"", 0));
}

#[test]
fn an_import_refuses_unread_what_is_not_named_a_midi_file_or_is_too_large_and_says_a_cancel() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    import(&mut harness);
    pick_file(&mut harness, &files, "song.txt", 10);
    assert_eq!(
        harness.app.status,
        "Could not import song.txt: it is not a .mid or .midi file."
    );
    import(&mut harness);
    pick_file(
        &mut harness,
        &files,
        "SONG.MIDI",
        IMPORT_LIMIT_BYTES as usize + 1,
    );
    assert_eq!(
        harness.app.status,
        format!(
            "Could not import SONG.MIDI: it is larger than the browser imports ({} MiB).",
            IMPORT_LIMIT_BYTES / 1_048_576
        )
    );
    assert!(files.script().reads.is_empty(), "neither was read");
    assert_eq!(files.script().let_go.len(), 2);
    import(&mut harness);
    files.answer_pick(Picked::Cancelled);
    harness.run(vec![]);
    assert_eq!(harness.app.status, "Nothing imported.");
}

#[test]
fn an_import_of_what_is_not_midi_or_grew_says_the_imports_own_words() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    import(&mut harness);
    pick_file(&mut harness, &files, "noise.mid", 5);
    files.answer_read(ReadAnswer::Read(b"noise".to_vec()));
    let sentence = said(&mut harness);
    assert!(
        sentence.starts_with("Could not import noise.mid: "),
        "{sentence}"
    );
    assert_eq!(harness.app.project, three_notes());
    import(&mut harness);
    pick_file(&mut harness, &files, "grew.mid", 4);
    files.answer_read(ReadAnswer::Read(b"grown".to_vec()));
    assert_eq!(
        said(&mut harness),
        "Could not import grew.mid: it changed while it was being imported."
    );
}

#[test]
fn an_import_over_unsaved_work_asks_first_and_again_after_an_edit_and_new_ends_it() {
    let (mut harness, files) = elsewhere(three_notes(), true);
    edit(&mut harness);
    import(&mut harness);
    pick_file(&mut harness, &files, "bach.mid", BACH_MIDI.len());
    assert!(asking(&harness).is_some());
    answer(&mut harness, "No");
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; nothing imported."
    );
    import(&mut harness);
    pick_file(&mut harness, &files, "bach.mid", BACH_MIDI.len());
    answer(&mut harness, "Yes");
    edit(&mut harness);
    files.answer_read(ReadAnswer::Read(BACH_MIDI.to_vec()));
    harness.run(vec![]);
    assert!(asking(&harness).is_some(), "asked again after the edit");
    answer(&mut harness, "No");
    assert_eq!(
        harness.app.status,
        "Kept the unsaved changes; nothing imported."
    );
    assert_ne!(harness.app.project.name, "bach");
    // New while the file is read ends the import: nothing is adopted when the read answers.
    import(&mut harness);
    pick_file(&mut harness, &files, "bach.mid", BACH_MIDI.len());
    answer(&mut harness, "Yes");
    new(&mut harness);
    answer(&mut harness, "Yes");
    assert!(!files.read_held(), "the read was dropped");
    assert_ne!(harness.app.project.name, "bach");
}

#[test]
fn a_file_command_is_refused_while_an_import_is_read_and_a_pick_waits_for_a_made_file() {
    let (mut harness, files, maker) = making(three_notes(), true);
    import(&mut harness);
    pick_file(&mut harness, &files, "bach.mid", BACH_MIDI.len());
    save(&mut harness);
    assert_eq!(
        harness.app.status,
        "Importing bach.mid; wait for it to finish."
    );
    export(&mut harness);
    assert_eq!(
        harness.app.status,
        "Importing bach.mid; wait for it to finish."
    );
    read(&mut harness, &files, "");
    // A pick left open is dropped by the export that begins; a later Open picks again.
    open(&mut harness);
    assert!(files.pick_held());
    export(&mut harness);
    assert!(!files.pick_held(), "the export dropped the pick");
    import(&mut harness);
    pick_file(&mut harness, &files, "bach.mid", BACH_MIDI.len());
    assert!(files.script().reads.len() == 1, "it waits for the export");
    chosen(&mut harness, &files, "song.mid");
    harness.run(vec![]);
    maker.made(40, 10, 1, 1);
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(3),
        name: "song.mid".to_owned(),
    });
    harness.run(vec![]);
    harness.run(vec![]);
    assert_eq!(
        files.script().reads.len(),
        2,
        "the waiting pick is read now"
    );
}

#[test]
fn an_export_by_writing_says_each_stage_and_its_end_and_leaves_the_document_as_it_was() {
    for dirty in [false, true] {
        let (mut harness, files, maker) = making(three_notes(), true);
        if dirty {
            edit(&mut harness);
        }
        let project = harness.app.project.clone();
        assert!(!spoken(&mut harness, vec![]).unsaved || dirty);
        export(&mut harness);
        assert_eq!(
            files.script().saves[0],
            (SaveTo::Ask, "Untitled.mid".to_owned())
        );
        assert_eq!(files.script().save_kinds, vec![FileKind::Midi]);
        assert!(
            spoken(&mut harness, vec![]).unsaved,
            "the page asks before it is left"
        );
        harness.key(plain(egui::Key::Space));
        assert_eq!(
            harness.app.status,
            "Choosing where Untitled.mid goes; finish that first."
        );
        save(&mut harness);
        assert_eq!(
            harness.app.status,
            "Choosing where Untitled.mid goes; finish that first."
        );
        chosen(&mut harness, &files, "song.mid");
        assert_eq!(said(&mut harness), "Exporting in the background…");
        assert_eq!(maker.script().begun.len(), 1);
        assert_eq!(maker.script().begun[0].1, FileMade::Midi);
        save(&mut harness);
        assert_eq!(
            harness.app.status,
            "Exporting song.mid; stop it or wait for it to finish."
        );
        command(&mut harness, |app| {
            app.toggle_recording(crate::platform::Platform::Browser);
        });
        assert_eq!(
            harness.app.status,
            "Exporting song.mid; stop it or wait for it to finish."
        );
        maker.made(41, 1_000, 634, 2);
        harness.run(vec![]);
        assert_eq!(files.script().held_bodies[0].number, 41);
        save(&mut harness);
        assert_eq!(
            harness.app.status,
            "Writing song.mid; wait for it to finish."
        );
        files.answer_save(SaveAnswer::Written {
            place: SavePlace(9),
            name: "song.mid".to_owned(),
        });
        assert_eq!(
            said(&mut harness),
            "Exported 634 notes from 2 tracks to song.mid."
        );
        assert_eq!(files.script().forgotten, vec![SavePlace(9)]);
        assert_eq!(
            files.script().let_go.last().map(|file| file.number),
            Some(41)
        );
        assert_eq!(harness.app.dirty, dirty);
        assert_eq!(harness.app.project, project);
        assert_eq!(spoken(&mut harness, vec![]).unsaved, dirty);
        // The next Save is the document's: it asks for a place of its own.
        save(&mut harness);
        assert_eq!(
            files.script().saves[1],
            (SaveTo::Ask, "Untitled.evil".to_owned())
        );
    }
}

#[test]
fn a_downloaded_file_is_said_handed_over_and_asks_nothing() {
    let (mut harness, files, maker) = making(three_notes(), false);
    render_wav(&mut harness);
    assert_eq!(
        files.script().saves[0],
        (SaveTo::Ask, "Untitled.wav".to_owned())
    );
    files.want(SaveWants::Body {
        name: "Untitled.wav".to_owned(),
    });
    assert_eq!(said(&mut harness), "Rendering in the background…");
    assert_eq!(maker.script().begun[0].1, FileMade::Wav);
    maker.made(42, 2_000, 3, 1);
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: "Untitled.wav".to_owned(),
        picker_refused: false,
    });
    assert_eq!(
        said(&mut harness),
        "Downloading Untitled.wav: 3 notes from 1 track."
    );
    assert!(asking(&harness).is_none());
    assert!(!harness.app.files.making());
}

#[test]
fn a_place_cancelled_refused_or_named_as_a_project_ends_the_file_and_says_nothing_of_empty() {
    let (mut harness, files, maker) = making(three_notes(), true);
    export(&mut harness);
    files.answer_save(SaveAnswer::Cancelled);
    assert_eq!(said(&mut harness), "Nothing exported.");
    render_wav(&mut harness);
    files.answer_save(SaveAnswer::NameRefused);
    assert_eq!(
        said(&mut harness),
        "Could not ask where Untitled.wav goes: the browser refused the name. Render it again."
    );
    render_wav(&mut harness);
    files.answer_save(SaveAnswer::PickerRefused);
    assert_eq!(
        said(&mut harness),
        "The browser would not ask where Untitled.wav goes; try again."
    );
    export(&mut harness);
    files.choose("song.EVIL");
    assert_eq!(
        said(&mut harness),
        "song.EVIL is a project's name; choose another."
    );
    // Chosen and wanting its body in the same frame, as the page's private file answers.
    export(&mut harness);
    files.choose("other.evil");
    files.want(SaveWants::Body {
        name: "other.evil".to_owned(),
    });
    assert_eq!(
        said(&mut harness),
        "other.evil is a project's name; choose another."
    );
    assert!(maker.script().begun.is_empty(), "nothing was made");
    assert!(!files.save_held());
}

/// A made file's place is asked for apart from the document's kept place, which the front end
/// compares with the place chosen: the open project's own file is refused unwritten, saying
/// nothing of empty, and the document stays saved to its place.
#[test]
fn a_made_file_chosen_over_the_open_projects_file_is_refused_and_the_document_is_untouched() {
    let (mut harness, files, maker) = making(three_notes(), true);
    export(&mut harness);
    assert_eq!(files.script().saves.last().unwrap().0, SaveTo::Ask);
    files.answer_save(SaveAnswer::Cancelled);
    harness.run(vec![]);
    edit(&mut harness);
    save_written(&mut harness, &files, "song.mid", 3);
    assert!(!harness.app.dirty);
    export(&mut harness);
    assert_eq!(
        files.script().saves.last().unwrap().0,
        SaveTo::AskApartFrom(SavePlace(3))
    );
    files.choose("song.mid");
    harness.run(vec![]);
    files.answer_save(SaveAnswer::OpenProjectsFile);
    assert_eq!(
        said(&mut harness),
        "song.mid is the open project's file; choose another."
    );
    assert!(maker.script().begun.is_empty(), "nothing was made");
    assert!(!harness.app.dirty, "the document is no longer saved");
    assert!(
        files.script().forgotten.is_empty(),
        "the kept place was forgotten"
    );
    edit(&mut harness);
    save(&mut harness);
    assert_eq!(
        files.script().saves.last().unwrap().0,
        SaveTo::Kept(SavePlace(3)),
        "the next Save does not go to the project's own place"
    );
}

#[test]
fn a_look_that_fails_or_never_answers_says_so_and_that_the_file_may_be_empty() {
    let (mut harness, files, _maker) = making(three_notes(), true);
    export(&mut harness);
    files.choose("song.mid");
    harness.run(vec![]);
    files.answer_save(SaveAnswer::LookFailed(Some("NotFoundError".to_owned())));
    assert_eq!(
        said(&mut harness),
        "Could not look at song.mid: NotFoundError. song.mid may have been left empty."
    );
    export(&mut harness);
    files.choose("song.mid");
    harness.run(vec![]);
    harness.app.files.deadline = Duration::ZERO;
    assert_eq!(
        said(&mut harness),
        "Could not look at song.mid: the browser did not answer. song.mid may have been left \
         empty."
    );
}

#[test]
fn stopping_a_file_in_the_worker_ends_it_and_a_failure_says_the_workers_words() {
    let (mut harness, files, maker) = making(three_notes(), true);
    render_wav(&mut harness);
    chosen(&mut harness, &files, "mix.wav");
    harness.run(vec![]);
    assert!(harness.app.making_a_file_in_the_worker());
    harness.node("Cancel the work");
    let stopped = spoken(&mut harness, vec![plain(egui::Key::Space)]).announcement;
    assert_eq!(
        stopped.as_deref(),
        Some("Render stopped. mix.wav may have been left empty.")
    );
    assert_eq!(maker.script().cancelled, 1);
    assert!(
        !files.save_held(),
        "the place was dropped, so nothing is written"
    );
    assert!(!harness.app.files.making());
    // The CANCEL button stops it the same way.
    export(&mut harness);
    chosen(&mut harness, &files, "song.mid");
    harness.run(vec![]);
    harness.click("Cancel the work");
    let sentence = harness.app.status.clone();
    assert_eq!(sentence, "song.mid may have been left empty.");
    assert_eq!(maker.script().cancelled, 2);
    export(&mut harness);
    chosen(&mut harness, &files, "song.mid");
    harness.run(vec![]);
    maker.fail("too many melodic instruments");
    assert_eq!(
        said(&mut harness),
        "Could not export MIDI: too many melodic instruments. song.mid may have been left empty."
    );
}

#[test]
fn a_file_changed_while_it_was_made_is_asked_about_and_no_leaves_it_be() {
    let (mut harness, files, maker) = making(three_notes(), true);
    render_wav(&mut harness);
    chosen(&mut harness, &files, "mix.wav");
    harness.run(vec![]);
    maker.made(43, 10, 3, 1);
    harness.run(vec![]);
    files.want(SaveWants::Changed {
        name: "mix.wav".to_owned(),
    });
    assert_eq!(
        said(&mut harness),
        "File changed. mix.wav has changed since it was chosen. Replace it? No, button"
    );
    assert_eq!(
        asking(&harness),
        Some(super::question::Asking::ReplaceChangedFile)
    );
    answer(&mut harness, "No");
    assert_eq!(harness.app.status, "Nothing rendered.");
    assert_eq!(
        files.script().let_go.last().map(|file| file.number),
        Some(43)
    );
    render_wav(&mut harness);
    chosen(&mut harness, &files, "mix.wav");
    harness.run(vec![]);
    maker.made(44, 10, 3, 1);
    harness.run(vec![]);
    files.want(SaveWants::Changed {
        name: "mix.wav".to_owned(),
    });
    harness.run(vec![]);
    answer(&mut harness, "Yes");
    assert_eq!(files.script().replaced, 1);
}

#[test]
fn a_write_that_fails_or_outlives_its_deadline_says_so_and_an_abandoned_one_settles_later() {
    let (mut harness, files, maker) = making(three_notes(), true);
    export(&mut harness);
    chosen(&mut harness, &files, "song.mid");
    harness.run(vec![]);
    maker.made(45, 0, 1, 1);
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Failed("QuotaExceededError".to_owned()));
    assert_eq!(
        said(&mut harness),
        "Could not write song.mid: QuotaExceededError. song.mid may have been left empty."
    );
    export(&mut harness);
    chosen(&mut harness, &files, "song.mid");
    harness.run(vec![]);
    maker.made(46, 0, 1, 1);
    harness.run(vec![]);
    harness.app.files.deadline = Duration::ZERO;
    assert_eq!(
        said(&mut harness),
        "Could not confirm that song.mid was written: the write did not finish. Export it \
         again, under another name."
    );
    assert_eq!(files.script().abandoned, 1);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    files.settle_abandoned(true);
    assert_eq!(
        said(&mut harness),
        "The earlier write of song.mid finished after all."
    );
}

#[test]
fn a_file_is_refused_while_the_transport_renders_or_records_and_a_wav_when_too_much() {
    let (mut harness, files, maker) = making(three_notes(), true);
    harness.key(plain(egui::Key::Space));
    assert_eq!(maker.script().renders, 1, "Play renders");
    export(&mut harness);
    assert_eq!(harness.app.status, "Rendering; stop it first.");
    harness.key(plain(egui::Key::Space));
    harness.run(vec![]);
    command(&mut harness, |app| {
        app.toggle_recording(crate::platform::Platform::Browser);
    });
    export(&mut harness);
    assert_eq!(harness.app.status, "Recording; stop the take first.");
    assert!(files.script().saves.is_empty());
    let mut long = three_notes();
    long.tracks[0].notes[0].duration_ticks = 480 * 2 * 60 * 40;
    let (mut harness, files, _maker) = making(long, true);
    render_wav(&mut harness);
    assert_eq!(
        harness.app.status,
        "Too much to render in the browser build yet."
    );
    assert!(files.script().saves.is_empty(), "no place was asked for");
}

#[test]
fn an_export_over_the_laid_out_work_is_refused_before_a_place_and_at_it_is_asked_for_one() {
    // A pattern of a thousand notes in parts of one repeat each: the ceiling's parts, then one
    // part more, every track counted, the muted ones too.
    let with_parts = |parts: u64| {
        let mut project = three_notes();
        project.tracks.truncate(1);
        project.tracks[0].notes.clear();
        project.tracks[0].muted = true;
        let pattern = project
            .add_pattern(evil_project::Pattern {
                name: "Dense".to_owned(),
                length_ticks: 480,
                notes: vec![note_at(60, 0, 1); 1_000],
                ..evil_project::Pattern::default()
            })
            .unwrap();
        project.tracks[0].parts = (0..parts)
            .map(|_| evil_project::Part {
                pattern,
                start_tick: 0,
                length_ticks: 480,
            })
            .collect();
        project
    };
    let (mut harness, files, _maker) = making(with_parts(4_001), true);
    export(&mut harness);
    assert_eq!(
        harness.app.status,
        "Too much to render in the browser build yet."
    );
    assert!(files.script().saves.is_empty(), "no place was asked for");
    let (mut harness, files, _maker) = making(with_parts(4_000), true);
    export(&mut harness);
    assert_eq!(files.script().saves.len(), 1, "no place was asked for");
}

#[test]
fn a_wav_its_own_request_makes_too_much_is_refused_once_its_place_is_chosen() {
    let mut project = three_notes();
    project.tracks.truncate(1);
    project.tracks[0].notes.truncate(1);
    // The longest note a request of no bytes admits, then a request of mebibytes beside it.
    let too_much = |project: &Project, ticks: u64| {
        let mut longer = project.clone();
        longer.tracks[0].notes[0].duration_ticks = ticks;
        crate::platform::Platform::Browser.wav_renders_too_much(
            &longer,
            &crate::platform::NoSoundFiles,
            0,
            None,
            0,
            Default::default(),
        )
    };
    let (mut admitted, mut refused) = (480_u64, 480 * 2 * 60 * 40);
    while refused - admitted > 1 {
        let middle = admitted.midpoint(refused);
        if too_much(&project, middle) {
            refused = middle;
        } else {
            admitted = middle;
        }
    }
    project.tracks[0].notes[0].duration_ticks = admitted;
    project.tracks[0].name = "x".repeat(4 * 1_048_576);
    let (mut harness, files, maker) = making(project, true);
    render_wav(&mut harness);
    assert_eq!(files.script().saves.len(), 1, "the place is asked for");
    chosen(&mut harness, &files, "mix.wav");
    assert_eq!(
        said_over_two_frames(&mut harness),
        "Too much to render in the browser build yet. mix.wav may have been left empty. | "
    );
    assert!(maker.script().begun.is_empty(), "nothing is made");
    assert!(!harness.app.files.making());
}

#[test]
fn a_refusal_on_a_framed_page_is_said_before_the_stage_and_new_lets_the_file_finish() {
    let (mut harness, files, maker) = making(three_notes(), true);
    export(&mut harness);
    files.script().picker_refused = true;
    files.want(SaveWants::Body {
        name: "Untitled.mid".to_owned(),
    });
    let sentence = said(&mut harness);
    assert!(
        sentence.starts_with("The browser would not ask where to save")
            && sentence.ends_with("Exporting in the background…"),
        "{sentence}"
    );
    assert_eq!(harness.app.files.saves_by(), SavesBy::DownloadingNewFiles);
    new(&mut harness);
    assert!(harness.app.files.making(), "New does not end the file");
    maker.made(47, 10, 3, 1);
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: "Untitled.mid".to_owned(),
        picker_refused: true,
    });
    assert_eq!(
        said(&mut harness),
        "Downloading Untitled.mid: 3 notes from 1 track."
    );
}

#[test]
fn play_during_a_files_write_is_the_documents_again() {
    let (mut harness, files, maker) = making(three_notes(), true);
    render_wav(&mut harness);
    chosen(&mut harness, &files, "mix.wav");
    harness.run(vec![]);
    maker.made(48, 10, 3, 1);
    harness.run(vec![]);
    harness.key(plain(egui::Key::Space));
    assert_eq!(
        maker.script().renders,
        1,
        "Play renders while the file is written"
    );
}

#[test]
fn the_files_made_in_the_worker_are_the_desktops_bytes() {
    let project = Project::from_json(BACH_PROJECT).unwrap();
    let (mut harness, files) = elsewhere(project.clone(), true);
    export(&mut harness);
    chosen(&mut harness, &files, "bach.mid");
    let mut held = None;
    for _ in 0..500 {
        harness.run(vec![]);
        if let Some(file) = files.script().held_bodies.first() {
            held = Some(file.clone());
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let held = held.expect("the export was made");
    assert_eq!(made_in_this_process(held.number).unwrap(), BACH_EXPORT);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(1),
        name: "bach.mid".to_owned(),
    });
    assert_eq!(
        said(&mut harness),
        "Exported 634 notes from 2 tracks to bach.mid."
    );
    command(&mut harness, StudioApp::render_section_audio);
    let (start_tick, end_tick) = harness.app.transport.range();
    chosen(&mut harness, &files, "section.wav");
    let mut held = None;
    for _ in 0..1_000 {
        harness.run(vec![]);
        if let Some(file) = files.script().held_bodies.get(1) {
            held = Some(file.clone());
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let held = held.expect("the WAV was made");
    let rendered = evil_render::render_project_range(
        &project,
        &evil_render::MemorySources::default(),
        start_tick,
        end_tick,
    )
    .unwrap();
    assert_eq!(
        made_in_this_process(held.number).unwrap(),
        rendered.sound.to_wav_bytes().unwrap()
    );
}
