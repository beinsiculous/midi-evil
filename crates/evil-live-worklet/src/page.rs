//! What the page knows of its one worklet: which attempt to start it is under way, what sound the
//! keyboard and the pads were last given and which the worklet has taken up, and what is still to
//! be sent. The keyboard's half is here, and the pads' in `pads`. It makes
//! nothing and posts nothing itself, so that every order things can come in is tested natively;
//! `evil-web` holds the browser's side.
//!
//! State is sent and never queued: what was asked for before the worklet was up is sent once, as
//! it is then, and no note is sent to a worklet that has not said it holds the sound it is for.
//! Whatever is late — an attempt that was given up, an answer about another track's sound —
//! belongs to a number that is spent, and changes nothing.

use std::collections::VecDeque;

use evil_synth::{
    Delay, Filter, LiveControls, PERFORMANCE_SOURCE_COUNT, Patch, SampleData, Waveshaper,
};

use crate::cost::notes_at_once;
use crate::rate::{turned_controls, turned_patch};
use crate::samples;
use crate::wire::{self, Message, Note, Sound, TakenUp};

mod clock;
mod pads;
mod roll;
pub use clock::Moment;
use pads::Pads;
pub use roll::Repeated;

/// One message to post: its bytes and the samples that cross beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Outgoing {
    /// The number the worklet answers a sound or a kit with.
    pub number: Option<u32>,
    pub bytes: Vec<u8>,
    pub samples: Vec<SampleData>,
}

/// Why a sound is not played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    SamplesTooLarge,
    /// In the synth's own words, or the worklet's.
    Because(String),
}

/// How far an instrument has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing<Failure> {
    Loading,
    Ready,
    /// The sound it was given is not played, and the one before has ended.
    Refused(Refusal),
    Failed(Failure),
}

/// The page's one audio worklet node.
enum Node<Failure> {
    NoneYet,
    Loading,
    Up,
    Failed(Failure),
}

/// What of a patch the live controls carry as well, and the synth plays from there.
#[derive(Clone, Default)]
struct OwnInserts {
    filter: Option<Filter>,
    waveshaper: Option<Waveshaper>,
    delay: Option<Delay>,
}

impl OwnInserts {
    fn of(controls: &LiveControls) -> Self {
        Self {
            filter: controls.filter.clone(),
            waveshaper: controls.waveshaper.clone(),
            delay: controls.delay.clone(),
        }
    }
}

enum Taken {
    Waiting,
    Playing,
    Refused(Refusal),
}

/// What plays: one track's sound, as the application last gave it.
struct Surface {
    patch: Patch,
    controls: LiveControls,
    sustain: bool,
    taken: Taken,
    /// What the worklet has, turned to the context's rate: none where that is not known.
    sent_controls: Option<LiveControls>,
    sent_sustain: Option<bool>,
    /// What the sound that plays has, for controls that carry a refused patch's.
    playing: OwnInserts,
    /// The patch is an edit the sound that plays goes on without.
    edit_refused: bool,
    controls_refused: bool,
    notes_at_once: Option<u8>,
}

/// A sound sent and not yet answered.
struct Awaited {
    number: u32,
    /// Another surface has taken the place of the one it was for.
    late: bool,
    taken_up: TakenUp,
    playing: OwnInserts,
    notes_at_once: Option<u8>,
    brought: Option<Vec<SampleData>>,
}

pub struct Page<Failure> {
    /// The most bytes of samples a sound may have.
    sample_limit_bytes: usize,
    sample_rate: u32,
    attempt: u64,
    node: Node<Failure>,
    surface: Option<Surface>,
    next_number: u32,
    awaited: VecDeque<Awaited>,
    /// The samples the worklet holds.
    samples: Vec<SampleData>,
    refused_edit: Option<Refusal>,
    pads: Pads,
    /// The attempt under way has yet to be answered for its first sound or kit.
    starting: bool,
}

impl<Failure> Page<Failure> {
    /// A page whose sounds may have this many bytes of samples, and whose kits that many.
    pub fn new(sample_limit_bytes: usize, kit_limit_bytes: usize) -> Self {
        Self {
            sample_limit_bytes,
            sample_rate: 0,
            attempt: 0,
            node: Node::NoneYet,
            surface: None,
            next_number: 0,
            awaited: VecDeque::new(),
            samples: Vec::new(),
            refused_edit: None,
            pads: Pads::new(kit_limit_bytes),
            starting: false,
        }
    }
}

fn just(message: &Message) -> Outgoing {
    Outgoing {
        number: None,
        bytes: wire::encode(message),
        samples: Vec::new(),
    }
}

impl<Failure: Clone> Page<Failure> {
    /// Begins an attempt to start the node of a context that runs at `sample_rate`, and gives its
    /// number. Whatever an earlier one still does is late.
    pub fn begin(&mut self, sample_rate: u32) -> u64 {
        self.attempt += 1;
        self.sample_rate = sample_rate;
        self.node = Node::Loading;
        self.starting = true;
        self.lose_the_worklet();
        if let Some(surface) = &mut self.surface {
            surface.taken = Taken::Waiting;
        }
        self.attempt
    }

    pub fn is_current(&self, attempt: u64) -> bool {
        attempt == self.attempt && matches!(self.node, Node::Loading | Node::Up)
    }

    /// Whether this attempt has yet to end in a worklet that answered for a sound, which is what
    /// the time it is given is counted to.
    pub fn is_starting(&self, attempt: u64) -> bool {
        self.is_current(attempt) && self.starting
    }

    /// Whether the last node ended, or never came to be.
    pub fn has_failed(&self) -> bool {
        matches!(self.node, Node::Failed(_))
    }

    /// Whether a node of a context at `sample_rate` is starting or up.
    pub fn has_a_node(&self, sample_rate: u32) -> bool {
        matches!(self.node, Node::Loading | Node::Up) && self.sample_rate == sample_rate
    }

    /// The attempt, or the node it made, ended; false when it was already given up.
    pub fn failed(&mut self, attempt: u64, failure: Failure) -> bool {
        if !self.is_current(attempt) {
            return false;
        }
        self.attempt += 1;
        self.node = Node::Failed(failure);
        self.lose_the_worklet();
        true
    }

    /// Nothing sent is answered any more, and the next worklet holds no samples.
    fn lose_the_worklet(&mut self) {
        self.awaited.clear();
        self.samples.clear();
        self.pads.lose_the_worklet();
    }

    fn is_up(&self) -> bool {
        matches!(self.node, Node::Up)
    }

    /// The worklet has its module and hears the page: it is sent the state as it is now.
    pub fn up(&mut self, attempt: u64) -> Vec<Outgoing> {
        if attempt != self.attempt || !matches!(self.node, Node::Loading) {
            return Vec::new();
        }
        self.node = Node::Up;
        let mut outgoing = Vec::from_iter(self.send_the_sound());
        outgoing.extend(self.send_the_kit());
        // With nothing shown that plays, or a sound the page itself refuses, there is no answer
        // to wait for.
        self.starting = !outgoing.is_empty();
        outgoing
    }

    /// The worklet took up the sound or the kit numbered so, or refused it; what waited for that
    /// is sent.
    pub fn answered(
        &mut self,
        attempt: u64,
        number: u32,
        answer: Result<(), String>,
    ) -> Vec<Outgoing> {
        if !self.is_current(attempt) {
            return Vec::new();
        }
        if self.pads.awaits(number) {
            self.starting = false;
            self.pads.answered(answer);
            return self.send_the_kit().into_iter().collect();
        }
        self.sound_answered(number, answer);
        Vec::new()
    }

    fn sound_answered(&mut self, number: u32, answer: Result<(), String>) {
        if self
            .awaited
            .front()
            .is_none_or(|awaited| awaited.number != number)
        {
            return;
        }
        let Some(awaited) = self.awaited.pop_front() else {
            return;
        };
        self.starting = false;
        if answer.is_ok()
            && let Some(brought) = awaited.brought
        {
            self.samples = brought;
        }
        let Some(surface) = self.surface.as_mut().filter(|_| !awaited.late) else {
            return;
        };
        match (answer, awaited.taken_up) {
            (Ok(()), _) => {
                surface.taken = Taken::Playing;
                surface.playing = awaited.playing;
                surface.notes_at_once = awaited.notes_at_once;
            }
            (Err(reason), TakenUp::Afresh) => {
                surface.taken = Taken::Refused(Refusal::Because(reason));
            }
            (Err(reason), TakenUp::ByLaterNotes) => {
                surface.edit_refused = true;
                // The controls and the sustain that came with it were not taken up either.
                surface.sent_controls = None;
                surface.sent_sustain = None;
                self.refused_edit = Some(Refusal::Because(reason));
            }
        }
    }

    /// Another surface that plays is shown, or the same again: what sounds ends, and the worklet
    /// is given the whole of this sound.
    pub fn show(&mut self, patch: Patch, controls: LiveControls) -> Vec<Outgoing> {
        let mut outgoing = self.leave();
        self.surface = Some(Surface {
            patch,
            sent_controls: None,
            controls,
            sustain: false,
            taken: Taken::Waiting,
            sent_sustain: None,
            playing: OwnInserts::default(),
            edit_refused: false,
            controls_refused: false,
            notes_at_once: None,
        });
        if self.is_up() {
            outgoing.extend(self.send_the_sound());
        }
        outgoing
    }

    /// No keyboard is shown: everything it sounds ends, and the node is kept.
    pub fn leave(&mut self) -> Vec<Outgoing> {
        self.surface = None;
        self.refused_edit = None;
        for awaited in &mut self.awaited {
            awaited.late = true;
        }
        self.silence()
    }

    /// Ends everything the keyboard sounds, the worklet's sustain with it: one that is on afterwards is
    /// sent again.
    pub fn silence(&mut self) -> Vec<Outgoing> {
        if !self.is_up() {
            return Vec::new();
        }
        if let Some(surface) = &mut self.surface {
            surface.sent_sustain = Some(false);
        }
        vec![just(&Message::Note(Note::Panic))]
    }

    /// Takes up what has changed, then plays the notes, if the sound they are for is the one the
    /// worklet holds. `patch` is given where it may have been edited.
    pub fn update(
        &mut self,
        patch: Option<&Patch>,
        values: [f32; PERFORMANCE_SOURCE_COUNT],
        controls: LiveControls,
        sustain: bool,
        notes: &[Note],
    ) -> Vec<Outgoing> {
        let Some(surface) = &mut self.surface else {
            return Vec::new();
        };
        surface.controls = LiveControls {
            performance_values: Some(values),
            ..controls
        };
        surface.sustain = sustain;
        let edited = patch.filter(|patch| **patch != surface.patch);
        if let Some(patch) = edited {
            surface.patch.clone_from(patch);
        }
        if !self.is_up() {
            return Vec::new();
        }
        let mut outgoing = Vec::new();
        if edited.is_some() {
            outgoing.extend(self.send_the_sound());
        }
        // What came before a silence ends with it, and the sustain that is on now came after it.
        let after_a_silence = match notes.iter().rposition(|note| *note == Note::Panic) {
            Some(silence) => {
                outgoing.extend(self.silence());
                &notes[silence + 1..]
            }
            None => notes,
        };
        outgoing.extend(self.send_the_controls());
        let playing = self
            .surface
            .as_ref()
            .is_some_and(|surface| matches!(surface.taken, Taken::Playing));
        if playing {
            outgoing.extend(
                after_a_silence
                    .iter()
                    .map(|note| just(&Message::Note(*note))),
            );
        }
        outgoing
    }

    fn send_the_controls(&mut self) -> Vec<Outgoing> {
        let mut outgoing = Vec::new();
        let Some(surface) = &mut self.surface else {
            return outgoing;
        };
        if matches!(surface.taken, Taken::Refused(_)) {
            return outgoing;
        }
        let mut controls = surface.controls.clone();
        if surface.edit_refused {
            let OwnInserts {
                filter,
                waveshaper,
                delay,
            } = surface.playing.clone();
            controls = LiveControls {
                filter,
                waveshaper,
                delay,
                ..controls
            };
        }
        let controls = turned_controls(controls, self.sample_rate);
        if let Some(values) = controls.performance_values
            && let Some(sent) = &mut surface.sent_controls
            && sent.performance_values != Some(values)
        {
            sent.performance_values = Some(values);
            outgoing.push(just(&Message::PerformanceValues(values)));
        }
        if surface.sent_controls.as_ref() != Some(&controls) {
            match controls.validate(self.sample_rate) {
                Ok(()) => {
                    surface.sent_controls = Some(controls.clone());
                    surface.controls_refused = false;
                    outgoing.push(just(&Message::Controls(Box::new(controls))));
                }
                Err(error) => {
                    if !std::mem::replace(&mut surface.controls_refused, true) {
                        self.refused_edit = Some(Refusal::Because(error.to_string()));
                    }
                }
            }
        }
        if surface.sent_sustain != Some(surface.sustain) {
            surface.sent_sustain = Some(surface.sustain);
            outgoing.push(just(&Message::Sustain(surface.sustain)));
        }
        outgoing
    }

    /// The whole of the surface's sound, as an edit of the one that plays or afresh where none
    /// does; nothing when the page itself refuses it.
    fn send_the_sound(&mut self) -> Option<Outgoing> {
        let surface = self.surface.as_mut()?;
        let taken_up = match surface.taken {
            Taken::Playing => TakenUp::ByLaterNotes,
            Taken::Waiting | Taken::Refused(_) => TakenUp::Afresh,
        };
        let mut patch = turned_patch(&surface.patch, self.sample_rate);
        let bound = notes_at_once(&patch, self.sample_rate);
        if bound.is_some() {
            patch.polyphony = bound;
        }
        let controls = turned_controls(surface.controls.clone(), self.sample_rate);
        let because = |error: evil_synth::Error| Refusal::Because(error.to_string());
        let judged = surface
            .patch
            .validate()
            .and_then(|()| patch.validate_for_live())
            .and_then(|()| controls.validate(self.sample_rate))
            .map_err(because)
            .and_then(|()| {
                let taken = samples::take_out(&mut patch);
                if samples::bytes(&taken.distinct) > self.sample_limit_bytes {
                    Err(Refusal::SamplesTooLarge)
                } else {
                    Ok(taken)
                }
            });
        let taken = match judged {
            Ok(taken) => taken,
            Err(refusal) => {
                if taken_up == TakenUp::ByLaterNotes {
                    surface.edit_refused = true;
                    self.refused_edit = Some(refusal);
                } else {
                    surface.taken = Taken::Refused(refusal);
                }
                return None;
            }
        };
        // Until the worklet has answered it is not known which samples it holds.
        let brings_samples = taken.distinct != self.samples
            || self.awaited.iter().any(|awaited| awaited.brought.is_some());
        if taken_up == TakenUp::Afresh {
            surface.taken = Taken::Waiting;
        }
        surface.edit_refused = false;
        surface.sent_controls = Some(controls.clone());
        surface.sent_sustain = Some(surface.sustain);
        let number = self.next_number;
        self.next_number = self.next_number.wrapping_add(1);
        self.awaited.push_back(Awaited {
            number,
            late: false,
            taken_up,
            playing: OwnInserts::of(&controls),
            notes_at_once: bound,
            brought: brings_samples.then(|| taken.distinct.clone()),
        });
        Some(Outgoing {
            number: Some(number),
            bytes: wire::encode(&Message::Sound(Box::new(Sound {
                taken_up,
                patch,
                played: taken.played,
                brings_samples,
                controls,
                sustain: surface.sustain,
            }))),
            samples: if brings_samples {
                taken.distinct
            } else {
                Vec::new()
            },
        })
    }

    pub fn standing(&self) -> Standing<Failure> {
        self.standing_of(self.surface.as_ref().map(|surface| &surface.taken))
    }

    fn standing_of(&self, taken: Option<&Taken>) -> Standing<Failure> {
        match &self.node {
            Node::Failed(failure) => Standing::Failed(failure.clone()),
            Node::NoneYet | Node::Loading => Standing::Loading,
            Node::Up => match taken {
                None | Some(Taken::Waiting) => Standing::Loading,
                Some(Taken::Playing) => Standing::Ready,
                Some(Taken::Refused(refusal)) => Standing::Refused(refusal.clone()),
            },
        }
    }

    /// The rate of the patch it was given, not of the context: a patch of another rate is another
    /// instrument's.
    pub fn given_sample_rate(&self) -> Option<u32> {
        self.surface
            .as_ref()
            .map(|surface| surface.patch.sample_rate)
    }

    /// How many notes the sound that plays is held to, where that is fewer than its own limit.
    pub fn notes_at_once(&self) -> Option<u8> {
        self.surface
            .as_ref()
            .and_then(|surface| surface.notes_at_once)
    }

    /// Why the last change was refused, once: the sound goes on as it was.
    pub fn take_refused_edit(&mut self) -> Option<Refusal> {
        self.refused_edit.take()
    }
}

#[cfg(test)]
mod pads_tests;
#[cfg(test)]
mod tests;
