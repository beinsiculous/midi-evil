//! The page's pads and the worklet's engine together, block by block, with every message and
//! every answer handed over by hand and as late as a test asks.

use std::collections::VecDeque;

use evil_beats::{DrumFilter, DrumKit, DrumMachine, DrumPad, KitPad, PadInput, PreparedPad};
use evil_synth::LiveControls;

use super::*;
use crate::BLOCK_FRAMES;
use crate::engine::Engine;
use crate::wire::Kit;

const RATE: u32 = 48_000;
const LIMIT: usize = 1_000_000;

/// A moment at which the page's clock and the context's read the same.
fn at(seconds: f64) -> Moment {
    Moment {
        on_the_page: seconds,
        in_the_context: seconds,
        running: true,
    }
}

struct Both {
    page: Page<&'static str>,
    engine: Engine,
    attempt: u64,
    /// Every message the engine was handed, with how many samples came beside it.
    handed: Vec<(Message, usize)>,
    /// What the engine answered and the page has not heard yet.
    answers: VecDeque<(u32, Result<(), String>)>,
    /// The repeats of each block that had any, not yet heard by the page.
    told: VecDeque<(f64, Vec<u8>)>,
    frame: usize,
}

impl Both {
    fn up(kit: &DrumKit) -> Self {
        let mut page = Page::new(LIMIT, LIMIT);
        let attempt = page.begin(RATE);
        assert_eq!(page.show_pads(kit, at(0.0)), []);
        let outgoing = page.up(attempt);
        let mut both = Self {
            page,
            engine: Engine::default(),
            attempt,
            handed: Vec::new(),
            answers: VecDeque::new(),
            told: VecDeque::new(),
            frame: 0,
        };
        assert!(both.page.is_starting(attempt));
        both.hand(outgoing);
        both.answer();
        assert!(!both.page.is_starting(attempt));
        both
    }

    fn now(&self) -> Moment {
        at(self.frame as f64 / f64::from(RATE))
    }

    fn hand(&mut self, outgoing: Vec<Outgoing>) {
        for message in outgoing {
            self.handed
                .push((wire::decode(&message.bytes).unwrap(), message.samples.len()));
            self.engine
                .message_room(message.bytes.len())
                .unwrap()
                .copy_from_slice(&message.bytes);
            for samples in &message.samples {
                self.engine
                    .sample_room(samples.len())
                    .unwrap()
                    .copy_from_slice(samples);
            }
            let answer = self.engine.take();
            if let Some(number) = message.number {
                self.answers.push_back((number, answer));
            }
        }
    }

    /// Gives the page every answer, and the engine what each let go.
    fn answer(&mut self) {
        while let Some((number, answer)) = self.answers.pop_front() {
            let outgoing = self.page.answered(self.attempt, number, answer);
            self.hand(outgoing);
        }
    }

    fn update(&mut self, kit: &DrumKit) {
        let outgoing = self.page.update_pads(kit);
        self.hand(outgoing);
    }

    fn play(&mut self, strikes: &[(usize, u8)], then: PadInput) {
        let now = self.now();
        let outgoing = self.page.play_pads(strikes.iter().copied(), then, now);
        self.hand(outgoing);
    }

    fn silence(&mut self) {
        let now = self.now();
        let outgoing = self.page.silence_pads(now);
        self.hand(outgoing);
    }

    fn block(&mut self) -> Vec<[f32; 2]> {
        self.engine.render();
        if !self.engine.repeats().is_empty() {
            self.told
                .push_back((self.frame as f64, self.engine.repeats().to_vec()));
        }
        self.frame += BLOCK_FRAMES;
        let (left, right) = (self.engine.left(), self.engine.right());
        left.iter()
            .zip(right)
            .map(|(left, right)| [*left, *right])
            .collect()
    }

    fn tell(&mut self) {
        for (block, bytes) in std::mem::take(&mut self.told) {
            self.page
                .pads_repeated(self.attempt, block, &bytes, self.now());
        }
    }

    fn kits(&self) -> Vec<(&Kit, usize)> {
        self.handed
            .iter()
            .filter_map(|(message, samples)| match message {
                Message::Kit(kit) => Some((&**kit, *samples)),
                _ => None,
            })
            .collect()
    }

    fn held(&self) -> Vec<u16> {
        self.handed
            .iter()
            .filter_map(|(message, _)| match message {
                Message::PadInput { input, .. } => Some(input.held),
                _ => None,
            })
            .collect()
    }
}

fn wave(frames: usize, step: f32) -> Vec<f32> {
    (0..frames)
        .map(|frame| (frame as f32 * step).sin() * 0.8)
        .collect()
}

fn kit() -> DrumKit {
    let mut kit = DrumKit::empty("Kit");
    kit.pads[0] = Some(KitPad::new(DrumPad::new(wave(9_000, 0.05), 44_100)));
    let mut stereo = KitPad::new(DrumPad::new_stereo(
        wave(7_000, 0.02),
        wave(7_000, 0.03),
        RATE,
    ));
    stereo.voice.filter = Some(DrumFilter::default());
    stereo.bus_sends = [0.5, 0.0, 0.25];
    kit.pads[5] = Some(stereo);
    kit.buses[0].filter = Some(DrumFilter::default());
    kit
}

fn nothing() -> PadInput {
    PadInput {
        held: 0,
        velocity: 100,
        repeat: None,
        tempo: 120.0,
    }
}

fn prepared(kit: &DrumKit, machine: &mut DrumMachine) {
    for (slot, pad) in kit.pads.iter().enumerate() {
        let pad = pad.as_ref().map(|pad| PreparedPad::new(pad).unwrap());
        machine.set_pad(slot, pad);
    }
    machine.set_buses(kit.buses);
    machine.set_gain(kit.gain);
}

#[test]
fn the_worklets_pads_give_the_native_machines_frames_sample_for_sample() {
    let mut kit = kit();
    let mut both = Both::up(&kit);
    let mut native = DrumMachine::default();
    prepared(&kit, &mut native);
    let mut heard = 0.0_f32;
    for block in 0..400 {
        match block {
            3 => {
                let held = PadInput {
                    held: 0b10_0001,
                    repeat: Some(16),
                    ..nothing()
                };
                both.play(&[(0, 90), (5, 127), (0, 60)], held);
                for input in held.after(None, [(0, 90), (5, 127), (0, 60)]) {
                    native
                        .set_input(input.held, input.velocity, input.repeat, input.tempo)
                        .unwrap();
                }
            }
            60 => {
                kit.pads[0].as_mut().unwrap().voice.tuning_semitones = 7.0;
                kit.pads[5].as_mut().unwrap().voice.gain = 0.3;
                kit.buses[0].pan = -0.5;
                kit.gain = 0.6;
                both.update(&kit);
                both.answer();
                prepared(&kit, &mut native);
            }
            300 => {
                both.silence();
                native.stop();
            }
            _ => {}
        }
        for (frame, heard_now) in both.block().into_iter().enumerate() {
            assert_eq!(heard_now, native.next_frame(), "{block}, {frame}");
            heard = heard.max(heard_now[0].abs());
        }
    }
    assert!(heard > 0.1, "{heard}");
}

#[test]
fn a_pads_samples_cross_once_and_only_those_that_changed_cross_again() {
    let mut kit = kit();
    let mut both = Both::up(&kit);
    for step in 1..4 {
        kit.pads[0].as_mut().unwrap().voice.tuning_semitones = step as f32;
        both.update(&kit);
        both.answer();
    }
    let before = kit.clone();
    let pad = &mut kit.pads[0].as_mut().unwrap().voice;
    pad.playback_end_frame = Some(1_000);
    pad.crop_to_playback_range().unwrap();
    both.update(&kit);
    both.answer();
    both.update(&before);
    both.answer();
    // The same sounds read anew, as another bank's are, and one of them on another pad too.
    let mut again = self::kit();
    let first = again.pads[0].clone();
    again.pads[7] = first;
    let now = both.now();
    let outgoing = both.page.show_pads(&again, now);
    both.hand(outgoing);
    both.answer();
    let crossed: Vec<_> = both.kits().iter().map(|(_, samples)| *samples).collect();
    assert_eq!(crossed, [3, 0, 0, 0, 1, 1, 0]);
    assert_eq!(both.page.pads_standing(), Standing::Ready);
    both.play(&[(7, 127)], nothing());
    assert!(both.block().iter().any(|frame| frame[0].abs() > 0.05));
}

#[test]
fn one_kit_is_under_way_at_a_time_and_the_last_of_those_that_waited_is_sent() {
    let mut kit = kit();
    let mut both = Both::up(&kit);
    for step in 1..=20 {
        kit.pads[0].as_mut().unwrap().voice.tuning_semitones = step as f32;
        both.update(&kit);
        // A strike waits for none of them, and none is merged with another.
        both.play(&[(0, 100)], nothing());
    }
    let tunings = |both: &Both| -> Vec<f32> {
        both.kits()
            .iter()
            .map(|(kit, _)| {
                let pad = kit.pads[0].as_ref().unwrap();
                pad.settings.voice.tuning_semitones
            })
            .collect()
    };
    assert_eq!(tunings(&both), [0.0, 1.0]);
    let strikes = both.held().iter().filter(|held| **held == 1).count();
    assert_eq!(strikes, 20);
    both.answer();
    assert_eq!(tunings(&both), [0.0, 1.0, 20.0]);
    both.answer();
    assert_eq!(tunings(&both).len(), 3, "nothing is left to send");
}

#[test]
fn a_kit_over_the_limit_is_refused_before_it_is_sent() {
    let mut kit = kit();
    let mut both = Both::up(&kit);
    let small = kit.pads[0].replace(KitPad::new(DrumPad::new(vec![0.5; LIMIT / 4], RATE)));
    both.update(&kit);
    assert_eq!(both.kits().len(), 1);
    assert_eq!(
        both.page.take_refused_pads_change(),
        Some(Refusal::SamplesTooLarge)
    );
    assert_eq!(both.page.take_refused_pads_change(), None);
    assert_eq!(both.page.pads_standing(), Standing::Ready);
    both.play(&[(0, 100)], nothing());
    assert!(
        both.block().iter().any(|frame| frame[0].abs() > 0.01),
        "the pads go on as they were"
    );
    let now = both.now();
    let outgoing = both.page.show_pads(&kit, now);
    both.hand(outgoing);
    assert_eq!(both.kits().len(), 1);
    assert_eq!(
        both.page.pads_standing(),
        Standing::Refused(Refusal::SamplesTooLarge)
    );
    both.play(&[(0, 100)], nothing());
    assert!(both.block().iter().all(|frame| *frame == [0.0; 2]));
    kit.pads[0] = small;
    both.update(&kit);
    both.answer();
    assert_eq!(both.page.pads_standing(), Standing::Ready);
}

#[test]
fn a_kit_the_worklet_refuses_leaves_the_pads_as_they_were_and_the_next_is_sent_whole() {
    let mut kit = kit();
    let mut both = Both::up(&kit);
    both.play(&[(0, 100)], nothing());
    kit.pads[0].as_mut().unwrap().voice = DrumPad::new(wave(500, 0.1), RATE);
    let mut outgoing = both.page.update_pads(&kit);
    assert_eq!(outgoing.len(), 1);
    // As where the browser gives no room for them.
    outgoing[0].samples.clear();
    both.hand(outgoing);
    both.answer();
    assert!(matches!(
        both.page.take_refused_pads_change(),
        Some(Refusal::Because(_))
    ));
    assert!(both.block().iter().any(|frame| frame[0].abs() > 0.01));
    kit.gain = 0.5;
    both.update(&kit);
    both.answer();
    assert_eq!(both.page.take_refused_pads_change(), None);
    let (last, samples) = both.kits().last().copied().unwrap();
    assert_eq!((last.gain, samples), (0.5, 1));
}

#[test]
fn a_strike_is_not_sent_before_the_worklet_holds_its_kit() {
    let kit = kit();
    let mut page: Page<&str> = Page::new(LIMIT, LIMIT);
    let attempt = page.begin(RATE);
    page.show_pads(&kit, at(0.0));
    assert_eq!(page.play_pads([(0, 100)], nothing(), at(0.0)), []);
    let sent = page.up(attempt);
    assert_eq!(page.pads_standing(), Standing::Loading);
    assert_eq!(page.play_pads([(0, 100)], nothing(), at(0.0)), []);
    page.answered(attempt, sent[0].number.unwrap(), Ok(()));
    assert_eq!(page.play_pads([(0, 100)], nothing(), at(0.0)).len(), 3);
    assert!(page.failed(attempt, "ended"));
    assert_eq!(page.pads_standing(), Standing::Failed("ended"));
    let next = page.begin(RATE);
    assert_eq!(page.pads_standing(), Standing::Loading);
    let sent = page.up(next);
    assert_eq!(sent[0].samples.len(), 3, "the next worklet holds none");
}

/// Two banks, the second shown before the first was answered for: the answer is no news of the
/// second, which is sent then.
#[test]
fn an_answer_for_a_bank_since_replaced_lets_the_next_one_go() {
    let mut both = Both::up(&kit());
    let mut other = kit();
    for tuning in [3.0, 4.0] {
        other.pads[0].as_mut().unwrap().voice.tuning_semitones = tuning;
        let now = both.now();
        let outgoing = both.page.show_pads(&other, now);
        both.hand(outgoing);
    }
    assert_eq!(both.kits().len(), 2);
    let (number, answer) = both.answers.pop_front().unwrap();
    let outgoing = both.page.answered(both.attempt, number, answer);
    assert_eq!(both.page.pads_standing(), Standing::Loading);
    both.hand(outgoing);
    both.answer();
    assert_eq!(both.kits().len(), 3);
    assert_eq!(both.page.pads_standing(), Standing::Ready);
}

#[test]
fn the_keyboard_and_the_pads_sound_together_and_silencing_one_leaves_the_other() {
    let patch = evil_synth::preset("lead").unwrap();
    let mut both = Both::up(&kit());
    let outgoing = both
        .page
        .show(patch.clone(), LiveControls::for_patch(&patch));
    both.hand(outgoing);
    both.answer();
    assert_eq!(both.page.standing(), Standing::Ready);
    let mut alone = evil_synth::LiveSynth::new(crate::rate::turned_patch(&patch, RATE)).unwrap();
    alone.set_controls(LiveControls::for_patch(&patch)).unwrap();
    alone.note_on(60, 100).unwrap();
    let outgoing = both.page.update(
        None,
        patch.effective_performance_values(),
        LiveControls::for_patch(&patch),
        false,
        &[Note::On {
            pitch: 60,
            velocity: 100,
        }],
    );
    both.hand(outgoing);
    both.play(&[(0, 127)], nothing());
    let synth: Vec<_> = (0..BLOCK_FRAMES).map(|_| alone.next_frame()).collect();
    assert_ne!(both.block(), synth, "both are heard");
    both.silence();
    let synth: Vec<_> = (0..BLOCK_FRAMES).map(|_| alone.next_frame()).collect();
    assert_eq!(both.block(), synth, "the keyboard goes on alone");
}

/// Whatever moment a take ends at, and however late the page is heard and told, the take has each
/// repeat until then once, and the next take those after it.
#[test]
fn a_take_has_every_repeat_until_it_ends_once_and_none_after() {
    const HELD: PadInput = PadInput {
        held: 0b10_0001,
        velocity: 90,
        repeat: Some(32),
        tempo: 140.0,
    };
    let period = HELD.period_seconds().unwrap();
    let press = 5;
    let mut ends = 0;
    for ends_at in 40..75 {
        for told_late in [0, 1, 4, 9] {
            for silenced in [false, true] {
                let mut both = Both::up(&kit());
                let mut takes = [Vec::new(), Vec::new()];
                let mut end = 0.0;
                for block in 0..140 {
                    if block == press {
                        both.play(&[(0, 90), (5, 90)], HELD);
                    }
                    if block == ends_at {
                        end = both.now().in_the_context;
                        let (repeats, outgoing) = both.page.finish_the_pads_take(at(end));
                        both.hand(outgoing);
                        takes[0].extend(repeats);
                        if silenced {
                            both.silence();
                        }
                        ends += 1;
                    }
                    both.block();
                    if block % (told_late + 1) == 0 {
                        both.tell();
                        let take = usize::from(block >= ends_at);
                        takes[take].extend(both.page.take_pads_repeats(both.now()));
                    }
                }
                let pressed_at = (press * BLOCK_FRAMES) as f64 / f64::from(RATE);
                for slot in [0, 5] {
                    let times: Vec<_> = takes
                        .iter()
                        .map(|take| {
                            let mut times: Vec<_> = take
                                .iter()
                                .filter(|repeat| repeat.slot == slot)
                                .map(|repeat| repeat.at_seconds)
                                .collect();
                            times.sort_by(f64::total_cmp);
                            times
                        })
                        .collect();
                    let until_the_end = ((end - pressed_at) / period).floor() as usize;
                    let case = format!("{ends_at}, {told_late}, {silenced}, pad {slot}");
                    assert_eq!(times[0].len(), until_the_end, "{case}");
                    for (index, time) in times[0].iter().chain(&times[1]).enumerate() {
                        let expected = pressed_at + period * (index + 1) as f64;
                        assert!((time - expected).abs() < 1e-4, "{case}: {index} at {time}");
                    }
                    assert_eq!(times[1].is_empty(), silenced, "{case}");
                }
            }
        }
    }
    assert!(ends > 0);
}

/// The page presses a while before the worklet hears of it, so its own reckoning is early: a
/// repeat reckoned into the first take is not told into the second.
#[test]
fn a_repeat_reckoned_a_little_early_is_not_counted_again() {
    let mut page: Page<&str> = Page::new(LIMIT, LIMIT);
    let attempt = page.begin(RATE);
    page.show_pads(&kit(), at(0.0));
    let sent = page.up(attempt);
    page.answered(attempt, sent[0].number.unwrap(), Ok(()));
    let held = PadInput {
        held: 1,
        repeat: Some(16),
        ..nothing()
    };
    page.play_pads([(0, 90)], held, at(1.0));
    let (first, sent) = page.finish_the_pads_take(at(1.126));
    let Ok(Message::PadInput { take, .. }) = wire::decode(&sent[0].bytes) else {
        panic!("the worklet is told of the next take");
    };
    assert_eq!(first.len(), 1);
    let mut struck = crate::wire::RepeatsOfABlock::default();
    let tell = |page: &mut Page<&str>, struck: &mut crate::wire::RepeatsOfABlock, at: f64| {
        struck.begin(take);
        struck.push(wire::Repeat {
            frame: 0,
            velocity: 90,
            pads: 1,
        });
        page.pads_repeated(attempt, at * f64::from(RATE), struck.bytes(), self::at(at));
        page.take_pads_repeats(self::at(at)).len()
    };
    assert_eq!(tell(&mut page, &mut struck, 1.135), 0, "the same repeat");
    assert_eq!(tell(&mut page, &mut struck, 1.260), 1, "the next");
}

#[test]
fn what_a_replaced_or_a_suspended_worklet_tells_of_is_no_takes() {
    let mut both = Both::up(&kit());
    let held = PadInput {
        held: 1,
        repeat: Some(32),
        ..nothing()
    };
    both.play(&[(0, 90)], held);
    for _ in 0..60 {
        both.block();
    }
    let (block, bytes) = both.told[0].clone();
    for (attempt, suspended, counted) in [
        (both.attempt - 1, false, 0),
        (both.attempt, true, 0),
        (both.attempt, false, 1),
    ] {
        let now = Moment {
            running: !suspended,
            ..both.now()
        };
        both.page.pads_repeated(attempt, block, &bytes, now);
        let heard = both.page.take_pads_repeats(now).len();
        assert_eq!(heard, counted, "{attempt}, {suspended}");
    }
}

/// When the page hears of what the worklet struck by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    BeforeTheTakeEnds,
    AfterIt,
    Never,
}

/// What is held changes just after a repeat, and the take ends soon after: however late the
/// worklet hears of the change, and whenever the page hears of the repeats, the take has each
/// that sounded once.
#[test]
fn a_take_has_each_repeat_that_sounded_before_what_is_held_changed_once() {
    const HELD: PadInput = PadInput {
        held: 1,
        velocity: 90,
        repeat: Some(16),
        tempo: 120.0,
    };
    const PRESS: usize = 5;
    let released = PadInput { held: 0, ..HELD };
    let once = PadInput {
        repeat: None,
        ..HELD
    };
    let faster = PadInput {
        repeat: Some(32),
        ..HELD
    };
    let slower = PadInput {
        tempo: 90.0,
        ..HELD
    };
    type Change = (&'static str, &'static [(usize, u8)], PadInput);
    let changes: [Change; 5] = [
        ("a release", &[], released),
        ("repeat off", &[], once),
        ("another rate", &[], faster),
        ("another tempo", &[], slower),
        ("a release and a press", &[(0, 90)], HELD),
    ];
    let mut sounded_in_all = 0;
    // The first repeat comes in the forty-seventh block after the press.
    for (changes_after, latency) in (45..52).flat_map(|after| [(after, 0), (after, 1), (after, 4)])
    {
        for (change, strikes, then) in changes {
            for told in [Told::BeforeTheTakeEnds, Told::AfterIt, Told::Never] {
                let mut both = Both::up(&kit());
                let mut on_their_way = VecDeque::new();
                let mut hits = Vec::new();
                let mut every_block = Vec::new();
                let change_at = PRESS + changes_after;
                let end_at = change_at + 6;
                for block in 0..end_at + 20 {
                    let now = both.now();
                    let sent = match block {
                        PRESS => both.page.play_pads([(0, 90)], HELD, now),
                        _ if block == change_at => {
                            both.page.play_pads(strikes.iter().copied(), then, now)
                        }
                        _ if block == end_at => {
                            if told == Told::BeforeTheTakeEnds {
                                both.tell();
                            }
                            let (repeats, sent) = both.page.finish_the_pads_take(now);
                            hits.extend(repeats);
                            sent
                        }
                        _ => Vec::new(),
                    };
                    on_their_way.push_back(sent);
                    if on_their_way.len() > latency {
                        let heard = on_their_way.pop_front().unwrap();
                        both.hand(heard);
                    }
                    let already = both.told.len();
                    both.block();
                    every_block.extend(both.told.iter().skip(already).cloned());
                }
                let end = ((end_at + latency) * BLOCK_FRAMES) as f64;
                let sounded: Vec<f64> = every_block
                    .iter()
                    .flat_map(|(block, bytes)| {
                        let (_, repeats) = wire::read_repeats(bytes).unwrap();
                        repeats
                            .into_iter()
                            .map(|repeat| block + f64::from(repeat.frame))
                            .collect::<Vec<_>>()
                    })
                    .filter(|frame| *frame < end)
                    .map(|frame| frame / f64::from(RATE))
                    .collect();
                if told == Told::AfterIt {
                    both.tell();
                    let now = both.now();
                    let late: Vec<_> = both
                        .page
                        .take_pads_repeats(now)
                        .into_iter()
                        .filter(|repeat| repeat.at_seconds < end / f64::from(RATE))
                        .collect();
                    hits.extend(late);
                }
                let case = format!("{change}, {told:?}, {changes_after}, {latency}");
                hits.sort_by(|one, other| one.at_seconds.total_cmp(&other.at_seconds));
                let times: Vec<_> = hits.iter().map(|hit| hit.at_seconds).collect();
                assert_eq!(
                    times.len(),
                    sounded.len(),
                    "{case}: {times:?} for {sounded:?}"
                );
                let latest = (latency * BLOCK_FRAMES) as f64 / f64::from(RATE) + 1e-4;
                for (hit, sounded) in times.iter().zip(&sounded) {
                    assert!(
                        (sounded - hit).abs() < latest,
                        "{case}: {hit} for {sounded}"
                    );
                }
                sounded_in_all += sounded.len();
            }
        }
    }
    assert!(sounded_in_all > 100, "{sounded_in_all}");
}

/// The context stands still for two seconds between a repeat and the page's taking it: it is
/// placed where it sounded, by whichever road it was counted, whether the standstill was looked
/// at or not, and the first repeat after it by the clocks as they are then.
#[test]
fn a_repeat_is_placed_where_it_sounded_whatever_the_context_did_since() {
    const HELD: PadInput = PadInput {
        held: 1,
        velocity: 90,
        repeat: Some(16),
        tempo: 120.0,
    };
    const STOOD_STILL: f64 = 2.0;
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Counted {
        NoticeBefore,
        NoticeAfter,
        Silence,
    }
    for counted in [
        Counted::NoticeBefore,
        Counted::NoticeAfter,
        Counted::Silence,
    ] {
        for looked_at in [true, false] {
            let case = format!("{counted:?}, {looked_at}");
            let mut both = Both::up(&kit());
            // The page has been open for longer than the context.
            let read = |both: &Both, since: f64, running| Moment {
                on_the_page: 7.0 + both.now().in_the_context + since,
                running,
                ..both.now()
            };
            let press = |both: &mut Both, now: Moment| {
                let sent = both.page.play_pads([(0, 90)], HELD, now);
                both.hand(sent);
                for _ in 0..50 {
                    both.block();
                }
                now.on_the_page + HELD.period_seconds().unwrap()
            };
            // The first the page is given of the context's clock.
            let now = read(&both, 0.0, true);
            let first = press(&mut both, now);
            let tell = |both: &mut Both, now| {
                for (block, bytes) in std::mem::take(&mut both.told) {
                    both.page.pads_repeated(both.attempt, block, &bytes, now);
                }
            };
            let runs = read(&both, 0.0, true);
            let stands_still = read(&both, 0.0, false);
            if counted == Counted::NoticeBefore {
                tell(&mut both, runs);
            }
            if looked_at {
                // Anything the page hears has it read the clocks, one it makes nothing of too.
                both.page
                    .pads_repeated(both.attempt, 0.0, &[], stands_still);
            }
            if counted == Counted::Silence {
                let now = if looked_at { stands_still } else { runs };
                let sent = both.page.silence_pads(now);
                both.hand(sent);
            }
            let goes_on = read(&both, STOOD_STILL, true);
            if counted == Counted::NoticeAfter {
                tell(&mut both, goes_on);
            }
            let repeats = both.page.take_pads_repeats(goes_on);
            assert_eq!(repeats.len(), 1, "{case}");
            let placed = repeats[0].at_seconds;
            assert!(
                (placed - first).abs() < 1e-3,
                "{case}: {placed} for {first}"
            );
            both.told.clear();
            let sent = both.page.silence_pads(goes_on);
            both.hand(sent);
            let second = press(&mut both, goes_on);
            let now = read(&both, STOOD_STILL, true);
            tell(&mut both, now);
            let repeats = both.page.take_pads_repeats(now);
            assert_eq!(repeats.len(), 1, "{case}");
            let placed = repeats[0].at_seconds;
            assert!(
                (placed - second).abs() < 1e-3,
                "{case}: {placed} for {second}"
            );
        }
    }
}

#[test]
fn every_factory_drum_kit_fits_and_loads_in_the_live_worklet() {
    const LIVE_BANK_BYTES: usize = 2_880_000 * std::mem::size_of::<f32>();
    for &slug in evil_beats::KIT_PRESET_NAMES {
        let kit = evil_beats::kit_preset(slug).unwrap();
        let mut page: Page<&str> = Page::new(LIVE_BANK_BYTES, LIVE_BANK_BYTES);
        let attempt = page.begin(RATE);
        assert!(page.show_pads(&kit, at(0.0)).is_empty(), "{slug}");
        let mut engine = Engine::default();
        for message in page.up(attempt) {
            engine
                .message_room(message.bytes.len())
                .unwrap()
                .copy_from_slice(&message.bytes);
            for samples in &message.samples {
                engine
                    .sample_room(samples.len())
                    .unwrap()
                    .copy_from_slice(samples);
            }
            assert_eq!(engine.take(), Ok(()), "{slug} refused by worklet");
            if let Some(number) = message.number {
                assert!(page.answered(attempt, number, Ok(())).is_empty(), "{slug}");
            }
        }
        assert!(
            matches!(page.pads_standing(), Standing::Ready),
            "{slug} did not become ready"
        );
    }
}
