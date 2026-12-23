//! The wire on the desktop: every request and answer round trips through its form and buffers,
//! a form whose lengths lie is refused without anything allocated on their word, and the work a
//! worker does gives what the desktop gives.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use evil_project::Project;
use evil_render::{MemorySources, RenderOutput, RenderProgress, SourceKind};
use evil_render_worker::wire::{
    self, Answer, AnswerBuffers, AnswerForm, DraftFigures, DraftLimits, DraftRefusal, Failure,
    FailureStage, GivenFile, MadeFigures, MadeKind, Request, TempoCandidate,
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
        GivenFile::new(SourceKind::Patch, "lead.json", LEAD.to_vec()),
        GivenFile::new(SourceKind::Kit, "drums.evilkit", DRUMS.to_vec()),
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

/// The figures of a draft with two tempo candidates.
fn figures() -> DraftFigures {
    DraftFigures {
        beats_per_minute: 120.0,
        grid: 16,
        note_count: 5,
        quantization_origin_seconds: 0.25,
        tempo_candidates: vec![
            TempoCandidate {
                beats_per_minute: 120.0,
                score: 0.75,
            },
            TempoCandidate {
                beats_per_minute: 60.0,
                score: 0.5,
            },
        ],
    }
}

/// The limits a page names for a draft.
const LIMITS: DraftLimits = DraftLimits {
    frames: 30 * 60 * 48_000,
    text_bytes: 19 * 1_048_576,
};

#[test]
fn a_draft_answer_its_refusals_and_a_returned_failure_round_trip() {
    let encoded = wire::encode_answer(Answer::Drafted {
        project_text: PULSE_DRAFT.to_owned(),
        figures: figures(),
    });
    assert_eq!(
        wire::decode_answer(&encoded.form, lengths(&encoded))
            .unwrap()
            .form,
        AnswerForm::Drafted {
            project_text: PULSE_DRAFT.to_owned(),
            figures: figures(),
        }
    );
    for refusal in [
        DraftRefusal::TooLong {
            frame_limit: LIMITS.frames,
            sample_rate: 44_100,
        },
        DraftRefusal::TextTooLarge {
            limit_bytes: LIMITS.text_bytes,
        },
    ] {
        let encoded = wire::encode_answer(Answer::DraftRefused(refusal));
        assert_eq!(
            wire::decode_answer(&encoded.form, lengths(&encoded))
                .unwrap()
                .form,
            AnswerForm::DraftRefused(refusal)
        );
    }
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
            limits: LIMITS,
        },
        Request::Draft {
            file_name: "pulse.wav".to_owned(),
            recording: PULSE.to_vec(),
            beats_per_minute: None,
            grid: 8,
            limits: DraftLimits {
                frames: 1,
                text_bytes: 2,
            },
        },
    ] {
        assert_eq!(round_trip(&request), request);
    }
}

#[test]
fn a_drafts_form_made_without_its_recording_reads_with_the_recording_beside_it() {
    let form = wire::encode_draft_form("pulse.wav", PULSE.len() as u64, Some(120.0), 16, LIMITS);
    let request = Request::Draft {
        file_name: "pulse.wav".to_owned(),
        recording: PULSE.to_vec(),
        beats_per_minute: Some(120.0),
        grid: 16,
        limits: LIMITS,
    };
    assert_eq!(form, wire::encode_request(&request).form);
    assert_eq!(
        wire::decode_request(&form, vec![PULSE.to_vec()]).unwrap(),
        request
    );
    // A recording read at another length than it was picked with is not the one the form names.
    for read in [&PULSE[..PULSE.len() - 1], PULSE, &[PULSE, &[0]].concat()] {
        if read.len() != PULSE.len() {
            assert!(wire::decode_request(&form, vec![read.to_vec()]).is_err());
        }
    }
    assert!(wire::decode_request(&form, Vec::new()).is_err());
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
        project_text: String::new(),
        figures: figures(),
    });
    assert!(wire::decode_answer(&drafted.form, buffers).is_err());
    let refused = wire::encode_answer(Answer::DraftRefused(DraftRefusal::TextTooLarge {
        limit_bytes: 1,
    }));
    assert!(wire::decode_answer(&refused.form, buffers).is_err());
}

#[test]
fn a_draft_answer_naming_more_tempo_candidates_than_its_form_holds_is_refused() {
    let encoded = wire::encode_answer(Answer::Drafted {
        project_text: String::new(),
        figures: figures(),
    });
    // The count is the eight bytes before the two candidates' thirty-two.
    let mut lied = encoded.form.clone();
    let count_at = lied.len() - 32 - 8;
    lied[count_at..count_at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    let largest = largest_allocation_of(|| {
        assert!(wire::decode_answer(&lied, lengths(&encoded)).is_err());
    });
    assert!(largest < 4_096, "the decoder allocated {largest} bytes");
}

#[test]
fn a_form_of_another_version_or_with_bytes_past_its_end_is_refused() {
    let encoded = wire::encode_answer(Answer::Drafted {
        project_text: "{}".to_owned(),
        figures: figures(),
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

fn draft_of(recording: Vec<u8>, limits: DraftLimits) -> Answer {
    evil_render_worker::work::answer(Request::Draft {
        file_name: "pulse.wav".to_owned(),
        recording,
        beats_per_minute: Some(120.0),
        grid: 16,
        limits,
    })
}

#[test]
fn a_draft_in_the_work_is_the_desktops_draft() {
    let Answer::Drafted {
        project_text,
        figures,
    } = draft_of(PULSE.to_vec(), LIMITS)
    else {
        panic!("the draft failed");
    };
    let expected: serde_json::Value = serde_json::from_str(PULSE_DRAFT).unwrap();
    let project: serde_json::Value = serde_json::from_str(&project_text).unwrap();
    assert_eq!(project, expected["project"]);
    // The text is the desktop's file of the project, as `create_draft` saves it.
    assert_eq!(
        project_text,
        Project::from_json(&project_text)
            .unwrap()
            .to_json_pretty()
            .unwrap()
    );
    // The figures are the desktop's own, bit for bit: the report's text rounds them.
    let desktop = evil_imports::draft_from_bytes("pulse.wav", PULSE, Some(120.0), 16).unwrap();
    assert_eq!(figures.beats_per_minute, desktop.bpm);
    assert_eq!(figures.grid, desktop.grid);
    assert_eq!(figures.note_count, desktop.note_count);
    assert_eq!(
        figures.quantization_origin_seconds,
        desktop.quantization_origin_seconds
    );
    assert_eq!(
        figures
            .tempo_candidates
            .iter()
            .map(|candidate| (candidate.beats_per_minute, candidate.score))
            .collect::<Vec<_>>(),
        desktop
            .tempo_candidates
            .iter()
            .map(|candidate| (candidate.bpm, candidate.score))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        expected["note_count"].as_u64().unwrap(),
        desktop.note_count as u64
    );
}

/// A WAV header of 16-bit `channels` at `sample_rate` whose data chunk claims `frames` frames,
/// followed by `held_frames` frames of silence: a header may claim more than its file holds.
fn wav_claiming(channels: u16, sample_rate: u32, frames: u32, held_frames: u32) -> Vec<u8> {
    let block_align = channels * 2;
    let data_bytes = frames * u32::from(block_align);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    bytes.resize(
        bytes.len() + (held_frames * u32::from(block_align)) as usize,
        0,
    );
    bytes
}

#[test]
fn a_recording_whose_header_names_more_frames_than_the_limit_is_refused_before_decoding() {
    let limits = DraftLimits {
        frames: 1_000,
        ..LIMITS
    };
    // Its header says too long though it holds nothing: refused on the header's word alone.
    let Answer::DraftRefused(refusal) = draft_of(wav_claiming(2, 44_100, 1_001, 0), limits) else {
        panic!("a recording over the frames was drafted");
    };
    assert_eq!(
        refusal,
        DraftRefusal::TooLong {
            frame_limit: 1_000,
            sample_rate: 44_100,
        }
    );
    // At the limit it is decoded, and the decoder answers for silence in its own words.
    let Answer::Failed(failure) = draft_of(wav_claiming(2, 44_100, 1_000, 1_000), limits) else {
        panic!("a silent recording at the limit was not decoded");
    };
    assert_eq!(failure.message, "no onsets were detected");
}

#[test]
fn bytes_that_are_no_wav_and_a_header_claiming_more_than_its_file_are_the_decoders_to_refuse() {
    let Answer::Failed(no_wav) = draft_of(b"not a recording".to_vec(), LIMITS) else {
        panic!("bytes that are no WAV were drafted");
    };
    let decoder = evil_imports::draft_from_bytes("pulse.wav", b"not a recording", Some(120.0), 16)
        .unwrap_err()
        .to_string();
    assert_eq!(no_wav.message, decoder);
    let claiming = wav_claiming(1, 48_000, 48_000, 10);
    let Answer::Failed(short) = draft_of(claiming.clone(), LIMITS) else {
        panic!("a header claiming more than its file was drafted");
    };
    let decoder = evil_imports::draft_from_bytes("pulse.wav", &claiming, Some(120.0), 16)
        .unwrap_err()
        .to_string();
    assert_eq!(short.message, decoder);
}

/// `recording` with the 16-bit field of its format chunk at `offset` replaced by `value`.
fn with_format_field(mut recording: Vec<u8>, offset: usize, value: u16) -> Vec<u8> {
    recording[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    recording
}

#[test]
fn a_header_of_no_channels_or_no_bits_a_sample_is_the_decoders_to_refuse_and_panics_nothing() {
    const CHANNELS_AT: usize = 22;
    const BITS_PER_SAMPLE_AT: usize = 34;
    let limits = DraftLimits {
        frames: 1_000,
        ..LIMITS
    };
    for (what, recording, words) in [
        (
            "no channels",
            with_format_field(wav_claiming(2, 44_100, 1_000, 1_000), CHANNELS_AT, 0),
            "file contains zero channels",
        ),
        (
            "no bits a sample",
            with_format_field(wav_claiming(2, 44_100, 1_000, 1_000), BITS_PER_SAMPLE_AT, 0),
            "bits per sample is 0",
        ),
    ] {
        let Answer::Failed(failure) = draft_of(recording.clone(), limits) else {
            panic!("a header of {what} was drafted");
        };
        let decoder = evil_imports::draft_from_bytes("pulse.wav", &recording, Some(120.0), 16)
            .unwrap_err()
            .to_string();
        assert_eq!(failure.message, decoder, "{what}");
        assert!(decoder.ends_with(words), "{what}: {decoder}");
    }
}

#[test]
fn a_draft_whose_projects_text_is_over_its_limit_is_refused() {
    let Answer::Drafted { project_text, .. } = draft_of(PULSE.to_vec(), LIMITS) else {
        panic!("the draft failed");
    };
    let at_the_limit = DraftLimits {
        text_bytes: project_text.len() as u64,
        ..LIMITS
    };
    assert!(matches!(
        draft_of(PULSE.to_vec(), at_the_limit),
        Answer::Drafted { .. }
    ));
    let under = DraftLimits {
        text_bytes: project_text.len() as u64 - 1,
        ..LIMITS
    };
    let Answer::DraftRefused(refusal) = draft_of(PULSE.to_vec(), under) else {
        panic!("a draft over its text's limit was answered");
    };
    assert_eq!(
        refusal,
        DraftRefusal::TextTooLarge {
            limit_bytes: project_text.len() as u64 - 1
        }
    );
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
    let given = vec![GivenFile::new(
        SourceKind::Patch,
        "patches/missing.json",
        LEAD.to_vec(),
    )];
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

#[test]
fn a_render_to_play_reports_each_track_and_sounds_as_one_that_reports_nothing() {
    let request = || Request::Render {
        project_text: SONG.to_owned(),
        start_tick: 0,
        end_tick: None,
        files: files(),
    };
    let mut heard = Vec::new();
    let reported =
        evil_render_worker::work::answer_reporting(request(), &mut |progress| heard.push(progress));
    let (Answer::Rendered(reported), Answer::Rendered(silent)) =
        (reported, evil_render_worker::work::answer(request()))
    else {
        panic!("a render answered something else");
    };
    let tracks = silent.track_count;
    assert!(tracks > 1);
    let expected: Vec<_> = (0..=tracks)
        .map(|rendered_tracks| RenderProgress {
            rendered_tracks,
            tracks,
        })
        .collect();
    assert_eq!(heard, expected);
    assert_eq!(reported.sound.left, silent.sound.left);
    assert_eq!(reported.sound.right, silent.sound.right);
}

#[test]
fn a_wav_reports_each_track_as_a_render_to_play_does() {
    let mut heard = Vec::new();
    let answer = evil_render_worker::work::answer_reporting(
        Request::RenderWav {
            project_text: SONG.to_owned(),
            start_tick: 0,
            end_tick: None,
            files: files(),
        },
        &mut |progress| heard.push(progress.rendered_tracks),
    );
    let Answer::Made { figures, .. } = answer else {
        panic!("a WAV answered something else");
    };
    assert_eq!(heard, (0..=figures.track_count).collect::<Vec<_>>());
}
