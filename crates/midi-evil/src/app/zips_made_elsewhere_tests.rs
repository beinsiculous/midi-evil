//! The browser's Track stems… and Arrangement parts… through whole frames of the application, run
//! natively against files and a worker a test plays the page's part for: each one zip, judged
//! before its place, ordered with the command's time and limits, said at each ending, and made by
//! the worker's own work into the desktop's WAVs.

use std::time::Duration;

use super::files_elsewhere_tests::{command, elsewhere};
use super::front_end_tests::*;
use super::test_harness::*;
use super::*;
use crate::files_elsewhere::{FileKind, SaveAnswer, SavePlace, SaveTo, SaveWants};
use crate::render_elsewhere::{FileMade, LocalTime, ZipBatch, ZipOrder, ZipRefusal};
use evil_project::{ControllerEvent, Instrument, Note, Part, Pattern};
use evil_render::{RenderScope, SourceKind};

const LEAD: &[u8] = include_bytes!("../../../../wasm-tests/fixtures/lead.json");

const AT_THE_COMMAND: LocalTime = LocalTime {
    year: 2026,
    month: 12,
    day: 5,
    hour: 13,
    minute: 45,
    second: 30,
};

const AT_THE_PLACE: LocalTime = LocalTime {
    year: 2026,
    month: 12,
    day: 5,
    hour: 13,
    minute: 46,
    second: 0,
};

fn note(start_tick: u64, duration_ticks: u64) -> Note {
    Note {
        pitch: 60,
        velocity: 100,
        start_tick,
        duration_ticks,
    }
}

/// Four tracks: a lead of notes and a controller the synthesis does not render, a track of no
/// notes, a muted track whose patch no other track uses, and a part of a pattern on the lead;
/// beside them an instrument nothing plays.
fn four_tracks() -> Project {
    let mut project = three_notes();
    project.tracks[0].controllers.push(ControllerEvent {
        tick: 0,
        controller: 74,
        value: 64,
    });
    let muted = project
        .add_instrument(Instrument::synth("Muted", "muted.json"))
        .unwrap();
    project
        .add_instrument(Instrument::synth("Unplayed", "unplayed.json"))
        .unwrap();
    project
        .add_track(Track {
            name: "Empty".into(),
            instrument: 0,
            ..Track::default()
        })
        .unwrap();
    project
        .add_track(Track {
            name: "Muted".into(),
            instrument: muted,
            muted: true,
            notes: vec![note(0, 960)],
            ..Track::default()
        })
        .unwrap();
    let riff = project
        .add_pattern(Pattern {
            name: "Riff".into(),
            length_ticks: 480,
            notes: vec![note(0, 240)],
            ..Pattern::default()
        })
        .unwrap();
    let silence = project
        .add_pattern(Pattern {
            name: "Silence".into(),
            length_ticks: 480,
            ..Pattern::default()
        })
        .unwrap();
    project.tracks[0].parts = vec![
        Part {
            pattern: riff,
            start_tick: 1_920,
            length_ticks: 960,
        },
        Part {
            pattern: silence,
            start_tick: 2_880,
            length_ticks: 480,
        },
    ];
    project
}

/// The browser's build with its files kept by `files`, its files made by `maker`, every patch the
/// project names given, and the front end's clock at the command's time.
fn zipping(project: Project, writes: bool) -> (Harness, ScriptedFiles, ScriptedMaker) {
    let (mut harness, files) = elsewhere(project, writes);
    let maker = ScriptedMaker::default();
    harness.app.render_elsewhere = Box::new(maker.clone());
    give_patches(&mut harness);
    files.script().local_time = AT_THE_COMMAND;
    (harness, files, maker)
}

fn give_patches(harness: &mut Harness) {
    for (number, name) in (1..).zip(["muted.json", "unplayed.json"]) {
        give_loaded_in_this_process(
            &mut harness.app,
            number,
            SourceKind::Patch,
            name,
            LEAD.to_vec(),
        );
    }
}

/// The patches `give_patches` gives, as the desktop's renderer reads them.
fn given_patches() -> evil_render::MemorySources {
    let mut sources = evil_render::MemorySources::default();
    for name in ["muted.json", "unplayed.json"] {
        sources.insert(SourceKind::Patch, name, LEAD);
    }
    sources
}

fn stems(harness: &mut Harness) {
    command(harness, StudioApp::render_track_stems);
}

fn parts(harness: &mut Harness) {
    command(harness, StudioApp::render_arrangement_parts);
}

/// What the next frame announces.
fn said(harness: &mut Harness) -> String {
    spoken(harness, vec![]).announcement.unwrap_or_default()
}

/// The place chosen as `name`, the clock moved on meanwhile, and the body wanted.
fn chosen(harness: &mut Harness, files: &ScriptedFiles, name: &str) {
    files.choose(name);
    harness.run(vec![]);
    files.script().local_time = AT_THE_PLACE;
    files.want(SaveWants::Body {
        name: name.to_owned(),
    });
}

#[test]
fn stems_are_one_zip_ordered_at_the_command_with_every_tracks_files_and_said_with_their_figures() {
    let (mut harness, files, maker) = zipping(four_tracks(), true);
    stems(&mut harness);
    assert_eq!(
        files.script().saves[0],
        (SaveTo::Ask, "Stems.zip".to_owned())
    );
    assert_eq!(files.script().save_kinds, vec![FileKind::Zip]);
    chosen(&mut harness, &files, "Stems.zip");
    assert_eq!(said(&mut harness), "Rendering in the background…");
    let (request, made) = maker.script().begun[0].clone();
    assert_eq!(
        made,
        FileMade::Zip(ZipOrder {
            batch: ZipBatch::Stems,
            modified: AT_THE_COMMAND,
            limit_bytes: 3 * 1_024 * 1_048_576,
            limit_entries: 5_000,
        })
    );
    let references: Vec<_> = request
        .files
        .iter()
        .map(|file| file.reference.as_str())
        .collect();
    assert_eq!(
        references,
        ["muted.json"],
        "the muted track's, not the unplayed's"
    );
    assert!(harness.app.making_a_file_in_the_worker());
    maker.zipped(50, 1_000, 3, 1, 1);
    harness.run(vec![]);
    assert_eq!(files.script().held_bodies[0].number, 50);
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(3),
        name: "Stems.zip".to_owned(),
    });
    assert_eq!(
        said(&mut harness),
        "Rendered 3 track stems to Stems.zip, skipped 1 with no notes; 1 CC/RPN event(s) \
         preserved for MIDI export but not rendered."
    );
    assert_eq!(
        files.script().let_go.last().map(|file| file.number),
        Some(50)
    );
    assert!(!harness.app.files.making());
}

#[test]
fn parts_are_ordered_as_parts_and_a_download_says_it_is_handed_over() {
    let (mut harness, files, maker) = zipping(four_tracks(), false);
    parts(&mut harness);
    assert_eq!(
        files.script().saves[0],
        (SaveTo::Ask, "Parts.zip".to_owned())
    );
    files.want(SaveWants::Body {
        name: "Parts.zip".to_owned(),
    });
    assert_eq!(said(&mut harness), "Rendering in the background…");
    let (request, made) = maker.script().begun[0].clone();
    let FileMade::Zip(order) = made else {
        panic!("parts were not ordered as a zip");
    };
    assert_eq!(order.batch, ZipBatch::Parts);
    assert!(request.files.is_empty(), "only the lead has a part");
    maker.zipped(51, 10, 1, 1, 0);
    harness.run(vec![]);
    files.answer_save(SaveAnswer::Downloaded {
        name: "Parts.zip".to_owned(),
        picker_refused: false,
    });
    assert_eq!(
        said(&mut harness),
        "Downloading Parts.zip: 1 arrangement part, skipped 1 with no notes."
    );
}

#[test]
fn nothing_to_export_is_said_before_a_place_and_a_plan_found_empty_after_it() {
    let mut silent = three_notes();
    for track in &mut silent.tracks {
        track.notes.clear();
    }
    let (mut harness, files, _maker) = zipping(silent, true);
    stems(&mut harness);
    assert_eq!(
        harness.app.status,
        "No track or arrangement part with notes to export."
    );
    // Notes, and no part: nothing for parts before any place.
    let (mut harness, files_of_notes, _maker) = zipping(three_notes(), true);
    parts(&mut harness);
    assert_eq!(
        harness.app.status,
        "No track or arrangement part with notes to export."
    );
    assert!(files.script().saves.is_empty() && files_of_notes.script().saves.is_empty());
    // Parts whose patterns have no note: the worker's plan finds it, after the place.
    let mut empty_parts = four_tracks();
    empty_parts.tracks[0].parts.remove(0);
    let (mut harness, files, maker) = zipping(empty_parts, true);
    parts(&mut harness);
    chosen(&mut harness, &files, "Parts.zip");
    harness.run(vec![]);
    maker.refuse(ZipRefusal::NothingToExport);
    assert_eq!(
        said(&mut harness),
        "No track or arrangement part with notes to export. Parts.zip may have been left empty."
    );
}

#[test]
fn a_zip_over_a_limit_or_the_workers_bound_is_refused_before_a_place_in_its_sentence() {
    let (mut harness, files, _maker) = zipping(four_tracks(), true);
    // Two tracks have a note or a part; the third has neither, and is not counted.
    harness.app.files.zip_limits.entries = 1;
    stems(&mut harness);
    assert_eq!(
        harness.app.status,
        "More than 1 track; the browser's zip does not hold them."
    );
    assert!(files.script().saves.is_empty());
    // A part a minute long is ten mebibytes of sound.
    let mut minute_long = four_tracks();
    minute_long.tracks[0].parts[0].length_ticks = 480 * 2 * 60;
    let (mut harness, files, _maker) = zipping(minute_long, true);
    harness.app.files.zip_limits.bytes = 1_048_576;
    parts(&mut harness);
    assert_eq!(
        harness.app.status,
        "The parts would make a zip larger than the browser makes (1 MiB)."
    );
    assert!(files.script().saves.is_empty());
    // A muted track over the worker's bound alone, beside a short one that sounds.
    let mut long = four_tracks();
    long.tracks[2].notes[0].duration_ticks = 480 * 2 * 60 * 13;
    let (mut harness, files, _maker) = zipping(long, true);
    stems(&mut harness);
    assert_eq!(
        harness.app.status,
        "Too much to render in the browser build yet."
    );
    assert!(files.script().saves.is_empty());
}

#[test]
fn the_workers_refusals_and_failures_end_the_zip_and_say_the_place_may_be_empty() {
    for (refusal, sentence) in [
        (
            ZipRefusal::TooLarge {
                limit_bytes: 2 * 1_048_576,
            },
            "The stems would make a zip larger than the browser makes (2 MiB).",
        ),
        (
            ZipRefusal::TooManyEntries { limit: 1 },
            "More than 1 track; the browser's zip does not hold them.",
        ),
        (
            ZipRefusal::NoRoom,
            "Not enough room in the browser's storage to make the zip.",
        ),
        (
            ZipRefusal::NoStore,
            "This window keeps no storage to make a zip in; a normal window does.",
        ),
    ] {
        let (mut harness, files, maker) = zipping(four_tracks(), true);
        stems(&mut harness);
        chosen(&mut harness, &files, "Stems.zip");
        harness.run(vec![]);
        maker.refuse(refusal);
        assert_eq!(
            said(&mut harness),
            format!("{sentence} Stems.zip may have been left empty.")
        );
        assert!(!harness.app.files.making());
    }
    let (mut harness, files, maker) = zipping(four_tracks(), true);
    stems(&mut harness);
    chosen(&mut harness, &files, "Stems.zip");
    harness.run(vec![]);
    maker.fail("02-muted.wav: the synthesis failed");
    assert_eq!(
        said(&mut harness),
        "Could not render audio: 02-muted.wav: the synthesis failed Stems.zip may have been \
         left empty."
    );
}

#[test]
fn stopping_a_zip_ends_its_worker_and_says_render_stopped() {
    let (mut harness, files, maker) = zipping(four_tracks(), true);
    stems(&mut harness);
    chosen(&mut harness, &files, "Stems.zip");
    harness.run(vec![]);
    harness.node("Cancel the work");
    let stopped = spoken(&mut harness, vec![plain(egui::Key::Space)]).announcement;
    assert_eq!(
        stopped.as_deref(),
        Some("Render stopped. Stems.zip may have been left empty.")
    );
    assert_eq!(maker.script().cancelled, 1);
}

#[test]
fn where_the_page_keeps_no_store_a_zip_is_refused_before_a_place_and_goes_on_while_unknown() {
    let (mut harness, files, maker) = zipping(four_tracks(), true);
    maker.script().no_store = true;
    stems(&mut harness);
    assert_eq!(
        harness.app.status,
        "This window keeps no storage to make a zip in; a normal window does."
    );
    assert!(files.script().saves.is_empty());
    maker.script().store_unknown = true;
    stems(&mut harness);
    assert_eq!(files.script().saves.len(), 1, "a place is asked for");
}

#[test]
fn a_zip_is_refused_beside_an_earlier_unsettled_write_of_a_wav_and_not_of_a_zip() {
    let (mut harness, files, maker) = zipping(three_notes(), true);
    command(&mut harness, StudioApp::render_audio);
    files.choose("mix.wav");
    harness.run(vec![]);
    files.want(SaveWants::Body {
        name: "mix.wav".to_owned(),
    });
    harness.run(vec![]);
    maker.made(60, 0, 3, 1);
    harness.run(vec![]);
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    assert_eq!(files.abandoned_unsettled(), 1);
    stems(&mut harness);
    assert_eq!(harness.app.status, "Still writing mix.wav from before.");
    assert_eq!(
        files.script().saves.len(),
        1,
        "no place was asked for the zip"
    );
    files.settle_abandoned(true);
    harness.run(vec![]);
    // A zip's write abandoned in its turn refuses nothing: its body is on disk.
    stems(&mut harness);
    chosen(&mut harness, &files, "Stems.zip");
    harness.run(vec![]);
    maker.zipped(61, 0, 3, 0, 0);
    harness.run(vec![]);
    harness.app.files.deadline = Duration::ZERO;
    harness.run(vec![]);
    harness.app.files.deadline = super::files_elsewhere::MACHINE_DEADLINE;
    assert_eq!(files.abandoned_unsettled(), 1);
    stems(&mut harness);
    assert_eq!(
        files.script().saves.len(),
        3,
        "a place is asked for the second zip"
    );
}

#[test]
fn a_zips_write_past_a_wavs_deadline_for_its_size_and_within_its_own_is_written() {
    let (mut harness, files, maker) = zipping(four_tracks(), true);
    harness.app.files.deadline = Duration::ZERO;
    stems(&mut harness);
    chosen(&mut harness, &files, "Stems.zip");
    harness.run(vec![]);
    // A WAV of this size is given a second; a zip a minute.
    maker.zipped(62, 300 * 1_048_576, 3, 1, 0);
    harness.run(vec![]);
    std::thread::sleep(Duration::from_millis(1_100));
    harness.run(vec![]);
    assert_eq!(files.script().abandoned, 0, "the write is not abandoned");
    files.answer_save(SaveAnswer::Written {
        place: SavePlace(4),
        name: "Stems.zip".to_owned(),
    });
    assert!(said(&mut harness).starts_with("Rendered 3 track stems to Stems.zip"));
}

/// A stored zip's entries, by name, read from its directory.
fn entries_of(archive: &[u8]) -> Vec<(String, Vec<u8>)> {
    let u16_at = |at: usize| usize::from(u16::from_le_bytes([archive[at], archive[at + 1]]));
    let u32_at = |at: usize| u32::from_le_bytes(archive[at..at + 4].try_into().unwrap()) as usize;
    let end = archive.len() - 22;
    let mut at = u32_at(end + 16);
    (0..u16_at(end + 10))
        .map(|_| {
            let size = u32_at(at + 20);
            let name_length = u16_at(at + 28);
            let offset = u32_at(at + 42);
            let name = String::from_utf8(archive[at + 46..at + 46 + name_length].to_vec()).unwrap();
            at += 46 + name_length;
            let data = offset + 30 + name_length;
            (name, archive[data..data + size].to_vec())
        })
        .collect()
}

#[test]
fn the_zip_made_by_the_workers_own_work_holds_the_desktops_wavs() {
    let project = four_tracks();
    let (mut harness, files) = elsewhere(project.clone(), true);
    give_patches(&mut harness);
    stems(&mut harness);
    files.choose("Stems.zip");
    harness.run(vec![]);
    files.want(SaveWants::Body {
        name: "Stems.zip".to_owned(),
    });
    let mut held = None;
    for _ in 0..1_000 {
        harness.run(vec![]);
        if let Some(file) = files.script().held_bodies.first() {
            held = Some(file.clone());
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let held = held.expect("the zip was made");
    let archive = made_in_this_process(held.number).unwrap();
    assert_eq!(held.size, archive.len() as u64);
    let entries = entries_of(&archive);
    let names: Vec<_> = entries.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["01-track-1.wav", "03-muted.wav"]);
    for ((_, bytes), track_index) in entries.iter().zip([0, 2]) {
        let rendered = evil_render::render_project_scoped(
            &project,
            &given_patches(),
            RenderScope::Track { track_index },
        )
        .unwrap();
        assert_eq!(*bytes, rendered.sound.to_wav_bytes().unwrap());
    }
}

/// Frames until `seconds` have passed, and everything announced in them.
fn frames_for(harness: &mut Harness, seconds: f64) -> Vec<String> {
    let until = harness.time + seconds;
    let mut announced = Vec::new();
    while harness.time < until {
        announced.extend(spoken(harness, vec![]).announcement);
    }
    announced
}

#[test]
fn a_long_zip_or_wav_says_every_ten_seconds_how_far_it_has_got_and_so_does_its_refusal() {
    let progress = |rendered_tracks, tracks| {
        Some(evil_render::RenderProgress {
            rendered_tracks,
            tracks,
        })
    };
    let wav = |harness: &mut Harness| command(harness, StudioApp::render_audio);
    type Ask<'a> = (&'a dyn Fn(&mut Harness), &'a str, &'a str);
    let asked: [Ask; 3] = [
        (&stems, "made.zip", "3 of 8 stems done"),
        (&parts, "made.zip", "3 of 8 parts done"),
        (&wav, "made.wav", "3 of 8 tracks done"),
    ];
    for (ask, name, got) in asked {
        let (mut harness, files, maker) = zipping(four_tracks(), true);
        ask(&mut harness);
        chosen(&mut harness, &files, name);
        assert_eq!(said(&mut harness), "Rendering in the background…");
        maker.script().progress = progress(3, 8);
        assert!(frames_for(&mut harness, 9.0).is_empty(), "said too soon");
        assert_eq!(
            frames_for(&mut harness, 2.0),
            [format!("Still rendering, {got}.")]
        );
        wav(&mut harness);
        assert_eq!(
            harness.app.status,
            format!("Rendering {name}; stop it or wait for it to finish. {got}.")
        );
        maker.made(9, 1_000, 3, 1);
        harness.run(vec![]);
        assert!(
            frames_for(&mut harness, 12.0)
                .iter()
                .all(|line| !line.starts_with("Still")),
            "said once made"
        );
    }
}
