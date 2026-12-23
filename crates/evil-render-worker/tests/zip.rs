//! A zip on the desktop: its request and its answers round trip through the wire, and the work
//! makes it over a sink that concatenates, read back by a reader written here: every entry the
//! desktop's WAV of the same scope, under the desktop's names, the batch refused at each of its
//! limits and failed in the words of what failed.

use evil_project::{Instrument, Note, Part, Pattern, Project, Track};
use evil_render::{MemorySources, RenderScope, SourceKind};
use evil_render_worker::wire::{
    self, Answer, AnswerBuffers, AnswerForm, DosTime, FailureStage, GivenFile, MadeFigures,
    MadeKind, Request, ZipBatch, ZipRefusal,
};
use evil_render_worker::work::{Concatenating, Sink, SinkError, ZipBreakage, ZipOrder, make_zip};

const SONG: &str = include_str!("../../../wasm-tests/fixtures/song.evil");
const LEAD: &[u8] = include_bytes!("../../../wasm-tests/fixtures/lead.json");
const DRUMS: &[u8] = include_bytes!("../../../wasm-tests/fixtures/drums.evilkit");

const NO_BUFFERS: AnswerBuffers = AnswerBuffers {
    left: 0,
    right: 0,
    meter_blocks: 0,
};

fn files() -> Vec<GivenFile> {
    vec![
        GivenFile::new(SourceKind::Patch, "lead.json", LEAD.to_vec()),
        GivenFile::new(SourceKind::Kit, "drums.evilkit", DRUMS.to_vec()),
    ]
}

fn sources() -> MemorySources {
    let mut sources = MemorySources::default();
    for file in files() {
        for reference in file.references {
            sources.insert(file.kind, reference, file.bytes.clone());
        }
    }
    sources
}

/// The fixture song with its drums muted, a track of no notes, an instrument nothing plays whose
/// patch is never given, and on the lead two parts: one with notes and one of a silent pattern.
fn project() -> Project {
    let mut project = Project::from_json(SONG).unwrap();
    project.tracks[1].muted = true;
    project
        .add_instrument(Instrument::synth("Unplayed", "unplayed.json"))
        .unwrap();
    project
        .add_track(Track {
            name: "Silent".to_owned(),
            instrument: 0,
            ..Track::default()
        })
        .unwrap();
    let riff = project
        .add_pattern(Pattern {
            name: "Riff".to_owned(),
            length_ticks: 480,
            notes: vec![Note {
                pitch: 72,
                velocity: 90,
                start_tick: 0,
                duration_ticks: 240,
            }],
            ..Pattern::default()
        })
        .unwrap();
    let silence = project
        .add_pattern(Pattern {
            name: "Silence".to_owned(),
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

const MODIFIED: DosTime = DosTime {
    date: ((2026 - 1980) << 9) | (12 << 5) | 5,
    time: (13 << 11) | (45 << 5) | 15,
};

fn order(project: &Project, batch: ZipBatch) -> ZipOrder {
    ZipOrder {
        project_text: serde_json::to_string(project).unwrap(),
        files: files(),
        batch,
        modified: MODIFIED,
        limit_bytes: 3 * 1_024 * 1_024 * 1_024,
        limit_entries: 5_000,
    }
}

fn made(order: ZipOrder, breakage: ZipBreakage) -> (Answer, Vec<u8>) {
    let mut sink = Concatenating::default();
    let answer = make_zip(order, &mut sink, breakage);
    (answer, sink.0)
}

/// An entry as this reader finds it.
struct Entry {
    name: String,
    bytes: Vec<u8>,
    crc: u32,
    time: DosTime,
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// Reads a stored zip from its end record through its directory to each local header, the two
/// held to agree.
fn read(archive: &[u8]) -> Vec<Entry> {
    let end = archive.len() - 22;
    assert_eq!(u32_at(archive, end), 0x0605_4B50);
    let count = usize::from(u16_at(archive, end + 10));
    let mut at = u32_at(archive, end + 16) as usize;
    let mut entries = Vec::new();
    for _ in 0..count {
        assert_eq!(u32_at(archive, at), 0x0201_4B50);
        let time = DosTime {
            time: u16_at(archive, at + 12),
            date: u16_at(archive, at + 14),
        };
        let crc = u32_at(archive, at + 16);
        let size = u32_at(archive, at + 20) as usize;
        let name_length = usize::from(u16_at(archive, at + 28));
        let offset = u32_at(archive, at + 42) as usize;
        let name = String::from_utf8(archive[at + 46..at + 46 + name_length].to_vec()).unwrap();
        at += 46 + name_length;
        assert_eq!(u32_at(archive, offset), 0x0403_4B50);
        assert_eq!(u32_at(archive, offset + 14), crc);
        assert_eq!(u32_at(archive, offset + 18) as usize, size, "{name}");
        let data = offset + 30 + name_length;
        entries.push(Entry {
            name,
            bytes: archive[data..data + size].to_vec(),
            crc,
            time,
        });
    }
    assert_eq!(at, end);
    entries
}

/// The CRC-32 as the format defines it, a bit at a time: no table shared with the crate's.
fn bitwise_crc(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn desktop_wav(project: &Project, scope: RenderScope) -> Vec<u8> {
    evil_render::render_project_scoped(project, &sources(), scope)
        .unwrap()
        .sound
        .to_wav_bytes()
        .unwrap()
}

#[test]
fn the_stems_are_the_desktops_wavs_under_its_names_the_muted_one_sounding() {
    let project = project();
    let (answer, archive) = made(order(&project, ZipBatch::Stems), ZipBreakage::default());
    let Answer::MadeInStore { figures, size } = answer else {
        panic!("the stems were not made");
    };
    assert_eq!(size, archive.len() as u64);
    assert_eq!(
        figures.kind,
        MadeKind::Zip {
            entries_made: 2,
            entries_skipped: 1
        }
    );
    let entries = read(&archive);
    let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["01-lead.wav", "02-drums.wav"]);
    for (index, entry) in entries.iter().enumerate() {
        assert_eq!(
            entry.bytes,
            desktop_wav(&project, RenderScope::Track { track_index: index }),
            "{}",
            entry.name
        );
        assert_eq!(entry.crc, bitwise_crc(&entry.bytes));
        assert_eq!(entry.time, MODIFIED);
    }
    let lead = evil_render::render_project_scoped(
        &project,
        &sources(),
        RenderScope::Track { track_index: 0 },
    )
    .unwrap();
    let drums = evil_render::render_project_scoped(
        &project,
        &sources(),
        RenderScope::Track { track_index: 1 },
    )
    .unwrap();
    assert_eq!(figures.note_count, lead.note_count + drums.note_count);
}

#[test]
fn the_parts_are_the_desktops_wavs_and_a_silent_part_is_skipped() {
    let project = project();
    let (answer, archive) = made(order(&project, ZipBatch::Parts), ZipBreakage::default());
    let Answer::MadeInStore { figures, .. } = answer else {
        panic!("the parts were not made");
    };
    assert_eq!(
        figures.kind,
        MadeKind::Zip {
            entries_made: 1,
            entries_skipped: 1
        }
    );
    let entries = read(&archive);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "01-lead__part-0001-riff.wav");
    assert_eq!(
        entries[0].bytes,
        desktop_wav(
            &project,
            RenderScope::TrackPart {
                track_index: 0,
                part_index: 0
            }
        )
    );
}

#[test]
fn nothing_to_export_more_entries_than_the_limit_and_more_bytes_are_refused() {
    let mut silent = project();
    for track in &mut silent.tracks {
        track.notes.clear();
    }
    silent.tracks[0].parts.clear();
    let (answer, archive) = made(order(&silent, ZipBatch::Stems), ZipBreakage::default());
    assert!(matches!(
        answer,
        Answer::ZipRefused(ZipRefusal::NothingToExport)
    ));
    assert!(archive.is_empty());
    let project = project();
    let fewer = ZipOrder {
        limit_entries: 1,
        ..order(&project, ZipBatch::Stems)
    };
    let (answer, archive) = made(fewer, ZipBreakage::default());
    assert!(matches!(
        answer,
        Answer::ZipRefused(ZipRefusal::TooManyEntries { limit: 1 })
    ));
    assert!(archive.is_empty(), "refused before anything is rendered");
    // Room for the first stem alone: refused the moment the second cannot fit, the first written.
    let (_, whole) = made(order(&project, ZipBatch::Stems), ZipBreakage::default());
    let first = read(&whole).remove(0);
    let room = 30 + 46 + 2 * first.name.len() as u64 + first.bytes.len() as u64 + 22;
    let smaller = ZipOrder {
        limit_bytes: room,
        ..order(&project, ZipBatch::Stems)
    };
    let (answer, archive) = made(smaller, ZipBreakage::default());
    assert!(matches!(
        answer,
        Answer::ZipRefused(ZipRefusal::TooLarge { limit_bytes }) if limit_bytes == room
    ));
    assert_eq!(
        archive.len() as u64,
        room - 46 - first.name.len() as u64 - 22
    );
    // Unheld, as the gate's controls ask, both limits let the batch through.
    let unheld = ZipBreakage {
        bytes_limit_unheld: true,
        entries_limit_unheld: true,
        ..ZipBreakage::default()
    };
    let both = ZipOrder {
        limit_bytes: room,
        limit_entries: 1,
        ..order(&project, ZipBatch::Stems)
    };
    assert!(matches!(made(both, unheld).0, Answer::MadeInStore { .. }));
}

/// A sink that takes `room` bytes and then refuses as `error`.
struct Filling {
    room: usize,
    taken: usize,
    error: SinkError,
}

impl Sink for Filling {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError> {
        if self.taken + bytes.len() > self.room {
            return Err(self.error.clone());
        }
        self.taken += bytes.len();
        Ok(())
    }
}

#[test]
fn a_full_store_refuses_the_batch_and_any_other_error_fails_it_in_its_words() {
    let project = project();
    let mut full = Filling {
        room: 100_000,
        taken: 0,
        error: SinkError::Full,
    };
    assert!(matches!(
        make_zip(
            order(&project, ZipBatch::Stems),
            &mut full,
            ZipBreakage::default()
        ),
        Answer::ZipRefused(ZipRefusal::NoRoom)
    ));
    let mut broken = Filling {
        room: 0,
        taken: 0,
        error: SinkError::Failed("the disk went away".to_owned()),
    };
    let Answer::Failed(failure) = make_zip(
        order(&project, ZipBatch::Stems),
        &mut broken,
        ZipBreakage::default(),
    ) else {
        panic!("a failing sink did not fail the batch");
    };
    assert_eq!(failure.message, "the disk went away");
}

#[test]
fn an_entry_that_fails_names_itself_and_a_missing_source_fails_in_the_renders_words() {
    let project = project();
    let second = ZipBreakage {
        failing_entry: Some(1),
        ..ZipBreakage::default()
    };
    let (answer, _) = made(order(&project, ZipBatch::Stems), second);
    let Answer::Failed(failure) = answer else {
        panic!("the second entry's failure did not fail the batch");
    };
    assert_eq!(failure.stage, FailureStage::Render);
    assert!(
        failure.message.starts_with("02-drums.wav: "),
        "{}",
        failure.message
    );
    let without_the_kit = ZipOrder {
        files: files()
            .into_iter()
            .filter(|file| file.kind != SourceKind::Kit)
            .collect(),
        ..order(&project, ZipBatch::Stems)
    };
    let (answer, archive) = made(without_the_kit, ZipBreakage::default());
    let Answer::Failed(failure) = answer else {
        panic!("a missing kit did not fail the batch");
    };
    assert_eq!(failure.stage, FailureStage::Resolution);
    assert!(
        failure.message.contains("drums.evilkit"),
        "{}",
        failure.message
    );
    assert!(archive.is_empty());
}

#[test]
fn a_crc_of_zeros_is_what_its_control_writes() {
    let project = project();
    let zeros = ZipBreakage {
        crc_of_zeros: true,
        ..ZipBreakage::default()
    };
    let (_, archive) = made(order(&project, ZipBatch::Stems), zeros);
    assert!(read(&archive).iter().all(|entry| entry.crc == 0));
}

#[test]
fn a_zips_request_and_its_answers_round_trip() {
    let request = Request::RenderZip {
        project_text: SONG.to_owned(),
        files: files(),
        batch: ZipBatch::Parts,
        modified: MODIFIED,
        limit_bytes: 1 << 33,
        limit_entries: 7,
        file_name: "0e4b-made.zip".to_owned(),
    };
    let encoded = wire::encode_request(&request);
    assert_eq!(encoded.buffers.len(), 2);
    let buffers = encoded
        .buffers
        .iter()
        .map(|buffer| buffer.to_vec())
        .collect();
    assert_eq!(
        wire::decode_request(&encoded.form, buffers).unwrap(),
        request
    );
    let figures = MadeFigures {
        kind: MadeKind::Zip {
            entries_made: 3,
            entries_skipped: 1,
        },
        note_count: 4,
        track_count: 5,
        native_only_automation_events: 0,
        unsupported_controller_events: 6,
        unsupported_mixer_automation_events: 7,
        skipped_drum_notes: 8,
    };
    let encoded = wire::encode_answer(Answer::MadeInStore {
        figures,
        size: 3_221_225_472,
    });
    assert!(encoded.file.is_empty(), "no body travels");
    assert_eq!(
        wire::decode_answer(&encoded.form, NO_BUFFERS).unwrap().form,
        AnswerForm::Made {
            figures,
            size: 3_221_225_472
        }
    );
    for refusal in [
        ZipRefusal::TooLarge { limit_bytes: 9 },
        ZipRefusal::TooManyEntries { limit: 2 },
        ZipRefusal::NothingToExport,
        ZipRefusal::NoRoom,
        ZipRefusal::NoStore,
    ] {
        let encoded = wire::encode_answer(Answer::ZipRefused(refusal));
        assert_eq!(
            wire::decode_answer(&encoded.form, NO_BUFFERS).unwrap().form,
            AnswerForm::ZipRefused(refusal)
        );
    }
}

#[test]
fn a_zip_asked_with_no_sink_fails_and_one_with_a_sink_is_made() {
    let request = Request::RenderZip {
        project_text: serde_json::to_string(&project()).unwrap(),
        files: files(),
        batch: ZipBatch::Stems,
        modified: MODIFIED,
        limit_bytes: 1 << 30,
        limit_entries: 10,
        file_name: "made.zip".to_owned(),
    };
    assert!(matches!(
        evil_render_worker::work::answer(request.clone()),
        Answer::Failed(_)
    ));
    let mut sink = Concatenating::default();
    let mut heard = Vec::new();
    let answer = evil_render_worker::work::answer_into_reporting(
        request,
        &mut sink,
        ZipBreakage::default(),
        &mut |progress| heard.push((progress.rendered_tracks, progress.tracks)),
    );
    assert!(matches!(answer, Answer::MadeInStore { .. }));
    assert_eq!(read(&sink.0).len(), 2);
    assert_eq!(heard, [(0, 2), (1, 2), (2, 2)], "it counts its entries");
}

/// The gate's zip fixture, its muted track's patch given as the gate's `give=patch` gives it.
const FOUR_TRACKS: &str =
    include_str!("../../../coordination/web/probes/fixtures/zip-four-tracks.evil");
/// What its stems' and parts' zips hold, entry by entry: the batch, the name, the size, and the
/// CRC-32 as the desktop's target makes it and as wasm's does — wasm takes its floating-point
/// functions from a mathematics library of its own, which rounds a few samples a step apart. This
/// test holds the desktop's column; `wasm-tests` and the gate's rows hold wasm's.
const FOUR_TRACKS_ENTRIES: &str =
    include_str!("../../../wasm-tests/fixtures/expected/zip-four-tracks-entries.txt");

#[test]
fn the_gates_zip_fixture_makes_the_desktops_wavs_its_tracked_entries_name() {
    let project = Project::from_json(FOUR_TRACKS).unwrap();
    let given = || {
        vec![GivenFile::new(
            SourceKind::Patch,
            "patches/missing.json",
            LEAD.to_vec(),
        )]
    };
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "patches/missing.json", LEAD);
    let mut lines = Vec::new();
    for (batch, label) in [(ZipBatch::Stems, "stems"), (ZipBatch::Parts, "parts")] {
        let plan = match batch {
            ZipBatch::Stems => evil_render::stem_export_plan(&project, None),
            ZipBatch::Parts => evil_render::part_export_plan(&project, None, None),
        }
        .unwrap();
        let (answer, archive) = made(
            ZipOrder {
                files: given(),
                ..order(&project, batch)
            },
            ZipBreakage::default(),
        );
        assert!(matches!(answer, Answer::MadeInStore { .. }));
        let entries = read(&archive);
        assert_eq!(entries.len(), plan.exports.len());
        for (entry, export) in entries.iter().zip(&plan.exports) {
            let desktop = evil_render::render_project_scoped(&project, &sources, export.scope)
                .unwrap()
                .sound
                .to_wav_bytes()
                .unwrap();
            assert_eq!(entry.bytes, desktop, "{}", entry.name);
            assert_eq!(entry.crc, bitwise_crc(&desktop));
            lines.push(format!(
                "{label} {} {} {:08x}",
                entry.name,
                entry.bytes.len(),
                entry.crc
            ));
        }
    }
    let tracked: Vec<String> = FOUR_TRACKS_ENTRIES
        .lines()
        .map(|line| line.split(' ').take(4).collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(
        tracked,
        lines,
        "the tracked entries are not what the fixture makes:\n{}",
        lines.join("\n")
    );
}

/// The gate's fixture of hostile names: tracks and patterns named with separators, `..`, a
/// leading dot, control characters, three hundred bytes, and two of one name.
const HOSTILE_NAMES: &str =
    include_str!("../../../coordination/web/probes/fixtures/zip-hostile-names.evil");
/// Its stems' and parts' entry names, which the gate's row holds the browser's zips to.
const HOSTILE_NAMES_ENTRIES: &str =
    include_str!("../../../wasm-tests/fixtures/expected/zip-hostile-names-entries.txt");

#[test]
fn hostile_names_become_evil_renders_names_unique_and_tracked() {
    let project = Project::from_json(HOSTILE_NAMES).unwrap();
    let mut lines = Vec::new();
    for (batch, label) in [(ZipBatch::Stems, "stems"), (ZipBatch::Parts, "parts")] {
        let plan = match batch {
            ZipBatch::Stems => evil_render::stem_export_plan(&project, None),
            ZipBatch::Parts => evil_render::part_export_plan(&project, None, None),
        }
        .unwrap();
        let (answer, archive) = made(order(&project, batch), ZipBreakage::default());
        assert!(matches!(answer, Answer::MadeInStore { .. }));
        let names: Vec<String> = read(&archive).into_iter().map(|entry| entry.name).collect();
        let planned: Vec<&str> = plan
            .exports
            .iter()
            .map(|export| export.file_name.as_str())
            .collect();
        assert_eq!(names, planned);
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len(), "{names:?}");
        lines.extend(names.into_iter().map(|name| format!("{label} {name}")));
    }
    let tracked: Vec<&str> = HOSTILE_NAMES_ENTRIES.lines().collect();
    assert_eq!(
        tracked,
        lines,
        "the tracked names are not what the fixture makes:\n{}",
        lines.join("\n")
    );
}
