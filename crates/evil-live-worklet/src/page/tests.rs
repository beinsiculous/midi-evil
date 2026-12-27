//! The page and the worklet's engine together, with every message handed over by hand.

use std::time::{Duration, Instant};

use evil_synth::{Oscillator, SampleOscillator, SampleZone, Unison, Waveform};

use super::*;
use crate::BLOCK_FRAMES;
use crate::engine::Engine;

/// Under what the five samples of `over_the_limit` come to.
const LIMIT: usize = 96 * 1_048_576;

/// The one node of a page and the messages on their way to it.
struct Both {
    page: Page<&'static str>,
    engine: Engine,
    attempt: u64,
    /// Every message the engine was handed, with how many samples came beside it.
    handed: Vec<(Message, usize)>,
}

impl Both {
    /// A page whose surface shows `patch`, its node still loading.
    fn loading(patch: &Patch, sample_rate: u32) -> Self {
        let mut page = Page::new(LIMIT, LIMIT);
        let attempt = page.begin(sample_rate);
        assert_eq!(page.show(patch.clone(), LiveControls::for_patch(patch)), []);
        Self {
            page,
            engine: Engine::default(),
            attempt,
            handed: Vec::new(),
        }
    }

    fn up(patch: &Patch, sample_rate: u32) -> Self {
        let mut both = Self::loading(patch, sample_rate);
        both.come_up();
        both
    }

    fn come_up(&mut self) {
        let outgoing = self.page.up(self.attempt);
        self.hand(outgoing);
    }

    /// Hands the engine what the page sent, and the page every answer.
    fn hand(&mut self, outgoing: Vec<Outgoing>) {
        for Outgoing {
            number,
            bytes,
            samples,
        } in outgoing
        {
            self.handed
                .push((wire::decode(&bytes).unwrap(), samples.len()));
            self.engine
                .message_room(bytes.len())
                .unwrap()
                .copy_from_slice(&bytes);
            for samples in &samples {
                self.engine
                    .sample_room(samples.len())
                    .unwrap()
                    .copy_from_slice(samples);
            }
            let answer = self.engine.take();
            if let Some(number) = number {
                self.page.answered(self.attempt, number, answer);
            }
        }
    }

    fn update(&mut self, patch: &Patch, change: impl FnOnce(&mut LiveControls), notes: &[Note]) {
        let outgoing = self.updated(patch, change, false, notes);
        self.hand(outgoing);
    }

    /// The same with nothing handed over yet, under this sustain.
    fn updated(
        &mut self,
        patch: &Patch,
        change: impl FnOnce(&mut LiveControls),
        sustain: bool,
        notes: &[Note],
    ) -> Vec<Outgoing> {
        let mut controls = LiveControls::for_patch(patch);
        change(&mut controls);
        let values = patch.effective_performance_values();
        self.page
            .update(Some(patch), values, controls, sustain, notes)
    }

    fn play(&mut self, patch: &Patch, sustain: bool, notes: &[Note]) {
        let outgoing = self.updated(patch, |_| {}, sustain, notes);
        self.hand(outgoing);
    }

    /// Whether a note struck now and let go goes on sounding.
    fn rings_on(&mut self, patch: &Patch, sustain: bool) -> bool {
        self.play(patch, sustain, &[STRIKE, LET_GO]);
        self.loudest(400);
        self.loudest(3) > 0.05
    }

    fn show(&mut self, patch: &Patch) -> Vec<Outgoing> {
        self.page
            .show(patch.clone(), LiveControls::for_patch(patch))
    }

    /// The loudest of the left channel over this many blocks.
    fn loudest(&mut self, blocks: usize) -> f32 {
        (0..blocks)
            .flat_map(|_| {
                self.engine.render();
                *self.engine.left()
            })
            .fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }

    fn sounds(&self) -> impl Iterator<Item = &Sound> {
        self.handed.iter().filter_map(|(message, _)| match message {
            Message::Sound(sound) => Some(&**sound),
            _ => None,
        })
    }
}

const STRIKE: Note = Note::On {
    pitch: 60,
    velocity: 100,
};

const LET_GO: Note = Note::Off { pitch: 60 };

fn held() -> Patch {
    let mut patch = Patch::default();
    patch.envelope.sustain_level = 0.8;
    patch
}

#[test]
fn a_context_of_another_rate_holds_a_note_through_a_hundred_frames_of_the_page() {
    let patch = Patch {
        sample_rate: 48_000,
        ..held()
    };
    let mut both = Both::up(&patch, 44_100);
    assert_eq!(both.page.standing(), Standing::Ready);
    both.update(&patch, |_| {}, &[STRIKE]);
    for frame in 0..100 {
        both.update(
            &patch,
            |controls| controls.song_beat = f64::from(frame),
            &[],
        );
        assert!(both.loudest(3) > 0.05, "frame {frame}");
        assert_eq!(both.page.given_sample_rate(), Some(48_000));
    }
    assert_eq!(both.sounds().count(), 1, "the patch crossed once");
    assert_eq!(both.sounds().next().unwrap().patch.sample_rate, 44_100);
}

#[test]
fn a_frequency_the_context_cannot_carry_is_held_under_its_rate_on_every_road() {
    let mut patch = held();
    patch.filter = Some(Filter {
        cutoff_hz: 23_000.0,
        ..Filter::default()
    });
    patch.oscillators[0].end_frequency_hz = 23_500.0;
    patch.validate().unwrap();
    let mut both = Both::up(&patch, 44_100);
    assert_eq!(both.page.standing(), Standing::Ready);
    // The application's own controls carry the patch's filter.
    both.update(&patch, |controls| controls.bend = 0.5, &[STRIKE]);
    let mut edited = patch.clone();
    edited.gain = 0.5;
    both.update(&edited, |_| {}, &[]);
    assert_eq!(both.page.take_refused_edit(), None);
    assert!(both.loudest(20) > 0.05);
    let mut cutoffs = 0;
    for (message, _) in &both.handed {
        let filters = match message {
            Message::Controls(controls) => vec![&controls.filter],
            Message::Sound(sound) => vec![&sound.patch.filter, &sound.controls.filter],
            _ => vec![],
        };
        for filter in filters {
            assert_eq!(filter.as_ref().unwrap().cutoff_hz, 44_100.0 * 0.49);
            cutoffs += 1;
        }
    }
    assert!(cutoffs >= 5, "{cutoffs}");
}

#[test]
fn a_patchs_samples_cross_once_and_are_whole_and_shared_on_the_other_side() {
    let audio: Vec<f32> = (0..2_000).map(|frame| (frame as f32 * 0.1).sin()).collect();
    let mut patch = held();
    patch.oscillators[0].waveform = Waveform::Sample;
    let sample = SampleOscillator::new(audio.clone(), 48_000);
    // Equal to the first though not shared with it, as a patch read from its text may have it.
    let other = SampleOscillator::new_stereo(
        audio.clone(),
        audio.iter().map(|sample| -sample).collect(),
        48_000,
    );
    patch.oscillators[0].sample_zones = vec![
        SampleZone::new(0, 59, sample),
        SampleZone::new(60, 127, other),
    ];
    let mut both = Both::up(&patch, 48_000);
    assert_eq!(both.handed[0].1, 2, "two distinct channels of three");
    let mut reference = evil_synth::LiveSynth::new(patch.clone()).unwrap();
    reference
        .set_controls(LiveControls::for_patch(&patch))
        .unwrap();
    reference.note_on(60, 100).unwrap();
    both.update(&patch, |_| {}, &[STRIKE]);
    for _ in 0..10 {
        both.engine.render();
        for frame in 0..BLOCK_FRAMES {
            assert_eq!(
                [both.engine.left()[frame], both.engine.right()[frame]],
                reference.next_frame()
            );
        }
    }
    patch.gain = 0.4;
    both.update(&patch, |_| {}, &[]);
    assert_eq!(both.sounds().count(), 2);
    let beside: Vec<_> = both.handed.iter().map(|(_, samples)| *samples).collect();
    assert_eq!(beside.iter().sum::<usize>(), 2, "they had not changed");
    assert_eq!(both.page.standing(), Standing::Ready);
}

#[test]
fn what_changed_while_the_worklet_loaded_is_in_the_one_sound_it_is_given() {
    let patch = held();
    let mut both = Both::loading(&patch, 48_000);
    let mut edited = patch.clone();
    edited.gain = 0.3;
    let values = [0.1, 0.2, 0.3, 0.4, 0.9];
    let controls = LiveControls {
        bend: 0.75,
        ..LiveControls::for_patch(&edited)
    };
    let outgoing = both
        .page
        .update(Some(&edited), values, controls, true, &[STRIKE]);
    assert_eq!(outgoing, [], "a note is not kept for later");
    assert_eq!(both.page.standing(), Standing::Loading);
    both.come_up();
    assert_eq!(both.page.standing(), Standing::Ready);
    let [(Message::Sound(sound), 0)] = &both.handed[..] else {
        panic!("{:?}", both.handed);
    };
    assert_eq!(sound.patch.gain, 0.3);
    assert_eq!(sound.controls.bend, 0.75);
    assert_eq!(sound.controls.performance_values, Some(values));
    assert!(sound.sustain);
    assert_eq!(both.loudest(20), 0.0);
}

#[test]
fn an_attempt_that_ends_late_changes_nothing() {
    let patch = held();
    let mut both = Both::loading(&patch, 48_000);
    let late = both.attempt;
    assert!(both.page.failed(late, "it ran out of time"));
    let failed = Standing::Failed("it ran out of time");
    assert_eq!(both.page.up(late), []);
    assert!(!both.page.failed(late, "its script"));
    both.page.answered(late, 0, Ok(()));
    assert_eq!(both.page.standing(), failed);
    both.update(&patch, |_| {}, &[STRIKE]);
    assert_eq!(both.page.standing(), failed, "a note starts nothing");
    both.attempt = both.page.begin(48_000);
    assert_eq!(both.page.up(late), []);
    assert!(!both.page.failed(late, "its script"));
    assert!(both.page.is_starting(both.attempt) && !both.page.is_starting(late));
    both.come_up();
    assert_eq!(both.page.standing(), Standing::Ready);
    both.page.answered(late, 1, Err("late".to_owned()));
    assert_eq!(both.page.standing(), Standing::Ready);
    assert!(!both.page.is_starting(both.attempt));
}

#[test]
fn another_tracks_sound_ends_the_last_and_is_not_played_before_the_worklet_holds_it() {
    let patch = held();
    let mut both = Both::up(&patch, 48_000);
    both.update(&patch, |_| {}, &[STRIKE]);
    assert!(both.loudest(20) > 0.05);
    let mut other = patch.clone();
    other.name = "Other".to_owned();
    let mut outgoing = both.show(&other);
    let sound = outgoing.pop().unwrap();
    both.hand(outgoing);
    assert_eq!(both.loudest(20), 0.0, "what sounded has ended");
    assert_eq!(both.page.standing(), Standing::Loading);
    both.update(&other, |_| {}, &[STRIKE]);
    assert_eq!(both.loudest(20), 0.0);
    // A third track is shown before the second's answer comes back.
    let outgoing = both.show(&patch);
    both.page
        .answered(both.attempt, sound.number.unwrap(), Ok(()));
    assert_eq!(both.page.standing(), Standing::Loading, "not this track's");
    both.hand(outgoing);
    assert_eq!(both.page.standing(), Standing::Ready);
}

/// One whose distinct samples are together over the most a patch may have.
fn over_the_limit() -> Patch {
    let mut patch = held();
    patch.oscillators[0].waveform = Waveform::Sample;
    patch.oscillators[0].sample_zones = (0..5)
        .map(|key| {
            let audio = vec![f32::from(key) / 10.0; 192_000 * 28];
            SampleZone::new(key, key, SampleOscillator::new(audio, 192_000))
        })
        .collect();
    patch
}

#[test]
fn samples_over_the_limit_leave_an_edited_sound_and_silence_another_tracks() {
    let patch = held();
    let large = over_the_limit();
    let filtered = |controls: &mut LiveControls| controls.filter = Some(Filter::default());
    let mut both = Both::up(&patch, 48_000);
    both.update(&patch, |_| {}, &[STRIKE]);
    both.update(&large, filtered, &[]);
    assert_eq!(
        both.page.take_refused_edit(),
        Some(Refusal::SamplesTooLarge)
    );
    assert_eq!(both.page.standing(), Standing::Ready);
    both.update(&large, filtered, &[]);
    assert_eq!(both.page.take_refused_edit(), None, "said once");
    assert!(both.loudest(20) > 0.05);
    assert!(
        both.handed.iter().all(|(message, _)| !matches!(
            message,
            Message::Controls(controls) if controls.filter.is_some()
        )),
        "the refused patch's filter is not heard either"
    );
    let outgoing = both.show(&large);
    both.hand(outgoing);
    let refused = Standing::Refused(Refusal::SamplesTooLarge);
    assert_eq!(both.page.standing(), refused);
    both.update(&large, |controls| controls.bend = 0.5, &[STRIKE]);
    assert_eq!(both.loudest(20), 0.0);
    both.update(&patch, |_| {}, &[]);
    assert_eq!(both.page.standing(), Standing::Ready, "another is accepted");
}

#[test]
fn a_sound_the_worklet_refuses_is_no_other_tracks_sound() {
    let patch = held();
    let mut both = Both::up(&patch, 48_000);
    let refuse = |both: &mut Both, outgoing: Vec<Outgoing>| {
        let number = outgoing.last().unwrap().number.unwrap();
        both.page
            .answered(both.attempt, number, Err("no room".to_owned()));
    };
    let because = || Refusal::Because("no room".to_owned());
    let outgoing = both.show(&patch);
    refuse(&mut both, outgoing);
    assert_eq!(both.page.standing(), Standing::Refused(because()));
    let mut edited = patch.clone();
    edited.gain = 0.2;
    both.update(&edited, |_| {}, &[]);
    assert_eq!(both.sounds().last().unwrap().taken_up, TakenUp::Afresh);
    assert_eq!(both.page.standing(), Standing::Ready);
    // An edit of the sound that plays: that sound goes on.
    edited.gain = 0.3;
    let values = edited.effective_performance_values();
    let controls = LiveControls {
        performance_values: Some(values),
        ..LiveControls::for_patch(&edited)
    };
    let outgoing = both
        .page
        .update(Some(&edited), values, controls, false, &[]);
    refuse(&mut both, outgoing);
    assert_eq!(both.page.standing(), Standing::Ready);
    assert_eq!(both.page.take_refused_edit(), Some(because()));
}

#[test]
fn a_sustain_that_is_on_after_the_page_was_silenced_is_sent_again() {
    let patch = held();
    let mut both = Both::up(&patch, 48_000);
    assert!(!both.rings_on(&patch, false));
    assert!(both.rings_on(&patch, true));
    let silence = both.page.silence();
    both.hand(silence);
    assert_eq!(both.loudest(3), 0.0);
    assert!(both.rings_on(&patch, true));
    // And one that is off is not said twice.
    let silence = both.page.silence();
    both.hand(silence);
    assert_eq!(both.updated(&patch, |_| {}, false, &[]), []);
}

#[test]
fn a_pedal_pressed_in_the_frame_that_silences_sustains_what_is_struck_after_it() {
    let patch = held();
    for sustained_before in [false, true] {
        let mut both = Both::up(&patch, 48_000);
        both.play(&patch, sustained_before, &[]);
        both.play(&patch, true, &[STRIKE, Note::Panic]);
        assert_eq!(both.loudest(3), 0.0, "what came before the silence");
        assert!(both.rings_on(&patch, true), "{sustained_before}");
        both.play(&patch, true, &[Note::Panic, STRIKE, LET_GO]);
        both.loudest(400);
        assert!(both.loudest(3) > 0.05, "{sustained_before}: in one frame");
    }
}

#[test]
fn what_came_with_an_edit_the_worklet_refused_is_sent_again() {
    let patch = held();
    let mut both = Both::up(&patch, 48_000);
    let edited = Patch {
        gain: 0.7,
        ..patch.clone()
    };
    let bent = |controls: &mut LiveControls| controls.bend = 0.5;
    let refused = both.updated(&edited, bent, true, &[]);
    let number = refused.last().unwrap().number.unwrap();
    both.page
        .answered(both.attempt, number, Err("no room".to_owned()));
    let again = both.updated(&edited, bent, true, &[]);
    let again: Vec<_> = again
        .iter()
        .map(|outgoing| wire::decode(&outgoing.bytes).unwrap())
        .collect();
    assert!(
        again
            .iter()
            .any(|message| matches!(message, Message::Controls(controls) if controls.bend == 0.5)),
        "{again:?}"
    );
    assert!(again.contains(&Message::Sustain(true)), "{again:?}");
    assert_eq!(both.updated(&edited, bent, true, &[]), [], "once");
}

#[test]
fn a_heavy_sound_is_held_to_the_notes_that_fit() {
    let patch = Patch {
        oscillators: vec![Oscillator::default(); 8],
        unison: Some(Unison {
            voices: 8,
            ..Unison::default()
        }),
        ..held()
    };
    let both = Both::up(&patch, 48_000);
    assert_eq!(both.page.notes_at_once(), Some(16));
    assert_eq!(both.sounds().next().unwrap().patch.polyphony, Some(16));
    assert_eq!(Both::up(&held(), 48_000).page.notes_at_once(), None);
}

#[test]
fn a_chord_on_thirty_seconds_of_stereo_is_struck_in_less_than_half_a_block() {
    let wave = |step: f32| {
        (0..48_000 * 30)
            .map(|frame| (frame as f32 * step).sin())
            .collect()
    };
    let mut patch = held();
    patch.oscillators[0].waveform = Waveform::Sample;
    patch.oscillators[0].sample =
        Some(SampleOscillator::new_stereo(wave(0.05), wave(0.08), 48_000));
    let mut both = Both::up(&patch, 48_000);
    let half_a_block = Duration::from_secs_f64(BLOCK_FRAMES as f64 / 48_000.0 / 2.0);
    // Eight notes, since a fast machine copies the samples for four in half a block.
    let chord = [48, 52, 55, 59, 60, 64, 67, 71].map(|pitch| {
        wire::encode(&Message::Note(Note::On {
            pitch,
            velocity: 100,
        }))
    });
    // The best of a few, since the machine may take the thread away in any one of them.
    let best = (0..10)
        .map(|_| {
            both.hand(vec![just(&Message::Note(Note::Panic))]);
            let began = Instant::now();
            for bytes in &chord {
                both.engine
                    .message_room(bytes.len())
                    .unwrap()
                    .copy_from_slice(bytes);
                both.engine.take().unwrap();
            }
            began.elapsed()
        })
        .min()
        .unwrap();
    assert!(best < half_a_block, "{best:?}");
    assert!(both.loudest(20) > 0.05);
}

#[test]
fn a_high_base_frequency_transposed_down_matches_the_unclamped_pitch_at_44100_hz() {
    let high = |pitch_tracking| Patch {
        sample_rate: 48_000,
        pitch_tracking,
        oscillators: vec![Oscillator {
            start_frequency_hz: 23_500.0,
            end_frequency_hz: 23_500.0,
            ..Oscillator::default()
        }],
        ..held()
    };
    let patch = high(true);
    let mut both = Both::up(&patch, 44_100);
    assert_eq!(both.page.standing(), Standing::Ready);
    both.play(
        &patch,
        false,
        &[Note::On {
            pitch: 45,
            velocity: 100,
        }],
    );
    let mut expected = evil_synth::LiveSynth::new(Patch {
        sample_rate: 44_100,
        oscillators: vec![Oscillator {
            start_frequency_hz: 5_875.0,
            end_frequency_hz: 5_875.0,
            ..Oscillator::default()
        }],
        ..held()
    })
    .unwrap();
    expected
        .set_controls(LiveControls::for_patch(&patch))
        .unwrap();
    expected.note_on(69, 100).unwrap();
    both.engine.render();
    let expected_block: Vec<_> = (0..BLOCK_FRAMES)
        .map(|_| expected.next_frame()[0])
        .collect();
    assert_eq!(both.engine.left(), expected_block.as_slice());

    // Note 69 still clamps safely at 0.49 of the browser rate, and non-tracking oscillators hold.
    both.play(
        &patch,
        false,
        &[
            Note::Panic,
            Note::On {
                pitch: 69,
                velocity: 100,
            },
        ],
    );
    both.engine.render();
    assert!(both.engine.left().iter().all(|sample| sample.is_finite()));
    let fixed = turned_patch(&high(false), 44_100);
    assert_eq!(fixed.oscillators[0].start_frequency_hz, 44_100.0 * 0.49);
    let mut ring2 = high(true);
    ring2.oscillator_mode = evil_synth::OscillatorMode::Ring2;
    ring2.oscillators.push(ring2.oscillators[0].clone());
    assert_eq!(
        turned_patch(&ring2, 44_100).oscillators[0].start_frequency_hz,
        23_500.0
    );
    assert_eq!(
        turned_patch(&ring2, 44_100).oscillators[1].start_frequency_hz,
        44_100.0 * 0.49
    );

    let mut invalid = patch;
    invalid.oscillators[0].start_frequency_hz = 25_000.0;
    assert!(matches!(
        Both::up(&invalid, 44_100).page.standing(),
        Standing::Refused(_)
    ));
}
