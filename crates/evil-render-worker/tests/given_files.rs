//! The files a page holds, on the desktop: an inspection's request and answers round trip, a
//! picked patch or kit is inspected as a render's loader reads it, a given file serves every
//! reference it is named under, and a given file whose bytes are not what its inspection read is
//! refused by its place before anything parses it.

use evil_project::Project;
use evil_render::{MemorySources, SoundCosts, SourceKind};
use evil_render_worker::wire::{
    self, Answer, AnswerBuffers, AnswerForm, Failure, FailureStage, GivenFile, Inspection, Request,
};
use evil_render_worker::work::{INSPECTED_NAME_LIMIT_BYTES, INSPECTION_REFUSAL_LIMIT_BYTES};

const SONG: &str = include_str!("../../../wasm-tests/fixtures/song.evil");
const LEAD: &[u8] = include_bytes!("../../../wasm-tests/fixtures/lead.json");
const DRUMS: &[u8] = include_bytes!("../../../wasm-tests/fixtures/drums.evilkit");

const NO_BUFFERS: AnswerBuffers = AnswerBuffers {
    left: 0,
    right: 0,
    meter_blocks: 0,
};

fn round_trip(request: &Request) -> Request {
    let encoded = wire::encode_request(request);
    let buffers = encoded
        .buffers
        .iter()
        .map(|buffer| buffer.to_vec())
        .collect();
    wire::decode_request(&encoded.form, buffers).unwrap()
}

fn answer_round_trip(answer: Answer) -> AnswerForm {
    let encoded = wire::encode_answer(answer);
    wire::decode_answer(&encoded.form, NO_BUFFERS).unwrap().form
}

/// The inspection of `bytes` picked as `file_name`.
fn inspected_as(kind: SourceKind, file_name: &str, bytes: &[u8]) -> Answer {
    evil_render_worker::work::answer(round_trip(&Request::Inspect {
        kind,
        file_name: file_name.to_owned(),
        bytes: bytes.to_vec(),
    }))
}

fn inspected(kind: SourceKind, bytes: &[u8]) -> Answer {
    let file_name = match kind {
        SourceKind::Patch => "picked.json",
        SourceKind::Kit => "picked.evilkit",
    };
    inspected_as(kind, file_name, bytes)
}

fn refusal_of(answer: Answer) -> String {
    let Answer::Failed(Failure { message, .. }) = answer else {
        panic!("the inspection was not refused");
    };
    message
}

#[test]
fn an_inspections_request_and_its_answers_round_trip() {
    let request = Request::Inspect {
        kind: SourceKind::Kit,
        file_name: "drums.evilkit".to_owned(),
        bytes: DRUMS.to_vec(),
    };
    assert_eq!(round_trip(&request), request);
    // A name longer than a request carries is cut on a character, and a form naming more is
    // refused.
    let long = Request::Inspect {
        kind: SourceKind::Patch,
        file_name: format!("{}.json", "é".repeat(INSPECTED_NAME_LIMIT_BYTES)),
        bytes: LEAD.to_vec(),
    };
    let Request::Inspect { file_name, .. } = round_trip(&long) else {
        panic!("the inspection did not round trip as one");
    };
    assert_eq!(file_name, "é".repeat(INSPECTED_NAME_LIMIT_BYTES / 2));
    let inspection = Inspection {
        name: "Lead".to_owned(),
        midi_program: Some(81),
        send_gains: [0.25, 0.5],
        crc: 0xDEAD_BEEF,
        costs: SoundCosts {
            channels: 1,
            held_tail_seconds: 1.25,
            ring_seconds: 30.0,
            feeds_sends: [false, true],
        },
    };
    assert_eq!(
        answer_round_trip(Answer::Inspected(inspection.clone())),
        AnswerForm::Inspected(inspection)
    );
    let no_program = Inspection {
        name: "Kit".to_owned(),
        midi_program: None,
        send_gains: [0.0, 0.0],
        crc: 7,
        costs: SoundCosts {
            channels: 2,
            held_tail_seconds: 0.0,
            ring_seconds: 0.0,
            feeds_sends: [false; 2],
        },
    };
    assert_eq!(
        answer_round_trip(Answer::Inspected(no_program.clone())),
        AnswerForm::Inspected(no_program)
    );
    assert_eq!(
        answer_round_trip(Answer::FileChanged { place: 3 }),
        AnswerForm::FileChanged { place: 3 }
    );
}

#[test]
fn an_inspections_form_made_without_its_file_reads_with_the_file_beside_it_and_no_other_length() {
    let form = wire::encode_inspection_form(SourceKind::Patch, "lead.json", LEAD.len() as u64);
    assert_eq!(
        wire::decode_request(&form, vec![LEAD.to_vec()]).unwrap(),
        Request::Inspect {
            kind: SourceKind::Patch,
            file_name: "lead.json".to_owned(),
            bytes: LEAD.to_vec(),
        }
    );
    for length in [LEAD.len() - 1, LEAD.len() + 1] {
        let read = vec![b' '; length];
        assert!(
            wire::decode_request(&form, vec![read]).is_err(),
            "a read of {length} bytes"
        );
    }
    assert!(wire::decode_request(&form, Vec::new()).is_err());
}

#[test]
fn a_given_files_form_carries_its_references_size_and_crc_and_refuses_another_length() {
    let mut lead = GivenFile::new(SourceKind::Patch, "patches/lead.json", LEAD.to_vec());
    lead.references.push("lead.json".to_owned());
    let request = Request::Render {
        project_text: SONG.to_owned(),
        start_tick: 0,
        end_tick: None,
        files: vec![
            lead,
            GivenFile::new(SourceKind::Kit, "drums.evilkit", DRUMS.to_vec()),
        ],
    };
    assert_eq!(round_trip(&request), request);
    // The page writes the form from the sizes and holds no bytes; the script's reads come beside.
    let Request::Render { files, .. } = &request else {
        unreachable!()
    };
    let posted = Request::Render {
        project_text: SONG.to_owned(),
        start_tick: 0,
        end_tick: None,
        files: files
            .iter()
            .map(|file| GivenFile {
                bytes: Vec::new(),
                ..file.clone()
            })
            .collect(),
    };
    let form = wire::encode_request(&posted).form;
    assert_eq!(
        wire::decode_request(&form, vec![LEAD.to_vec(), DRUMS.to_vec()]).unwrap(),
        request
    );
    let mut longer = DRUMS.to_vec();
    longer.push(b' ');
    assert!(wire::decode_request(&form, vec![LEAD.to_vec(), longer]).is_err());
    assert!(wire::decode_request(&form, vec![LEAD.to_vec()]).is_err());
}

#[test]
fn a_patch_and_a_kit_are_inspected_as_their_loaders_read_them() {
    let patch = evil_render::load_patch("lead.json", &{
        let mut sources = MemorySources::default();
        sources.insert(SourceKind::Patch, "lead.json", LEAD);
        sources
    })
    .unwrap();
    let Answer::Inspected(inspection) = inspected(SourceKind::Patch, LEAD) else {
        panic!("the patch was not inspected");
    };
    assert_eq!(inspection.name, patch.name);
    assert_eq!(inspection.midi_program, patch.midi_program);
    assert_eq!(inspection.send_gains, patch.send_gains);
    assert_eq!(inspection.costs, SoundCosts::of_patch(&patch));
    let given = GivenFile::new(SourceKind::Patch, "lead.json", LEAD.to_vec());
    assert_eq!(inspection.crc, given.crc);
    let Answer::Inspected(kit) = inspected(SourceKind::Kit, DRUMS) else {
        panic!("the kit was not inspected");
    };
    let mut kits = MemorySources::default();
    kits.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    let loaded_kit = evil_render::load_drum_kit("drums.evilkit", &kits).unwrap();
    assert_eq!(kit.name, loaded_kit.name);
    assert_eq!(kit.costs, SoundCosts::of_kit(&loaded_kit));
    assert_eq!(kit.midi_program, None);
}

#[test]
fn a_wrong_kind_and_garbage_are_refused_in_the_loaders_words() {
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Kit, "lead.evilkit", LEAD);
    let loaders_words = evil_render::load_drum_kit("lead.evilkit", &sources)
        .unwrap_err()
        .to_string();
    assert_eq!(
        refusal_of(inspected_as(SourceKind::Kit, "lead.evilkit", LEAD)),
        loaders_words
    );
    assert_eq!(
        loaders_words,
        "could not read drum bank: missing field `format` at line 69 column 1"
    );
    assert_eq!(
        refusal_of(inspected_as(
            SourceKind::Patch,
            "lead.json",
            b"\x00\xFFnot a patch"
        )),
        "could not read synth patch lead.json: stream did not contain valid UTF-8"
    );
    assert_eq!(
        refusal_of(inspected_as(SourceKind::Kit, "empty.evilkit", b"")),
        "could not read drum bank: EOF while parsing a value at line 1 column 0"
    );
}

#[test]
fn a_name_longer_than_the_list_shows_is_refused_and_a_refusal_is_cut_on_a_character() {
    let mut patch = evil_synth::Patch {
        name: "n".repeat(INSPECTED_NAME_LIMIT_BYTES),
        ..Default::default()
    };
    let at_the_limit = patch.to_json_pretty().unwrap();
    let Answer::Inspected(inspection) = inspected(SourceKind::Patch, at_the_limit.as_bytes())
    else {
        panic!("a name at the limit was refused");
    };
    assert_eq!(inspection.name.len(), INSPECTED_NAME_LIMIT_BYTES);
    patch.name.push('n');
    let over = patch.to_json_pretty().unwrap();
    assert_eq!(
        refusal_of(inspected(SourceKind::Patch, over.as_bytes())),
        evil_render_worker::work::NAME_TOO_LONG
    );
    // A refusal that quotes a long run of what it read is cut, never inside a character.
    let mut long = String::from("{\"name\": 7, \"");
    long.push_str(&"é".repeat(INSPECTION_REFUSAL_LIMIT_BYTES));
    long.push_str("\": 1}");
    let refusal = refusal_of(inspected(SourceKind::Patch, long.as_bytes()));
    assert!(
        refusal.len() <= INSPECTION_REFUSAL_LIMIT_BYTES,
        "{}",
        refusal.len()
    );
}

#[test]
fn one_given_file_serves_every_reference_it_is_named_under() {
    let mut project = Project::from_json(SONG).unwrap();
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "lead.json", LEAD);
    sources.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    let expected = evil_render::render_project_range(&project, &sources, 0, None).unwrap();
    // The same patch under a second reference, on a second instrument.
    let mut second = project.instruments[0].clone();
    second.source = evil_project::InstrumentSource::Synth {
        patch: "patches/lead.json".to_owned(),
    };
    project.instruments.push(second);
    let mut lead = GivenFile::new(SourceKind::Patch, "lead.json", LEAD.to_vec());
    lead.references.push("patches/lead.json".to_owned());
    let answer = evil_render_worker::work::answer(round_trip(&Request::Render {
        project_text: serde_json::to_string(&project).unwrap(),
        start_tick: 0,
        end_tick: None,
        files: vec![
            lead,
            GivenFile::new(SourceKind::Kit, "drums.evilkit", DRUMS.to_vec()),
        ],
    }));
    let Answer::Rendered(output) = answer else {
        panic!("the render failed");
    };
    assert_eq!(output.sound.left, expected.sound.left);
    assert_eq!(output.sound.right, expected.sound.right);
}

#[test]
fn a_given_file_whose_bytes_are_not_what_was_inspected_is_refused_by_its_place() {
    let mut drums = GivenFile::new(SourceKind::Kit, "drums.evilkit", DRUMS.to_vec());
    // Rewritten at the same length after it was inspected.
    let last = drums.bytes.len() - 2;
    drums.bytes[last] ^= 1;
    let files = vec![
        GivenFile::new(SourceKind::Patch, "lead.json", LEAD.to_vec()),
        drums,
    ];
    for request in [
        Request::Render {
            project_text: SONG.to_owned(),
            start_tick: 0,
            end_tick: None,
            files: files.clone(),
        },
        Request::RenderWav {
            project_text: SONG.to_owned(),
            start_tick: 0,
            end_tick: None,
            files: files.clone(),
        },
        Request::ExportMidi {
            project_text: SONG.to_owned(),
            start_tick: 0,
            end_tick: None,
            files: files.clone(),
        },
    ] {
        assert!(matches!(
            evil_render_worker::work::answer(round_trip(&request)),
            Answer::FileChanged { place: 1 }
        ));
    }
    let mut sink = evil_render_worker::work::Concatenating::default();
    let zip = evil_render_worker::work::answer_into(
        Request::RenderZip {
            project_text: SONG.to_owned(),
            files,
            batch: wire::ZipBatch::Stems,
            modified: wire::DosTime::of(2026, 12, 6, 12, 0, 0),
            limit_bytes: u64::MAX,
            limit_entries: 512,
            file_name: "stems.zip".to_owned(),
        },
        &mut sink,
        evil_render_worker::work::ZipBreakage::default(),
    );
    assert!(matches!(zip, Answer::FileChanged { place: 1 }));
    assert!(sink.0.is_empty(), "nothing was written before the check");
}

#[test]
fn a_failure_of_the_inspection_stage_is_said_at_resolution() {
    let Answer::Failed(failure) = inspected(SourceKind::Patch, b"7") else {
        panic!("a number was inspected as a patch");
    };
    assert_eq!(failure.stage, FailureStage::Resolution);
    assert!(!failure.cancelled);
}
