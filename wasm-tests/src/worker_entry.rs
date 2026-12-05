//! The render worker's entry in wasm, called as its script calls it, with a request the wire's
//! encoder built and an answer the wire's decoder reads: a render of the fixture within a step of
//! the desktop's, a missing source in the desktop's words at the stage the desktop names, and a
//! draft whose project and figures are the desktop's.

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
    let buffers = Array::new();
    for buffer in &encoded.buffers {
        buffers.push(&Uint8Array::from(*buffer));
    }
    let answered = evil_render_worker::entry::answer_request(&encoded.form, buffers);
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
    GivenFile {
        kind: SourceKind::Patch,
        reference: "lead.json".to_owned(),
        bytes: LEAD.to_vec(),
    }
}

fn drums() -> GivenFile {
    GivenFile {
        kind: SourceKind::Kit,
        reference: "drums.evilkit".to_owned(),
        bytes: DRUMS.to_vec(),
    }
}

#[wasm_bindgen_test]
fn the_entry_renders_the_fixture_within_a_step_of_the_desktops_render() {
    let (form, [left, right, meter_blocks]) = answer(&song(vec![lead(), drums()]));
    let AnswerForm::Rendered(rendered) = form else {
        panic!("the render answered {form:?}");
    };
    let output = rendered.into_output(left, right, &meter_blocks).unwrap();
    let wav = output.sound.to_wav_bytes().unwrap();
    crate::recorded_render::assert_matches_the_recorded_render(&wav, SONG_RENDER);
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
