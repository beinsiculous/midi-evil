//! The wire on the desktop: every request and answer round trips through its form and buffers,
//! a form whose lengths lie is refused without anything allocated on their word, and the work a
//! worker does gives what the desktop gives.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use evil_project::Project;
use evil_render::{MemorySources, RenderOutput, SourceKind};
use evil_render_worker::wire::{
    self, Answer, AnswerBuffers, AnswerForm, Failure, FailureStage, GivenFile, MadeFigures,
    MadeKind, Request,
};
use evil_synth::{ChannelMeter, MixAnalysis, StereoSound};

/// The system's allocator, keeping the largest single allocation each thread asked of it since
/// it was last reset: how a test sees that a decoder allocated nothing on a length it was lied to
/// about. Per thread, because the other tests allocate meanwhile on threads of their own.
struct LargestAllocation;

thread_local! {
    // Initialised without allocating and dropped without a destructor, so the allocator may
    // read it.
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

fn note(size: usize) {
    LARGEST.with(|largest| largest.set(largest.get().max(size)));
}

unsafe impl GlobalAlloc for LargestAllocation {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        note(size);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: LargestAllocation = LargestAllocation;

const SONG: &str = include_str!("../../../wasm-tests/fixtures/song.evil");
const LEAD: &[u8] = include_bytes!("../../../wasm-tests/fixtures/lead.json");
const DRUMS: &[u8] = include_bytes!("../../../wasm-tests/fixtures/drums.evilkit");
const PULSE: &[u8] = include_bytes!("../../../wasm-tests/fixtures/pulse.wav");
const PULSE_DRAFT: &str = include_str!("../../../wasm-tests/fixtures/expected/pulse-draft.json");
const BACH: &str = include_str!("../../../coordination/web/probes/fixtures/bach.evil");
const BACH_EXPORT: &[u8] = include_bytes!("../../../wasm-tests/fixtures/expected/bach-export.mid");
const MISSING_PATCH_MUTED: &str =
    include_str!("../../../coordination/web/probes/fixtures/missing-patch-muted.evil");
const MISSING_PATCH_MUTED_EXPORT: &[u8] =
    include_bytes!("../../../wasm-tests/fixtures/expected/missing-patch-muted-export.mid");
const NATIVE_ONLY_AUTOMATION: &str =
    include_str!("../../../coordination/web/probes/fixtures/native-only-automation.evil");

fn files() -> Vec<GivenFile> {
    vec![
        GivenFile {
            kind: SourceKind::Patch,
            reference: "lead.json".to_owned(),
            bytes: LEAD.to_vec(),
        },
        GivenFile {
            kind: SourceKind::Kit,
            reference: "drums.evilkit".to_owned(),
            bytes: DRUMS.to_vec(),
        },
    ]
}

fn round_trip(request: &Request) -> Request {
    let encoded = wire::encode_request(request);
    let buffers = encoded
        .buffers
        .iter()
        .map(|buffer| buffer.to_vec())
        .collect();
    wire::decode_request(&encoded.form, buffers).unwrap()
}

/// An answer's form decoded against its own buffers, and the render made whole again.
fn render_round_trip(output: RenderOutput) -> RenderOutput {
    let encoded = wire::encode_answer(Answer::Rendered(output));
    let decoded = wire::decode_answer(&encoded.form, lengths(&encoded)).unwrap();
    assert_eq!(decoded.worker_memory_bytes, None);
    let AnswerForm::Rendered(form) = decoded.form else {
        panic!("a render answered something else");
    };
    form.into_output(encoded.left, encoded.right, &encoded.meter_blocks)
        .unwrap()
}

fn lengths(encoded: &wire::EncodedAnswer) -> AnswerBuffers {
    AnswerBuffers {
        left: encoded.left.len(),
        right: encoded.right.len(),
        meter_blocks: encoded.meter_blocks.len(),
    }
}

/// A render's output with a value of its own in every field, and two meters of different
/// lengths.
fn every_field() -> RenderOutput {
    RenderOutput {
        sound: StereoSound {
            left: vec![0.25, -0.5, 0.125],
            right: vec![-0.25, 0.5, -0.125],
            sample_rate: 44_100,
        },
        mix_analysis: MixAnalysis {
            pre_saturator_peak: [1.25, 0.75],
            clipped_frames: 7,
        },
        channel_meters: vec![
            (
                0,
                ChannelMeter {
                    pre_sum_peak: [0.5, 0.25],
                    clipped_frames: 1,
                    meter_blocks: vec![[0.1, 0.2], [0.3, 0.4]],
                },
            ),
            (
                3,
                ChannelMeter {
                    pre_sum_peak: [0.75, 0.625],
                    clipped_frames: 2,
                    meter_blocks: vec![[0.5, 0.6]],
                },
            ),
        ],
        note_count: 11,
        track_count: 4,
        unsupported_controller_events: 3,
        unsupported_mixer_automation_events: 5,
        skipped_drum_notes: 2,
    }
}

fn same_output(first: &RenderOutput, second: &RenderOutput) {
    assert_eq!(first.sound.left, second.sound.left);
    assert_eq!(first.sound.right, second.sound.right);
    assert_eq!(first.sound.sample_rate, second.sound.sample_rate);
    assert_eq!(first.mix_analysis, second.mix_analysis);
    assert_eq!(first.channel_meters, second.channel_meters);
    assert_eq!(first.note_count, second.note_count);
    assert_eq!(first.track_count, second.track_count);
    assert_eq!(
        first.unsupported_controller_events,
        second.unsupported_controller_events
    );
    assert_eq!(
        first.unsupported_mixer_automation_events,
        second.unsupported_mixer_automation_events
    );
    assert_eq!(first.skipped_drum_notes, second.skipped_drum_notes);
}

#[test]
fn a_render_answer_round_trips_with_every_field_and_its_meters() {
    let output = every_field();
    let again = render_round_trip(every_field());
    same_output(&output, &again);
}

#[test]
fn a_render_answer_is_read_without_its_buffers_and_names_their_lengths() {
    let encoded = wire::encode_answer(Answer::Rendered(every_field()));
    assert_eq!(encoded.meter_blocks, [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
    let decoded = wire::decode_answer(&encoded.form, lengths(&encoded)).unwrap();
    let AnswerForm::Rendered(form) = decoded.form else {
        panic!("a render answered something else");
    };
    assert_eq!(form.frames, 3);
    assert_eq!(form.sample_rate, 44_100);
    let blocks: Vec<_> = form
        .channel_meters
        .iter()
        .map(|meter| (meter.channel, meter.block_count))
        .collect();
    assert_eq!(blocks, [(0, 2), (3, 1)]);
}

#[test]
fn a_draft_answer_and_a_returned_failure_round_trip() {
    let encoded = wire::encode_answer(Answer::Drafted {
        json: PULSE_DRAFT.to_owned(),
    });
    assert_eq!(
        wire::decode_answer(&encoded.form, lengths(&encoded))
            .unwrap()
            .form,
        AnswerForm::Drafted {
            json: PULSE_DRAFT.to_owned()
        }
    );
    for failure in [
        Failure {
            stage: FailureStage::Resolution,
            message: "could not resolve instrument source lead.json: lead.json is not among the \
                      files given"
                .to_owned(),
            cancelled: false,
        },
        Failure {
            stage: FailureStage::Render,
            message: "render cancelled".to_owned(),
            cancelled: true,
        },
    ] {
        let encoded = wire::encode_answer(Answer::Failed(failure.clone()));
        assert_eq!(
            wire::decode_answer(&encoded.form, lengths(&encoded))
                .unwrap()
                .form,
            AnswerForm::Failed(failure)
        );
    }
}

#[test]
fn a_render_request_and_a_draft_request_round_trip() {
    for request in [
        Request::Render {
            project_text: SONG.to_owned(),
            start_tick: 480,
            end_tick: Some(1_920),
            files: files(),
        },
        Request::Render {
            project_text: SONG.to_owned(),
            start_tick: 0,
            end_tick: None,
            files: Vec::new(),
        },
        Request::Draft {
            file_name: "pulse.wav".to_owned(),
            recording: PULSE.to_vec(),
            beats_per_minute: Some(120.0),
            grid: 16,
        },
        Request::Draft {
            file_name: "pulse.wav".to_owned(),
            recording: PULSE.to_vec(),
            beats_per_minute: None,
            grid: 8,
        },
    ] {
        assert_eq!(round_trip(&request), request);
    }
}

#[test]
fn a_request_sent_too_few_too_many_or_the_wrong_buffers_is_refused() {
    let request = Request::Render {
        project_text: SONG.to_owned(),
        start_tick: 0,
        end_tick: None,
        files: files(),
    };
    let encoded = wire::encode_request(&request);
    let given: Vec<Vec<u8>> = encoded
        .buffers
        .iter()
        .map(|buffer| buffer.to_vec())
        .collect();
    assert!(wire::decode_request(&encoded.form, given[..1].to_vec()).is_err());
    let mut more = given.clone();
    more.push(Vec::new());
    assert!(wire::decode_request(&encoded.form, more).is_err());
    let mut shorter = given;
    shorter[1].pop();
    assert!(wire::decode_request(&encoded.form, shorter).is_err());
}

/// A form's eight bytes at `at` replaced by `value`, little-endian.
fn lying(form: &[u8], at: usize, value: u64) -> Vec<u8> {
    let mut lied = form.to_vec();
    lied[at..at + 8].copy_from_slice(&value.to_le_bytes());
    lied
}

/// What decoding allocated at most: never more than a few kilobytes, whatever the form claimed.
fn largest_allocation_of(decode: impl FnOnce()) -> usize {
    LARGEST.with(|largest| largest.set(0));
    decode();
    LARGEST.with(Cell::get)
}

#[test]
fn a_decoder_given_lengths_that_lie_refuses_without_allocating_them() {
    const FAR_TOO_MANY: u64 = 1 << 40;
    // The render request's project text: its length is the form's first count, after the
    // version and the kind.
    let request = Request::Render {
        project_text: "{}".to_owned(),
        start_tick: 0,
        end_tick: None,
        files: Vec::new(),
    };
    let form = wire::encode_request(&request).form;
    let lied = lying(&form, 8, FAR_TOO_MANY);
    let largest = largest_allocation_of(|| {
        assert!(wire::decode_request(&lied, Vec::new()).is_err());
    });
    assert!(largest < 4_096, "the decoder allocated {largest} bytes");
    // Its count of files, after the text (8 + 2), the start (8) and the end (9).
    let lied = lying(&form, 8 + 8 + 2 + 8 + 9, FAR_TOO_MANY);
    let largest = largest_allocation_of(|| {
        assert!(wire::decode_request(&lied, Vec::new()).is_err());
    });
    assert!(largest < 4_096, "the decoder allocated {largest} bytes");

    // A render answer's frames, then its count of channel meters, then a meter's blocks.
    let encoded = wire::encode_answer(Answer::Rendered(every_field()));
    let buffers = lengths(&encoded);
    let frames_at = 8 + 4;
    let meters_at = frames_at + 8 + 4 + 4 + 8;
    let first_block_count_at = meters_at + 8 + 8 + 4 + 4 + 8;
    for at in [frames_at, meters_at, first_block_count_at] {
        let lied = lying(&encoded.form, at, FAR_TOO_MANY);
        let largest = largest_allocation_of(|| {
            assert!(wire::decode_answer(&lied, buffers).is_err());
        });
        assert!(
            largest < 4_096,
            "at {at} the decoder allocated {largest} bytes"
        );
    }
    // A meter that claims a block more than the buffer beside it holds.
    let lied = lying(&encoded.form, first_block_count_at, 3);
    assert!(wire::decode_answer(&lied, buffers).is_err());
    // Channels of another length than the form says.
    let shorter = AnswerBuffers {
        left: buffers.left - 1,
        ..buffers
    };
    assert!(wire::decode_answer(&encoded.form, shorter).is_err());
    // A draft or a failure sent buffers it does not have.
    let drafted = wire::encode_answer(Answer::Drafted {
        json: String::new(),
    });
    assert!(wire::decode_answer(&drafted.form, buffers).is_err());
}

#[test]
fn a_form_of_another_version_or_with_bytes_past_its_end_is_refused() {
    let encoded = wire::encode_answer(Answer::Drafted {
        json: "{}".to_owned(),
    });
    let mut other_version = encoded.form.clone();
    other_version[0] += 1;
    assert!(wire::decode_answer(&other_version, lengths(&encoded)).is_err());
    let mut longer = encoded.form.clone();
    longer.push(0);
    assert!(wire::decode_answer(&longer, lengths(&encoded)).is_err());
    assert!(wire::decode_answer(&encoded.form[..6], lengths(&encoded)).is_err());
}

#[test]
fn a_render_in_the_work_is_the_desktops_render_of_the_same_project_and_files() {
    let project = Project::from_json(SONG).unwrap();
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "lead.json", LEAD);
    sources.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    let expected = evil_render::render_project_range(&project, &sources, 0, None).unwrap();
    let request = round_trip(&Request::Render {
        project_text: SONG.to_owned(),
        start_tick: 0,
        end_tick: None,
        files: files(),
    });
    let Answer::Rendered(output) = evil_render_worker::work::answer(request) else {
        panic!("the render failed");
    };
    same_output(&expected, &render_round_trip(output));
}

#[test]
fn a_missing_source_in_the_work_fails_at_resolution_in_the_desktops_words() {
    let mut given = files();
    given.remove(0);
    let answer = evil_render_worker::work::answer(Request::Render {
        project_text: SONG.to_owned(),
        start_tick: 0,
        end_tick: None,
        files: given,
    });
    let Answer::Failed(failure) = answer else {
        panic!("a render with a missing source did not fail");
    };
    assert_eq!(
        failure,
        Failure {
            stage: FailureStage::Resolution,
            message: "could not resolve instrument source lead.json: lead.json is not among the \
                      files given"
                .to_owned(),
            cancelled: false,
        }
    );
}

#[test]
fn a_draft_in_the_work_is_the_desktops_draft() {
    let answer = evil_render_worker::work::answer(Request::Draft {
        file_name: "pulse.wav".to_owned(),
        recording: PULSE.to_vec(),
        beats_per_minute: Some(120.0),
        grid: 16,
    });
    let Answer::Drafted { json } = answer else {
        panic!("the draft failed");
    };
    assert_eq!(json + "\n", PULSE_DRAFT);
}

#[test]
fn a_wav_request_and_an_export_request_round_trip_and_differ_from_a_render() {
    let wav = Request::RenderWav {
        project_text: SONG.to_owned(),
        start_tick: 480,
        end_tick: Some(1_920),
        files: files(),
    };
    let export = Request::ExportMidi {
        project_text: SONG.to_owned(),
        start_tick: 0,
        end_tick: None,
        files: files(),
    };
    assert_eq!(round_trip(&wav), wav);
    assert_eq!(round_trip(&export), export);
    let render = wire::encode_request(&Request::Render {
        project_text: SONG.to_owned(),
        start_tick: 480,
        end_tick: Some(1_920),
        files: files(),
    })
    .form;
    assert_ne!(wire::encode_request(&wav).form, render);
}

#[test]
fn a_made_file_answers_with_its_figures_and_its_bytes_apart_from_the_buffers() {
    let figures = MadeFigures {
        kind: MadeKind::Midi,
        note_count: 1,
        track_count: 2,
        native_only_automation_events: 3,
        unsupported_controller_events: 4,
        unsupported_mixer_automation_events: 5,
        skipped_drum_notes: 6,
    };
    let encoded = wire::encode_answer(Answer::Made {
        figures,
        bytes: vec![7; 9],
    });
    assert_eq!(encoded.file, vec![7; 9]);
    assert_eq!(
        lengths(&encoded),
        AnswerBuffers {
            left: 0,
            right: 0,
            meter_blocks: 0
        }
    );
    assert_eq!(
        wire::decode_answer(&encoded.form, lengths(&encoded))
            .unwrap()
            .form,
        AnswerForm::Made { figures, size: 9 }
    );
    let sent_channels = AnswerBuffers {
        left: 1,
        right: 1,
        meter_blocks: 0,
    };
    assert!(wire::decode_answer(&encoded.form, sent_channels).is_err());
}

#[test]
fn a_wav_in_the_work_is_the_desktops_wav_of_the_same_render() {
    let project = Project::from_json(SONG).unwrap();
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "lead.json", LEAD);
    sources.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    let expected = evil_render::render_project_range(&project, &sources, 480, Some(3_840)).unwrap();
    let answer = evil_render_worker::work::answer(round_trip(&Request::RenderWav {
        project_text: SONG.to_owned(),
        start_tick: 480,
        end_tick: Some(3_840),
        files: files(),
    }));
    let Answer::Made { figures, bytes } = answer else {
        panic!("the WAV failed");
    };
    assert_eq!(bytes, expected.sound.to_wav_bytes().unwrap());
    assert_eq!(figures.kind, MadeKind::Wav);
    assert_eq!(
        (
            figures.note_count,
            figures.track_count,
            figures.skipped_drum_notes
        ),
        (
            expected.note_count,
            expected.track_count,
            expected.skipped_drum_notes
        )
    );
}

#[test]
fn an_export_in_the_work_is_the_desktops_export_and_the_recorded_file() {
    let project = Project::from_json(SONG).unwrap();
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "lead.json", LEAD);
    sources.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    let expected = evil_exports::export_native_project(&project, &sources).unwrap();
    let export = |project_text: &str, files| {
        evil_render_worker::work::answer(round_trip(&Request::ExportMidi {
            project_text: project_text.to_owned(),
            start_tick: 0,
            end_tick: None,
            files,
        }))
    };
    let Answer::Made { figures, bytes } = export(SONG, files()) else {
        panic!("the export failed");
    };
    assert_eq!(bytes, expected.data);
    assert_eq!(
        figures,
        MadeFigures {
            kind: MadeKind::Midi,
            note_count: expected.note_count,
            track_count: expected.track_count,
            native_only_automation_events: expected.native_only_mixer_automation_events,
            unsupported_controller_events: 0,
            unsupported_mixer_automation_events: 0,
            skipped_drum_notes: 0,
        }
    );
    // The file the browser gate's export of `bach` is held to.
    let Answer::Made { bytes, .. } = export(BACH, Vec::new()) else {
        panic!("the export of bach failed");
    };
    assert_eq!(bytes, BACH_EXPORT);
}

/// The worker's export of `project_text` given `files`.
fn exported(project_text: &str, files: Vec<GivenFile>) -> Answer {
    evil_render_worker::work::answer(round_trip(&Request::ExportMidi {
        project_text: project_text.to_owned(),
        start_tick: 0,
        end_tick: None,
        files,
    }))
}

#[test]
fn a_muted_track_on_a_patch_file_given_exports_to_the_recorded_native_bytes() {
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "patches/missing.json", LEAD);
    let native = evil_exports::export_native_project(
        &Project::from_json(MISSING_PATCH_MUTED).unwrap(),
        &sources,
    )
    .unwrap();
    assert_eq!(native.data, MISSING_PATCH_MUTED_EXPORT);
    // The file the browser gate's export of `missing-patch-muted`, given the patch, is held to.
    let given = vec![GivenFile {
        kind: SourceKind::Patch,
        reference: "patches/missing.json".to_owned(),
        bytes: LEAD.to_vec(),
    }];
    let Answer::Made { bytes, .. } = exported(MISSING_PATCH_MUTED, given) else {
        panic!("the export of the muted patch's project failed");
    };
    assert_eq!(bytes, MISSING_PATCH_MUTED_EXPORT);
}

#[test]
fn native_only_automation_is_counted_in_the_exports_figures() {
    let Answer::Made { figures, .. } = exported(NATIVE_ONLY_AUTOMATION, Vec::new()) else {
        panic!("the export of native-only automation failed");
    };
    assert_eq!(figures.native_only_automation_events, 3);
    assert_eq!(figures.note_count, 3);
}

#[test]
fn an_export_that_cannot_be_made_fails_in_the_exports_own_words() {
    let mut project = Project::from_json(SONG).unwrap();
    project.tracks.truncate(1);
    let template = project.tracks[0].clone();
    for index in 0..16 {
        let mut track = template.clone();
        track.name = format!("Lead {index}");
        project.tracks.push(track);
    }
    let mut instruments = project.instruments.clone();
    for index in 0..16 {
        let mut instrument = instruments[project.tracks[0].instrument].clone();
        instrument.name = format!("Lead {index}");
        instruments.push(instrument);
        project.tracks[index + 1].instrument = instruments.len() - 1;
    }
    project.instruments = instruments;
    let mut sources = MemorySources::default();
    sources.insert(SourceKind::Patch, "lead.json", LEAD);
    sources.insert(SourceKind::Kit, "drums.evilkit", DRUMS);
    let expected = evil_exports::export_native_project(&project, &sources)
        .expect_err("sixteen melodic instruments do not fit the channels");
    let answer = evil_render_worker::work::answer(Request::ExportMidi {
        project_text: serde_json::to_string(&project).unwrap(),
        start_tick: 0,
        end_tick: None,
        files: files(),
    });
    let Answer::Failed(failure) = answer else {
        panic!("an export that cannot be made was made");
    };
    assert_eq!(failure.stage, FailureStage::Render);
    assert_eq!(failure.message, expected.to_string());
}
