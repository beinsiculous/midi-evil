//! The pads' half of what the page knows: which kit it was last given and which the worklet has
//! taken up, what is still to be sent, and the repeats a take is given. The worklet itself, its
//! attempts and its end are the page's one, shared with the keyboard.
//!
//! One kit is under way at a time: a control that is dragged changes it faster than it is
//! answered, and only the last is worth sending. A strike never waits for one.

use evil_beats::{DrumKit, KitPad, PadInput};
use evil_synth::{DistinctSamples, SampleData};

use super::clock::Moment;
use super::roll::{Repeated, Roll};
use super::{Outgoing, Page, Refusal, Standing, Taken, just};
use crate::samples;
use crate::wire::{self, Kit, Message, Pad, TakenUp};

/// The kit's samples as they were last checked: each channel's, in the pads' order, the distinct
/// ones among them, and which of those each channel plays.
struct Checked {
    channels: Vec<SampleData>,
    distinct: Vec<SampleData>,
    played: Vec<u32>,
}

/// The bank the view shows.
struct Surface {
    kit: DrumKit,
    taken: Taken,
    /// The kit was changed since it was last sent.
    changed: bool,
    checked: Option<Checked>,
}

/// The kit sent and not yet answered.
struct Awaited {
    number: u32,
    /// Another bank has taken the place of the one it was for.
    late: bool,
    taken_up: TakenUp,
    plays: Vec<SampleData>,
}

pub(super) struct Pads {
    /// The most bytes of distinct samples a kit may have.
    limit_bytes: usize,
    surface: Option<Surface>,
    awaited: Option<Awaited>,
    /// The distinct samples the worklet holds, in its order.
    held: Vec<SampleData>,
    refused_change: Option<Refusal>,
    roll: Roll,
}

fn channels(kit: &DrumKit) -> impl Iterator<Item = &SampleData> {
    kit.pads
        .iter()
        .flatten()
        .flat_map(|pad| std::iter::once(&pad.voice.samples).chain(&pad.voice.right_samples))
}

fn are_shared<'data>(
    mut one: impl Iterator<Item = &'data SampleData>,
    mut other: impl Iterator<Item = &'data SampleData>,
) -> bool {
    loop {
        match (one.next(), other.next()) {
            (None, None) => return true,
            (Some(one), Some(other)) if one.is_shared_with(other) => {}
            _ => return false,
        }
    }
}

/// Whether two kits sound alike, asked at every frame: samples that are not one copy in memory
/// count as changed, since reading them all to find out would hold the page.
fn is_unchanged(kit: &DrumKit, other: &DrumKit) -> bool {
    are_shared(channels(kit), channels(other)) && kit == other
}

impl Checked {
    fn of(kit: &DrumKit) -> Self {
        let mut distinct = DistinctSamples::default();
        let played = channels(kit)
            .filter_map(|channel| distinct.place_within(channel.clone(), usize::MAX))
            .map(|place| place as u32)
            .collect();
        Self {
            channels: channels(kit).cloned().collect(),
            distinct: distinct.into_held(),
            played,
        }
    }
}

/// Where the worklet finds each of `distinct`: among those it holds, or after them among those it
/// is brought, which are given too.
fn places(held: &[SampleData], distinct: &[SampleData]) -> (Vec<u32>, Vec<SampleData>) {
    // By their hashes, and only where one is not a copy the worklet was sent.
    let mut all: Option<DistinctSamples> = None;
    let mut brought = Vec::new();
    let places = distinct
        .iter()
        .map(|samples| {
            if let Some(place) = held.iter().position(|held| held.is_shared_with(samples)) {
                return place as u32;
            }
            let all = all.get_or_insert_with(|| {
                let mut all = DistinctSamples::default();
                for samples in held {
                    let _ = all.place_within(samples.clone(), usize::MAX);
                }
                all
            });
            let place = all
                .place_within(samples.clone(), usize::MAX)
                .unwrap_or_default();
            if place == held.len() + brought.len() {
                brought.push(samples.clone());
            }
            place as u32
        })
        .collect();
    (places, brought)
}

impl Surface {
    fn judge(&mut self, limit_bytes: usize) -> Result<&Checked, Refusal> {
        let because = |error: evil_beats::Error| Refusal::Because(error.to_string());
        let checked = self
            .checked
            .take()
            .filter(|checked| are_shared(checked.channels.iter(), channels(&self.kit)));
        let checked = match checked {
            Some(checked) => {
                self.kit.validate_settings().map_err(because)?;
                checked
            }
            None => {
                self.kit.validate().map_err(because)?;
                Checked::of(&self.kit)
            }
        };
        let checked = self.checked.insert(checked);
        if samples::bytes(&checked.distinct) > limit_bytes {
            return Err(Refusal::SamplesTooLarge);
        }
        Ok(checked)
    }
}

/// A pad's settings with its samples and its name left out, which cross apart or not at all.
fn bare(pad: &KitPad) -> KitPad {
    let mut pad = pad.clone();
    pad.voice.name = String::new();
    pad.voice.samples = SampleData::default();
    pad.voice.right_samples = None;
    pad
}

impl Pads {
    pub fn new(limit_bytes: usize) -> Self {
        Self {
            limit_bytes,
            surface: None,
            awaited: None,
            held: Vec::new(),
            refused_change: None,
            roll: Roll::default(),
        }
    }

    /// The worklet that held a kit is no more, and the next holds none.
    pub fn lose_the_worklet(&mut self) {
        self.awaited = None;
        self.held.clear();
        self.roll.end();
        if let Some(surface) = &mut self.surface {
            surface.taken = Taken::Waiting;
            surface.changed = true;
        }
    }

    pub fn awaits(&self, number: u32) -> bool {
        self.awaited
            .as_ref()
            .is_some_and(|awaited| awaited.number == number)
    }

    pub fn taken(&self) -> Option<&Taken> {
        self.surface.as_ref().map(|surface| &surface.taken)
    }

    /// The kit under way was taken up or refused.
    pub fn answered(&mut self, answer: Result<(), String>) {
        let Some(awaited) = self.awaited.take() else {
            return;
        };
        if answer.is_ok() {
            self.held = awaited.plays;
        }
        let Some(surface) = self.surface.as_mut().filter(|_| !awaited.late) else {
            return;
        };
        match (answer, awaited.taken_up) {
            (Ok(()), _) => surface.taken = Taken::Playing,
            (Err(reason), TakenUp::Afresh) => {
                surface.taken = Taken::Refused(Refusal::Because(reason));
            }
            (Err(reason), TakenUp::ByLaterNotes) => {
                self.refused_change = Some(Refusal::Because(reason));
            }
        }
    }

    /// The kit as it is now, if it was changed since it was sent and nothing is under way;
    /// nothing when the page itself refuses it.
    pub fn next_kit(&mut self, number: u32, sample_rate: u32) -> Option<Outgoing> {
        if self.awaited.is_some() {
            return None;
        }
        let surface = self.surface.as_mut()?;
        if !std::mem::take(&mut surface.changed) {
            return None;
        }
        let taken_up = match surface.taken {
            Taken::Playing => TakenUp::ByLaterNotes,
            Taken::Waiting | Taken::Refused(_) => TakenUp::Afresh,
        };
        if let Err(refusal) = surface.judge(self.limit_bytes) {
            if taken_up == TakenUp::ByLaterNotes {
                self.refused_change = Some(refusal);
            } else {
                surface.taken = Taken::Refused(refusal);
            }
            return None;
        }
        let checked = surface.checked.as_ref()?;
        let (plays, brought) = places(&self.held, &checked.distinct);
        let mut played = checked.played.iter().copied();
        let pads = std::array::from_fn(|slot| {
            let pad = surface.kit.pads[slot].as_ref()?;
            Some(Pad {
                settings: bare(pad),
                left: played.next()?,
                right: match pad.voice.right_samples {
                    Some(_) => Some(played.next()?),
                    None => None,
                },
            })
        });
        if taken_up == TakenUp::Afresh {
            surface.taken = Taken::Waiting;
        }
        self.awaited = Some(Awaited {
            number,
            late: false,
            taken_up,
            plays: checked.distinct.clone(),
        });
        Some(Outgoing {
            number: Some(number),
            bytes: wire::encode(&Message::Kit(Box::new(Kit {
                taken_up,
                sample_rate,
                gain: surface.kit.gain,
                buses: surface.kit.buses,
                pads,
                plays,
            }))),
            samples: brought,
        })
    }
}

impl<Failure: Clone> Page<Failure> {
    /// Sends the kit if it is time to, under the next number.
    pub(super) fn send_the_kit(&mut self) -> Option<Outgoing> {
        if !self.is_up() {
            return None;
        }
        let kit = self.pads.next_kit(self.next_number, self.sample_rate)?;
        self.next_number = self.next_number.wrapping_add(1);
        Some(kit)
    }

    /// A bank's pads are shown, or the same again: what they sounded ends, and the worklet is
    /// given the whole of this kit. Every `now` here and below is the
    /// moment it is called at.
    pub fn show_pads(&mut self, kit: &DrumKit, now: Moment) -> Vec<Outgoing> {
        let mut outgoing = self.leave_pads(now);
        self.pads.surface = Some(Surface {
            kit: kit.clone(),
            taken: Taken::Waiting,
            changed: true,
            checked: None,
        });
        outgoing.extend(self.send_the_kit());
        outgoing
    }

    /// No pads are shown: what they sound ends, and the worklet keeps their kit.
    pub fn leave_pads(&mut self, now: Moment) -> Vec<Outgoing> {
        self.pads.surface = None;
        self.pads.refused_change = None;
        if let Some(awaited) = &mut self.pads.awaited {
            awaited.late = true;
        }
        self.silence_pads(now)
    }

    /// Ends every pad and lets go of what is held. The repeats due until now are the take's.
    pub fn silence_pads(&mut self, now: Moment) -> Vec<Outgoing> {
        let now = self.pads.roll.at(now);
        if self.pads.roll.input().is_none() {
            // Nothing was played since the last silence.
            return Vec::new();
        }
        self.pads.roll.settle(now);
        self.pads.roll.end();
        if self.is_up() {
            vec![just(&Message::SilencePads)]
        } else {
            Vec::new()
        }
    }

    /// The kit as it is at this frame, which is sent if anything in it changed.
    pub fn update_pads(&mut self, kit: &DrumKit) -> Vec<Outgoing> {
        let Some(surface) = &mut self.pads.surface else {
            return Vec::new();
        };
        if is_unchanged(&surface.kit, kit) {
            return Vec::new();
        }
        surface.kit.clone_from(kit);
        surface.changed = true;
        self.send_the_kit().into_iter().collect()
    }

    /// Sounds each strike, a slot and its velocity, in its order and then holds what is held, if
    /// the worklet has the kit they are for: each a message of its own, whatever kit is under way.
    pub fn play_pads(
        &mut self,
        strikes: impl IntoIterator<Item = (usize, u8)>,
        then: PadInput,
        now: Moment,
    ) -> Vec<Outgoing> {
        let now = self.pads.roll.at(now);
        if !self.is_up() || !matches!(self.pads.taken(), Some(Taken::Playing)) {
            return Vec::new();
        }
        then.after(self.pads.roll.input(), strikes)
            .into_iter()
            .map(|input| {
                self.pads.roll.play(input, now);
                self.pad_input(input)
            })
            .collect()
    }

    fn pad_input(&self, input: PadInput) -> Outgoing {
        just(&Message::PadInput {
            input,
            take: self.pads.roll.take(),
        })
    }

    /// What the worklet says it struck by itself, in the block that began at this frame of the
    /// context's. Nothing that is heard of while the context is suspended is a take's.
    pub fn pads_repeated(&mut self, attempt: u64, block: f64, bytes: &[u8], now: Moment) {
        self.pads.roll.at(now);
        if !self.is_current(attempt) {
            return;
        }
        let Ok((take, repeats)) = wire::read_repeats(bytes) else {
            return;
        };
        let take = now.running.then_some(take);
        for repeat in repeats {
            let at = (block + f64::from(repeat.frame)) / f64::from(self.sample_rate);
            self.pads.roll.repeated(repeat, at, take);
        }
    }

    /// The repeats since this was last asked, for a take.
    pub fn take_pads_repeats(&mut self, now: Moment) -> Vec<Repeated> {
        self.pads.roll.at(now);
        self.pads.roll.take_repeats()
    }

    /// A take ends now, in one step: it is given every repeat due until now, whether or not the
    /// worklet has told of it, and what is told of it afterwards is dropped.
    pub fn finish_the_pads_take(&mut self, now: Moment) -> (Vec<Repeated>, Vec<Outgoing>) {
        let now = self.pads.roll.at(now);
        self.pads.roll.settle(now);
        let outgoing = self
            .pads
            .roll
            .input()
            .filter(|_| self.is_up())
            .map(|input| self.pad_input(input));
        (
            self.pads.roll.take_repeats(),
            outgoing.into_iter().collect(),
        )
    }

    pub fn pads_standing(&self) -> Standing<Failure> {
        self.standing_of(self.pads.taken())
    }

    /// Why the last change of the kit was refused, once: the pads go on as they were.
    pub fn take_refused_pads_change(&mut self) -> Option<Refusal> {
        self.pads.refused_change.take()
    }
}
