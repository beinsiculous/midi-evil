//! The Synth view's files, where files are kept elsewhere: a patch opened as a draft, a sound
//! loaded into an oscillator or a key zone, and a draft saved and given to its track, which goes to
//! its place as every made file does, in `making`, and is made here on the page.
//!
//! Nothing is locked while a file is chosen, read or written. Each command remembers the draft it
//! was given for, by its number, and what it was to replace as that then was. What comes back finds
//! the draft wherever it is by then, on screen or kept for its track; it is dropped where the draft
//! is gone, and asks before it replaces what has changed since.

use evil_render::SourceKind;
use evil_synth::{Patch, SampleOscillator};
use web_time::Instant;

use super::banks::{Linked, MadeHere, whole};
use super::patch_reading::{Unread, patch_in};
use super::*;
use crate::app::draft_loss::LosesADraft;
use crate::app::resampling::DraftIs;
use crate::files_elsewhere::{
    Inspected, LIVE_NUMBERS_LIMIT_BYTES, LIVE_PATCH_LIMIT_BYTES, LIVE_SAMPLE_LIMIT_BYTES,
};
use crate::instruments::{Sound, SoundKind};
use crate::patch_lab::{LoadInto, Replaced};
use crate::speech::synth as synth_said;

/// The draft a command was given for, and where a saved one is linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BegunWithDraft {
    document: u64,
    instrument: Option<usize>,
    draft: u64,
}

/// What a file is read for, and what it would replace as it was.
pub(super) enum ReadForSynth {
    /// The draft itself, edited this often.
    Draft { edits: u64 },
    Sound {
        into: LoadInto,
        replaces: Box<Replaced>,
    },
}

impl ReadForSynth {
    pub(super) fn reading(&self) -> Reading {
        match self {
            Self::Draft { .. } => Reading::Patch,
            Self::Sound { .. } => Reading::Sound,
        }
    }

    fn came_too_late(&self, file: &str) -> String {
        match self {
            Self::Draft { .. } => synth_said::patch_came_too_late(file),
            Self::Sound { .. } => synth_said::sample_came_too_late(file),
        }
    }

    /// The question over what changed while `file` was read; none of one that is gone.
    fn changed_meanwhile(&self, file: &str, lab: &PatchLab) -> Option<String> {
        Some(match self {
            Self::Draft { .. } => synth_said::draft_changed_meanwhile(file),
            Self::Sound { into, .. } => match *into {
                LoadInto::Oscillator(index) => synth_said::oscillator_changed_meanwhile(index),
                LoadInto::Zone { identity, .. } => {
                    synth_said::zone_changed_meanwhile(lab.place_of_zone(identity)?.1)
                }
            },
        })
    }

    fn kept(&self, file: &str, lab: Option<&PatchLab>) -> String {
        match self {
            Self::Draft { .. } => synth_said::kept_the_draft(file),
            Self::Sound { into, .. } => match *into {
                LoadInto::Oscillator(index) => synth_said::kept_the_oscillator(index),
                LoadInto::Zone { identity, place } => {
                    let now = lab.and_then(|lab| lab.place_of_zone(identity));
                    synth_said::kept_the_zone(now.map_or(place, |(_, now)| now))
                }
            },
        }
    }
}

/// What was read, not yet in the draft.
enum ReadHere {
    Patch(Box<Patch>),
    Sound(Box<SampleOscillator>),
}

enum ReadStage {
    Reading {
        file: HeldFile,
        handle: Box<dyn ReadHandle>,
        since: Instant,
    },
    /// What it was to replace changed meanwhile, and the question whether to is open.
    AskingAgain(ReadHere),
}

/// A file read for the Synth view, from its pick's answer until it is in the draft or dropped.
pub(in crate::app) struct ReadingForSynth {
    name: String,
    read_for: ReadForSynth,
    begun: BegunWithDraft,
    stage: ReadStage,
}

impl ReadingForSynth {
    pub(super) fn refusal(&self) -> String {
        self.read_for.reading().still_reading(&self.name)
    }
}

/// A draft being saved, as it was when it was asked to be.
pub(super) struct SavedPatch {
    begun: BegunWithDraft,
    /// The sound its instrument named then: a link never replaces one chosen since.
    named_then: Option<String>,
    /// An undo took its instrument away, and another has its number since.
    instrument_replaced: bool,
    /// How often the draft had been made a duplicate.
    duplications: u32,
    patch: Patch,
}

impl SavedPatch {
    /// Its own instrument, where the project it was begun in is still open.
    pub(super) fn own_instrument(&self, document: u64) -> Option<usize> {
        (self.begun.document == document)
            .then_some(self.begun.instrument)
            .flatten()
    }

    pub(super) fn draft(&self) -> u64 {
        self.begun.draft
    }

    /// An edit was made of a project that had `before` instruments and has `now`.
    pub(super) fn instruments_were_added(&mut self, before: usize, now: usize) {
        if self
            .begun
            .instrument
            .is_some_and(|index| (before..now).contains(&index))
        {
            self.instrument_replaced = true;
        }
    }
}

impl FilesKeptElsewhere {
    /// The number of every synth draft a file chosen, read or written will answer to.
    pub(in crate::app) fn drafts_awaiting_a_file(&self) -> impl Iterator<Item = u64> {
        let picked = match &self.pick {
            Some((Picking::ForSynth(_, begun), _)) => Some(begun.draft),
            _ => None,
        };
        let under_way = match &self.operation {
            Some(Operation::ForSynth(reading)) => Some(reading.begun.draft),
            Some(Operation::MakeFile(making)) => making.saves_the_draft(),
            _ => None,
        };
        picked.into_iter().chain(under_way)
    }
}

impl StudioApp {
    /// New, where the application asks its own question before an unsaved draft is replaced.
    pub(in crate::app) fn new_patch_elsewhere(&mut self) {
        if !self.may_lose_a_draft(LosesADraft::NewPatch) {
            return;
        }
        let Some(lab) = &self.patch_lab else {
            return;
        };
        let mut new = PatchLab::new_preset(lab.track_index);
        new.loaded_from = lab.loaded_from;
        let track = self.name_of_track(lab.track_index);
        self.patch_lab = Some(new);
        self.report(synth_said::new_patch(&track));
    }

    fn name_of_track(&self, index: usize) -> String {
        self.project
            .tracks
            .get(index)
            .map_or_else(String::new, |track| track.name.clone())
    }

    fn begun_with_the_draft(&self) -> Option<BegunWithDraft> {
        Some(BegunWithDraft {
            document: self.document,
            instrument: self.drafts.synth_owner(),
            draft: self.patch_lab.as_ref()?.number(),
        })
    }

    /// Open patch: the question over unsaved changes, then a pick.
    pub(in crate::app) fn open_a_patch_elsewhere(&mut self) {
        if !self.structural_edit_allowed()
            || self.refused_by_an_operation()
            || !self.may_lose_a_draft(LosesADraft::OpenPatch)
        {
            return;
        }
        let Some(edits) = self.patch_lab.as_mut().map(PatchLab::count_edits) else {
            return;
        };
        self.pick_for_the_synth(ReadForSynth::Draft { edits });
    }

    /// Load a sample, into an oscillator or a key zone.
    pub(in crate::app) fn load_a_sound_elsewhere(&mut self, into: LoadInto) {
        if self.refused_by_an_operation() {
            return;
        }
        let Some(replaces) = self
            .patch_lab
            .as_ref()
            .and_then(|lab| lab.replaced_by(into))
        else {
            return;
        };
        self.pick_for_the_synth(ReadForSynth::Sound {
            into,
            replaces: Box::new(replaces),
        });
    }

    fn pick_for_the_synth(&mut self, read_for: ReadForSynth) {
        let Some(begun) = self.begun_with_the_draft() else {
            return;
        };
        self.stop_keyboard();
        self.files.pick = None;
        let kind = kind_of(read_for.reading());
        self.files.pick = Some((
            Picking::ForSynth(read_for, begun),
            self.files.seam.pick(kind),
        ));
    }

    /// Why what was read for the draft is not wanted, where it is not: the draft is gone, or the
    /// oscillator or zone the file was for, though another oscillator may have its place.
    fn no_longer_wanted(
        &mut self,
        read_for: &ReadForSynth,
        begun: BegunWithDraft,
        file: &str,
    ) -> Option<String> {
        if self.where_the_draft_is(begun.draft).is_none() {
            return Some(read_for.came_too_late(file));
        }
        let ReadForSynth::Sound { into, replaces } = read_for else {
            return None;
        };
        let into = *into;
        let lab = self.draft_numbered(begun.draft)?;
        let is_there = lab
            .replaced_by(into)
            .is_some_and(|now| now.is_of_the_same_part(replaces));
        if !is_there {
            return Some(match into {
                LoadInto::Oscillator(index) => synth_said::oscillator_is_gone(index),
                LoadInto::Zone { place, .. } => synth_said::zone_is_gone(place),
            });
        }
        lab.refuses_a_sound(into)
            .map(|reason| crate::speech::unavailable_reason(reason).to_owned())
    }

    /// The pick answered: a file is refused unread by its name or its size, dropped where its draft
    /// is gone, and otherwise read.
    pub(super) fn picked_for_the_synth(
        &mut self,
        read_for: ReadForSynth,
        begun: BegunWithDraft,
        file: HeldFile,
    ) {
        let reading = read_for.reading();
        let limit_bytes = limit_of(reading);
        let refusal = if let Some(operation) = &self.files.operation {
            Some(operation.refusal())
        } else if let Some(sentence) = self.no_longer_wanted(&read_for, begun, &file.name) {
            Some(sentence)
        } else if !kind_of(reading).names(&file.name) {
            Some(match reading {
                Reading::Patch => synth_said::not_a_patch(&file.name),
                _ => crate::speech::pads::not_a_sound(&file.name),
            })
        } else {
            (file.size > limit_bytes).then(|| reading.too_large(&file.name, limit_bytes))
        };
        if let Some(refusal) = refusal {
            self.report(refusal);
            self.files.seam.let_go(file);
            return;
        }
        // One byte more, so that a file that grew is told from one that did not.
        let handle = self.files.seam.read(&file, file.size + 1);
        self.report(reading.reading(&file.name));
        self.files.operation = Some(Operation::ForSynth(ReadingForSynth {
            name: file.name.clone(),
            read_for,
            begun,
            stage: ReadStage::Reading {
                file,
                handle,
                since: Instant::now(),
            },
        }));
    }

    pub(super) fn poll_reading_for_the_synth(&mut self) {
        let deadline = self.files.deadline;
        let Some(Operation::ForSynth(under_way)) = &mut self.files.operation else {
            return;
        };
        let ReadStage::Reading { handle, since, .. } = &mut under_way.stage else {
            return;
        };
        let answer = handle.answer();
        if answer.is_none() && since.elapsed() < deadline {
            return;
        }
        let Some(Operation::ForSynth(ReadingForSynth {
            name,
            read_for,
            begun,
            stage: ReadStage::Reading { file, .. },
        })) = self.files.operation.take()
        else {
            unreachable!("matched above");
        };
        let size = file.size;
        self.files.seam.let_go(file);
        let reading = read_for.reading();
        let read = answer
            .ok_or_else(|| reading.not_given(&name))
            .and_then(|answer| whole(reading, answer, &name, size));
        // Dropped before it is parsed: nothing of it is wanted.
        let read = read.and_then(
            |bytes| match self.no_longer_wanted(&read_for, begun, &name) {
                Some(sentence) => Err(sentence),
                None => read_here(&read_for, &name, &bytes),
            },
        );
        match read {
            Err(sentence) => {
                self.report(sentence);
                self.after_an_operation();
            }
            Ok(read) => self.put_in_the_draft_or_ask(name, read_for, begun, read),
        }
    }

    /// Puts what was read in the draft, or asks first where what it replaces has changed since.
    fn put_in_the_draft_or_ask(
        &mut self,
        name: String,
        read_for: ReadForSynth,
        begun: BegunWithDraft,
        read: ReadHere,
    ) {
        let question = self.draft_numbered(begun.draft).and_then(|lab| {
            let changed = match &read_for {
                ReadForSynth::Draft { edits } => lab.count_edits() != *edits,
                ReadForSynth::Sound { into, replaces } => {
                    lab.replaced_by(*into).as_ref() != Some(&**replaces)
                }
            };
            changed
                .then(|| read_for.changed_meanwhile(&name, lab))
                .flatten()
        });
        match question {
            Some(question) if !self.files_broken(Broken::PutWithoutLookingAgain) => {
                self.stop_keyboard();
                self.files.operation = Some(Operation::ForSynth(ReadingForSynth {
                    name,
                    read_for,
                    begun,
                    stage: ReadStage::AskingAgain(read),
                }));
                self.ask(
                    Asking::ReplaceWhatChanged,
                    synth_said::CHANGED_MEANWHILE_TITLE,
                    question,
                );
            }
            _ => {
                let said = self.put_in_the_draft(&name, &read_for, begun, read);
                self.report(said);
                self.after_an_operation();
            }
        }
    }

    /// The answer about a draft edited while its file was read; false where the question was about
    /// another view's file.
    pub(super) fn replace_in_the_draft_answered(&mut self, reply: Reply) -> bool {
        let (name, read_for, begun, read) = match self.files.operation.take() {
            Some(Operation::ForSynth(ReadingForSynth {
                name,
                read_for,
                begun,
                stage: ReadStage::AskingAgain(read),
            })) => (name, read_for, begun, read),
            other => {
                self.files.operation = other;
                return false;
            }
        };
        let said = match reply {
            Reply::No => read_for.kept(&name, self.draft_numbered(begun.draft).as_deref()),
            Reply::Yes => self
                .no_longer_wanted(&read_for, begun, &name)
                .unwrap_or_else(|| self.put_in_the_draft(&name, &read_for, begun, read)),
        };
        self.report(said);
        self.after_an_operation();
        true
    }

    fn put_in_the_draft(
        &mut self,
        file: &str,
        read_for: &ReadForSynth,
        begun: BegunWithDraft,
        read: ReadHere,
    ) -> String {
        let Some(whose) = self.where_the_draft_is(begun.draft) else {
            return read_for.came_too_late(file);
        };
        match (read, read_for) {
            (ReadHere::Patch(patch), _) => self.replace_the_draft(*patch, file, begun, &whose),
            (ReadHere::Sound(sample), ReadForSynth::Sound { into, .. }) => {
                let name = sample.name.clone();
                let into = *into;
                let limited = !self.files_broken(Broken::DraftsSamplesUncounted);
                let Some(lab) = self.draft_numbered(begun.draft) else {
                    return read_for.came_too_late(file);
                };
                let which = whose.which(lab);
                let Some(with) = lab.with_sample(into, *sample) else {
                    return read_for.came_too_late(file);
                };
                if limited && with.bytes > LIVE_SAMPLE_LIMIT_BYTES {
                    return synth_said::no_room_for(file, with.bytes, LIVE_SAMPLE_LIMIT_BYTES);
                }
                lab.take(with);
                match into {
                    LoadInto::Oscillator(index) => synth_said::sample_loaded(&name, index, which),
                    LoadInto::Zone { identity, place } => {
                        let place = lab.place_of_zone(identity).map_or(place, |(_, now)| now);
                        synth_said::zone_loaded(&name, place, which)
                    }
                }
            }
            (ReadHere::Sound(_), ReadForSynth::Draft { .. }) => read_for.came_too_late(file),
        }
    }

    /// Opens `patch` as the draft in place of the one it was opened over.
    fn replace_the_draft(
        &mut self,
        patch: Patch,
        file: &str,
        begun: BegunWithDraft,
        whose: &DraftIs,
    ) -> String {
        let Some(replaced) = self.draft_numbered(begun.draft) else {
            return synth_said::patch_came_too_late(file);
        };
        let mut lab = PatchLab::draft(patch, file.to_owned(), replaced.track_index);
        // Its track plays what it did, until the draft is saved.
        lab.loaded_from = replaced.loaded_from;
        let name = lab.patch.name.clone();
        match whose {
            DraftIs::Shown => {
                let track = self.name_of_track(lab.track_index);
                self.patch_lab = Some(lab);
                synth_said::patch_opened(&name, &track)
            }
            DraftIs::Parked { instrument, track } => {
                self.drafts.replace_synth(*instrument, lab);
                synth_said::patch_opened_for(&name, track)
            }
        }
    }

    /// Save & assign: the edits as they are now, also while they are kept aside for a comparison,
    /// to a place asked for in this frame. Refused before that where this page could not open the
    /// file again.
    pub(in crate::app) fn save_the_patch_elsewhere(&mut self) {
        if self.refused_by_an_operation() {
            return;
        }
        let Some(begun) = self.begun_with_the_draft() else {
            return;
        };
        let Some(lab) = &mut self.patch_lab else {
            return;
        };
        if lab.track_index >= self.project.tracks.len() {
            self.report(synth_said::ITS_TRACK_IS_GONE);
            return;
        }
        lab.count_edits();
        let patch = lab.edited_patch().clone();
        let duplications = lab.duplications();
        let name = last_component(lab.save_file_name()).to_owned();
        let size = patch.validate().and_then(|()| patch.written_bytes());
        let refusal = match size {
            Err(error) => Some(synth_said::not_saved(&error.to_string())),
            Ok(size) if size as u64 > LIVE_PATCH_LIMIT_BYTES => Some(
                synth_said::too_large_to_open_again(&name, size, LIVE_PATCH_LIMIT_BYTES),
            ),
            Ok(_) => None,
        };
        if let Some(refusal) = refusal {
            self.report(refusal);
            return;
        }
        self.stop_keyboard();
        // An instrument added in this frame is not one that comes after the save.
        self.record_pending_edit();
        let named_then = begun
            .instrument
            .and_then(|index| self.sound_named_by(index, SourceKind::Patch))
            .map(str::to_owned);
        let saved = SavedPatch {
            begun,
            named_then,
            instrument_replaced: false,
            duplications,
            patch,
        };
        self.place_a_file_made_here(FileToMake::Patch, name, MadeHere::Patch(Box::new(saved)));
    }

    /// The patch's text, held as a picked file is, so that what is written and what is loaded for
    /// the visit are the same bytes.
    pub(super) fn write_the_patch(&mut self) {
        let Some(making) = self.making_mut() else {
            return;
        };
        let Some(MadeHere::Patch(saved)) = &making.made_here else {
            return;
        };
        match saved.patch.to_json_pretty() {
            Ok(text) => self.write_what_was_made(text.into_bytes()),
            Err(error) => {
                self.end_the_made_file(synth_said::not_saved(&error.to_string()), true);
            }
        }
    }

    /// The file is written: what was written is what the draft's Reset returns to, wherever the
    /// draft is by now, whatever becomes of the rest of the save. A duplicate made of it since is
    /// another patch, of a name of its own and not saved.
    pub(super) fn the_patch_is_written(&mut self) {
        let Some(making) = self.making_mut() else {
            return;
        };
        let name = making.name.clone();
        let Some(MadeHere::Patch(saved)) = &making.made_here else {
            return;
        };
        let (begun, duplications) = (saved.begun, saved.duplications);
        let written = saved.patch.clone();
        if let Some(lab) = self.draft_numbered(begun.draft)
            && lab.duplications() == duplications
        {
            lab.mark_written(written, name);
        }
    }

    /// The saved patch, inspected, among the visit's loaded sounds, and only then given to the
    /// instrument it was begun for, if that is still there and still names the sound it did.
    pub(super) fn the_saved_patch_is_inspected(
        &mut self,
        saved: SavedPatch,
        file: HeldFile,
        answer: Result<Inspected, String>,
    ) {
        let name = file.name.clone();
        let inspected = match answer {
            Ok(inspected) => inspected,
            Err(cause) => {
                self.files.seam.let_go(file);
                self.end_the_made_file(synth_said::saved_not_checked(&name, &cause), false);
                return;
            }
        };
        let number = file.number;
        self.sounds.remember(Sound {
            name: inspected.name.clone(),
            reference: name.clone(),
            kind: SoundKind::Synth,
            user: true,
        });
        if let Some(replaced) = self.files.loaded.insert(SourceKind::Patch, file, inspected) {
            self.let_go_unloaded(replaced);
        }
        let linked = if saved.instrument_replaced {
            Err(Linked::TrackGone)
        } else {
            self.instrument_to_link(
                SourceKind::Patch,
                saved.begun.document,
                saved.begun.instrument,
                saved.named_then.as_deref(),
                &name,
            )
        };
        let sentence = match linked {
            Err(Linked::AnotherSound) => synth_said::saved_another_sound(&name),
            Err(_) => synth_said::saved_track_gone(&name),
            Ok(instrument) => {
                self.link_the_saved_patch(instrument, &saved, &name, number);
                let track = self.track_playing(instrument).unwrap_or_default();
                let edited_since = self
                    .unsaved_synths()
                    .iter()
                    .any(|(draft, _)| *draft == saved.begun.draft);
                synth_said::saved_here(&name, &track, edited_since)
            }
        };
        self.end_the_made_file(sentence, false);
    }

    fn link_the_saved_patch(&mut self, index: usize, saved: &SavedPatch, name: &str, number: u64) {
        let before = self.project.instruments[index].clone();
        let instrument = &mut self.project.instruments[index];
        let InstrumentSource::Synth { patch } = &mut instrument.source else {
            return;
        };
        // A reference the file already satisfies is kept, so a project keeps naming its folder.
        if last_component(patch) != name {
            name.clone_into(patch);
        }
        let reference = patch.clone();
        instrument.apply_patch_metadata(&saved.patch);
        if *instrument != before {
            self.dirty = true;
        }
        // The draft goes on as it is, of this file now, and is not read again.
        if let Some(lab) = self.draft_numbered(saved.begun.draft) {
            lab.loaded_from = Some(number);
        }
        if self.drafts.synth_owner() == Some(index)
            && let Some(lab) = &self.patch_lab
            && lab.number() == saved.begun.draft
        {
            self.keyboard_patch.hold(Some(number));
            if self.keyboard_binding.is_some() {
                self.keyboard_binding = Some((self.roll.selected_track, reference));
            }
        }
    }
}

fn read_here(read_for: &ReadForSynth, name: &str, bytes: &[u8]) -> Result<ReadHere, String> {
    let reading = read_for.reading();
    let could_not = |cause: String| reading.could_not(name, cause.trim_end_matches('.'));
    match read_for {
        ReadForSynth::Draft { .. } => patch_in(bytes)
            .map(|patch| ReadHere::Patch(Box::new(patch)))
            .map_err(|unread| match unread {
                Unread::TooManyNumbers => {
                    synth_said::numbers_too_large(name, LIVE_NUMBERS_LIMIT_BYTES)
                }
                Unread::TooManySamples => {
                    synth_said::patch_holds_too_much(name, LIVE_SAMPLE_LIMIT_BYTES)
                }
                Unread::Because(cause) => could_not(cause),
            }),
        // A sound longer than a sample may be is refused from its header, undecoded.
        ReadForSynth::Sound { .. } => SampleOscillator::from_audio_bytes(name, bytes)
            .map(|sample| ReadHere::Sound(Box::new(sample)))
            .map_err(|error| could_not(error.to_string())),
    }
}
