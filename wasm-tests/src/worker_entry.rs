//! The render worker's entry in wasm, called as its script calls it, with a request the wire's
//! encoder built and an answer the wire's decoder reads: a render of the fixture within a step of
//! the desktop's, a missing source in the desktop's words at the stage the desktop names, a
//! draft whose project and figures are the desktop's; a picked patch or kit inspected as the
//! render's loaders read it, a wrong kind and garbage refused; and a render's files given as the
//! page gives them, a form without their bytes and each file's bytes after the form's own buffers
//! in its order, one rewritten at its own length named by its place.

use evil_project::{Note, Part, Pattern, Project};
use evil_render::SourceKind;
use evil_render_worker::wire::{
    self, AnswerBuffers, AnswerForm, Failure, FailureStage, GivenFile, Request,
};
use js_sys::{Array, Float32Array, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

const SONG: &str = include_str!("../fixtures/song.evil");
const LEAD: &[u8] = include_bytes!("../fixtures/lead.json");
const DRUMS: &[u8] = include_bytes!("../fixtures/drums.evilkit");
const PULSE: &[u8] = include_bytes!("../fixtures/pulse.wav");
const PULSE_DRAFT: &str = include_str!("../fixtures/expected/pulse-draft.json");
const SONG_RENDER: &[u8] = include_bytes!("../fixtures/expected/song-render.wav");

/// The entry's answer to `request`: its form read, and the three arrays beside it.
fn answer(request: &Request) -> (AnswerForm, [Vec<f32>; 3]) {
    let encoded = wire::encode_request(request);
    answer_form(&encoded.form, &encoded.buffers, &[])
}

/// The entry's answer to `form`, its own `buffers` and the files read beside it, which the script
/// appends after the form's own in the order they were posted.
fn answer_form(
    form: &[u8],
    buffers: &[&[u8]],
    files_read: &[&[u8]],
) -> (AnswerForm, [Vec<f32>; 3]) {
    let posted = Array::new();
    for buffer in buffers.iter().chain(files_read) {
        posted.push(&Uint8Array::from(*buffer));
    }
    let answered = evil_render_worker::entry::answer_request(form, posted);
    assert_eq!(answered.length(), 4, "a form and three arrays");
    let form = answered.get(0).unchecked_into::<Uint8Array>().to_vec();
    let arrays = [1, 2, 3].map(|index| {
        answered
            .get(index)
            .unchecked_into::<Float32Array>()
            .to_vec()
    });
    let lengths = AnswerBuffers {
        left: arrays[0].len(),
        right: arrays[1].len(),
        meter_blocks: arrays[2].len(),
    };
    (wire::decode_answer(&form, lengths).unwrap().form, arrays)
}

fn song(files: Vec<GivenFile>) -> Request {
    Request::Render {
        project_text: SONG.to_owned(),
        start_tick: 0,
        end_tick: None,
        files,
    }
}

fn lead() -> GivenFile {
    GivenFile::new(SourceKind::Patch, "lead.json", LEAD.to_vec())
}

fn drums() -> GivenFile {
    GivenFile::new(SourceKind::Kit, "drums.evilkit", DRUMS.to_vec())
}

/// The entry's inspection of `bytes` as a sound of `kind`, the file beside a form written from its
/// size alone, as the page writes it.
fn inspected(kind: SourceKind, bytes: &[u8]) -> AnswerForm {
    let name = match kind {
        SourceKind::Patch => "picked.json",
        SourceKind::Kit => "picked.evilkit",
    };
    let form = wire::encode_inspection_form(kind, name, bytes.len() as u64);
    answer_form(&form, &[], &[bytes]).0
}

#[wasm_bindgen_test]
fn the_entry_inspects_a_patch_and_a_kit_as_the_renders_loaders_read_them() {
    let AnswerForm::Inspected(patch) = inspected(SourceKind::Patch, LEAD) else {
        panic!("the patch was not inspected");
    };
    let mut sources = evil_render::MemorySources::default();
    sources.insert(SourceKind::Patch, "lead.json", LEAD);
    sources.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    let loaded = evil_render::load_patch("lead.json", &sources).unwrap();
    assert_eq!(patch.name, loaded.name);
    assert_eq!(patch.midi_program, loaded.midi_program);
    assert_eq!(patch.send_gains, loaded.send_gains);
    assert_eq!(patch.crc, lead().crc);
    let AnswerForm::Inspected(kit) = inspected(SourceKind::Kit, DRUMS) else {
        panic!("the kit was not inspected");
    };
    assert_eq!(
        kit.name,
        evil_render::load_drum_kit("drums.evilkit", &sources)
            .unwrap()
            .name
    );
    assert_eq!(kit.crc, drums().crc);
}

/// A kit's bytes are not refused as a patch: the patch's loader reads the kit's text as a patch of
/// its name and every other field its default, as the desktop's does.
#[wasm_bindgen_test]
fn the_entry_refuses_a_wrong_kind_and_garbage_at_resolution() {
    for (kind, bytes) in [
        (SourceKind::Kit, LEAD),
        (SourceKind::Patch, b"\x00\xFFnot a patch".as_slice()),
        (SourceKind::Kit, b"".as_slice()),
    ] {
        let form = inspected(kind, bytes);
        let AnswerForm::Failed(failure) = &form else {
            panic!("{kind:?} of {} bytes was inspected: {form:?}", bytes.len());
        };
        assert_eq!(failure.stage, FailureStage::Resolution);
        assert!(!failure.message.is_empty());
    }
}

#[wasm_bindgen_test]
fn the_entry_reads_a_renders_files_after_its_form_in_order_and_names_a_changed_one_by_place() {
    // The page writes the form from each file's size and CRC-32, with none of its bytes.
    let without_bytes = |file: GivenFile| GivenFile {
        bytes: Vec::new(),
        ..file
    };
    let request = song(vec![without_bytes(lead()), without_bytes(drums())]);
    let encoded = wire::encode_request(&request);
    // The form's own buffers are the files' empty bytes, which the page does not post.
    assert!(encoded.buffers.iter().all(|buffer| buffer.is_empty()));
    let (form, [left, right, meter_blocks]) = answer_form(&encoded.form, &[], &[LEAD, DRUMS]);
    let AnswerForm::Rendered(rendered) = form else {
        panic!("the render of the files read beside its form answered {form:?}");
    };
    let output = rendered.into_output(left, right, &meter_blocks).unwrap();
    crate::recorded_render::assert_matches_the_recorded_render(
        &output.sound.to_wav_bytes().unwrap(),
        SONG_RENDER,
    );
    let mut rewritten = DRUMS.to_vec();
    let last = rewritten.len() - 2;
    rewritten[last] ^= 1;
    let (form, _) = answer_form(&encoded.form, &[], &[LEAD, &rewritten]);
    assert_eq!(form, AnswerForm::FileChanged { place: 1 });
    // A file read at another length than the form counts is no request at all.
    let (form, _) = answer_form(&encoded.form, &[], &[LEAD, &DRUMS[1..]]);
    assert!(matches!(form, AnswerForm::Failed(_)), "{form:?}");
}

#[wasm_bindgen_test]
fn the_entry_renders_the_fixture_within_a_step_of_the_desktops_render() {
    let mut project = Project::from_json(SONG).unwrap();
    let pattern = project
        .add_pattern(Pattern {
            length_ticks: 1,
            ..Pattern::default()
        })
        .unwrap();
    project
        .add_part(
            0,
            Part {
                pattern,
                start_tick: 0,
                length_ticks: 1_000_000_000_000,
            },
        )
        .unwrap();
    let render = |project: &Project| {
        answer(&Request::Render {
            project_text: project.to_json_pretty().unwrap(),
            start_tick: 0,
            end_tick: None,
            files: vec![lead(), drums()],
        })
    };
    let (form, [left, right, meter_blocks]) = render(&project);
    let AnswerForm::Rendered(rendered) = form else {
        panic!("the render answered {form:?}");
    };
    let output = rendered.into_output(left, right, &meter_blocks).unwrap();
    let wav = output.sound.to_wav_bytes().unwrap();
    crate::recorded_render::assert_matches_the_recorded_render(&wav, SONG_RENDER);

    project.patterns[pattern].notes.push(Note::default());
    let (form, _) = render(&project);
    let AnswerForm::Failed(failure) = form else {
        panic!("the worker accepted oversized sparse repeats");
    };
    assert!(
        failure
            .message
            .contains("arrangement parts expand to too many events")
    );
}

#[wasm_bindgen_test]
fn the_entry_names_a_missing_source_at_resolution_in_the_desktops_words() {
    let (form, _) = answer(&song(vec![drums()]));
    assert_eq!(
        form,
        AnswerForm::Failed(Failure {
            stage: FailureStage::Resolution,
            message: "could not resolve instrument source lead.json: lead.json is not among the \
                      files given"
                .to_owned(),
            cancelled: false,
        })
    );
}

#[wasm_bindgen_test]
fn the_entry_drafts_the_recording_to_the_project_and_figures_the_desktop_gives() {
    let (form, _) = answer(&Request::Draft {
        file_name: "pulse.wav".to_owned(),
        recording: PULSE.to_vec(),
        beats_per_minute: Some(120.0),
        grid: 16,
        limits: wire::DraftLimits {
            frames: 30 * 60 * 48_000,
            text_bytes: 19 * 1_048_576,
        },
    });
    let AnswerForm::Drafted {
        project_text,
        figures,
    } = form
    else {
        panic!("the draft answered {form:?}");
    };
    let expected: serde_json::Value = serde_json::from_str(PULSE_DRAFT).unwrap();
    let project: serde_json::Value = serde_json::from_str(&project_text).unwrap();
    assert_eq!(project, expected["project"]);
    assert_eq!(figures.beats_per_minute, expected["bpm"].as_f64().unwrap());
    assert_eq!(
        figures.note_count as u64,
        expected["note_count"].as_u64().unwrap()
    );
    assert_eq!(
        figures.tempo_candidates.len(),
        expected["tempo_candidates"].as_array().unwrap().len()
    );
}
