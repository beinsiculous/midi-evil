//! The exports as the script calls them, against the synth itself.

use evil_synth::{LiveControls, LiveSynth, Oscillator, Patch, SampleOscillator, Waveform};

use super::*;
use crate::BLOCK_FRAMES;
use crate::samples::take_out;
use crate::wire::{Message, Note, Sound, TakenUp, encode};

/// Writes and takes one message as `live-worklet.js` does.
fn send(message: &Message, samples: &[&[f32]]) -> u32 {
    let bytes = encode(message);
    let room = live_message_room(bytes.len());
    assert!(!room.is_null());
    // SAFETY: the room is a buffer of just this length, which nothing else has until it is taken.
    unsafe { std::slice::from_raw_parts_mut(room, bytes.len()) }.copy_from_slice(&bytes);
    for samples in samples {
        let room = live_sample_room(samples.len());
        assert!(!room.is_null());
        // SAFETY: as above.
        unsafe { std::slice::from_raw_parts_mut(room, samples.len()) }.copy_from_slice(samples);
    }
    live_take()
}

fn block() -> [[f32; BLOCK_FRAMES]; 2] {
    live_render();
    // SAFETY: each place holds one block, which is written only as the next is rendered.
    unsafe {
        [
            *live_left().cast::<[f32; BLOCK_FRAMES]>(),
            *live_right().cast::<[f32; BLOCK_FRAMES]>(),
        ]
    }
}

/// A sound of an oscillator, a stereo sample, a filter and a delay, so each road is walked.
fn sound() -> Patch {
    let wave = |step: f32| {
        (0..9_000)
            .map(|frame| (frame as f32 * step).sin())
            .collect()
    };
    let mut patch = evil_synth::preset("lead").unwrap();
    patch.oscillators.push(Oscillator {
        waveform: Waveform::Sample,
        sample: Some(SampleOscillator::new_stereo(wave(0.05), wave(0.08), 48_000)),
        ..Oscillator::default()
    });
    patch
}

#[test]
fn the_exports_play_the_synths_own_frames_sample_for_sample() {
    let patch = sound();
    let controls = LiveControls {
        gain: 0.5,
        pan: -0.25,
        ..LiveControls::for_patch(&patch)
    };
    let mut reference = LiveSynth::new(patch.clone()).unwrap();
    reference.set_controls(controls.clone()).unwrap();
    let mut bare = patch;
    let taken = take_out(&mut bare);
    let beside: Vec<&[f32]> = taken.distinct.iter().map(|samples| &**samples).collect();
    assert_eq!(beside.len(), 2);
    assert_eq!(block(), [[0.0; BLOCK_FRAMES]; 2], "silent before a sound");
    let first = Message::Sound(Box::new(Sound {
        taken_up: TakenUp::Afresh,
        patch: bare,
        played: taken.played,
        brings_samples: true,
        controls: controls.clone(),
        sustain: false,
    }));
    assert_eq!(send(&first, &beside), 0);
    let bent = LiveControls {
        bend: 0.5,
        ..controls
    };
    let values = [0.9, 0.1, 0.5, 0.7, 0.3];
    type Step = (Message, Box<dyn Fn(&mut LiveSynth)>);
    let note = |pitch| {
        Message::Note(Note::On {
            pitch,
            velocity: 90,
        })
    };
    let steps: Vec<Step> = vec![
        (note(60), Box::new(|synth| synth.note_on(60, 90).unwrap())),
        (note(67), Box::new(|synth| synth.note_on(67, 90).unwrap())),
        (
            Message::Controls(Box::new(bent.clone())),
            Box::new(move |synth| synth.set_controls(bent.clone()).unwrap()),
        ),
        (
            Message::PerformanceValues(values),
            Box::new(move |synth| synth.set_performance_values(values).unwrap()),
        ),
        (
            Message::Sustain(true),
            Box::new(|synth| synth.set_sustain(true)),
        ),
        (
            Message::Note(Note::Off { pitch: 60 }),
            Box::new(|synth| synth.note_off(60)),
        ),
        (
            Message::Note(Note::ReleaseSustained { pitch: 60 }),
            Box::new(|synth| synth.release_sustained(60)),
        ),
        (
            Message::Sustain(false),
            Box::new(|synth| synth.set_sustain(false)),
        ),
        (
            Message::Note(Note::Panic),
            Box::new(LiveSynth::all_notes_off),
        ),
        (note(72), Box::new(|synth| synth.note_on(72, 90).unwrap())),
    ];
    let mut heard = 0.0_f32;
    for (index, (message, same)) in steps.into_iter().enumerate() {
        assert_eq!(send(&message, &[]), 0);
        same(&mut reference);
        for _ in 0..20 {
            let [left, right] = block();
            for frame in 0..BLOCK_FRAMES {
                assert_eq!(
                    [left[frame], right[frame]],
                    reference.next_frame(),
                    "{index}"
                );
                heard = heard.max(left[frame].abs());
            }
        }
    }
    assert!(heard > 0.05);
}

#[test]
fn a_refused_sound_says_why_and_leaves_the_one_that_plays() {
    let patch = Patch::default();
    let message = |patch: Patch, taken_up| {
        Message::Sound(Box::new(Sound {
            taken_up,
            controls: LiveControls::for_patch(&patch),
            patch,
            played: Vec::new(),
            brings_samples: true,
            sustain: false,
        }))
    };
    assert_eq!(send(&message(patch.clone(), TakenUp::Afresh), &[]), 0);
    let strike = Note::On {
        pitch: 60,
        velocity: 100,
    };
    send(&Message::Note(strike), &[]);
    assert!(block()[0].iter().any(|sample| *sample != 0.0));
    let refused = Patch { gain: 2.0, ..patch };
    for taken_up in [TakenUp::Afresh, TakenUp::ByLaterNotes] {
        let before = block();
        assert_eq!(send(&message(refused.clone(), taken_up), &[]), 1);
        // SAFETY: the reason stays where it is until another sound is refused.
        let reason = unsafe { std::slice::from_raw_parts(live_refusal(), live_refusal_length()) };
        let reason = std::str::from_utf8(reason).unwrap();
        assert_eq!(reason, refused.validate().unwrap_err().to_string());
        // Nothing playing would leave the last block where it was.
        assert_ne!(block(), before);
    }
}

#[test]
fn the_module_says_the_build_it_is_from() {
    // SAFETY: the identity is a constant of this length.
    let identity = unsafe { std::slice::from_raw_parts(live_identity(), live_identity_length()) };
    assert_eq!(identity, BUILD_IDENTITY.as_bytes());
}
